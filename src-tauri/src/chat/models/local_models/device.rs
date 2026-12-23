//! Where the built-in models run, and what this computer can run (report 05 §6.2, roadmap R5.3).
//!
//! `detect` reads the hardware; this file turns it into the fallback chain ("Automático"),
//! judges each profile against it, and keeps the manual choice and the last startup test
//! (`probe`) per computer. The chain and the verdicts are pure, so they are tested with
//! simulated hardware.

use super::fit;
use crate::chat::error::ChatError;
use crate::chat::profiles::Profile;
use crate::support::settings_file::SettingsFile;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

pub(crate) mod detect;
pub(crate) mod probe;
pub(crate) mod table;

/// Who made a graphics card.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum GpuVendor {
    Nvidia,
    Amd,
    Intel,
    Apple,
    Other,
}

/// The Decisor's local model on this computer (R5.11, "Modelo do Decisor"): R5.7's generative
/// reader on the served chat model by default, Laya (faster, less accurate; measured in
/// `docs/modelos-locais-medicoes.md`), harrier's vectors first for routing (R5.13), or no local
/// model at all.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum DecisorModel {
    #[default]
    Generative,
    Laya,
    Flash,
    /// "Rápido (vetores)" (R5.13): one centroid per option over harrier's vectors for the
    /// routing questions, the generative reader for the rest and whenever it is unsure.
    Vectors,
    Off,
}

/// Whether a card has memory of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum GpuKind {
    Dedicated,
    /// Shares the system's memory.
    Integrated,
    Unknown,
}

/// One graphics card as detected. `None` is "não detetado".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct Gpu {
    pub name: String,
    pub vendor: GpuVendor,
    pub kind: GpuKind,
    /// Its own memory; never set for an integrated card, whose memory is the system's.
    pub vram_mb: Option<u32>,
    pub free_mb: Option<u32>,
    pub driver: Option<String>,
    /// The name `llama-server --device` takes (`Vulkan1`, `CUDA0`), when its build listed it.
    pub llama_device: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct Cpu {
    pub name: Option<String>,
    pub threads: Option<u32>,
    /// The instruction sets llama.cpp's processor builds care about: `avx2`, `avx512f`, `neon`…
    pub features: Vec<String>,
}

/// What detection found.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct Hardware {
    pub ram_total_mb: Option<u32>,
    /// What the system can give without swapping (`MemAvailable`).
    pub ram_free_mb: Option<u32>,
    pub gpus: Vec<Gpu>,
    pub cpu: Cpu,
    /// Apple Silicon: one Metal device on memory shared with the processor.
    pub apple_silicon: bool,
    /// The bundled `llama-server` listed its devices: a card it did not list is one it cannot
    /// use (no Vulkan driver for it in this sandbox, or a processor-only build).
    pub runtime_listed: bool,
}

/// How `llama-server` reaches a device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum Backend {
    Cuda,
    Vulkan,
    Metal,
    Cpu,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum DeviceKind {
    DedicatedGpu,
    IntegratedGpu,
    AppleGpu,
    Processor,
}

/// A place a model can run: one step of the fallback chain.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct Device {
    /// Stable across detections: `cpu`, `metal`, or `gpu:<name>`.
    pub id: String,
    pub name: String,
    pub kind: DeviceKind,
    pub backend: Backend,
    /// An integrated card: "Automático" takes it only when the test measured a gain.
    pub needs_gain: bool,
    /// A dedicated card's own memory.
    pub vram_mb: Option<u32>,
    pub driver: Option<String>,
    /// What `llama-server --device` gets; `None` leaves the choice to its automatic fit.
    pub llama_device: Option<String>,
}

pub(crate) const CPU_ID: &str = "cpu";

impl Device {
    fn processor(hw: &Hardware) -> Device {
        Device {
            id: CPU_ID.into(),
            name: hw.cpu.name.clone().unwrap_or_else(|| "Processor".into()),
            kind: DeviceKind::Processor,
            backend: Backend::Cpu,
            needs_gain: false,
            vram_mb: None,
            driver: None,
            // llama.cpp's word for "offload nothing".
            llama_device: Some("none".into()),
        }
    }

