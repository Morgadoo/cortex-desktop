//! HyperFrames on this computer: fetched once, from the npm registry and Google's store of
//! Chrome builds, and then only read. The fetch is the one moment an animation uses the network,
//! and it asks the egress gate; the render that follows has none.
//!
//! Every package is pinned with its checksum by `assets/animation/package-lock.json`, npm runs
//! none of their install scripts, and neither program gets anything of the app's environment.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use super::programs;
use crate::chat::egress;
use crate::chat::error::ChatError;

/// The HyperFrames release used; pinned so a render behaves the same from day to day.
pub const VERSION: &str = "0.9.66";
/// To change the release: set the version in both, then in the folder run
/// `npm install --package-lock-only --ignore-scripts` and take the `funding` entries out.
const PACKAGE: &str = include_str!("../../../../assets/animation/package.json");
const LOCK: &str = include_str!("../../../../assets/animation/package-lock.json");
/// Where the packages and the browser come from.
const SOURCES: [&str; 2] = [
    "https://registry.npmjs.org/",
    "https://storage.googleapis.com/chrome-for-testing-public/",
];
/// The longest the download may take, on a slow connection.
const FETCH_LIMIT: Duration = Duration::from_secs(20 * 60);
/// Told to HyperFrames in every run: it reports its use to its makers, looks for newer versions
/// and updates itself unless told not to.
pub(super) const QUIET: [(&str, &str); 4] = [
    ("HYPERFRAMES_NO_TELEMETRY", "1"),
    ("DO_NOT_TRACK", "1"),
    ("HYPERFRAMES_NO_UPDATE_CHECK", "1"),
    ("HYPERFRAMES_NO_AUTO_INSTALL", "1"),
];

/// HyperFrames as installed here.
pub(super) struct Installed {
    pub folder: PathBuf,
    pub script: PathBuf,
    pub browser: PathBuf,
}

/// The folder it is kept in, one for each release.
fn folder(config_dir: &Path) -> PathBuf {
    config_dir
        .join("cache")
        .join("renderers")
        .join(format!("hyperframes-{VERSION}"))
}

/// The installed copy, when it is whole.
pub(super) fn installed(config_dir: &Path) -> Option<Installed> {
    let folder = folder(config_dir).canonicalize().ok()?;
    let script = script_in(&folder);
    let browser = browser_in(&folder)?;
    script.is_file().then_some(Installed {
        folder,
        script,
        browser,
    })
}

fn script_in(folder: &Path) -> PathBuf {
    folder.join("node_modules/hyperframes/bin/hyperframes.mjs")
}

fn browser_in(folder: &Path) -> Option<PathBuf> {
    walkdir::WalkDir::new(folder.join("browser"))
        .max_depth(8)
        .into_iter()
        .filter_map(Result::ok)
        .find(|e| {
            e.file_type().is_file()
                && matches!(
                    e.file_name().to_str(),
                    Some("chrome-headless-shell" | "chrome-headless-shell.exe")
                )
        })
        .map(walkdir::DirEntry::into_path)
}

/// Whether the download may happen: refused with Privado on. A settings file that cannot be read
/// counts as Privado on.
pub(super) fn may_fetch(config_dir: &Path) -> Result<(), ChatError> {
    let pass = egress::Pass::new(config_dir, egress::Purpose::ProgramDownload);
    SOURCES.iter().try_for_each(|source| pass.check(source))
}

