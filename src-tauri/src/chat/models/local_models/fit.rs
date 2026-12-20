//! Offline catalogue estimates adapted from llmfit (see THIRD-PARTY-NOTICES.md).
use super::{
    device::{self, Backend, Device, Hardware},
    speech_choice, Entry, Kind,
};
use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Rating {
    Runs,
    Slow,
    TooLarge,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Fit {
    rating: Rating,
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

// Approximate GGUF bytes per parameter including block metadata. Reserve half a GB for context.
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
    .find(|(_, bytes)| billions * bytes + 0.5 <= available * 0.98)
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

pub(super) fn evaluate(e: &Entry, hw: &Hardware, d: &Device) -> Option<Fit> {
    let available = device::memory_gb(hw, d)?;
    let gb = f64::from(e.size_mb) / 1000.;
    let mut fit = Fit {
        rating: Rating::TooLarge,
        score: 0,
        tokens_per_second: None,
        best_quant: None,
    };
    if e.kind == Kind::Speech {
        let ram = hw.ram_free_mb.or(hw.ram_total_mb)?;
        let rank = speech_choice::rank(e.id, ram);
        if gb + 0.5 <= f64::from(ram) / 1024. * 0.98 {
            fit.rating = if rank > 100 {
                Rating::Runs
            } else {
                Rating::Slow
            };
            fit.score = rank.saturating_sub(100) * 10;
        }
        return Some(fit);
    }
    if e.kind != Kind::Chat {
        return None;
    }
    let (total, active) = if let Some(model) = &e.llama {
        (model.billions, model.active_billions)
    } else {
        let b =
            e.id.rsplit('-')
                .next()?
                .strip_suffix('b')?
                .parse::<f64>()
                .ok()?;
        (b, b)
    };
    fit.best_quant = best_quant(total, available);
    if gb + 0.5 > available * 0.98 {
        return Some(fit);
    }
    let tps = speed(d, gb, total, active);
    let share = (gb + 0.5) / available;
    let memory = (share / 0.5).min(1.).min((1. - share) / 0.2);
    fit.score = (65. * memory + 35. * (tps / device::FAST_ENOUGH).min(1.)).round() as u32;
    fit.tokens_per_second = Some(tps.round().max(1.) as u32);
    fit.rating = if tps >= device::FAST_ENOUGH {
        Rating::Runs
    } else {
        Rating::Slow
    };
    Some(fit)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::local_models::CATALOG;

    #[test]
    fn precision_and_pinned_file_are_distinct() {
        for (gb, q) in [
            (10., Some("Q8_0")),
            (8., Some("Q6_K")),
            (6.5, Some("Q5_K_M")),
            (6., Some("Q4_K_M")),
            (5., Some("Q3_K_M")),
            (4., Some("Q2_K")),
            (3., None),
        ] {
            assert_eq!(best_quant(8., gb), q);
        }
        let mut hw = Hardware::default();
        let d = device::chain(&hw, false).pop().unwrap();
        let model = &CATALOG[0];
        assert!(evaluate(model, &hw, &d).is_none());
        hw.ram_free_mb = Some(0);
        assert_eq!(evaluate(model, &hw, &d).unwrap().rating, Rating::TooLarge);
        hw.ram_free_mb = Some(16384);
        for e in CATALOG.iter().filter(|e| e.kind == Kind::Chat) {
            assert!(evaluate(e, &hw, &d).is_some());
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
            evaluate(model, &hw, &d).unwrap()
        };
        let middle = at(0.65);
        assert_eq!(middle.rating, Rating::Slow);
        assert!(middle.score > at(0.25).score);
        assert!(middle.score > at(0.92).score);
        assert_eq!(at(0.99).rating, Rating::TooLarge);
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