    fn card(gpu: &Gpu, backend: Backend, needs_gain: bool) -> Device {
        Device {
            id: format!("gpu:{}", gpu.name),
            name: gpu.name.clone(),
            kind: if needs_gain {
                DeviceKind::IntegratedGpu
            } else {
                DeviceKind::DedicatedGpu
            },
            backend,
            needs_gain,
            vram_mb: if needs_gain { None } else { gpu.vram_mb },
            driver: gpu.driver.clone(),
            llama_device: gpu.llama_device.clone(),
        }
    }
}

/// The fallback chain of report 05 §6.2, best first; the processor is always last and the NPU is
/// never in it. `cuda` says whether the `llama-server` here is a CUDA build.
pub(crate) fn chain(hw: &Hardware, cuda: bool) -> Vec<Device> {
    let most_memory = |a: &&Gpu, b: &&Gpu| b.vram_mb.unwrap_or(0).cmp(&a.vram_mb.unwrap_or(0));
    let usable = |g: &&Gpu| !hw.runtime_listed || g.llama_device.is_some();
    let mut dedicated: Vec<&Gpu> = hw
        .gpus
        .iter()
        .filter(usable)
        .filter(|g| g.kind == GpuKind::Dedicated)
        .collect();
    dedicated.sort_by(most_memory);
    let mut out = Vec::new();
    // 1. NVIDIA, on CUDA when that build is here.
    for g in dedicated.iter().filter(|g| g.vendor == GpuVendor::Nvidia) {
        let backend = if cuda { Backend::Cuda } else { Backend::Vulkan };
        out.push(Device::card(g, backend, false));
    }
    // 2. Any other dedicated card (AMD, Intel Arc) on Vulkan.
    for g in dedicated.iter().filter(|g| g.vendor != GpuVendor::Nvidia) {
        out.push(Device::card(g, Backend::Vulkan, false));
    }
    // 3. Apple Silicon.
    if hw.apple_silicon {
        out.push(Device {
            id: "metal".into(),
            name: hw
                .cpu
                .name
                .clone()
                .unwrap_or_else(|| "Apple Silicon".into()),
            kind: DeviceKind::AppleGpu,
            backend: Backend::Metal,
            needs_gain: false,
            vram_mb: None,
            driver: None,
            llama_device: None,
        });
    }
    // 4. Integrated cards, only when the test shows they beat the processor. A card of unknown
    // kind is treated as integrated: the test decides, and a wrong guess costs only speed.
    for g in hw
        .gpus
        .iter()
        .filter(usable)
        .filter(|g| g.kind != GpuKind::Dedicated)
    {
        out.push(Device::card(g, Backend::Vulkan, true));
    }
    // 5. The processor, which works on every computer.
    out.push(Device::processor(hw));
    // Two identical cards: the second keeps an id of its own.
    for i in 1..out.len() {
        let taken = |id: &str| out[..i].iter().any(|d| d.id == id);
        if taken(&out[i].id) {
            let base = out[i].id.clone();
            let id = (2..).map(|n| format!("{base} ({n})")).find(|id| !taken(id));
            out[i].id = id.unwrap_or(base);
        }
    }
    out
}

/// A device that failed to load, with the driver it failed on: it is skipped until that changes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Failed {
    pub id: String,
    pub driver: Option<String>,
}

fn has_failed(device: &Device, failed: &[Failed]) -> bool {
    failed
        .iter()
        .any(|f| f.id == device.id && f.driver == device.driver)
}

/// One measurement of the startup test.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct Measurement {
    pub device_id: String,
    pub device_name: String,
    pub driver: Option<String>,
    /// Generation speed: what decides whether a profile feels fast.
    pub tokens_per_second: f64,
    /// Reading speed, when the server reports it.
    pub prompt_per_second: Option<f64>,
}

/// The last startup test.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct TestResult {
    /// The model that ran, as `vendor/model`.
    pub model: String,
    /// Its size in billions of parameters, when its id gives one; the other profiles are
    /// estimated from it.
    pub billions: Option<f64>,
    pub measured: Vec<Measurement>,
    /// RFC 3339.
    pub at: String,
}

