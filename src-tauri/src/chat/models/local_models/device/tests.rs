//! The fallback chain and the verdicts with simulated hardware (report 05 §6.2, §7.2).

use super::*;

const GB: u32 = 1024;

/// A computer with `ram` GB, about a third of it in use, and these cards.
fn computer(ram: u32, gpus: Vec<Gpu>) -> Hardware {
    Hardware {
        ram_total_mb: Some(ram * GB),
        ram_free_mb: Some(ram * GB * 2 / 3),
        gpus,
        cpu: Cpu {
            name: Some("Test CPU".into()),
            threads: Some(8),
            features: vec!["avx2".into()],
        },
        apple_silicon: false,
        runtime_listed: false,
    }
}

fn card(name: &str, vendor: GpuVendor, kind: GpuKind, vram_gb: Option<u32>, llama: &str) -> Gpu {
    Gpu {
        name: name.into(),
        vendor,
        kind,
        vram_mb: vram_gb.map(|v| v * GB),
        free_mb: None,
        driver: Some("1.0".into()),
        llama_device: Some(llama.into()),
    }
}

fn nvidia(vram_gb: u32) -> Gpu {
    card(
        "NVIDIA Test",
        GpuVendor::Nvidia,
        GpuKind::Dedicated,
        Some(vram_gb),
        "Vulkan1",
    )
}

fn igpu() -> Gpu {
    card(
        "Intel Graphics",
        GpuVendor::Intel,
        GpuKind::Integrated,
        None,
        "Vulkan0",
    )
}

fn ids(chain: &[Device]) -> Vec<&str> {
    chain.iter().map(|d| d.id.as_str()).collect()
}

fn verdict_of(v: &[ProfileVerdict], p: Profile) -> &ProfileVerdict {
    v.iter().find(|x| x.profile == p).unwrap()
}

/// A test that measured `speeds` (device id, tok/s) with a 4B model.
fn tested(speeds: &[(&str, f64)]) -> TestResult {
    TestResult {
        model: "local/qwen3.5-4b".into(),
        billions: Some(4.0),
        measured: speeds
            .iter()
            .map(|(id, s)| Measurement {
                device_id: id.to_string(),
                device_name: id.to_string(),
                driver: if *id == CPU_ID {
                    None
                } else {
                    Some("1.0".into())
                },
                tokens_per_second: *s,
                prompt_per_second: None,
            })
            .collect(),
        at: "2026-12-17T12:00:00Z".into(),
    }
}

fn no_choice() -> BTreeMap<Profile, String> {
    BTreeMap::new()
}

#[test]
fn no_gpu_runs_on_the_processor_and_inteligente_is_not_available() {
    let hw = computer(16, vec![]);
    let chain = chain(&hw, false);
    assert_eq!(ids(&chain), ["cpu"]);
    assert_eq!(chain[0].llama_device.as_deref(), Some("none"));
    let device = automatic(&chain, &[], None).unwrap();
    let v = verdicts(&hw, device, None, &no_choice());
    assert_eq!(verdict_of(&v, Profile::Fast).verdict, Verdict::Runs);
    assert_eq!(verdict_of(&v, Profile::Fast).model, "Qwen3.5 2B");
    let balanced = verdict_of(&v, Profile::Balanced);
    assert_eq!(balanced.model, "Qwen3.5 9B");
    // No test yet: an estimate, which says so and never sends the profile to the cloud.
    assert_eq!(balanced.verdict, Verdict::Slower);
    assert!(balanced.tokens_per_second.is_some() && !balanced.measured);
    assert!(balanced.vision, "Equilibrado reads images");
    assert_eq!(balanced.size_mb, 5_681 + 918, "the projector comes with it");
    // 16 GB, a third in use: MiniCPM5's 9.1 GB needs 14 GB free.
    let smart = verdict_of(&v, Profile::Smart);
    assert_eq!(smart.model, "MiniCPM5 15B-A2.5B");
    assert_eq!(smart.verdict, Verdict::NotAvailable);
    assert_eq!(smart.needs_gb, Some(14), "(9.1 + 0.5) / 0.7, rounded up");
    assert_eq!(smart.options.len(), 2, "MiniCPM5 or Gemma 4 12B");
    // An 8 GB laptop with 6 GB free: the table's 8 GB row; Inteligente has no model there and
    // says what the smallest one needs.
    let mut small = computer(8, vec![]);
    small.ram_free_mb = Some(6 * GB);
    let v = verdicts(&small, &chain[0], None, &no_choice());
    assert_eq!(verdict_of(&v, Profile::Fast).model, "Qwen3.5 2B");
    let balanced = verdict_of(&v, Profile::Balanced);
    assert_eq!(
        (balanced.model.as_str(), balanced.verdict),
        ("Qwen3.5 4B", Verdict::Runs)
    );
    let smart = verdict_of(&v, Profile::Smart);
    assert_eq!(smart.verdict, Verdict::NotAvailable);
    assert_eq!(smart.model_id, None);
    assert_eq!(smart.needs_gb, Some(14));
    // 4 GB: the 0.8B, as the canonical view says; the 2B only if it fits, and here it does not.
    let mut tiny = computer(4, vec![]);
    tiny.ram_free_mb = Some(2 * GB);
    let v = verdicts(&tiny, &chain[0], None, &no_choice());
    assert_eq!(verdict_of(&v, Profile::Fast).model, "Qwen3.5 0.8B");
    assert_eq!(verdict_of(&v, Profile::Fast).verdict, Verdict::Runs);
    let balanced = verdict_of(&v, Profile::Balanced);
    assert_eq!(
        (balanced.model.as_str(), balanced.verdict),
        ("Qwen3.5 2B", Verdict::NotAvailable)
    );
    assert_eq!(balanced.needs_gb, Some(4));
}

