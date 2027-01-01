//! The agent machine's image (roadmap R6.2, report 07 §5.1, decision C7): the recipe in
//! `assets/desktop/` (Xvnc, openbox, Chromium, xdotool), its tag, and building it.
//!
//! The tag is a hash of every file that goes into the build, so a changed recipe makes a new
//! image instead of reusing a stale one, and an unchanged one is never built twice. Building is
//! a download of about a gigabyte: it runs only when asked (R6.3 asks when the person gives an
//! agent a machine), never at app start, and reports each step as it starts. The engine is the
//! workbench's Podman command (R6.1's detection), behind [`Runner`] so the paths are tested
//! without one.

use std::collections::VecDeque;
use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};

use serde::Serialize;
use sha2::{Digest, Sha256};
use tokio::io::AsyncBufReadExt;

use crate::chat::error::ChatError;
use crate::chat::store::chat_dir;

/// The files of the build context, in the order they are hashed: the recipe and what it copies.
const FILES: [(&str, &str); 6] = [
    (
        "Containerfile",
        include_str!("../../../../assets/desktop/Containerfile"),
    ),
    (
        "start-desktop.sh",
        include_str!("../../../../assets/desktop/start-desktop.sh"),
    ),
    (
        "browser.sh",
        include_str!("../../../../assets/desktop/browser.sh"),
    ),
    (
        "net-relay.py",
        include_str!("../../../../assets/desktop/net-relay.py"),
    ),
    (
        "chromium-policy.json",
        include_str!("../../../../assets/desktop/chromium-policy.json"),
    ),
    (
        "openbox-menu.xml",
        include_str!("../../../../assets/desktop/openbox-menu.xml"),
    ),
];

const REPOSITORY: &str = "localhost/cortex-desktop";

/// How many of the build's last lines a failure shows.
const FAILURE_LINES: usize = 12;

/// The tag of an image built from `files`: each file's name and text, each preceded by its
/// length, so renaming a file or moving text between two also changes it.
pub(crate) fn tag_for(files: &[(&str, &str)]) -> String {
    let mut hash = Sha256::new();
    for (name, text) in files {
        for part in [name.as_bytes(), text.as_bytes()] {
            hash.update((part.len() as u64).to_le_bytes());
            hash.update(part);
        }
    }
    let hex: String = hash
        .finalize()
        .iter()
        .take(6)
        .map(|b| format!("{b:02x}"))
        .collect();
    format!("{REPOSITORY}:{hex}")
}

/// The image this version of the app runs its machines from.
pub(crate) fn image_tag() -> String {
    tag_for(&FILES)
}

/// Where the machine image stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "state")]
#[cfg_attr(
    feature = "typescript",
    derive(ts_rs::TS),
    ts(export, rename = "MachineImageStatus")
)]
pub enum ImageStatus {
    /// Podman cannot be reached (not installed, or not Linux).
    Unavailable,
    /// Podman works; the image with this version's tag is not built.
    Missing,
    Building,
    Ready,
    /// The build failed; `error` is its last lines.
    Failed {
        error: String,
    },
}

/// What a build reports while it runs, as the event `chat://machine-image`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
#[cfg_attr(
    feature = "typescript",
    derive(ts_rs::TS),
    ts(export, rename = "MachineImageEvent")
)]
pub enum ImageEvent {
    /// A step of the recipe started: `step` of `total`, and its instruction, shortened.
    Step {
        step: u32,
        total: u32,
        instruction: String,
    },
    /// The request ended, built or not.
    Finished { status: ImageStatus },
}

/// The image's state while the app runs (`state.part::<MachineImage>()`): whether a build is
/// running, so a second request does not start another.
#[derive(Default)]
pub struct MachineImage {
    building: AtomicBool,
}

/// A command that runs on, with its input and output held by the caller (the live screen's
/// relay, R6.5). End it with [`Piped::end`]; dropping it kills the process.
pub(crate) struct Piped {
    pub input: Box<dyn tokio::io::AsyncWrite + Send + Unpin>,
    pub output: Box<dyn tokio::io::AsyncRead + Send + Unpin>,
    pub child: Option<tokio::process::Child>,
}