impl TestResult {
    fn speed_on(&self, id: &str) -> Option<f64> {
        self.measured
            .iter()
            .find(|m| m.device_id == id)
            .map(|m| m.tokens_per_second)
    }
}

/// The device "Automático" picks: the first of the chain that has not failed, taking an
/// integrated card only when the test measured it faster than the processor.
pub(crate) fn automatic<'a>(
    chain: &'a [Device],
    failed: &[Failed],
    test: Option<&TestResult>,
) -> Option<&'a Device> {
    let cpu = test.and_then(|t| t.speed_on(CPU_ID));
    chain.iter().find(|d| {
        if has_failed(d, failed) && d.kind != DeviceKind::Processor {
            return false;
        }
        if !d.needs_gain {
            return true;
        }
        matches!((test.and_then(|t| t.speed_on(&d.id)), cpu), (Some(gpu), Some(cpu)) if gpu > cpu)
    })
}

/// The device in use: the manual choice while that device is still here, else "Automático".
pub(crate) fn in_use<'a>(
    chain: &'a [Device],
    manual: Option<&str>,
    failed: &[Failed],
    test: Option<&TestResult>,
) -> Option<&'a Device> {
    manual
        .and_then(|id| chain.iter().find(|d| d.id == id))
        .or_else(|| automatic(chain, failed, test))
}

/// A model a profile can use here: a catalogue entry, with its projector for Equilibrado.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Candidate {
    pub id: &'static str,
    pub name: &'static str,
    /// The download in GB, the projector included when it comes with the profile.
    pub file_gb: f64,
    /// Its parameters, in billions.
    pub billions: f64,
    /// Parameters read per token, in billions: all of them, or the active ones of a mixture.
    pub active_billions: f64,
    pub vision: bool,
}

impl Candidate {
    /// The catalogue entry `id` as `profile` would use it: Equilibrado brings the projector.
    pub(crate) fn of(id: &'static str, profile: Profile) -> Option<Candidate> {
        let e = super::entry(id)?;
        let llama = e.llama.as_ref()?;
        let vision = profile == Profile::Balanced && llama.projector.is_some();
        let mb = e.size_mb + if vision { llama.projector_mb() } else { 0 };
        Some(Candidate {
            id: e.id,
            name: e.name,
            file_gb: f64::from(mb) / 1000.0,
            billions: llama.billions,
            active_billions: llama.active_billions,
            vision,
        })
    }

    /// The chat model `e` by itself, as the catalogue offers it: no projector. The older models
    /// that only candle runs say their size in their id.
    pub(super) fn alone(e: &'static super::Entry) -> Option<Candidate> {
        if e.kind != super::Kind::Chat {
            return None;
        }
        let (billions, active_billions) = match &e.llama {
            Some(m) => (m.billions, m.active_billions),
            None => {
                let size = e.id.rsplit('-').next()?.strip_suffix('b')?;
                let b = size.parse::<f64>().ok()?;
                (b, b)
            }
        };
        Some(Candidate {
            id: e.id,
            name: e.name,
            file_gb: f64::from(e.size_mb) / 1000.0,
            billions,
            active_billions,
            vision: false,
        })
    }

    /// The download in MB.
    pub(crate) fn size_mb(&self) -> u32 {
        (self.file_gb * 1000.0).round() as u32
    }
}

/// The KV cache at 8K tokens and the runtime's buffers, on top of the file (report 05 §7.2).
const OVERHEAD_GB: f64 = 0.5;
/// A model may take at most this share of the memory it gets (report 05 §7.2).
const MAX_SHARE: f64 = 0.7;
/// Left to the system and the app when the free memory is not known (report 05 §7.2).
const RESERVE_MB: u32 = 6 * 1024;

/// The memory a model on `device` can use, in GB: the free system memory, plus a dedicated
/// card's own (llama.cpp offloads what does not fit on the card). `None` when nothing is known.
pub(crate) fn memory_gb(hw: &Hardware, device: &Device) -> Option<f64> {
    let ram = hw
        .ram_free_mb
        .or_else(|| hw.ram_total_mb.map(|t| t.saturating_sub(RESERVE_MB)));
    let vram = match device.kind {
        DeviceKind::DedicatedGpu => device.vram_mb,
        _ => None,
    };
    if ram.is_none() && vram.is_none() {
        return None;
    }
    Some(f64::from(ram.unwrap_or(0) + vram.unwrap_or(0)) / 1024.0)
}

