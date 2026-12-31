//! The `llama-server` binary the built-in chat models run on (decision B6, report 05 §6.1): the
//! copy bundled with the app (every package has one, R5.12), else, in a development build or an
//! install that lost it, one downloaded once from llama.cpp's GitHub release, pinned by tag and
//! SHA-256 in `llama-release.json`. Nothing is fetched until the user downloads or uses a
//! built-in chat model, and never when a bundled copy is there.

use super::downloads::fetch_verified;
use crate::chat::error::ChatError;
use serde::Deserialize;
use std::path::{Path, PathBuf};

/// llama.cpp's releases. Built from constants only: no setting or variable can point the
/// download anywhere else.
const RELEASES: &str = "https://github.com/ggml-org/llama.cpp/releases/download";

/// The release Cortex was tested with: the one pin, which the Flatpak manifest repeats (a test
/// checks) and `scripts/fetch-llama-server.mjs` reads to bundle it in the other packages.
const PINS: &str = include_str!("llama-release.json");

const BINARY: &str = if cfg!(windows) {
    "llama-server.exe"
} else {
    "llama-server"
};

#[derive(Deserialize)]
struct Pins {
    tag: String,
    assets: Vec<Asset>,
}

/// One prebuilt archive of the pinned release.
#[derive(Deserialize, Clone, Debug, PartialEq)]
pub(super) struct Asset {
    os: String,
    arch: String,
    pub(super) name: String,
    pub(super) sha256: String,
}

fn pins() -> Pins {
    // Checked by a test; an unreadable file would only mean "no pinned build".
    serde_json::from_str(PINS).unwrap_or(Pins {
        tag: String::new(),
        assets: Vec::new(),
    })
}

/// The pinned tag, and the archive for `os` and `arch` (as `std::env::consts` names them), if
/// the release has one Cortex pins.
pub(super) fn pinned(os: &str, arch: &str) -> Option<(String, Asset)> {
    let pins = pins();
    let asset = pins
        .assets
        .into_iter()
        .find(|a| a.os == os && a.arch == arch)?;
    Some((pins.tag, asset))
}

/// Where a pinned archive is downloaded from.
pub(super) fn release_url(tag: &str, asset: &Asset) -> String {
    format!("{RELEASES}/{tag}/{}", asset.name)
}

/// Downloaded runtimes live next to the models, in the app's local data folder.
fn runtimes_dir(models_root: &Path) -> PathBuf {
    models_root.parent().unwrap_or(models_root).join("runtimes")
}

fn installed_dir(models_root: &Path, tag: &str) -> PathBuf {
    runtimes_dir(models_root).join(format!("llama.cpp-{tag}"))
}

/// The places the binary may be, in order: a path in `CORTEX_LLAMA_SERVER` (development and
/// tests), the copy bundled with the app, then the downloaded one.
fn candidates(models_root: &Path, env: Option<PathBuf>, exe: Option<PathBuf>) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = env.into_iter().collect();
    if let Some(dir) = exe.as_deref().and_then(Path::parent) {
        out.extend(bundled(dir));
    }
    if let Some((tag, _)) = pinned(std::env::consts::OS, std::env::consts::ARCH) {
        out.push(installed_dir(models_root, &tag).join(BINARY));
    }
    out
}

/// Where the packages put the bundled copy, from the folder of the app's executable: Tauri's
/// resource folder for each package (`src-tauri/tauri.llama.conf.json`), and the Flatpak's.
fn bundled(exe_dir: &Path) -> [PathBuf; 4] {
    [
        // .deb, .rpm and AppImage: <prefix>/bin/cortex-desktop, resources in <prefix>/lib/cortex/
        // (the Linux product name, src-tauri/tauri.linux.conf.json).
        exe_dir.join("../lib/cortex/llama.cpp").join(BINARY),
        // The Flatpak: /app/bin/cortex-desktop, /app/lib/cortex-desktop/ (flatpak/).
        exe_dir.join("../lib/cortex-desktop/llama.cpp").join(BINARY),
        // macOS: Cortex.app/Contents/MacOS/, resources in Contents/Resources/.
        exe_dir.join("../Resources/llama.cpp").join(BINARY),
        // Windows, and a build run from `target/`: next to the executable.
        exe_dir.join("llama.cpp").join(BINARY),
    ]
}

/// The binary, if this computer has one; never touches the network.
pub(crate) fn locate(models_root: &Path) -> Option<PathBuf> {
    candidates(
        models_root,
        std::env::var_os("CORTEX_LLAMA_SERVER").map(PathBuf::from),
        std::env::current_exe().ok(),
    )
    .into_iter()
    .find(|p| p.is_file())
}

