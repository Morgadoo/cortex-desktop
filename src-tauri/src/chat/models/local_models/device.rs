//! Where the built-in models run, and what this computer can run (report 05 §6.2, roadmap R5.3).
//!
//! `detect` reads the hardware; this file turns it into the fallback chain ("Automático"),
//! judges each profile against it, and keeps the manual choice and the last startup test
//! (`probe`) per computer. The chain and the verdicts are pure, so they are tested with
//! simulated hardware.

use crate::chat::error::ChatError;
use crate::chat::profiles::Profile;
use crate::support::settings_file::SettingsFile;
use serde::{Deserialize, Serialize};
use std::path::Path;

pub(crate) mod detect;
pub(crate) mod probe;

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

/// A model a profile can use here, with its Q4_K_M file size (report 05 §3.7, §5.4).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Candidate {
    pub name: &'static str,
    pub file_gb: f64,
    /// Parameters read per token, in billions: all of them, or the active ones of a mixture.
    pub active_billions: f64,
}

const fn candidate(name: &'static str, file_gb: f64, active_billions: f64) -> Candidate {
    Candidate {
        name,
        file_gb,
        active_billions,
    }
}

/// Each profile's models, best first: its provisional default (R5.1), then the smaller ones the
/// canonical view names for weak computers (§3: Rápido 2B, 0.8B with 4 GB; Equilibrado 4B;
/// Inteligente none, so the cloud). R5.4's hardware table replaces this.
pub(crate) fn ladder(profile: Profile) -> &'static [Candidate] {
    const FAST: &[Candidate] = &[
        candidate("Qwen3.5-4B", 2.7, 4.0),
        candidate("Qwen3.5-2B", 1.3, 2.0),
        candidate("Qwen3.5-0.8B", 0.53, 0.8),
    ];
    const BALANCED: &[Candidate] = &[
        candidate("Qwen3.5-9B", 5.7, 9.0),
        candidate("Qwen3.5-4B", 2.7, 4.0),
    ];
    const SMART: &[Candidate] = &[candidate("Gemma 4 26B-A4B", 17.0, 4.0)];
    match profile {
        Profile::Fast => FAST,
        Profile::Balanced => BALANCED,
        Profile::Smart => SMART,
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

fn fits(model: &Candidate, memory_gb: Option<f64>) -> bool {
    memory_gb.is_none_or(|m| model.file_gb + OVERHEAD_GB <= m * MAX_SHARE)
}

/// The free memory `model` needs, rounded up to whole GB.
fn needs_gb(model: &Candidate) -> u32 {
    ((model.file_gb + OVERHEAD_GB) / MAX_SHARE).ceil() as u32
}

/// How a profile does here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum Verdict {
    /// 15 tokens per second or more.
    Runs,
    /// 5 to 15.
    Slower,
    /// Fits in memory; no test yet, so the speed is unknown.
    Fits,
    /// Too slow, or not enough memory: "Não disponível neste computador".
    NotAvailable,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct ProfileVerdict {
    pub profile: Profile,
    /// The model judged: the one the profile would use here, or its default when none fits.
    pub model: String,
    pub verdict: Verdict,
    /// Measured or estimated generation speed, after a test.
    pub tokens_per_second: Option<f64>,
    /// The free memory the profile's default needs, when it is not available for lack of it.
    pub needs_gb: Option<u32>,
}

const FAST_ENOUGH: f64 = 15.0;
const USABLE: f64 = 5.0;
/// Larger models lose a little more than their size predicts (report 05 §6.2).
const SIZE_PENALTY: f64 = 0.8;

/// The speed `model` should reach, from the test on `device`: the measured speed for a model of
/// the probe's size, else scaled by size (report 05 §6.2).
fn estimate(model: &Candidate, device: &Device, test: Option<&TestResult>) -> Option<f64> {
    let test = test?;
    let measured = test.speed_on(&device.id)?;
    let probe = test.billions?;
    if (probe - model.active_billions).abs() < 0.05 {
        return Some(measured);
    }
    Some(measured * probe / model.active_billions * SIZE_PENALTY)
}

/// Judges every profile on `device`: the first model of its ladder that fits and is usable.
pub(crate) fn verdicts(
    hw: &Hardware,
    device: &Device,
    test: Option<&TestResult>,
) -> Vec<ProfileVerdict> {
    let memory = memory_gb(hw, device);
    Profile::ALL
        .into_iter()
        .map(|profile| {
            let models = ladder(profile);
            let judged = models.iter().filter(|m| fits(m, memory)).find_map(|m| {
                let speed = estimate(m, device, test);
                let verdict = match speed {
                    None => Verdict::Fits,
                    Some(s) if s >= FAST_ENOUGH => Verdict::Runs,
                    Some(s) if s >= USABLE => Verdict::Slower,
                    Some(_) => return None,
                };
                Some((m, verdict, speed))
            });
            match judged {
                Some((m, verdict, speed)) => ProfileVerdict {
                    profile,
                    model: m.name.into(),
                    verdict,
                    tokens_per_second: speed,
                    needs_gb: None,
                },
                None => {
                    let default = &models[0];
                    let short_of_memory = !models.iter().any(|m| fits(m, memory));
                    ProfileVerdict {
                        profile,
                        model: default.name.into(),
                        verdict: Verdict::NotAvailable,
                        tokens_per_second: None,
                        needs_gb: short_of_memory.then(|| needs_gb(default)),
                    }
                }
            }
        })
        .collect()
}

/// What is kept per computer: the manual device, the last test and the devices that failed.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct Stored {
    pub manual: Option<String>,
    pub test: Option<TestResult>,
    pub failed: Vec<Failed>,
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
        .map(|d| verdicts(&hw, d, test))
        .unwrap_or_default();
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
    }
}

#[cfg(test)]
mod tests;