/// Whether a file of `file_gb` fits in `memory_gb` with its cache, leaving the rest to the system.
pub(super) fn fits_in(file_gb: f64, memory_gb: f64) -> bool {
    file_gb + OVERHEAD_GB <= memory_gb * MAX_SHARE
}

/// The free memory a file of `file_gb` needs, rounded up to whole GB.
pub(super) fn needed(file_gb: f64) -> u32 {
    ((file_gb + OVERHEAD_GB) / MAX_SHARE).ceil() as u32
}

pub(super) fn fits(model: &Candidate, memory_gb: Option<f64>) -> bool {
    memory_gb.is_none_or(|m| fits_in(model.file_gb, m))
}

pub(super) fn needs_gb(model: &Candidate) -> u32 {
    needed(model.file_gb)
}

/// How a model does here, for a profile and in the catalogue alike (`fit::judge`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum Verdict {
    /// 15 tokens per second or more, measured or estimated.
    Runs,
    /// Less: 5 to 15 when measured, anything below 15 when only estimated.
    Slower,
    /// Not enough memory, or measured below 5.
    NotAvailable,
}

/// A model the advanced setting offers for a profile.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct ModelOption {
    pub id: String,
    pub name: String,
    pub size_mb: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct ProfileVerdict {
    pub profile: Profile,
    /// The model judged: the one the profile uses here, or, when the tier has none for it, the
    /// smallest a larger computer would use.
    pub model: String,
    /// Its catalogue id; `None` when the tier has no model for the profile.
    pub model_id: Option<String>,
    /// Its download in MB, the projector included for Equilibrado.
    pub size_mb: u32,
    /// Equilibrado: it comes with its projector and reads images.
    pub vision: bool,
    /// Downloaded, with the projector when it needs one.
    pub installed: bool,
    pub verdict: Verdict,
    /// The generation speed the verdict comes from.
    pub tokens_per_second: Option<f64>,
    /// That speed comes from the short test on this device; false for an estimate.
    pub measured: bool,
    /// The free memory the model needs, when it is not available for lack of it.
    pub needs_gb: Option<u32>,
    /// The models the tier offers for the profile, recommended first, when there is a choice.
    pub options: Vec<ModelOption>,
}

pub(super) const FAST_ENOUGH: f64 = 15.0;
pub(super) const USABLE: f64 = 5.0;
/// Larger models lose a little more than their size predicts (report 05 §6.2).
const SIZE_PENALTY: f64 = 0.8;

/// The speed `model` should reach, from the test on `device`: the measured speed for a model of
/// the probe's size, else scaled by size (report 05 §6.2).
pub(super) fn estimate(
    model: &Candidate,
    device: &Device,
    test: Option<&TestResult>,
) -> Option<f64> {
    let test = test?;
    let measured = test.speed_on(&device.id)?;
    let probe = test.billions?;
    if (probe - model.active_billions).abs() < 0.05 {
        return Some(measured);
    }
    Some(measured * probe / model.active_billions * SIZE_PENALTY)
}

