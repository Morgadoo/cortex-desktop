//! The hardware → models table (report 05 §7.2 and §3.7, roadmap R5.4): which built-in model each
//! profile uses on this computer, chosen by a tier read from the detected hardware.
//!
//! Pure data and pure functions, tested with simulated hardware. The models are catalogue ids
//! (`catalog.rs`), so every one has its pinned files; Equilibrado's always reads images (its
//! projector comes with it). Where the report names two models, the first is used and the other
//! is the advanced setting "Modelo local de cada perfil" (owner's rule, 2026-12-17).

use super::{Device, DeviceKind, Hardware};
use crate::chat::profiles::Profile;
use serde::{Deserialize, Serialize};

/// What kind of computer this is, for choosing models.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum Tier {
    /// About 4 GB of memory.
    Ram4,
    /// About 8 GB, or memory not detected.
    Ram8,
    Ram16,
    /// 32 GB or more (this PC, with 30).
    Ram32,
    /// A dedicated graphics card with 8 GB or more of its own.
    Gpu8,
    /// A dedicated graphics card with 16 GB or more of its own.
    Gpu16,
    /// Apple Silicon: memory shared by the processor and the graphics.
    Apple16,
    Apple32,
    Apple64,
}

/// One row of the table: each profile's models, recommended first; none means "Não disponível
/// neste computador" (the cloud, with Privado off).
struct Row {
    tier: Tier,
    fast: &'static [&'static str],
    balanced: &'static [&'static str],
    smart: &'static [&'static str],
    /// The server's context, in tokens.
    context: u32,
}

const Q08: &str = "qwen3.5-0.8b";
const Q2: &str = "qwen3.5-2b";
const Q4: &str = "qwen3.5-4b";
const Q9: &str = "qwen3.5-9b";
const G12: &str = "gemma-4-12b";
const G26: &str = "gemma-4-26b-a4b";
const MINICPM: &str = "minicpm5-15b-a2.5b";
const Q36: &str = "qwen3.6-35b-a3b";

const LONG: u32 = super::super::sidecar::CONTEXT;
/// The weak computers' context. Not 8K: the chat's instructions and tools alone take about
/// 8.2K tokens, and a turn on an 8K server failed with "exceeds the available context" (R5.4
/// app check). Qwen3.5's hybrid attention keeps 16K of cache well under 0.5 GB.
const SHORT: u32 = 16_384;

/// Report 05 §7.2, row by row, the first model named first. Two departures: Qwen4-35B-A3B
/// (Apple ≥ 64 GB) is not offered yet (a 35 GB file in two parts), so Qwen3.6-35B-A3B takes its
/// place; and LFM3-1.7B, the 16 GB Rápido alternative, waits for its licence to be checked (§3.7).
/// The 4 and 8 GB rows have a shorter context, so the KV cache leaves the system room (§3.7).
/// The 32 GB row is this PC's: R5.1's measured defaults, with Equilibrado decided by C4 (the
/// European Portuguese test): Gemma 4 12B first, Qwen3.5-9B, faster, as the alternative.
const TABLE: &[Row] = &[
    Row {
        tier: Tier::Ram4,
        fast: &[Q08],
        // "Se couber": the memory rule decides, on the screen and before a download.
        balanced: &[Q2],
        smart: &[],
        context: SHORT,
    },
    Row {
        tier: Tier::Ram8,
        fast: &[Q2],
        balanced: &[Q4],
        smart: &[],
        context: SHORT,
    },
    Row {
        tier: Tier::Ram16,
        fast: &[Q2],
        balanced: &[Q9],
        // MiniCPM5 first, as §7.2 names it: 2.5B active parameters run well on a processor.
        smart: &[MINICPM, G12],
        context: LONG,
    },
    Row {
        tier: Tier::Ram32,
        fast: &[Q4],
        balanced: &[G12, Q9],
        smart: &[G26, Q36],
        context: LONG,
    },
    Row {
        tier: Tier::Gpu8,
        fast: &[Q4],
        balanced: &[Q9],
        smart: &[G12, Q36],
        context: LONG,
    },
    Row {
        tier: Tier::Gpu16,
        fast: &[Q4],
        balanced: &[G12],
        smart: &[G26],
        context: LONG,
    },
    Row {
        tier: Tier::Apple16,
        fast: &[Q2],
        balanced: &[Q9],
        smart: &[MINICPM, G12],
        context: LONG,
    },
    Row {
        tier: Tier::Apple32,
        fast: &[Q4],
        balanced: &[G12],
        smart: &[G26, Q36],
        context: LONG,
    },
    Row {
        tier: Tier::Apple64,
        fast: &[Q9],
        balanced: &[G26],
        smart: &[Q36],
        context: LONG,
    },
];

fn row(tier: Tier) -> &'static Row {
    TABLE.iter().find(|r| r.tier == tier).unwrap_or(&TABLE[1])
}

const GB: u32 = 1024;

/// The tier of this computer, with models on `device` (the one in use). The bands sit between
/// the nominal sizes: a "16 GB" laptop reports about 15.3 GB, and this PC's 32 GB report 30.
pub(crate) fn tier(hw: &Hardware, device: Option<&Device>) -> Tier {
    let vram = device
        .filter(|d| d.kind == DeviceKind::DedicatedGpu)
        .and_then(|d| d.vram_mb)
        .unwrap_or(0);
    // A card of less than 8 GB (this PC's 4 GB) does not make a tier: the memory does.
    if vram >= 15 * GB {
        return Tier::Gpu16;
    }
    if vram >= 7 * GB {
        return Tier::Gpu8;
    }
    let Some(total) = hw.ram_total_mb else {
        return Tier::Ram8;
    };
    if hw.apple_silicon {
        if total >= 56 * GB {
            return Tier::Apple64;
        }
        if total >= 24 * GB {
            return Tier::Apple32;
        }
        if total >= 12 * GB {
            return Tier::Apple16;
        }
    }
    match total {
        t if t < 6 * GB => Tier::Ram4,
        t if t < 12 * GB => Tier::Ram8,
        t if t < 24 * GB => Tier::Ram16,
        _ => Tier::Ram32,
    }
}

/// The models `profile` can use on `tier`, the recommended one first; empty when none.
pub(crate) fn options(tier: Tier, profile: Profile) -> &'static [&'static str] {
    let r = row(tier);
    match profile {
        Profile::Fast => r.fast,
        Profile::Balanced => r.balanced,
        Profile::Smart => r.smart,
    }
}

/// The context the chat server starts with on `tier`.
pub(crate) fn context(tier: Tier) -> u32 {
    row(tier).context
}

/// The model `profile` uses on `tier`: the person's choice when the tier offers it, else the
/// recommended one; `None` when the tier has none for the profile.
pub(crate) fn chosen(tier: Tier, profile: Profile, choice: Option<&str>) -> Option<&'static str> {
    let options = options(tier, profile);
    choice
        .and_then(|c| options.iter().find(|o| **o == c))
        .or_else(|| options.first())
        .copied()
}

/// For a profile a tier has no model for: the first model the memory tiers give it, from the
/// smallest, so the screen can say how much memory the profile needs.
pub(crate) fn nearest(profile: Profile) -> &'static str {
    [Tier::Ram4, Tier::Ram8, Tier::Ram16, Tier::Ram32]
        .into_iter()
        .find_map(|t| options(t, profile).first())
        .copied()
        .unwrap_or(Q4)
}

/// Every tier, for the tests.
#[cfg(test)]
pub(crate) fn tiers() -> impl Iterator<Item = Tier> {
    TABLE.iter().map(|r| r.tier)
}

#[cfg(test)]
mod tests;