impl Piped {
    /// Closes the command's input and gives it two seconds to end before it is killed. A
    /// `podman exec` killed at once leaves its command running in the container (measured on
    /// the R6.2 image); one whose input ends passes the end on, and the command stops.
    pub(crate) async fn end(self) {
        let Piped {
            input,
            output,
            child,
        } = self;
        drop(input);
        drop(output);
        if let Some(mut child) = child {
            let _ = tokio::time::timeout(std::time::Duration::from_secs(2), child.wait()).await;
        }
    }
}

/// Runs the container engine's commands (the arguments after `podman`).
#[async_trait::async_trait]
pub(crate) trait Runner: Send + Sync {
    /// Whether the engine can be reached at all.
    fn reachable(&self) -> bool;
    /// Runs a command with its output discarded; whether it succeeded.
    async fn succeeds(&self, args: &[OsString]) -> bool;
    /// Runs a command; what it printed when it succeeded, `Err` with its errors otherwise.
    async fn output(&self, args: &[OsString]) -> Result<String, ChatError>;
    /// [`output`](Self::output) as the bytes printed, untouched: a screenshot (R6.4).
    async fn bytes(&self, args: &[OsString]) -> Result<Vec<u8>, ChatError> {
        self.output(args).await.map(String::into_bytes)
    }
    /// Runs a command, giving each line it prints (output and errors) to `line`; whether it
    /// succeeded.
    async fn stream(
        &self,
        args: &[OsString],
        line: &mut (dyn for<'l> FnMut(&'l str) + Send),
    ) -> bool;
    /// Starts a command and hands back its input and output, its errors discarded.
    async fn pipe(&self, args: &[OsString]) -> Result<Piped, ChatError> {
        let _ = args;
        Err(ChatError::Invalid(
            "This engine cannot relay a stream.".into(),
        ))
    }
}

/// Podman, found as the workbench finds it.
pub(crate) struct Podman;

#[async_trait::async_trait]
impl Runner for Podman {
    fn reachable(&self) -> bool {
        crate::chat::workbench::podman().is_some()
    }

    async fn succeeds(&self, args: &[OsString]) -> bool {
        let Some(mut c) = crate::chat::workbench::podman() else {
            return false;
        };
        c.args(args).stdout(Stdio::null()).stderr(Stdio::null());
        c.status().await.is_ok_and(|s| s.success())
    }

    async fn output(&self, args: &[OsString]) -> Result<String, ChatError> {
        self.bytes(args)
            .await
            .map(|out| String::from_utf8_lossy(&out).into_owned())
    }

    async fn bytes(&self, args: &[OsString]) -> Result<Vec<u8>, ChatError> {
        let Some(mut c) = crate::chat::workbench::podman() else {
            return Err(ChatError::Invalid("Podman cannot be reached.".into()));
        };
        let out = c
            .args(args)
            .kill_on_drop(true)
            .output()
            .await
            .map_err(|e| ChatError::Internal(format!("Podman did not start: {e}")))?;
        if out.status.success() {
            Ok(out.stdout)
        } else {
            Err(ChatError::Internal(
                String::from_utf8_lossy(&out.stderr).trim().to_string(),
            ))
        }
    }

