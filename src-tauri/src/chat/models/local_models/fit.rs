//! What this computer makes of a local model: one judgement for the profiles (`device::verdicts`)
//! and for the catalogue, so two lists cannot disagree about the same file (change
//! `settings-in-order`, D2). The offline speed estimates are adapted from llmfit (see
//! THIRD-PARTY-NOTICES.md).
use super::{
    device::{self, Backend, Candidate, Device, Hardware, TestResult, Verdict},
    speech_choice, Entry, Kind,
};
use serde::Serialize;

/// What one model does here.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Judged {
    pub verdict: Verdict,
    /// The speed the verdict comes from; `None` when the model is not available here.
    pub tokens_per_second: Option<f64>,
    /// The speed comes from the short test on this device, not from an estimate.
    pub measured: bool,
    /// The free memory it needs, when that is what it lacks.
    pub needs_gb: Option<u32>,
}

/// Judges `model` on `d`: whether it fits, then how fast it answers, from the short test when it
/// ran on this device and from the estimate otherwise. An estimate can be wrong by a factor of
/// two, so only a measurement says "too slow": with Privado off, that sends a profile to the cloud.
pub(super) fn judge(
    model: &Candidate,
    hw: &Hardware,
    d: &Device,
    test: Option<&TestResult>,
) -> Judged {
    if !device::fits(model, device::memory_gb(hw, d)) {
        return Judged {
            verdict: Verdict::NotAvailable,
            tokens_per_second: None,
            measured: false,
            needs_gb: Some(device::needs_gb(model)),
        };
    }
    let tested = device::estimate(model, d, test);
    let measured = tested.is_some();
    let tps =
        tested.unwrap_or_else(|| speed(d, model.file_gb, model.billions, model.active_billions));
    let verdict = if tps >= device::FAST_ENOUGH {
        Verdict::Runs
    } else if !measured || tps >= device::USABLE {
        Verdict::Slower
    } else {
        Verdict::NotAvailable
    };
    Judged {
        verdict,
        tokens_per_second: Some(tps).filter(|_| verdict != Verdict::NotAvailable),
        measured,
        needs_gb: None,
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Fit {
    verdict: Verdict,
    measured: bool,
    needs_gb: Option<u32>,
    score: u32,
    tokens_per_second: Option<u32>,
    best_quant: Option<&'static str>,
}

// GB/s. Match whole names, with more specific variants before the base cards.
fn bandwidth(name: &str) -> Option<f64> {
    let name = format!(" {} ", name.to_ascii_lowercase());
    if name.contains("laptop") {
        return None;
    }
    [
        ("5090", 1792.),
        ("5080", 960.),
        ("5070 ti", 896.),
        ("5070", 672.),
        ("5060", 448.),
        ("4090", 1008.),
        ("4080 super", 736.),
        ("4080", 717.),
        ("4070 ti super", 672.),
        ("4070", 504.),
        ("4060 ti", 288.),
        ("4060", 272.),
        ("3090 ti", 1008.),
        ("3090", 936.),
        ("3080 ti", 912.),
        ("3080", 760.),
        ("3070 ti", 608.),
        ("3070", 448.),
        ("3060 ti", 448.),
        ("3060", 360.),
        ("2080 ti", 616.),
        ("2080", 448.),
        ("2070", 448.),
        ("2060", 336.),
        ("1080 ti", 484.),
        ("1080", 320.),
        ("h100", 3350.),
        ("a100", 2039.),
        ("a6000", 768.),
        ("a10", 600.),
        ("l40s", 864.),
        ("l4", 300.),
        ("t4", 320.),
        ("9070", 640.),
        ("7900 xtx", 960.),
        ("7900 xt", 800.),
        ("7800 xt", 624.),
        ("7700 xt", 432.),
        ("7600 xt", 288.),
        ("6950 xt", 576.),
        ("6900 xt", 512.),
        ("6800", 512.),
        ("6700 xt", 384.),
        ("6600", 224.),
        ("m4 max", 546.),
        ("m4 pro", 273.),
        ("m4", 120.),
        ("m3 ultra", 819.),
        ("m3 max", 400.),
        ("m3 pro", 150.),
        ("m3", 100.),
        ("m2 ultra", 800.),
        ("m2 max", 400.),
        ("m2 pro", 200.),
        ("m2", 100.),
        ("m1 ultra", 800.),
        ("m1 max", 400.),
        ("m1 pro", 200.),
        ("m1", 68.),
    ]
    .into_iter()
    .find(|(model, _)| name.contains(&format!(" {model} ")))
    .map(|(_, gbps)| gbps)
}

// Approximate GGUF bytes per parameter including block metadata.
fn best_quant(billions: f64, available: f64) -> Option<&'static str> {
    [
        ("Q8_0", 1.06),
        ("Q6_K", 0.82),
        ("Q5_K_M", 0.71),
        ("Q4_K_M", 0.61),
        ("Q3_K_M", 0.48),
        ("Q2_K", 0.37),
    ]
    .into_iter()
    .find(|(_, bytes)| device::fits_in(billions * bytes, available))
    .map(|(q, _)| q)
}

fn speed(d: &Device, gb: f64, total: f64, active: f64) -> f64 {
    // A spill reads from slower system RAM. Use the CPU estimate in that case.
    let backend = if d.vram_mb.is_some_and(|mb| f64::from(mb) / 1024. < gb + 0.5) {
        Backend::Cpu
    } else {
        d.backend
    };
    if let Some(bw) = bandwidth(&d.name).filter(|_| backend != Backend::Cpu) {
        return 0.55 * bw / (gb * active / total);
    }
    // All pinned chat files are Q4_K_M (baseline multiplier 1).
    let k = match backend {
        Backend::Cuda => 220.,
        Backend::Metal => 160.,
        Backend::Vulkan => 150.,
        Backend::Cpu if cfg!(any(target_arch = "arm", target_arch = "aarch64")) => 90.,
        Backend::Cpu => 70.,
    };
    k / active
}

/// Dictation: the memory decides, and `rank` says which models suit this much of it. It does not
/// answer, so it has no speed.
fn evaluate_speech(e: &Entry, hw: &Hardware) -> Option<Fit> {
    let ram = hw.ram_free_mb.or(hw.ram_total_mb)?;
    let rank = speech_choice::rank(e.id, ram);
    let gb = f64::from(e.size_mb) / 1000.;
    let fits = device::fits_in(gb, f64::from(ram) / 1024.);
    Some(Fit {
        verdict: match (fits, rank > 100) {
            (false, _) => Verdict::NotAvailable,
            (true, true) => Verdict::Runs,
            (true, false) => Verdict::Slower,
        },
        measured: false,
        needs_gb: (!fits).then(|| device::needed(gb)),
        score: if fits {
            rank.saturating_sub(100) * 10
        } else {
            0
        },
        tokens_per_second: None,
        best_quant: None,
    })
}

/// What the catalogue says of `e`; `None` for what this computer's memory says nothing about.
pub(super) fn evaluate(
    e: &'static Entry,
    hw: &Hardware,
    d: &Device,
    test: Option<&TestResult>,
) -> Option<Fit> {
    let available = device::memory_gb(hw, d)?;
    if e.kind == Kind::Speech {
        return evaluate_speech(e, hw);
    }
    let model = Candidate::alone(e)?;
    let judged = judge(&model, hw, d, test);
    let score = judged.tokens_per_second.map_or(0, |tps| {
        let share = (model.file_gb + 0.5) / available;
        let memory = (share / 0.5).min(1.).min((1. - share) / 0.2);
        (65. * memory + 35. * (tps / device::FAST_ENOUGH).min(1.)).round() as u32
    });
    Some(Fit {
        verdict: judged.verdict,
        measured: judged.measured,
        needs_gb: judged.needs_gb,
        score,
        tokens_per_second: judged
            .tokens_per_second
            .map(|tps| tps.round().max(1.) as u32),
        best_quant: best_quant(model.billions, available),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::local_models::CATALOG;

    #[test]
    fn precision_and_pinned_file_are_distinct() {
        // The same rule as for the pinned file: 0.5 GB beside it, in 70 % of the memory.
        for (gb, q) in [
            (13., Some("Q8_0")),
            (11., Some("Q6_K")),
            (9., Some("Q5_K_M")),
            (8., Some("Q4_K_M")),
            (7., Some("Q3_K_M")),
            (5., Some("Q2_K")),
            (4., None),
        ] {
            assert_eq!(best_quant(8., gb), q);
        }
        let mut hw = Hardware::default();
        let d = device::chain(&hw, false).pop().unwrap();
        let model = &CATALOG[0];
        assert!(evaluate(model, &hw, &d, None).is_none());
        hw.ram_free_mb = Some(0);
        let none = evaluate(model, &hw, &d, None).unwrap();
        assert_eq!((none.verdict, none.score), (Verdict::NotAvailable, 0));
        assert!(none.needs_gb.is_some(), "it says what it lacks");
        hw.ram_free_mb = Some(16384);
        for e in CATALOG.iter().filter(|e| e.kind == Kind::Chat) {
            assert!(evaluate(e, &hw, &d, None).is_some());
        }
    }

    #[test]
    fn score_favours_the_middle_of_memory_and_slow_is_still_runnable() {
        let mut hw = Hardware::default();
        let d = device::chain(&hw, false).pop().unwrap();
        let model = CATALOG.iter().find(|e| e.id == "qwen3.5-9b").unwrap();
        let mut at = |share: f64| {
            hw.ram_free_mb =
                Some(((f64::from(model.size_mb) / 1000. + 0.5) * 1024. / share) as u32);
            evaluate(model, &hw, &d, None).unwrap()
        };
        let middle = at(0.65);
        assert_eq!(middle.verdict, Verdict::Slower);
        assert!(middle.score > at(0.25).score);
        assert!(middle.score > at(0.92).score);
        // Past 70 % of the free memory it does not fit, as for a profile.
        assert_eq!(at(0.72).verdict, Verdict::NotAvailable);
        assert_eq!(at(0.99).verdict, Verdict::NotAvailable);
    }

    /// The two lists were two judges: on this computer the catalogue called a model "Slow" that
    /// the profile, a card above, said should run.
    #[test]
    fn a_profile_and_the_catalogue_say_the_same_of_the_same_model() {
        let test = |tokens_per_second| TestResult {
            model: "local/qwen3.5-0.8b".into(),
            billions: Some(0.8),
            measured: vec![device::Measurement {
                device_id: device::CPU_ID.into(),
                device_name: "Processor".into(),
                driver: None,
                tokens_per_second,
                prompt_per_second: None,
            }],
            at: "2026-12-23T00:00:00Z".into(),
        };
        let slow = test(12.);
        let fast = test(400.);
        for ram_gb in [4, 8, 16, 32, 64] {
            let hw = Hardware {
                ram_total_mb: Some(ram_gb * 1024),
                ram_free_mb: Some(ram_gb * 1024 / 3 * 2),
                ..Hardware::default()
            };
            let d = device::chain(&hw, false).pop().unwrap();
            for test in [None, Some(&slow), Some(&fast)] {
                for p in device::verdicts(&hw, &d, test, &Default::default()) {
                    // Equilibrado's brings the image reader, which the catalogue's does not.
                    let Some(id) = p.model_id.filter(|_| !p.vision) else {
                        continue;
                    };
                    let e = crate::chat::local_models::entry(&id).unwrap();
                    let fit = evaluate(e, &hw, &d, test).unwrap();
                    assert_eq!(
                        (fit.verdict, fit.measured, fit.needs_gb),
                        (p.verdict, p.measured, p.needs_gb),
                        "{id} with {ram_gb} GB"
                    );
                    assert_eq!(
                        fit.tokens_per_second,
                        p.tokens_per_second.map(|t| t.round().max(1.) as u32),
                        "{id} with {ram_gb} GB"
                    );
                }
            }
        }
    }

    #[test]
    fn only_a_measurement_says_too_slow() {
        let hw = Hardware {
            ram_free_mb: Some(64 * 1024),
            ..Hardware::default()
        };
        let d = device::chain(&hw, false).pop().unwrap();
        // A dense 30B on a processor: the estimate is about 2 tokens a second.
        let model = Candidate {
            id: "test",
            name: "Test",
            file_gb: 18.,
            billions: 30.,
            active_billions: 30.,
            vision: false,
        };
        let estimated = judge(&model, &hw, &d, None);
        assert_eq!(estimated.verdict, Verdict::Slower);
        assert!(estimated
            .tokens_per_second
            .is_some_and(|t| t < device::USABLE));
        assert!(!estimated.measured);
        let test = TestResult {
            model: "local/test".into(),
            billions: Some(30.),
            measured: vec![device::Measurement {
                device_id: d.id.clone(),
                device_name: d.name.clone(),
                driver: None,
                tokens_per_second: 3.,
                prompt_per_second: None,
            }],
            at: "2026-12-23T00:00:00Z".into(),
        };
        let measured = judge(&model, &hw, &d, Some(&test));
        assert_eq!(measured.verdict, Verdict::NotAvailable);
        assert!(measured.measured);
        assert_eq!(measured.needs_gb, None, "it fits: memory is not the reason");
    }

    #[test]
    fn bandwidth_and_backend_estimates_use_active_weights() {
        let mut d = device::chain(&Hardware::default(), false).pop().unwrap();
        d.backend = Backend::Cuda;
        assert_eq!(speed(&d, 5., 8., 4.), 55.);
        d.name = "NVIDIA GeForce RTX 4090".into();
        assert!((speed(&d, 5., 8., 4.) - 221.76).abs() < 0.01);
        assert_eq!(bandwidth("Apple M2 Max"), Some(400.));
        assert_eq!(bandwidth("RTX 4090 Laptop GPU"), None);
    }
}
