//! Reading this computer's hardware (report 05 §6.2, "Deteção por sistema operativo").
//!
//! Each source is a parser of text, tested with outputs captured on real computers
//! (`tests/fixtures/device/`), and a reader that runs one fixed program or reads one file. A
//! reader gives up after a few seconds and returns `None` on any failure: what no source can tell
//! stays unknown ("não detetado"), and detection itself never fails. Nothing here runs at app
//! start; the screen and the startup test ask for it.

use super::{Cpu, Gpu, GpuKind, GpuVendor, Hardware};
use std::path::Path;
use std::time::Duration;

/// Long enough for `vulkaninfo` to load every driver; a hung tool must not hold the screen.
const COMMAND_LIMIT: Duration = Duration::from_secs(5);

const MIB: u64 = 1024 * 1024;

fn mb(bytes: u64) -> u32 {
    u32::try_from(bytes / MIB).unwrap_or(u32::MAX)
}

/// `MemTotal` and `MemAvailable` of `/proc/meminfo`, in MiB.
pub(crate) fn parse_meminfo(text: &str) -> (Option<u32>, Option<u32>) {
    let field = |name: &str| {
        text.lines()
            .find_map(|l| l.strip_prefix(name)?.strip_prefix(':'))
            .and_then(|v| v.trim().strip_suffix("kB")?.trim().parse::<u64>().ok())
            .map(|kb| mb(kb * 1024))
    };
    (field("MemTotal"), field("MemAvailable"))
}

/// The instruction sets worth showing, as `/proc/cpuinfo` and Rust name them.
const FEATURES: &[&str] = &["avx", "avx2", "avx512f", "avx_vnni", "fma", "f16c"];

/// The processor's name and features from the first block of `/proc/cpuinfo`.
pub(crate) fn parse_cpuinfo(text: &str) -> (Option<String>, Vec<String>) {
    let value = |key: &str| {
        text.lines().find_map(|l| {
            let (k, v) = l.split_once(':')?;
            (k.trim() == key).then(|| v.trim().to_string())
        })
    };
    // x86 says "model name"; ARM boards often say "Hardware" or nothing.
    let name = value("model name")
        .or_else(|| value("Hardware"))
        .filter(|n| !n.is_empty());
    let mut features: Vec<String> = Vec::new();
    if let Some(flags) = value("flags") {
        let have: Vec<&str> = flags.split_whitespace().collect();
        features.extend(
            FEATURES
                .iter()
                .filter(|f| have.contains(f))
                .map(|f| f.to_string()),
        );
    }
    // ARM: "Features : fp asimd …"; Advanced SIMD is NEON.
    if value("Features").is_some_and(|f| f.split_whitespace().any(|w| w == "asimd")) {
        features.push("neon".into());
    }
    (name, features)
}

/// The processor's features as this program sees them, where `/proc/cpuinfo` does not exist.
fn runtime_features() -> Vec<String> {
    // Which branch runs depends on the target. `extend` keeps clippy's
    // `vec_init_then_push` quiet on every target; an `allow` on the `let` does not.
    #[allow(unused_mut)]
    let mut out: Vec<String> = Vec::new();
    #[cfg(target_arch = "x86_64")]
    {
        let found = [
            ("avx", std::is_x86_feature_detected!("avx")),
            ("avx2", std::is_x86_feature_detected!("avx2")),
            ("avx512f", std::is_x86_feature_detected!("avx512f")),
            ("fma", std::is_x86_feature_detected!("fma")),
            ("f16c", std::is_x86_feature_detected!("f16c")),
        ];
        out.extend(found.iter().filter(|f| f.1).map(|f| f.0.to_string()));
    }
    #[cfg(target_arch = "aarch64")]
    out.extend(["neon".to_string()]);
    out
}