/// Judges every profile on `device`: the table's model for this computer (R5.4), with the
/// person's alternative from `choices`. No smaller model is tried: one that does not fit or is
/// too slow leaves the profile to the cloud (report 05 §3.7).
pub(crate) fn verdicts(
    hw: &Hardware,
    device: &Device,
    test: Option<&TestResult>,
    choices: &BTreeMap<Profile, String>,
) -> Vec<ProfileVerdict> {
    let tier = table::tier(hw, Some(device));
    Profile::ALL
        .into_iter()
        .map(|profile| {
            let picked = table::chosen(tier, profile, choices.get(&profile).map(String::as_str));
            let options: Vec<ModelOption> = table::options(tier, profile)
                .iter()
                .filter_map(|id| Candidate::of(id, profile))
                .map(|c| ModelOption {
                    id: c.id.into(),
                    name: c.name.into(),
                    size_mb: c.size_mb(),
                })
                .collect();
            let judged = picked
                .or(Some(table::nearest(profile)))
                .and_then(|id| Candidate::of(id, profile));
            let Some(model) = judged else {
                // Not reached: every table id is a catalogue entry (tested).
                return ProfileVerdict {
                    profile,
                    model: String::new(),
                    model_id: None,
                    size_mb: 0,
                    vision: false,
                    installed: false,
                    verdict: Verdict::NotAvailable,
                    tokens_per_second: None,
                    measured: false,
                    needs_gb: None,
                    options: Vec::new(),
                };
            };
            let judged = if picked.is_some() {
                fit::judge(&model, hw, device, test)
            } else {
                // The smallest a larger computer would use: this one's memory is not enough.
                fit::Judged {
                    verdict: Verdict::NotAvailable,
                    tokens_per_second: None,
                    measured: false,
                    needs_gb: Some(needs_gb(&model)),
                }
            };
            ProfileVerdict {
                profile,
                model: model.name.into(),
                model_id: picked.map(str::to_string),
                size_mb: model.size_mb(),
                vision: model.vision,
                installed: false,
                verdict: judged.verdict,
                tokens_per_second: judged.tokens_per_second,
                measured: judged.measured,
                needs_gb: judged.needs_gb,
                options: if options.len() > 1 {
                    options
                } else {
                    Vec::new()
                },
            }
        })
        .collect()
}

/// What is kept per computer: the manual device, the last test, the devices that failed, the
/// last detection (for the hardware table, without detecting on every turn) and the models the
/// person chose among the table's alternatives (R5.4).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct Stored {
    pub manual: Option<String>,
    pub test: Option<TestResult>,
    pub failed: Vec<Failed>,
    pub hardware: Option<Hardware>,
    pub choices: BTreeMap<Profile, String>,
    pub decisor: DecisorModel,
}

impl Stored {
    /// The device the models run on, from the stored detection.
    pub(super) fn device(&self) -> Option<Device> {
        let hw = self.hardware.as_ref()?;
        let chain = chain(hw, detect::is_cuda(hw));
        in_use(
            &chain,
            self.manual.as_deref(),
            &self.failed,
            self.test.as_ref(),
        )
        .cloned()
    }

    /// This computer's tier, from the stored detection; `None` before any.
    pub(crate) fn tier(&self) -> Option<table::Tier> {
        let hw = self.hardware.as_ref()?;
        Some(table::tier(hw, self.device().as_ref()))
    }

    /// The catalogue model `profile` uses here: `None` when no detection is stored,
    /// `Some(None)` when this computer's tier has no model for the profile.
    pub(crate) fn model_for(&self, profile: Profile) -> Option<Option<&'static str>> {
        let tier = self.tier()?;
        Some(table::chosen(
            tier,
            profile,
            self.choices.get(&profile).map(String::as_str),
        ))
    }

    /// Whether `model` fits in the memory the last detection found (true when nothing is known).
    pub(crate) fn fits(&self, model: &Candidate) -> bool {
        let memory = self
            .hardware
            .as_ref()
            .zip(self.device())
            .and_then(|(hw, d)| memory_gb(hw, &d));
        fits(model, memory)
    }

    /// The chat server's context here: the tier's, or the long default before any detection.
    pub(crate) fn context(&self) -> u32 {
        self.tier().map_or(super::sidecar::CONTEXT, table::context)
    }
}

/// In the local data folder, not the settings folder: sync may copy settings to a computer with
/// other hardware.
const FILE: SettingsFile<Stored> = SettingsFile::plain("models/device.json");

/// The local data folder: the models root's parent.
fn data_dir(models_root: &Path) -> &Path {
    models_root.parent().unwrap_or(models_root)
}

pub(crate) fn load(models_root: &Path) -> Stored {
    FILE.load(data_dir(models_root))
}

pub(crate) fn save(models_root: &Path, stored: &Stored) -> Result<(), ChatError> {
    FILE.save(data_dir(models_root), stored)
        .map_err(|e| ChatError::internal(e.to_string()))
}