#[test]
fn a_dedicated_card_of_each_size_comes_first() {
    // (VRAM, Equilibrado, Inteligente) with 16 GB of RAM beside the card; all fit.
    for (vram, balanced, smart) in [
        (4, "Qwen3.5 9B", "MiniCPM5 15B-A2.5B"),
        (8, "Qwen3.5 9B", "Gemma 4 12B"),
        (16, "Gemma 4 12B", "Gemma 4 26B-A4B"),
        (24, "Gemma 4 12B", "Gemma 4 26B-A4B"),
    ] {
        let hw = computer(16, vec![nvidia(vram)]);
        let chain = chain(&hw, false);
        assert_eq!(ids(&chain), ["gpu:NVIDIA Test", "cpu"], "{vram} GB");
        let gpu = automatic(&chain, &[], None).unwrap();
        assert_eq!(
            (gpu.kind, gpu.backend),
            (DeviceKind::DedicatedGpu, Backend::Vulkan)
        );
        assert_eq!(gpu.vram_mb, Some(vram * GB));
        let v = verdicts(&hw, gpu, None, &no_choice());
        for p in Profile::ALL {
            let judged = verdict_of(&v, p);
            assert_ne!(judged.verdict, Verdict::NotAvailable, "{vram} GB {p:?}");
            assert_eq!(judged.needs_gb, None, "{vram} GB {p:?}");
        }
        assert_eq!(
            verdict_of(&v, Profile::Balanced).model,
            balanced,
            "{vram} GB"
        );
        assert_eq!(verdict_of(&v, Profile::Smart).model, smart, "{vram} GB");
    }
    // The owner's PC: 4 GB card beside 22 of 30 GB free; Gemma 4 26B-A4B fits by offloading.
    let mut owner = computer(30, vec![nvidia(4)]);
    owner.ram_free_mb = Some(22 * GB);
    let chain = chain(&owner, false);
    let v = verdicts(&owner, &chain[0], None, &no_choice());
    let smart = verdict_of(&v, Profile::Smart);
    assert_eq!(
        (smart.model.as_str(), smart.verdict),
        ("Gemma 4 26B-A4B", Verdict::Runs)
    );
    // The alternative, chosen in the advanced setting.
    let choices = BTreeMap::from([(Profile::Smart, "qwen3.6-35b-a3b".to_string())]);
    let v = verdicts(&owner, &chain[0], None, &choices);
    let smart = verdict_of(&v, Profile::Smart);
    assert_eq!(smart.model_id.as_deref(), Some("qwen3.6-35b-a3b"));
    assert_eq!(
        smart.verdict,
        Verdict::NotAvailable,
        "22 GB do not fit here"
    );
    assert_eq!(smart.needs_gb, Some(33));
}