    async fn stream(
        &self,
        args: &[OsString],
        line: &mut (dyn for<'l> FnMut(&'l str) + Send),
    ) -> bool {
        let Some(mut c) = crate::chat::workbench::podman() else {
            return false;
        };
        c.args(args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        let mut child = match c.spawn() {
            Ok(child) => child,
            Err(e) => {
                line(&format!("Podman did not start: {e}"));
                return false;
            }
        };
        // Output and errors interleave as Podman prints them: both feed one channel.
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
        fn forward(
            pipe: Option<impl tokio::io::AsyncRead + Unpin + Send + 'static>,
            tx: tokio::sync::mpsc::UnboundedSender<String>,
        ) {
            let Some(pipe) = pipe else { return };
            tokio::spawn(async move {
                let mut lines = tokio::io::BufReader::new(pipe).split(b'\n');
                while let Ok(Some(bytes)) = lines.next_segment().await {
                    let text = String::from_utf8_lossy(&bytes);
                    if tx.send(text.trim_end_matches('\r').to_string()).is_err() {
                        break;
                    }
                }
            });
        }
        forward(child.stdout.take(), tx.clone());
        forward(child.stderr.take(), tx);
        while let Some(text) = rx.recv().await {
            line(&text);
        }
        child.wait().await.is_ok_and(|s| s.success())
    }

    async fn pipe(&self, args: &[OsString]) -> Result<Piped, ChatError> {
        let Some(mut c) = crate::chat::workbench::podman() else {
            return Err(ChatError::Invalid("Podman cannot be reached.".into()));
        };
        c.args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        let mut child = c
            .spawn()
            .map_err(|e| ChatError::Internal(format!("Podman did not start: {e}")))?;
        let (Some(input), Some(output)) = (child.stdin.take(), child.stdout.take()) else {
            return Err(ChatError::Internal(
                "Podman's pipes were not opened.".into(),
            ));
        };
        Ok(Piped {
            input: Box::new(input),
            output: Box::new(output),
            child: Some(child),
        })
    }
}

/// Where the build context and its log are written.
pub(super) fn context_dir(config_dir: &Path) -> PathBuf {
    chat_dir(config_dir).join("machines").join("image")
}

/// The machines' relay folders (R6.12), one per agent, each mounted into its machine. It was
/// `net` while a machine did not say which installation made it: one of those has no folder that
/// the app opens a proxy on.
pub(super) fn net_root(config_dir: &Path) -> PathBuf {
    chat_dir(config_dir).join("machines").join("relay")
}

fn exists_args(tag: &str) -> Vec<OsString> {
    ["image", "exists", tag].map(OsString::from).to_vec()
}

/// The build context has a fixed location in this installation's data folder. Keep its
/// path out of the image metadata, including when it contains non-UTF-8 bytes.
fn install_label(dir: &Path) -> String {
    format!("cortex.install={}", install_id(dir))
}

/// Which installation of the app this is, by where `dir`, its build context, lies.
pub(super) fn install_id(dir: &Path) -> String {
    format!("{:x}", Sha256::digest(dir.as_os_str().as_encoded_bytes()))
}

/// The arguments after `podman` that build `tag` from the context in `dir`. The base image is
/// pulled only when it is not here yet.
pub(crate) fn build_args(tag: &str, dir: &Path) -> Vec<OsString> {
    let mut args: Vec<OsString> = ["build", "--pull=missing", "--tag", tag, "--label"]
        .map(OsString::from)
        .to_vec();
    args.push(install_label(dir).into());
    args.push("--file".into());
    args.push(dir.join("Containerfile").into());
    args.push(dir.into());
    args
}

/// Reads Podman's `STEP 2/9: RUN dnf …` line: the step, the total and the instruction, cut to
/// one short line.
fn parse_step(line: &str) -> Option<(u32, u32, String)> {
    let (count, instruction) = line.strip_prefix("STEP ")?.split_once(": ")?;
    let (step, total) = count.split_once('/')?;
    let instruction = instruction.split_whitespace().collect::<Vec<_>>().join(" ");
    let short: String = instruction.chars().take(80).collect();
    let short = if short.len() < instruction.len() {
        format!("{short}…")
    } else {
        short
    };
    Some((step.parse().ok()?, total.parse().ok()?, short))
}

async fn check(runner: &dyn Runner, tag: &str) -> ImageStatus {
    if !runner.reachable() {
        ImageStatus::Unavailable
    } else if runner.succeeds(&exists_args(tag)).await {
        ImageStatus::Ready
    } else {
        ImageStatus::Missing
    }
}

/// Writes the build context, the recipe and what it copies, into `dir`; gives the log file.
fn write_context(dir: &Path) -> std::io::Result<std::fs::File> {
    std::fs::create_dir_all(dir)?;
    for (name, text) in FILES {
        std::fs::write(dir.join(name), text)?;
    }
    std::fs::File::create(dir.join("build.log"))
}