/// The installed copy, downloaded first when there is none.
pub(super) async fn ensure(config_dir: &Path, node: &Path) -> Result<Installed, ChatError> {
    if let Some(ready) = installed(config_dir) {
        return Ok(ready);
    }
    may_fetch(config_dir)?;
    let npm = programs::locate(config_dir, "npm").ok_or_else(|| {
        ChatError::Invalid("HyperFrames needs npm, which comes with Node.js: install it from nodejs.org, then ask again.".into())
    })?;
    let target = folder(config_dir);
    let parent = target.parent().unwrap_or(config_dir);
    std::fs::create_dir_all(parent).map_err(ChatError::internal)?;
    // Made aside and moved into place whole, so a download that stops leaves nothing half made.
    let staging = tempfile::Builder::new()
        .prefix(".fetch-")
        .tempdir_in(parent)
        .map_err(ChatError::internal)?;
    let made = staging.path().join("made");
    let home = staging.path().join("home");
    for dir in [&made, &home] {
        std::fs::create_dir(dir).map_err(ChatError::internal)?;
    }
    std::fs::write(made.join("package.json"), PACKAGE).map_err(ChatError::internal)?;
    std::fs::write(made.join("package-lock.json"), LOCK).map_err(ChatError::internal)?;
    let mut install = fetcher(&npm, &made, &home);
    install.args([
        "ci",
        "--ignore-scripts",
        "--no-audit",
        "--no-fund",
        "--no-update-notifier",
        "--registry",
        SOURCES[0],
    ]);
    finish(install, "the renderer").await?;
    // Asked again: the first download can take minutes.
    may_fetch(config_dir)?;
    let mut browser = fetcher(node, &made, &home);
    browser
        .arg(script_in(&made))
        .args(["browser", "ensure"])
        .env("HYPERFRAMES_CACHE_DIR", made.join("browser"));
    finish(browser, "the browser it draws with").await?;
    if let Err(e) = std::fs::rename(&made, &target) {
        // Another call finished the same download first: its copy is as good.
        if installed(config_dir).is_none() {
            return Err(ChatError::internal(e));
        }
    }
    installed(config_dir).ok_or_else(|| {
        ChatError::Invalid("The animation renderer was downloaded but is not whole.".into())
    })
}

/// A program of the download: it gets the `PATH`, the proxy settings and a home folder of its own,
/// and nothing else of the app's environment (keys, npm's tokens).
fn fetcher(program: &Path, folder: &Path, home: &Path) -> tokio::process::Command {
    let mut c = tokio::process::Command::new(program);
    c.current_dir(folder).env_clear();
    for key in [
        "PATH",
        "HTTP_PROXY",
        "HTTPS_PROXY",
        "NO_PROXY",
        "ALL_PROXY",
        "http_proxy",
        "https_proxy",
        "no_proxy",
        "all_proxy",
        "SSL_CERT_FILE",
        "SSL_CERT_DIR",
        "NODE_EXTRA_CA_CERTS",
        #[cfg(windows)]
        "SYSTEMROOT",
        #[cfg(windows)]
        "WINDIR",
        #[cfg(windows)]
        "COMSPEC",
        #[cfg(windows)]
        "PATHEXT",
    ] {
        if let Some(value) = std::env::var_os(key) {
            c.env(key, value);
        }
    }
    c.env("HOME", home)
        .env("USERPROFILE", home)
        .env("TMPDIR", home)
        .env("TEMP", home)
        .env("LANG", "C.UTF-8")
        .envs(QUIET)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    c
}

async fn finish(mut command: tokio::process::Command, what: &str) -> Result<(), ChatError> {
    let failed = |why: String| {
        ChatError::Invalid(format!("Could not download {what} for animations: {why}"))
    };
    let out = tokio::time::timeout(FETCH_LIMIT, command.output())
        .await
        .map_err(|_| failed("it took longer than 20 minutes.".into()))?
        .map_err(|e| failed(e.to_string()))?;
    if out.status.success() {
        return Ok(());
    }
    let log = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    Err(failed(super::last_lines(&log, 8)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The version in the code is the one the lock pins, and every package has its checksum and
    /// comes from the registry the inventory lists.
    #[test]
    fn the_lock_pins_every_package_of_this_release() {
        let package: serde_json::Value = serde_json::from_str(PACKAGE).unwrap();
        assert_eq!(package["dependencies"]["hyperframes"], VERSION);
        let lock: serde_json::Value = serde_json::from_str(LOCK).unwrap();
        let packages = lock["packages"].as_object().unwrap();
        assert_eq!(packages["node_modules/hyperframes"]["version"], VERSION);
        for (name, package) in packages.iter().filter(|(name, _)| !name.is_empty()) {
            assert!(
                package["integrity"]
                    .as_str()
                    .is_some_and(|i| i.starts_with("sha512-")),
                "{name} has no checksum"
            );
            assert!(
                package["resolved"]
                    .as_str()
                    .is_some_and(|r| r.starts_with(SOURCES[0])),
                "{name} comes from elsewhere"
            );
        }
    }
}