/// `nvidia-smi --query-gpu=name,memory.total,memory.free,driver_version --format=csv,noheader,nounits`.
pub(crate) fn parse_nvidia_smi(text: &str) -> Vec<Gpu> {
    text.lines()
        .filter_map(|line| {
            let cols: Vec<&str> = line.split(',').map(str::trim).collect();
            let [name, total, free, driver] = cols.as_slice() else {
                return None;
            };
            if name.is_empty() {
                return None;
            }
            Some(Gpu {
                name: name.to_string(),
                vendor: GpuVendor::Nvidia,
                kind: GpuKind::Dedicated,
                vram_mb: total.parse().ok(),
                free_mb: free.parse().ok(),
                driver: Some(driver.to_string()).filter(|d| !d.is_empty()),
                llama_device: None,
            })
        })
        .collect()
}

/// A card as `vulkaninfo --summary` describes it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct VulkanCard {
    pub name: String,
    pub vendor_id: Option<u32>,
    pub device_id: Option<u32>,
    pub kind: GpuKind,
    pub driver: Option<String>,
}

/// The `GPUn:` blocks of `vulkaninfo --summary`, without software renderers.
pub(crate) fn parse_vulkaninfo(text: &str) -> Vec<VulkanCard> {
    let mut blocks: Vec<Vec<(&str, &str)>> = Vec::new();
    for line in text.lines() {
        let t = line.trim();
        if t.starts_with("GPU") && t.ends_with(':') && t[3..t.len() - 1].parse::<u32>().is_ok() {
            blocks.push(Vec::new());
        } else if let (Some(block), Some((k, v))) = (blocks.last_mut(), t.split_once('=')) {
            block.push((k.trim(), v.trim()));
        }
    }
    let hex = |v: &str| u32::from_str_radix(v.trim_start_matches("0x"), 16).ok();
    blocks
        .into_iter()
        .filter_map(|b| {
            let get = |key: &str| b.iter().find(|(k, _)| *k == key).map(|(_, v)| *v);
            let kind = match get("deviceType")? {
                "PHYSICAL_DEVICE_TYPE_DISCRETE_GPU" => GpuKind::Dedicated,
                "PHYSICAL_DEVICE_TYPE_INTEGRATED_GPU" => GpuKind::Integrated,
                // llvmpipe and other software renderers are the processor, already in the chain.
                "PHYSICAL_DEVICE_TYPE_CPU" => return None,
                _ => GpuKind::Unknown,
            };
            Some(VulkanCard {
                name: get("deviceName")?.to_string(),
                vendor_id: get("vendorID").and_then(hex),
                device_id: get("deviceID").and_then(hex),
                kind,
                driver: get("driverInfo")
                    .or_else(|| get("driverVersion"))
                    .map(str::to_string),
            })
        })
        .collect()
}

/// A device in `llama-server --list-devices`: `  Vulkan1: NVIDIA RTX 500 … (4094 MiB, 3782 MiB free)`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct LlamaDevice {
    pub id: String,
    pub name: String,
    pub total_mb: Option<u32>,
    pub free_mb: Option<u32>,
}

pub(crate) fn parse_list_devices(text: &str) -> Vec<LlamaDevice> {
    text.lines()
        .filter_map(|line| {
            let (id, rest) = line.trim().split_once(": ")?;
            if id.contains(' ') || !id.ends_with(|c: char| c.is_ascii_digit()) {
                return None;
            }
            let (name, memory) = rest.rsplit_once(" (")?;
            let mut sizes = memory
                .trim_end_matches(')')
                .split(',')
                .map(|s| s.split_whitespace().next()?.parse::<u32>().ok());
            Some(LlamaDevice {
                id: id.to_string(),
                name: name.trim().to_string(),
                total_mb: sizes.next().flatten(),
                free_mb: sizes.next().flatten(),
            })
        })
        .collect()
}

/// One display device under `/sys/class/drm/card*/device`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct DrmCard {
    pub vendor_id: u32,
    pub device_id: u32,
    /// PCI slot, `0000:00:02.0`.
    pub slot: Option<String>,
    pub driver: Option<String>,
    /// amdgpu's `mem_info_vram_total`, in bytes.
    pub vram_bytes: Option<u64>,
    pub vram_used_bytes: Option<u64>,
}