/// The card a device is, for the graphics card's manager (R5.5): its own memory (a dedicated
/// card's, from the detection) and `llama-server`'s name for it. `None` for the processor.
pub(crate) fn card(hw: &Hardware, device: &Device) -> Option<super::gpu::Card> {
    if device.kind == DeviceKind::Processor {
        return None;
    }
    let free = hw
        .gpus
        .iter()
        .find(|g| g.name == device.name)
        .and_then(|g| g.free_mb);
    Some(super::gpu::Card {
        vram: device.vram_mb.map(|total| super::gpu::Vram {
            total_mb: total.into(),
            free_mb: free.unwrap_or(total).into(),
        }),
        device: device.llama_device.clone(),
    })
}

/// The card the models go on now ("Automático" or the person's choice), as the manager reads it
/// before each load: detected afresh, so a card plugged in or a driver updated counts at once.
pub(crate) struct InUse;

impl super::gpu::Probe for InUse {
    fn read(&self) -> Option<super::gpu::Card> {
        // Before `init` (tests, the CLI without a data folder): llama-server's own choice.
        let Ok(root) = super::root() else {
            return Some(super::gpu::Card::default());
        };
        // Called on a blocking thread of the runtime (`GpuMemory::load`).
        let hw = tokio::runtime::Handle::current()
            .block_on(detect::detect(super::runtime::locate(&root).as_deref()));
        let chain = chain(&hw, detect::is_cuda(&hw));
        let stored = load(&root);
        let device = in_use(
            &chain,
            stored.manual.as_deref(),
            &stored.failed,
            stored.test.as_ref(),
        )?;
        card(&hw, device)
    }
}

/// What the screen "Este computador consegue correr" shows.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct ThisComputer {
    pub hardware: Hardware,
    /// The fallback chain, best first.
    pub devices: Vec<Device>,
    /// The device "Automático" picks.
    pub automatic: Option<String>,
    /// The device chosen by hand, when it is still here.
    pub manual: Option<String>,
    /// The device the verdicts are for.
    pub in_use: Option<String>,
    pub profiles: Vec<ProfileVerdict>,
    pub test: Option<TestResult>,
    /// The test ran on another device or driver than the one in use now.
    pub test_outdated: bool,
    /// Ids of the devices that failed to load.
    pub failed: Vec<String>,
    /// Whether a local model is there for the test to run.
    pub can_test: bool,
    /// The row of the hardware table this computer uses (R5.4).
    pub tier: Option<table::Tier>,
    /// "Modelo do Decisor", and whether the model it needs is downloaded: Laya (R5.11) for
    /// Laya, harrier for "Rápido (vetores)" (R5.13).
    pub decisor: DecisorModel,
    pub decisor_installed: bool,
}

/// The view, from what was detected and what is stored. Pure.
pub(crate) fn view(hw: Hardware, cuda: bool, stored: &Stored, can_test: bool) -> ThisComputer {
    let devices = chain(&hw, cuda);
    let test = stored.test.as_ref();
    let automatic = automatic(&devices, &stored.failed, test).map(|d| d.id.clone());
    let manual = stored
        .manual
        .clone()
        .filter(|id| devices.iter().any(|d| &d.id == id));
    let using = in_use(&devices, manual.as_deref(), &stored.failed, test).cloned();
    let profiles = using
        .as_ref()
        .map(|d| verdicts(&hw, d, test, &stored.choices))
        .unwrap_or_default();
    let tier = Some(table::tier(&hw, using.as_ref()));
    let test_outdated = match (test, &using) {
        (Some(t), Some(d)) => !t
            .measured
            .iter()
            .any(|m| m.device_id == d.id && m.driver == d.driver),
        _ => false,
    };
    ThisComputer {
        failed: devices
            .iter()
            .filter(|d| has_failed(d, &stored.failed))
            .map(|d| d.id.clone())
            .collect(),
        in_use: using.map(|d| d.id),
        hardware: hw,
        devices,
        automatic,
        manual,
        profiles,
        test: stored.test.clone(),
        test_outdated,
        can_test,
        tier,
        decisor: stored.decisor,
        decisor_installed: false,
    }
}

#[cfg(test)]
mod tests;
