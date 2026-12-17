//! Each source's parser on outputs captured on the owner's PC (`tests/fixtures/device/`), and
//! merging them into one picture of the hardware.

use super::*;

fn fixture(name: &str) -> String {
    let path = format!(
        "{}/tests/fixtures/device/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

const RTX: &str = "NVIDIA RTX 500 Ada Generation Laptop GPU";

#[test]
fn meminfo_gives_total_and_available() {
    let (total, free) = parse_meminfo(&fixture("meminfo.txt"));
    assert_eq!(total, Some(31_502));
    assert_eq!(free, Some(22_850));
    assert_eq!(parse_meminfo("nonsense"), (None, None));
}

#[test]
fn cpuinfo_gives_the_name_and_the_features_llama_cpp_uses() {
    let (name, features) = parse_cpuinfo(&fixture("cpuinfo.txt"));
    assert_eq!(name.as_deref(), Some("Intel(R) Core(TM) Ultra 7 265H"));
    assert_eq!(features, ["avx", "avx2", "avx_vnni", "fma", "f16c"]);
    // An ARM board: no model name, Advanced SIMD.
    let arm = "processor\t: 0\nFeatures\t: fp asimd evtstrm crc32\nHardware\t: BCM2835\n";
    assert_eq!(
        parse_cpuinfo(arm),
        (Some("BCM2835".into()), vec!["neon".to_string()])
    );
}

#[test]
fn nvidia_smi_gives_name_memory_and_driver() {
    let gpus = parse_nvidia_smi(&fixture("nvidia-smi.csv"));
    assert_eq!(gpus.len(), 1);
    let g = &gpus[0];
    assert_eq!(g.name, RTX);
    assert_eq!((g.vram_mb, g.free_mb), (Some(4094), Some(3783)));
    assert_eq!(g.driver.as_deref(), Some("620.85.02"));
    assert_eq!((g.vendor, g.kind), (GpuVendor::Nvidia, GpuKind::Dedicated));
    assert!(parse_nvidia_smi("NVIDIA-SMI has failed because it couldn't communicate").is_empty());
}

#[test]
fn vulkaninfo_gives_kinds_and_skips_the_software_renderer() {
    let cards = parse_vulkaninfo(&fixture("vulkaninfo-summary.txt"));
    assert_eq!(cards.len(), 2, "llvmpipe is the processor");
    assert_eq!(cards[0].name, "Intel(R) Graphics (ARL)");
    assert_eq!(cards[0].kind, GpuKind::Integrated);
    assert_eq!(
        (cards[0].vendor_id, cards[0].device_id),
        (Some(0x8086), Some(0x7d51))
    );
    assert_eq!(cards[0].driver.as_deref(), Some("Mesa 25.0.4"));
    assert_eq!(cards[1].name, RTX);
    assert_eq!(cards[1].kind, GpuKind::Dedicated);
}

#[test]
fn llama_server_lists_its_devices_with_memory() {
    let vulkan = parse_list_devices(&fixture("list-devices-vulkan.txt"));
    assert_eq!(
        vulkan,
        [
            LlamaDevice {
                id: "Vulkan0".into(),
                name: "Intel(R) Graphics (ARL)".into(),
                total_mb: Some(23_626),
                free_mb: Some(20_622),
            },
            LlamaDevice {
                id: "Vulkan1".into(),
                name: RTX.into(),
                total_mb: Some(4094),
                free_mb: Some(3782),
            },
        ]
    );
    let cuda = parse_list_devices(&fixture("list-devices-cuda.txt"));
    assert_eq!(cuda[0].id, "CUDA0");
    assert!(parse_list_devices(&fixture("list-devices-cpu.txt")).is_empty());
}

#[test]
fn drm_uevents_and_pci_names() {
    let nvidia = parse_uevent(&fixture("drm-card0-uevent.txt")).unwrap();
    assert_eq!((nvidia.vendor_id, nvidia.device_id), (0x10de, 0x28ba));
    assert_eq!(nvidia.driver.as_deref(), Some("nvidia"));
    let intel = parse_uevent(&fixture("drm-card1-uevent.txt")).unwrap();
    assert_eq!(intel.slot.as_deref(), Some("0000:00:02.0"));
    // A connector, or anything that is not a display card.
    assert_eq!(parse_uevent("MAJOR=226\nDEVNAME=dri/card1\n"), None);
    assert_eq!(parse_uevent("PCI_CLASS=C0330\nPCI_ID=8086:7EC0\n"), None);
    let ids = fixture("pci.ids");
    assert_eq!(pci_name(&ids, 0x10de, 0x28ba).as_deref(), Some(RTX));
    assert_eq!(
        pci_name(&ids, 0x8086, 0x7d51).as_deref(),
        Some("Intel Arc Pro 130T/140T")
    );
    assert_eq!(pci_name(&ids, 0x10de, 0xffff), None);
}

/// Everything the owner's PC offers, as `detect` would gather it on Linux.
fn owners_pc() -> Sources {
    let card = |name: &str| parse_uevent(&fixture(name)).unwrap();
    Sources {
        meminfo: Some(fixture("meminfo.txt")),
        cpuinfo: Some(fixture("cpuinfo.txt")),
        // In bus order: the iGPU at 00:02.0 first.
        drm: vec![card("drm-card1-uevent.txt"), card("drm-card0-uevent.txt")],
        pci_ids: Some(fixture("pci.ids")),
        nvidia_smi: Some(fixture("nvidia-smi.csv")),
        list_devices: Some(fixture("list-devices-vulkan.txt")),
        threads: Some(16),
        ..Default::default()
    }
}

#[test]
fn merging_the_owners_pc() {
    let hw = merge(owners_pc());
    assert_eq!(hw.ram_total_mb, Some(31_502));
    assert_eq!(hw.cpu.threads, Some(16));
    assert_eq!(hw.gpus.len(), 2);
    let intel = &hw.gpus[0];
    assert_eq!(intel.name, "Intel Arc Pro 130T/140T");
    assert_eq!(intel.kind, GpuKind::Integrated, "the card at 00:02.0");
    assert_eq!(intel.llama_device.as_deref(), Some("Vulkan0"));
    assert_eq!(intel.vram_mb, None, "shared memory is not VRAM");
    let rtx = &hw.gpus[1];
    assert_eq!(rtx.name, RTX);
    assert_eq!(rtx.kind, GpuKind::Dedicated);
    assert_eq!(
        (rtx.vram_mb, rtx.driver.as_deref()),
        (Some(4094), Some("620.85.02"))
    );
    assert_eq!(rtx.llama_device.as_deref(), Some("Vulkan1"));
    assert!(hw.runtime_listed);
    assert!(!is_cuda(&hw));
    // With Vulkan's own word on the kinds, and llama-server's CUDA build instead.
    let hw = merge(Sources {
        vulkaninfo: Some(fixture("vulkaninfo-summary.txt")),
        list_devices: Some(fixture("list-devices-cuda.txt")),
        ..owners_pc()
    });
    assert_eq!(hw.gpus.len(), 2);
    assert_eq!(hw.gpus[0].driver.as_deref(), Some("Mesa 25.0.4"));
    assert_eq!(hw.gpus[1].llama_device.as_deref(), Some("CUDA0"));
    assert!(is_cuda(&hw));
}

#[test]
fn with_no_source_everything_is_unknown_and_nothing_fails() {
    let hw = merge(Sources::default());
    assert_eq!((hw.ram_total_mb, hw.ram_free_mb), (None, None));
    assert!(hw.gpus.is_empty());
    assert_eq!(hw.cpu.name, None);
}

#[test]
fn without_sysfs_the_cards_come_from_the_tools() {
    // Windows or macOS with an NVIDIA card: no drm folder, no pci.ids.
    let hw = merge(Sources {
        nvidia_smi: Some(fixture("nvidia-smi.csv")),
        list_devices: Some(fixture("list-devices-vulkan.txt")),
        ram_total_mb: Some(16_384),
        ..Default::default()
    });
    assert_eq!(hw.ram_total_mb, Some(16_384));
    let names: Vec<_> = hw.gpus.iter().map(|g| (g.name.as_str(), g.kind)).collect();
    assert_eq!(
        names,
        [
            (RTX, GpuKind::Dedicated),
            ("Intel(R) Graphics (ARL)", GpuKind::Unknown)
        ]
    );
    assert_eq!(hw.gpus[0].llama_device.as_deref(), Some("Vulkan1"));
}

#[tokio::test]
async fn a_missing_program_is_none_not_an_error() {
    assert_eq!(run(Path::new("cortex-no-such-tool"), &[]).await, None);
}