#[test]
fn nvidia_uses_cuda_when_that_build_is_here_and_cards_are_ordered() {
    let amd = card(
        "Radeon",
        GpuVendor::Amd,
        GpuKind::Dedicated,
        Some(24),
        "Vulkan2",
    );
    let mut big = nvidia(16);
    big.name = "NVIDIA Big".into();
    let hw = computer(32, vec![igpu(), nvidia(8), amd, big]);
    let chain = chain(&hw, true);
    let order: Vec<_> = chain
        .iter()
        .map(|d| (d.name.as_str(), d.backend, d.vram_mb))
        .collect();
    assert_eq!(
        order,
        [
            ("NVIDIA Big", Backend::Cuda, Some(16 * GB)),
            ("NVIDIA Test", Backend::Cuda, Some(8 * GB)),
            ("Radeon", Backend::Vulkan, Some(24 * GB)),
            ("Intel Graphics", Backend::Vulkan, None),
            ("Test CPU", Backend::Cpu, None),
        ]
    );
    assert!(chain[3].needs_gain);
    // Two identical cards keep apart.
    let twins = super::chain(&computer(32, vec![nvidia(8), nvidia(8)]), false);
    assert_eq!(
        ids(&twins),
        ["gpu:NVIDIA Test", "gpu:NVIDIA Test (2)", "cpu"]
    );
}

#[test]
fn an_integrated_card_needs_a_measured_gain() {
    let hw = computer(16, vec![igpu()]);
    let chain = chain(&hw, false);
    assert_eq!(ids(&chain), ["gpu:Intel Graphics", "cpu"]);
    assert_eq!(chain[0].kind, DeviceKind::IntegratedGpu);
    assert_eq!(automatic(&chain, &[], None).unwrap().id, "cpu", "untested");
    let slower = tested(&[("gpu:Intel Graphics", 9.0), ("cpu", 12.0)]);
    assert_eq!(automatic(&chain, &[], Some(&slower)).unwrap().id, "cpu");
    let faster = tested(&[("gpu:Intel Graphics", 18.0), ("cpu", 12.0)]);
    assert_eq!(
        automatic(&chain, &[], Some(&faster)).unwrap().id,
        "gpu:Intel Graphics"
    );
}

#[test]
fn a_failed_device_is_skipped_until_its_driver_changes() {
    let mut hw = computer(16, vec![nvidia(8)]);
    let failed = [Failed {
        id: "gpu:NVIDIA Test".into(),
        driver: Some("1.0".into()),
    }];
    assert_eq!(
        automatic(&chain(&hw, false), &failed, None).unwrap().id,
        "cpu"
    );
    hw.gpus[0].driver = Some("1.1".into());
    assert_eq!(
        automatic(&chain(&hw, false), &failed, None).unwrap().id,
        "gpu:NVIDIA Test"
    );
    // The processor never counts as failed.
    let cpu_failed = [Failed {
        id: CPU_ID.into(),
        driver: None,
    }];
    assert_eq!(
        automatic(&chain(&computer(8, vec![]), false), &cpu_failed, None)
            .unwrap()
            .id,
        "cpu"
    );
}

#[test]
fn a_card_the_bundled_runtime_cannot_see_is_left_out() {
    // A toolbox with no NVIDIA Vulkan driver: llama-server lists only the integrated card.
    let mut dgpu = nvidia(4);
    dgpu.llama_device = None;
    let mut hw = computer(32, vec![igpu(), dgpu]);
    hw.runtime_listed = true;
    assert_eq!(ids(&chain(&hw, false)), ["gpu:Intel Graphics", "cpu"]);
    // Without llama-server's list there is nothing to go by: the card stays.
    hw.runtime_listed = false;
    assert_eq!(
        ids(&chain(&hw, false)),
        ["gpu:NVIDIA Test", "gpu:Intel Graphics", "cpu"]
    );
}

#[test]
fn apple_silicon_runs_on_metal_and_the_npu_is_never_chosen() {
    let mut hw = computer(16, vec![]);
    hw.apple_silicon = true;
    hw.cpu.name = Some("Apple M3".into());
    let chain = chain(&hw, false);
    assert_eq!(ids(&chain), ["metal", "cpu"]);
    assert_eq!(chain[0].backend, Backend::Metal);
    // There is no NPU kind at all: nothing in the chain can be one.
    assert!(chain.iter().all(|d| d.kind != DeviceKind::IntegratedGpu));
}

#[test]
fn the_manual_choice_wins_while_the_device_is_here() {
    let hw = computer(16, vec![nvidia(8)]);
    let chain = chain(&hw, false);
    assert_eq!(in_use(&chain, Some("cpu"), &[], None).unwrap().id, "cpu");
    assert_eq!(
        in_use(&chain, Some("gpu:Gone"), &[], None).unwrap().id,
        "gpu:NVIDIA Test",
        "a device no longer here falls back to Automático"
    );
}