/// The card's `uevent`: `DRIVER=`, `PCI_ID=10DE:28BA`, `PCI_SLOT_NAME=`, `PCI_CLASS=` (display
/// classes start with 3). `None` for anything that is not a display card.
pub(crate) fn parse_uevent(text: &str) -> Option<DrmCard> {
    let get = |key: &str| {
        text.lines()
            .find_map(|l| l.strip_prefix(key)?.strip_prefix('='))
    };
    if !get("PCI_CLASS")?.starts_with('3') {
        return None;
    }
    let (vendor, device) = get("PCI_ID")?.split_once(':')?;
    Some(DrmCard {
        vendor_id: u32::from_str_radix(vendor, 16).ok()?,
        device_id: u32::from_str_radix(device, 16).ok()?,
        slot: get("PCI_SLOT_NAME").map(str::to_string),
        driver: get("DRIVER").map(str::to_string),
        vram_bytes: None,
        vram_used_bytes: None,
    })
}

/// A card's marketing name from `pci.ids`: the bracketed name when there is one
/// (`AD107GLM [RTX 500 Ada Generation Laptop GPU]`), with its maker's short name first.
pub(crate) fn pci_name(pci_ids: &str, vendor_id: u32, device_id: u32) -> Option<String> {
    let vendor = format!("{vendor_id:04x}  ");
    let device = format!("\t{device_id:04x}  ");
    let mut lines = pci_ids.lines().skip_while(|l| !l.starts_with(&vendor));
    lines.next()?;
    let raw = lines
        .take_while(|l| l.starts_with('\t') || l.starts_with('#') || l.is_empty())
        .find_map(|l| l.strip_prefix(&device))?
        .trim();
    let name = match raw.rsplit_once('[') {
        Some((_, inner)) => inner.trim_end_matches(']'),
        None => raw,
    };
    let maker = match vendor_of(vendor_id) {
        GpuVendor::Nvidia => "NVIDIA",
        GpuVendor::Amd => "AMD",
        GpuVendor::Intel => "Intel",
        GpuVendor::Apple | GpuVendor::Other => "",
    };
    Some(format!("{maker} {name}").trim().to_string())
}

pub(crate) fn vendor_of(pci_vendor: u32) -> GpuVendor {
    match pci_vendor {
        0x10de => GpuVendor::Nvidia,
        0x1002 | 0x1022 => GpuVendor::Amd,
        0x8086 => GpuVendor::Intel,
        0x106b => GpuVendor::Apple,
        _ => GpuVendor::Other,
    }
}

fn vendor_in_name(name: &str) -> GpuVendor {
    let n = name.to_lowercase();
    if n.contains("nvidia") || n.contains("geforce") || n.contains("rtx") {
        GpuVendor::Nvidia
    } else if n.contains("amd") || n.contains("radeon") {
        GpuVendor::Amd
    } else if n.contains("intel") || n.contains("arc") {
        GpuVendor::Intel
    } else if n.contains("apple") {
        GpuVendor::Apple
    } else {
        GpuVendor::Other
    }
}

/// What each source said, before merging.
#[derive(Debug, Default)]
pub(crate) struct Sources {
    pub meminfo: Option<String>,
    pub cpuinfo: Option<String>,
    pub drm: Vec<DrmCard>,
    pub pci_ids: Option<String>,
    pub nvidia_smi: Option<String>,
    pub vulkaninfo: Option<String>,
    pub list_devices: Option<String>,
    /// From the operating system's own call where there is no `/proc/meminfo`.
    pub ram_total_mb: Option<u32>,
    pub ram_free_mb: Option<u32>,
    pub cpu_name: Option<String>,
    pub threads: Option<u32>,
    pub apple_silicon: bool,
}

/// A card while the sources are merged, with what matches it to the other sources.
struct Card {
    gpu: Gpu,
    pci: Option<(u32, u32)>,
    slot: Option<String>,
    /// Every name a source gave it: `pci.ids`, `nvidia-smi`, Vulkan's.
    names: Vec<String>,
}

