//! The hardware → models table with simulated hardware (report 05 §7.2, §3.7).

use super::super::{chain, Cpu, Gpu, GpuKind, GpuVendor, Hardware, Stored};
use super::*;
use std::collections::BTreeMap;

const GB: u32 = 1024;

fn computer(ram_gb: Option<u32>, gpus: Vec<Gpu>, apple: bool) -> Hardware {
    Hardware {
        ram_total_mb: ram_gb.map(|r| r * GB),
        ram_free_mb: ram_gb.map(|r| r * GB / 2),
        gpus,
        cpu: Cpu::default(),
        apple_silicon: apple,
        runtime_listed: false,
    }
}

fn card(vendor: GpuVendor, kind: GpuKind, vram_gb: Option<u32>) -> Gpu {
    Gpu {
        name: format!("{vendor:?} card"),
        vendor,
        kind,
        vram_mb: vram_gb.map(|v| v * GB),
        free_mb: None,
        driver: None,
        llama_device: None,
    }
}

/// The tier of `hw` with the models on the device "Automático" picks.
fn tier_of(hw: &Hardware) -> Tier {
    let chain = chain(hw, false);
    let device = super::super::automatic(&chain, &[], None);
    tier(hw, device)
}

/// Each profile's model on `tier`, by catalogue id.
fn row_of(tier: Tier) -> [Option<&'static str>; 3] {
    Profile::ALL.map(|p| chosen(tier, p, None))
}

#[test]
fn the_tiers_follow_memory_cards_and_apple_silicon() {
    let nvidia = |gb| card(GpuVendor::Nvidia, GpuKind::Dedicated, Some(gb));
    let intel = card(GpuVendor::Intel, GpuKind::Integrated, None);
    let cases = [
        // No graphics card: the memory decides, including the 4 GB and 8 GB tiers.
        (computer(Some(4), vec![], false), Tier::Ram4),
        (computer(Some(8), vec![], false), Tier::Ram8),
        (computer(Some(16), vec![], false), Tier::Ram16),
        (computer(Some(32), vec![], false), Tier::Ram32),
        (computer(Some(64), vec![], false), Tier::Ram32),
        // Memory not detected: the cautious 8 GB row.
        (computer(None, vec![], false), Tier::Ram8),
        // An integrated card shares the memory: no tier of its own.
        (computer(Some(8), vec![intel.clone()], false), Tier::Ram8),
        // This PC: 30 GB and a 4 GB card, too small to make a tier.
        (
            computer(Some(30), vec![nvidia(4), intel], false),
            Tier::Ram32,
        ),
        (computer(Some(16), vec![nvidia(8)], false), Tier::Gpu8),
        (computer(Some(16), vec![nvidia(12)], false), Tier::Gpu8),
        (computer(Some(16), vec![nvidia(16)], false), Tier::Gpu16),
        (computer(Some(64), vec![nvidia(24)], false), Tier::Gpu16),
        // Apple Silicon, by its unified memory; 8 GB falls to the memory rows.
        (computer(Some(8), vec![], true), Tier::Ram8),
        (computer(Some(16), vec![], true), Tier::Apple16),
        (computer(Some(36), vec![], true), Tier::Apple32),
        (computer(Some(64), vec![], true), Tier::Apple64),
    ];
    for (hw, want) in cases {
        assert_eq!(tier_of(&hw), want, "{hw:?}");
    }
    // A real "16 GB" laptop reports a little less, and a "4 GB" one a little less too.
    let mut laptop = computer(None, vec![], false);
    laptop.ram_total_mb = Some(15_600);
    assert_eq!(tier_of(&laptop), Tier::Ram16);
    laptop.ram_total_mb = Some(3_800);
    assert_eq!(tier_of(&laptop), Tier::Ram4);
    // With models chosen by hand on the processor, a card makes no tier.
    let hw = computer(Some(16), vec![nvidia(16)], false);
    let cpu = chain(&hw, false).pop().unwrap();
    assert_eq!(tier(&hw, Some(&cpu)), Tier::Ram16);
}

#[test]
fn each_tier_maps_each_profile_to_its_model() {
    use Tier::*;
    let q = |id: &'static str| Some(id);
    let cases = [
        (Ram4, [q("qwen3.5-0.8b"), q("qwen3.5-2b"), None]),
        (Ram8, [q("qwen3.5-2b"), q("qwen3.5-4b"), None]),
        (
            Ram16,
            [q("qwen3.5-2b"), q("qwen3.5-9b"), q("minicpm5-15b-a2.5b")],
        ),
        (
            Ram32,
            [q("qwen3.5-4b"), q("qwen3.5-9b"), q("gemma-4-26b-a4b")],
        ),
        (Gpu8, [q("qwen3.5-4b"), q("qwen3.5-9b"), q("gemma-4-12b")]),
        (
            Gpu16,
            [q("qwen3.5-4b"), q("gemma-4-12b"), q("gemma-4-26b-a4b")],
        ),
        (
            Apple16,
            [q("qwen3.5-2b"), q("qwen3.5-9b"), q("minicpm5-15b-a2.5b")],
        ),
        (
            Apple32,
            [q("qwen3.5-4b"), q("gemma-4-12b"), q("gemma-4-26b-a4b")],
        ),
        (
            Apple64,
            [q("qwen3.5-9b"), q("gemma-4-26b-a4b"), q("qwen3.6-35b-a3b")],
        ),
    ];
    for (tier, want) in cases {
        assert_eq!(row_of(tier), want, "{tier:?}");
    }
    assert_eq!(tiers().count(), cases.len(), "every tier is tested");
    // The weak computers have a shorter context; the rest the long one.
    assert_eq!(
        context(Ram4),
        16_384,
        "the chat's prompt and tools alone take 8.2K"
    );
    assert_eq!(context(Ram8), 16_384);
    assert_eq!(context(Ram32), crate::chat::local_models::sidecar::CONTEXT);
}

