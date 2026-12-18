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
    // llama.cpp publishes no Intel Mac build: the packages build one (see the next tests).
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
        Some(PathBuf::from("/usr/bin/cortex-desktop")),
    );
    assert_eq!(list[0], PathBuf::from("/dev/llama-server"));
    let bundled: Vec<PathBuf> = [
        "/usr/bin/../lib/cortex/llama.cpp",
        "/usr/bin/../lib/cortex-desktop/llama.cpp",
        "/usr/bin/../Resources/llama.cpp",
        "/usr/bin/llama.cpp",
    ]
    .iter()
    .map(|d| Path::new(d).join(BINARY))
    .collect();
    assert_eq!(list[1..5], bundled[..]);
    if let Some((tag, _)) = pinned(std::env::consts::OS, std::env::consts::ARCH) {
        assert_eq!(
            list[5],
            Path::new("/data/runtimes")
                .join(format!("llama.cpp-{tag}"))
                .join(BINARY)
        );
    }
    let none = candidates(root, None, None);
    assert!(none.iter().all(|p| p.starts_with("/data/runtimes")));
}

/// Lays out an installed package under `dir` with an executable at `exe` (relative) and the
/// bundled copy at `bundle` (relative), plus a downloaded copy; returns the executable's path.
fn install_layout(dir: &Path, exe: &str, bundle: &str) -> PathBuf {
    let exe = dir.join(exe);
    std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
    std::fs::write(&exe, b"app").unwrap();
    let bundled = dir.join(bundle).join(BINARY);
    std::fs::create_dir_all(bundled.parent().unwrap()).unwrap();
    std::fs::write(&bundled, b"server").unwrap();
    exe
}

fn first_found(models_root: &Path, exe: PathBuf) -> Option<PathBuf> {
    candidates(models_root, None, Some(exe))
        .into_iter()
        .find(|p| p.is_file())
}

#[test]
fn each_package_finds_its_bundled_copy_before_a_downloaded_one() {
    let Some((tag, _)) = pinned(std::env::consts::OS, std::env::consts::ARCH) else {
        return;
    };
    let layouts = [
        ("usr/bin/cortex-desktop", "usr/lib/cortex/llama.cpp"),
        ("app/bin/cortex-desktop", "app/lib/cortex-desktop/llama.cpp"),
        (
            "Cortex.app/Contents/MacOS/cortex-desktop",
            "Cortex.app/Contents/Resources/llama.cpp",
        ),
        ("Cortex/cortex-desktop.exe", "Cortex/llama.cpp"),
    ];
    for (exe, bundle) in layouts {
        let dir = tempfile::tempdir().unwrap();
        let models = dir.path().join("data/models");
        let downloaded = dir
            .path()
            .join("data/runtimes")
            .join(format!("llama.cpp-{tag}"))
            .join(BINARY);
        std::fs::create_dir_all(downloaded.parent().unwrap()).unwrap();
        std::fs::write(&downloaded, b"old download").unwrap();
        let exe = install_layout(dir.path(), exe, bundle);
        let found = first_found(&models, exe.clone()).unwrap();
        assert_eq!(
            std::fs::read(&found).unwrap(),
            b"server",
            "{bundle}: {found:?}"
        );
        // Without the bundled copy (a development build), the download is the fallback.
        std::fs::remove_file(&found).unwrap();
        assert_eq!(first_found(&models, exe).unwrap(), downloaded, "{bundle}");
    }
}

#[test]
fn intel_macs_are_built_from_the_pinned_commit_and_never_downloaded() {
    let pins: serde_json::Value = serde_json::from_str(PINS).unwrap();
    let source = &pins["source"];
    assert_eq!(
        source["repository"],
        "https://github.com/ggml-org/llama.cpp"
    );
    let commit = source["commit"].as_str().unwrap();
    assert!(
        commit.len() == 40 && commit.chars().all(|c| c.is_ascii_hexdigit()),
        "{commit}"
    );
    let builds = source["builds"].as_array().unwrap();
    for b in builds {
        let (os, arch) = (b["os"].as_str().unwrap(), b["arch"].as_str().unwrap());
        // A platform with a prebuilt archive never needs the source build.
        assert!(pinned(os, arch).is_none(), "{os} {arch}");
    }
    assert!(builds
        .iter()
        .any(|b| b["os"] == "macos" && b["arch"] == "x86_64"));
}

#[test]
fn the_packages_take_the_folder_the_fetch_script_fills() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/..");
    let conf: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(format!("{dir}/src-tauri/tauri.llama.conf.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(conf["bundle"]["resources"]["llama.cpp"], "llama.cpp");
    let script = std::fs::read_to_string(format!("{dir}/scripts/fetch-llama-server.mjs")).unwrap();
    assert!(script.contains("src-tauri/src/chat/models/local_models/llama-release.json"));
    assert!(script.contains("'src-tauri/llama.cpp'"));
    let release = std::fs::read_to_string(format!("{dir}/.github/workflows/release.yml")).unwrap();
    assert!(release.contains("node scripts/fetch-llama-server.mjs --target"));
    assert!(release.contains("--config src-tauri/tauri.llama.conf.json"));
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