#[test]
fn speeds_decide_the_verdicts_after_a_test() {
    let hw = computer(32, vec![nvidia(24)]);
    let chain = chain(&hw, false);
    // 40 tok/s with the 4B: Gemma 4 12B ≈ 40 × 4 / 12 × 0.8 ≈ 10.7 (slower); Gemma 4 26B-A4B
    // reads 3.8B per token, ≈ 33.7.
    let test = tested(&[("gpu:NVIDIA Test", 40.0)]);
    let v = verdicts(&hw, &chain[0], Some(&test), &no_choice());
    assert_eq!(verdict_of(&v, Profile::Fast).verdict, Verdict::Runs);
    assert_eq!(verdict_of(&v, Profile::Fast).tokens_per_second, Some(40.0));
    let balanced = verdict_of(&v, Profile::Balanced);
    assert_eq!(balanced.verdict, Verdict::Slower);
    assert!(balanced.measured);
    assert!((balanced.tokens_per_second.unwrap() - 10.67).abs() < 0.01);
    assert_eq!(verdict_of(&v, Profile::Smart).verdict, Verdict::Runs);
    // Very slow: no smaller model is tried; the profile goes to the cloud.
    let slow = tested(&[("cpu", 2.0)]);
    let cpu_only = computer(16, vec![]);
    let v = verdicts(&cpu_only, &chain[1], Some(&slow), &no_choice());
    let fast = verdict_of(&v, Profile::Fast);
    assert_eq!(
        (fast.model.as_str(), fast.verdict),
        ("Qwen3.5 2B", Verdict::NotAvailable)
    );
    assert_eq!(fast.needs_gb, None, "it fits; it is too slow");
    assert_eq!(fast.tokens_per_second, None);
}

#[test]
fn the_view_marks_an_outdated_test_and_failed_devices() {
    let hw = computer(16, vec![nvidia(8)]);
    let stored = Stored {
        test: Some(tested(&[("gpu:NVIDIA Test", 30.0)])),
        failed: vec![],
        ..Default::default()
    };
    let view = view(hw.clone(), false, &stored, true);
    assert_eq!(view.automatic.as_deref(), Some("gpu:NVIDIA Test"));
    assert_eq!(view.in_use.as_deref(), Some("gpu:NVIDIA Test"));
    assert!(!view.test_outdated);
    assert_eq!(view.profiles.len(), 3);
    // A new driver: the result no longer describes this computer.
    let mut updated = hw;
    updated.gpus[0].driver = Some("2.0".into());
    let view2 = super::view(updated.clone(), false, &stored, true);
    assert!(view2.test_outdated);
    let failed = Stored {
        failed: vec![Failed {
            id: "gpu:NVIDIA Test".into(),
            driver: Some("2.0".into()),
        }],
        manual: Some("gpu:Gone".into()),
        ..Default::default()
    };
    let view3 = super::view(updated, false, &failed, false);
    assert_eq!(view3.failed, ["gpu:NVIDIA Test"]);
    assert_eq!(view3.in_use.as_deref(), Some("cpu"));
    assert_eq!(view3.manual, None);
    assert!(!view3.can_test);
}

#[test]
fn the_choice_and_the_test_are_kept_per_computer() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("models");
    assert_eq!(load(&root), Stored::default());
    let stored = Stored {
        manual: Some("cpu".into()),
        test: Some(tested(&[("cpu", 12.0)])),
        ..Default::default()
    };
    save(&root, &stored).unwrap();
    assert!(dir.path().join("models/device.json").is_file());
    assert_eq!(load(&root), stored);
}

#[test]
fn the_manager_gets_the_card_in_use_with_its_own_memory() {
    let mut rtx = nvidia(4);
    rtx.free_mb = Some(3_000);
    let hw = computer(32, vec![igpu(), rtx]);
    let chain = chain(&hw, false);
    let on_rtx = super::card(&hw, &chain[0]).unwrap();
    assert_eq!(
        on_rtx.vram,
        Some(crate::chat::local_models::gpu::Vram {
            total_mb: 4_096,
            free_mb: 3_000
        })
    );
    assert_eq!(on_rtx.device, chain[0].llama_device);
    // An integrated card shares the system's memory: the manager does not count it.
    let shared = chain.iter().find(|d| d.needs_gain).unwrap();
    assert_eq!(super::card(&hw, shared).unwrap().vram, None);
    let cpu = chain.iter().find(|d| d.id == CPU_ID).unwrap();
    assert_eq!(super::card(&hw, cpu), None);
}