#[test]
fn every_model_is_offered_and_equilibrado_reads_images() {
    for tier in tiers() {
        for profile in Profile::ALL {
            for id in options(tier, profile) {
                let e = crate::chat::local_models::entry(id).unwrap();
                assert!(crate::chat::local_models::offered(id), "{id}");
                assert!(e.llama.is_some(), "{id} runs on llama-server");
            }
        }
        let balanced = chosen(tier, Profile::Balanced, None).unwrap();
        let e = crate::chat::local_models::entry(balanced).unwrap();
        let projector = e.llama.as_ref().unwrap().projector.as_ref();
        assert!(
            projector.is_some_and(|f| f.name == "mmproj.gguf" && f.sha256.is_some()),
            "{tier:?}: {balanced} has no mmproj"
        );
        // And the alternatives a person can choose for Equilibrado read images too.
        for id in options(tier, Profile::Balanced) {
            let c = crate::chat::local_models::device::Candidate::of(id, Profile::Balanced);
            assert!(c.unwrap().vision, "{id}");
        }
    }
    // Rápido and Inteligente do not bring the projector.
    let fast = crate::chat::local_models::device::Candidate::of("qwen3.5-2b", Profile::Fast);
    assert!(!fast.unwrap().vision);
}

#[test]
fn this_pcs_row_is_r5_1s_provisional_defaults() {
    for p in Profile::ALL {
        let default = crate::chat::local_models::provisional_default(p);
        let id = chosen(Tier::Ram32, p, None).unwrap();
        let llama = crate::chat::local_models::entry(id)
            .unwrap()
            .llama
            .as_ref()
            .unwrap();
        assert_eq!(
            (llama.family, llama.billions),
            (default.family, default.billions),
            "{p:?}"
        );
    }
}

#[test]
fn an_alternative_is_used_only_where_the_tier_offers_it() {
    assert_eq!(
        chosen(Tier::Ram16, Profile::Smart, Some("gemma-4-12b")),
        Some("gemma-4-12b")
    );
    // A choice made on other hardware, or a model the row does not list: the recommended one.
    assert_eq!(
        chosen(Tier::Ram16, Profile::Smart, Some("gemma-4-26b-a4b")),
        Some("minicpm5-15b-a2.5b")
    );
    assert_eq!(
        chosen(Tier::Ram8, Profile::Smart, Some("gemma-4-12b")),
        None
    );
    assert_eq!(nearest(Profile::Smart), "minicpm5-15b-a2.5b");
    assert_eq!(nearest(Profile::Fast), "qwen3.5-0.8b");
}

#[test]
fn the_stored_detection_gives_the_model_and_the_context() {
    // Nothing detected yet: unknown, and the long context.
    let none = Stored::default();
    assert_eq!(none.model_for(Profile::Fast), None);
    assert_eq!(none.context(), crate::chat::local_models::sidecar::CONTEXT);
    let eight = Stored {
        hardware: Some(computer(Some(8), vec![], false)),
        ..Stored::default()
    };
    assert_eq!(eight.tier(), Some(Tier::Ram8));
    assert_eq!(eight.model_for(Profile::Balanced), Some(Some("qwen3.5-4b")));
    assert_eq!(eight.model_for(Profile::Smart), Some(None));
    assert_eq!(eight.context(), 16_384);
    let sixteen = Stored {
        hardware: Some(computer(Some(16), vec![], false)),
        choices: BTreeMap::from([(Profile::Smart, "gemma-4-12b".to_string())]),
        ..Stored::default()
    };
    assert_eq!(sixteen.model_for(Profile::Smart), Some(Some("gemma-4-12b")));
    // The manual device counts: the processor chosen by hand leaves the card's tier.
    let card16 = computer(
        Some(16),
        vec![card(GpuVendor::Nvidia, GpuKind::Dedicated, Some(16))],
        false,
    );
    let mut stored = Stored {
        hardware: Some(card16),
        ..Stored::default()
    };
    assert_eq!(stored.tier(), Some(Tier::Gpu16));
    stored.manual = Some(super::super::CPU_ID.into());
    assert_eq!(stored.tier(), Some(Tier::Ram16));
}