fn same_name(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

/// The bundled `llama-server`'s list: the device name each card takes, and memory where
/// nothing else gave it. A listed device no card matches becomes a card of its own.
fn attach_listed(cards: &mut Vec<Card>, listed: Option<&str>) {
    for d in listed.map(parse_list_devices).unwrap_or_default() {
        let vendor = vendor_in_name(&d.name);
        let by_name = cards
            .iter()
            .position(|c| c.names.iter().any(|n| same_name(n, &d.name)));
        // Vulkan names an Intel iGPU "Intel(R) Graphics (ARL)", pci.ids "Arc Pro 130T/140T":
        // the only card of that maker without a device yet is the one.
        let by_vendor = || {
            let free: Vec<usize> = (0..cards.len())
                .filter(|&i| cards[i].gpu.vendor == vendor && cards[i].gpu.llama_device.is_none())
                .collect();
            (free.len() == 1).then(|| free[0])
        };
        match by_name.or_else(by_vendor) {
            Some(i) => {
                let c = &mut cards[i];
                c.gpu.llama_device = Some(d.id);
                c.gpu.vram_mb = c.gpu.vram_mb.or(d.total_mb);
                c.gpu.free_mb = c.gpu.free_mb.or(d.free_mb);
                c.names.push(d.name);
            }
            None => cards.push(Card {
                gpu: Gpu {
                    name: d.name.clone(),
                    vendor,
                    kind: GpuKind::Unknown,
                    vram_mb: d.total_mb,
                    free_mb: d.free_mb,
                    driver: None,
                    llama_device: Some(d.id),
                },
                pci: None,
                slot: None,
                names: vec![d.name],
            }),
        }
    }
}

/// One `Hardware` from every source (design D2). Pure: the readers fill `Sources`.
pub(crate) fn merge(s: Sources) -> Hardware {
    let (total, free) = s.meminfo.as_deref().map(parse_meminfo).unwrap_or_default();
    let (ram_total_mb, ram_free_mb) = (total.or(s.ram_total_mb), free.or(s.ram_free_mb));
    let (cpuinfo_name, mut features) = s.cpuinfo.as_deref().map(parse_cpuinfo).unwrap_or_default();
    if s.cpuinfo.is_none() {
        features = runtime_features();
    }
    let mut cards: Vec<Card> = s
        .drm
        .iter()
        .map(|d| {
            let vendor = vendor_of(d.vendor_id);
            let name = s
                .pci_ids
                .as_deref()
                .and_then(|ids| pci_name(ids, d.vendor_id, d.device_id))
                .unwrap_or_else(|| format!("{:04x}:{:04x}", d.vendor_id, d.device_id));
            Card {
                gpu: Gpu {
                    name: name.clone(),
                    vendor,
                    kind: GpuKind::Unknown,
                    vram_mb: d.vram_bytes.map(mb),
                    free_mb: d
                        .vram_bytes
                        .zip(d.vram_used_bytes)
                        .map(|(t, u)| mb(t.saturating_sub(u))),
                    driver: None,
                    llama_device: None,
                },
                pci: Some((d.vendor_id, d.device_id)),
                slot: d.slot.clone(),
                names: vec![name],
            }
        })
        .collect();
    // NVIDIA's own tool: the exact name, memory and driver, in the same order as the PCI bus.
    let smi = s
        .nvidia_smi
        .as_deref()
        .map(parse_nvidia_smi)
        .unwrap_or_default();
    let mut extra = Vec::new();
    let mut nvidia = cards
        .iter_mut()
        .filter(|c| c.gpu.vendor == GpuVendor::Nvidia);
    for g in smi {
        match nvidia.next() {
            Some(c) => {
                c.names.push(g.name.clone());
                c.gpu = g;
            }
            None => extra.push(Card {
                names: vec![g.name.clone()],
                gpu: g,
                pci: None,
                slot: None,
            }),
        }
    }
    cards.extend(extra);
    // Vulkan: the kind, and the name llama-server's Vulkan build will print.
    for v in s
        .vulkaninfo
        .as_deref()
        .map(parse_vulkaninfo)
        .unwrap_or_default()
    {
        let found = cards.iter_mut().find(|c| {
            matches!((c.pci, v.vendor_id, v.device_id), (Some(p), Some(a), Some(b)) if p == (a, b))
                || c.names.iter().any(|n| same_name(n, &v.name))
        });
        match found {
            Some(c) => {
                c.gpu.kind = v.kind;
                c.gpu.driver = c.gpu.driver.take().or(v.driver);
                c.names.push(v.name);
            }
            None => cards.push(Card {
                gpu: Gpu {
                    name: v.name.clone(),
                    vendor: v
                        .vendor_id
                        .map_or_else(|| vendor_in_name(&v.name), vendor_of),
                    kind: v.kind,
                    vram_mb: None,
                    free_mb: None,
                    driver: v.driver,
                    llama_device: None,
                },
                pci: v.vendor_id.zip(v.device_id),
                slot: None,
                names: vec![v.name],
            }),
        }
    }
    attach_listed(&mut cards, s.list_devices.as_deref());
    let gpus = cards
        .into_iter()
        .map(|mut c| {
            if c.gpu.kind == GpuKind::Unknown {
                c.gpu.kind = guess_kind(&c);
            }
            // An integrated card's "memory" is the system's; counting it twice would be wrong.
            if c.gpu.kind == GpuKind::Integrated {
                c.gpu.vram_mb = None;
                c.gpu.free_mb = None;
            }
            c.gpu
        })
        .collect();
    Hardware {
        ram_total_mb,
        ram_free_mb,
        gpus,
        cpu: Cpu {
            name: cpuinfo_name.or(s.cpu_name),
            threads: s.threads,
            features,
        },
        apple_silicon: s.apple_silicon,
        runtime_listed: s.list_devices.is_some(),
    }
}

/// The kind when no source said it (design D2).
fn guess_kind(c: &Card) -> GpuKind {
    const TWO_GIB: u32 = 2048;
    match c.gpu.vendor {
        GpuVendor::Nvidia => GpuKind::Dedicated,
        // An APU reserves a small carve-out; a dedicated Radeon has gigabytes.
        GpuVendor::Amd => match c.gpu.vram_mb {
            Some(v) if v >= TWO_GIB => GpuKind::Dedicated,
            Some(_) => GpuKind::Integrated,
            None => GpuKind::Unknown,
        },
        // Intel's processor graphics always sits at 00:02.0; an Arc card sits on its own bus.
        GpuVendor::Intel => match c.slot.as_deref() {
            Some(slot) if slot.ends_with("00:02.0") => GpuKind::Integrated,
            Some(_) => GpuKind::Dedicated,
            None => GpuKind::Unknown,
        },
        GpuVendor::Apple => GpuKind::Integrated,
        GpuVendor::Other => GpuKind::Unknown,
    }
}

/// Runs one fixed program with fixed arguments, no shell; its output, or `None` if it is not
/// here, fails or takes too long.
async fn run(program: &Path, args: &[&str]) -> Option<String> {
    let mut command = tokio::process::Command::new(program);
    command
        .args(args)
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true);
    let output = tokio::time::timeout(COMMAND_LIMIT, command.output())
        .await
        .ok()?
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

fn read(path: &str) -> Option<String> {
    std::fs::read_to_string(path).ok()
}

/// The display cards under `/sys/class/drm`, with amdgpu's memory counters.
fn drm_cards() -> Vec<DrmCard> {
    let Ok(entries) = std::fs::read_dir("/sys/class/drm") else {
        return Vec::new();
    };
    let mut cards: Vec<(String, DrmCard)> = entries
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            // `card0`, not its connectors (`card0-DP-1`).
            if !name
                .strip_prefix("card")?
                .chars()
                .all(|c| c.is_ascii_digit())
            {
                return None;
            }
            let dir = e.path().join("device");
            let mut card = parse_uevent(&std::fs::read_to_string(dir.join("uevent")).ok()?)?;
            let number = |file: &str| {
                std::fs::read_to_string(dir.join(file))
                    .ok()
                    .and_then(|t| t.trim().parse::<u64>().ok())
            };
            card.vram_bytes = number("mem_info_vram_total");
            card.vram_used_bytes = number("mem_info_vram_used");
            Some((card.slot.clone().unwrap_or(name), card))
        })
        .collect();
    // Bus order, which is also nvidia-smi's.
    cards.sort_by(|a, b| a.0.cmp(&b.0));
    cards.into_iter().map(|(_, c)| c).collect()
}

