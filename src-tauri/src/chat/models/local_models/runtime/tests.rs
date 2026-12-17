//! The pins, the download URL, the lookup order and unpacking.

use super::*;

#[test]
fn every_pinned_build_comes_from_the_llama_cpp_release_on_github() {
    let pins = pins();
    assert!(pins.tag.starts_with('b'), "{}", pins.tag);
    assert!(!pins.assets.is_empty());
    for a in &pins.assets {
        assert_eq!(
            release_url(&pins.tag, a),
            format!(
                "https://github.com/ggml-org/llama.cpp/releases/download/{}/{}",
                pins.tag, a.name
            )
        );
        assert!(a.name.contains(&pins.tag), "{}", a.name);
        assert!(
            a.sha256.len() == 64 && a.sha256.chars().all(|c| c.is_ascii_hexdigit()),
            "{}",
            a.name
        );
    }
}

#[test]
fn linux_gets_the_vulkan_build_and_an_unpinned_platform_gets_none() {
    let (_, linux) = pinned("linux", "x86_64").unwrap();
    assert!(linux.name.ends_with("-bin-ubuntu-vulkan-x64.tar.gz"));
    let (_, windows) = pinned("windows", "x86_64").unwrap();
    assert!(windows.name.ends_with("-bin-win-vulkan-x64.zip"));
    assert!(pinned("macos", "aarch64").is_some());
    assert!(pinned("macos", "x86_64").is_none());
    assert!(pinned("freebsd", "x86_64").is_none());
}

#[test]
fn the_flatpak_ships_the_pinned_linux_builds() {
    let manifest = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../flatpak/io.github.morgadoo.cortex-desktop.yml"
    ))
    .unwrap();
    for arch in ["x86_64", "aarch64"] {
        let (tag, asset) = pinned("linux", arch).unwrap();
        assert!(manifest.contains(&release_url(&tag, &asset)), "{arch}");
        assert!(manifest.contains(&asset.sha256), "{arch}");
    }
}

#[test]
fn the_variable_comes_first_then_the_bundled_copy_then_the_download() {
    let root = Path::new("/data/models");
    let list = candidates(
        root,
        Some(PathBuf::from("/dev/llama-server")),
        Some(PathBuf::from("/app/bin/cortex-desktop")),
    );
    assert_eq!(list[0], PathBuf::from("/dev/llama-server"));
    assert_eq!(
        list[1],
        Path::new("/app/bin/../lib/cortex-desktop/llama.cpp").join(BINARY)
    );
    assert_eq!(list[2], Path::new("/app/bin/llama.cpp").join(BINARY));
    if let Some((tag, _)) = pinned(std::env::consts::OS, std::env::consts::ARCH) {
        assert_eq!(
            list[3],
            Path::new("/data/runtimes")
                .join(format!("llama.cpp-{tag}"))
                .join(BINARY)
        );
    }
    let none = candidates(root, None, None);
    assert!(none.iter().all(|p| p.starts_with("/data/runtimes")));
}

fn tar_gz(entries: &[(&[u8], &[u8])]) -> Vec<u8> {
    let mut builder = tar::Builder::new(flate2::write::GzEncoder::new(
        Vec::new(),
        flate2::Compression::fast(),
    ));
    for (name, data) in entries {
        // Written by hand: the builder itself refuses `..`, which is what this test needs.
        let mut header = tar::Header::new_gnu();
        header.as_gnu_mut().unwrap().name[..name.len()].copy_from_slice(name);
        header.set_size(data.len() as u64);
        header.set_mode(0o755);
        header.set_entry_type(tar::EntryType::Regular);
        header.set_cksum();
        builder.append(&header, *data).unwrap();
    }
    builder.into_inner().unwrap().finish().unwrap()
}

#[test]
fn a_release_archive_is_unpacked_and_its_binary_found() {
    let dir = tempfile::tempdir().unwrap();
    let archive = dir.path().join("llama-b1-bin-ubuntu-vulkan-x64.tar.gz");
    let binary = format!("llama-b1/{BINARY}");
    std::fs::write(
        &archive,
        tar_gz(&[
            (binary.as_bytes(), b"#!/bin/sh\n"),
            (b"llama-b1/libllama.so", b"lib"),
            (b"llama-b1/LICENSE", b"MIT"),
        ]),
    )
    .unwrap();
    let staging = dir.path().join("staging");
    let target = dir.path().join("llama.cpp-b1");
    install(&archive, &staging, &target).unwrap();
    assert!(target.join(BINARY).is_file());
    assert!(target.join("libllama.so").is_file());
    assert!(target.join("LICENSE").is_file());
}

#[test]
fn an_archive_with_a_path_outside_its_folder_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let archive = dir.path().join("evil.tar.gz");
    std::fs::write(
        &archive,
        tar_gz(&[(b"llama-b1/ok", b"fine"), (b"../escaped", b"bad")]),
    )
    .unwrap();
    let into = dir.path().join("into");
    std::fs::create_dir_all(&into).unwrap();
    let err = unpack(&archive, &into).unwrap_err();
    assert!(err.to_string().contains("outside its folder"), "{err}");
    assert!(!dir.path().join("escaped").exists());
}

#[test]
fn a_zip_is_unpacked_too() {
    use std::io::Write as _;
    let dir = tempfile::tempdir().unwrap();
    let archive = dir.path().join("llama-b1-bin-win-vulkan-x64.zip");
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&archive).unwrap());
    let options = zip::write::SimpleFileOptions::default();
    zip.start_file(BINARY, options).unwrap();
    zip.write_all(b"MZ").unwrap();
    zip.start_file("ggml-vulkan.dll", options).unwrap();
    zip.write_all(b"dll").unwrap();
    zip.finish().unwrap();
    let staging = dir.path().join("staging");
    let target = dir.path().join("llama.cpp-b1");
    install(&archive, &staging, &target).unwrap();
    assert!(target.join(BINARY).is_file());
    assert!(target.join("ggml-vulkan.dll").is_file());
}