/// The binary: the one found, else the pinned release downloaded, verified and unpacked now.
/// Called only on a user's action on a built-in chat model.
pub(crate) async fn obtain(models_root: &Path) -> Result<PathBuf, ChatError> {
    if let Some(found) = locate(models_root) {
        return Ok(found);
    }
    let (tag, asset) = pinned(std::env::consts::OS, std::env::consts::ARCH).ok_or_else(|| {
        ChatError::Invalid("llama.cpp has no build for this computer that Cortex knows.".into())
    })?;
    // Two first messages at once download it once.
    let _one = super::LOCAL_MODELS.runtime_fetch.lock().await;
    if let Some(found) = locate(models_root) {
        return Ok(found);
    }
    let dir = runtimes_dir(models_root);
    std::fs::create_dir_all(&dir).map_err(ChatError::internal)?;
    let archive = dir.join(&asset.name);
    // Allowed in Privado (it sends nothing of the person's); asked so the rule stays in one place.
    crate::chat::egress::check(crate::chat::egress::Purpose::ModelDownload, RELEASES)?;
    let client = crate::support::http::following(
        RELEASES,
        std::time::Duration::from_secs(600),
        crate::chat::egress::redirects(crate::chat::egress::Purpose::ModelDownload),
    )
    .map_err(ChatError::Invalid)?;
    log::info!("downloading llama.cpp {tag} ({})", asset.name);
    fetch_verified(
        &client,
        &release_url(&tag, &asset),
        &archive,
        Some(&asset.sha256),
        |_| {},
        || false,
    )
    .await?;
    let target = installed_dir(models_root, &tag);
    let staging = dir.join(format!("llama.cpp-{tag}.part"));
    let unpacked = {
        let (archive, staging, target) = (archive.clone(), staging.clone(), target.clone());
        tokio::task::spawn_blocking(move || install(&archive, &staging, &target))
            .await
            .map_err(ChatError::internal)?
    };
    let _ = std::fs::remove_file(&archive);
    let _ = std::fs::remove_dir_all(&staging);
    unpacked?;
    locate(models_root)
        .ok_or_else(|| ChatError::Invalid("The llama.cpp download has no llama-server.".into()))
}

/// Unpacks `archive` into `staging`, then moves the folder holding the binary to `target`, so a
/// half-unpacked runtime is never found.
fn install(archive: &Path, staging: &Path, target: &Path) -> Result<(), ChatError> {
    let _ = std::fs::remove_dir_all(staging);
    std::fs::create_dir_all(staging).map_err(ChatError::internal)?;
    unpack(archive, staging)?;
    let home = find_binary(staging, 3)
        .and_then(|b| b.parent().map(Path::to_path_buf))
        .ok_or_else(|| ChatError::Invalid("The llama.cpp download has no llama-server.".into()))?;
    let _ = std::fs::remove_dir_all(target);
    std::fs::rename(&home, target).map_err(ChatError::internal)
}

/// Unpacks a `.tar.gz` or `.zip`, refusing any entry that would land outside `into`.
pub(super) fn unpack(archive: &Path, into: &Path) -> Result<(), ChatError> {
    let outside =
        || ChatError::Invalid("The llama.cpp download has a file outside its folder.".into());
    let file = std::fs::File::open(archive).map_err(ChatError::internal)?;
    let name = archive.to_string_lossy();
    if name.ends_with(".zip") {
        let mut zip = zip::ZipArchive::new(file).map_err(ChatError::internal)?;
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i).map_err(ChatError::internal)?;
            let rel = entry.enclosed_name().ok_or_else(outside)?;
            let path = into.join(rel);
            if entry.is_dir() {
                std::fs::create_dir_all(&path).map_err(ChatError::internal)?;
                continue;
            }
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(ChatError::internal)?;
            }
            let mut out = std::fs::File::create(&path).map_err(ChatError::internal)?;
            std::io::copy(&mut entry, &mut out).map_err(ChatError::internal)?;
        }
        return Ok(());
    }
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(file));
    for entry in tar.entries().map_err(ChatError::internal)? {
        let mut entry = entry.map_err(ChatError::internal)?;
        let path = entry.path().map_err(ChatError::internal)?.into_owned();
        let escapes = path.components().any(|c| {
            !matches!(
                c,
                std::path::Component::Normal(_) | std::path::Component::CurDir
            )
        });
        if escapes {
            return Err(outside());
        }
        // `unpack_in` also refuses to write through a link that leads outside.
        if !entry.unpack_in(into).map_err(ChatError::internal)? {
            return Err(outside());
        }
    }
    Ok(())
}

/// The binary somewhere under `dir`, at most `depth` folders down.
fn find_binary(dir: &Path, depth: usize) -> Option<PathBuf> {
    let direct = dir.join(BINARY);
    if direct.is_file() {
        return Some(direct);
    }
    if depth == 0 {
        return None;
    }
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .find_map(|e| find_binary(&e.path(), depth - 1))
}

#[cfg(test)]
mod tests;