/// The memory the system can give right now without swapping, in MiB.
pub(crate) fn free_ram_mb() -> Option<u32> {
    let meminfo = std::fs::read_to_string("/proc/meminfo").ok();
    let here = meminfo.and_then(|text| parse_meminfo(&text).1);
    here.or_else(|| os_ram_mb().1)
}

/// The total and free memory from the operating system, where there is no `/proc/meminfo`.
#[cfg(windows)]
fn os_ram_mb() -> (Option<u32>, Option<u32>) {
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut status = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // SAFETY: `status` is a valid MEMORYSTATUSEX with its length set, as the call requires.
    match unsafe { GlobalMemoryStatusEx(&mut status) } {
        Ok(()) => (Some(mb(status.ullTotalPhys)), Some(mb(status.ullAvailPhys))),
        Err(_) => (None, None),
    }
}

#[cfg(not(windows))]
fn os_ram_mb() -> (Option<u32>, Option<u32>) {
    (None, None)
}

/// Reads every source this computer has. `llama_server` is the bundled binary, when found.
pub(crate) async fn detect(llama_server: Option<&Path>) -> Hardware {
    let threads = std::thread::available_parallelism()
        .ok()
        .and_then(|n| u32::try_from(n.get()).ok());
    let (ram_total_mb, ram_free_mb) = os_ram_mb();
    let mut s = Sources {
        meminfo: read("/proc/meminfo"),
        cpuinfo: read("/proc/cpuinfo"),
        drm: drm_cards(),
        pci_ids: read("/usr/share/hwdata/pci.ids").or_else(|| read("/usr/share/misc/pci.ids")),
        threads,
        ram_total_mb,
        ram_free_mb,
        cpu_name: std::env::var("PROCESSOR_IDENTIFIER").ok(),
        ..Default::default()
    };
    let smi = run(
        Path::new("nvidia-smi"),
        &[
            "--query-gpu=name,memory.total,memory.free,driver_version",
            "--format=csv,noheader,nounits",
        ],
    );
    let vulkan = run(Path::new("vulkaninfo"), &["--summary"]);
    let listed = async {
        match llama_server {
            Some(binary) => run(binary, &["--list-devices"]).await,
            None => None,
        }
    };
    (s.nvidia_smi, s.vulkaninfo, s.list_devices) = tokio::join!(smi, vulkan, listed);
    if cfg!(target_os = "macos") {
        let sysctl = Path::new("/usr/sbin/sysctl");
        let (memsize, brand, arm) = tokio::join!(
            run(sysctl, &["-n", "hw.memsize"]),
            run(sysctl, &["-n", "machdep.cpu.brand_string"]),
            run(sysctl, &["-n", "hw.optional.arm64"]),
        );
        s.ram_total_mb = memsize.and_then(|m| m.trim().parse::<u64>().ok()).map(mb);
        s.cpu_name = brand.map(|b| b.trim().to_string());
        s.apple_silicon = arm.is_some_and(|a| a.trim() == "1");
    }
    merge(s)
}

/// Whether the bundled `llama-server`'s list names CUDA devices: then it is a CUDA build.
pub(crate) fn is_cuda(hw: &Hardware) -> bool {
    hw.gpus.iter().any(|g| {
        g.llama_device
            .as_deref()
            .is_some_and(|d| d.starts_with("CUDA"))
    })
}

#[cfg(test)]
mod tests;