/// Builds `tag` from the context in `dir`, each line into `build.log`.
async fn run_build(
    runner: &dyn Runner,
    dir: &Path,
    tag: &str,
    on_event: &mut (dyn FnMut(ImageEvent) + Send),
) -> ImageStatus {
    if let Err(blocked) = crate::chat::egress::check_image() {
        return ImageStatus::Failed {
            error: blocked.message(),
        };
    }
    let mut log = match write_context(dir) {
        Ok(log) => log,
        Err(e) => {
            return ImageStatus::Failed {
                error: format!("Could not write {}: {e}", dir.display()),
            }
        }
    };
    let mut last: VecDeque<String> = VecDeque::with_capacity(FAILURE_LINES);
    let ok = runner
        .stream(&build_args(tag, dir), &mut |line| {
            let _ = writeln!(log, "{line}");
            if let Some((step, total, instruction)) = parse_step(line) {
                on_event(ImageEvent::Step {
                    step,
                    total,
                    instruction,
                });
            }
            if last.len() == FAILURE_LINES {
                last.pop_front();
            }
            last.push_back(line.to_string());
        })
        .await;
    if ok {
        ImageStatus::Ready
    } else {
        ImageStatus::Failed {
            error: Vec::from(last).join("\n"),
        }
    }
}

/// Removes only this installation's old tags, leaving unlabelled and other installs' images:
/// about 1.4 GB each. Without `--force`, so one a stopped machine still uses stays until that
/// machine is recreated on the current tag (see `lifecycle`).
async fn remove_old_tags(runner: &dyn Runner, dir: &Path, tag: &str) {
    let list: Vec<OsString> = [
        "image",
        "ls",
        "--filter",
        &format!("reference={REPOSITORY}"),
        "--filter",
        &format!("label={}", install_label(dir)),
        "--format",
        "{{.Repository}}:{{.Tag}}",
    ]
    .map(OsString::from)
    .to_vec();
    let Ok(text) = runner.output(&list).await else {
        return;
    };
    for old in old_tags(&text, tag) {
        runner.succeeds(&["rmi".into(), OsString::from(old)]).await;
    }
}

/// The tags of this image in `podman image ls` output, other than `tag`.
fn old_tags<'a>(listed: &'a str, tag: &str) -> Vec<&'a str> {
    let prefix = format!("{REPOSITORY}:");
    listed
        .lines()
        .map(str::trim)
        .filter(|t| t.starts_with(&prefix) && *t != tag && !t.ends_with(":<none>"))
        .collect()
}

/// Builds `tag` in `dir` unless the engine already has it; every request ends with a
/// `Finished` event.
async fn ensure(
    runner: &dyn Runner,
    dir: &Path,
    tag: &str,
    on_event: &mut (dyn FnMut(ImageEvent) + Send),
) -> ImageStatus {
    let status = match check(runner, tag).await {
        ImageStatus::Missing => {
            let built = run_build(runner, dir, tag, on_event).await;
            if built == ImageStatus::Ready {
                remove_old_tags(runner, dir, tag).await;
            }
            built
        }
        other => other,
    };
    on_event(ImageEvent::Finished {
        status: status.clone(),
    });
    status
}

/// Lowers the "building" flag when the build ends, however it ends.
struct Release<'a>(&'a AtomicBool);

impl Drop for Release<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

pub(super) async fn build_with(
    image: &MachineImage,
    runner: &dyn Runner,
    dir: &Path,
    on_event: &mut (dyn FnMut(ImageEvent) + Send),
) -> ImageStatus {
    if image
        .building
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return ImageStatus::Building;
    }
    let _release = Release(&image.building);
    ensure(runner, dir, &image_tag(), on_event).await
}

/// The image's state now: asks Podman whether the image exists, so call it only on request.
pub(crate) async fn status(image: &MachineImage) -> ImageStatus {
    if image.building.load(Ordering::SeqCst) {
        return ImageStatus::Building;
    }
    check(&Podman, &image_tag()).await
}

/// Builds the image if it is missing, reporting each step to `on_event`. Only on request: it
/// downloads about a gigabyte the first time.
pub(crate) async fn build(
    image: &MachineImage,
    config_dir: &Path,
    on_event: &mut (dyn FnMut(ImageEvent) + Send),
) -> ImageStatus {
    build_with(image, &Podman, &context_dir(config_dir), on_event).await
}

#[cfg(test)]
mod tests;
