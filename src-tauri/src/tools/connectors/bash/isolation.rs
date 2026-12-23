//! The shell commands of a code task, and of a chat in a Code folder, isolated (roadmap R6.9,
//! decision C1, report 08 §5.5): a fresh rootless Podman container, else bubblewrap with the same
//! rules, else this computer, behind the approval prompt. The command lines are
//! `cortex_machines::task_shell`'s; this module picks the backend, writes the environment file,
//! and says once, in one sentence, when a folder's commands fall back. Design D2–D8 of the change
//! `task-bash-container`.

use std::collections::HashSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Mutex;

use cortex_machines::task_shell::{
    self, Checked, ChosenImage, Ended, ImageKind, KeptGit, PrefixRunner, Program, TaskShell,
};

use crate::chat::code::{ShellPrograms, TaskSettings};
use crate::support::child::without_open_files;
use crate::support::folder::Folder;
use crate::tools::allowed_folder::Refused;
use crate::tools::error::ToolError;

/// Where the connector finds the code tasks' settings and keeps the caches and environment
/// files of the bubblewrap and Podman runs.
#[derive(Debug, Clone)]
pub(crate) struct Places {
    pub(crate) config_dir: PathBuf,
    pub(crate) cache_dir: PathBuf,
}

impl Places {
    fn shell_dir(&self) -> PathBuf {
        shell_dir(&self.cache_dir)
    }
}

/// Where the task commands' caches and environment files live under the app's cache folder.
pub(super) fn shell_dir(cache_dir: &Path) -> PathBuf {
    cache_dir.join("task-shell")
}

/// Where the app notes the empty `.git` it made in a folder. Not in the caches: commands write
/// those.
pub(super) fn notes_dir(cache_dir: &Path) -> PathBuf {
    cache_dir.join("made-git")
}

/// Takes away the empty `.git` that a run of the app which did not end by itself left in a folder.
/// Blocks.
pub(crate) fn remove_left(cache_dir: &Path) {
    task_shell::remove_left(&notes_dir(cache_dir), &|container| {
        crate::chat::workbench::podman_prefix().is_some_and(|prefix| gone(prefix, container))
    });
}

/// Whether the container `name` is not there, removing it if it is. Blocks.
fn gone(prefix: &[OsString], name: &str) -> bool {
    use cortex_machines::task_shell::Runner;
    PrefixRunner(prefix)
        .podman(
            &["rm", "--force", "--ignore", "--time", "0", name],
            std::time::Duration::from_secs(30),
        )
        .is_ok_and(|ran| ran.ok)
}

/// Has `git` stay until the sandbox that `command`, a bubblewrap without its arguments yet, will
/// start has ended. `None` when nothing has to go then.
pub(super) fn keep_until_end(
    command: &mut tokio::process::Command,
    git: Option<KeptGit>,
) -> Option<Ended> {
    let git = git.filter(KeptGit::is_empty_one)?;
    #[cfg(target_os = "linux")]
    if let Ok((info, said)) = std::io::pipe() {
        use std::os::fd::AsRawFd;
        command.args(["--info-fd", &said.as_raw_fd().to_string()]);
        crate::support::child::with_open_file(command, said.into());
        return Some(git.until_sandbox_ends(info));
    }
    let _ = command;
    git.leave();
    None
}

/// The folder's `.git` while a container has it.
pub(crate) struct KeptByContainer {
    prefix: Vec<OsString>,
    name: String,
    git: Option<KeptGit>,
}

impl KeptByContainer {
    fn end(prefix: &[OsString], name: &str, git: KeptGit) {
        match gone(prefix, name) {
            true => drop(git),
            false => git.leave(),
        }
    }

    pub(crate) async fn finish(mut self) {
        if let Some(git) = self.git.take() {
            let (prefix, name) = (self.prefix.clone(), self.name.clone());
            let _ = tokio::task::spawn_blocking(move || Self::end(&prefix, &name, git)).await;
        }
    }
}

/// A turn the person stops drops the command: its container may go on.
impl Drop for KeptByContainer {
    fn drop(&mut self) {
        if let Some(git) = self.git.take() {
            let (prefix, name) = (self.prefix.clone(), self.name.clone());
            std::thread::spawn(move || Self::end(&prefix, &name, git));
        }
    }
}

/// What still has to happen to the folder's `.git` once the command has ended.
pub(crate) enum After {
    Sandbox(Ended),
    Container(KeptByContainer),
}

impl After {
    /// To be called when the command itself has ended; what it left running ends with it.
    pub(crate) async fn finish(self) {
        match self {
            After::Sandbox(ended) => {
                let wait = move || ended.wait(std::time::Duration::from_secs(2));
                let _ = tokio::task::spawn_blocking(wait).await;
            }
            After::Container(kept) => kept.finish().await,
        }
    }
}

/// How a command ran, reported in its result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Isolation {
    Container,
    Bubblewrap,
    None,
}

impl Isolation {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Isolation::Container => "container",
            Isolation::Bubblewrap => "bubblewrap",
            Isolation::None => "none",
        }
    }
}

/// The backends this computer has: Podman's command prefix (here, or the host's from a toolbox)
/// and a bubblewrap that runs.
#[derive(Debug, Clone, Default)]
pub(crate) struct Backends {
    pub(crate) podman: Option<Vec<OsString>>,
    pub(crate) bwrap: Option<PathBuf>,
}

impl Backends {
    /// What can isolate the commands of the folder `root`, for the app whose data is in
    /// `config_dir`: what this computer has, or nothing when the app's data is inside that folder,
    /// where every command could change it. Blocks the first time.
    pub(crate) fn for_folder(config_dir: &Path, root: &Path) -> Self {
        #[cfg(test)]
        if crate::chat::sandbox::unsandboxed_for_test()
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .iter()
            .any(|d| d == config_dir)
        {
            return Self::default();
        }
        let real = |path: &Path| path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        if real(config_dir).starts_with(real(root)) {
            return Self::default();
        }
        Self::detect()
    }

    /// The workbench's and `run_code`'s answers, kept for the life of the process. Blocks the
    /// first time (it asks Podman for its version).
    pub(crate) fn detect() -> Self {
        Self {
            podman: crate::chat::workbench::podman_prefix().map(<[OsString]>::to_vec),
            bwrap: crate::chat::sandbox::bubblewrap()
                .filter(|_| task_shell::bwrap_possible(&task_shell::host_entry))
                .cloned(),
        }
    }

    /// Whether a code task's commands can run isolated here at all.
    pub(crate) fn any(&self) -> bool {
        self.podman.is_some() || self.bwrap.is_some()
    }
}

/// One-time sentences, per worktree, remembered by the connector (not process-wide).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Notice {
    NoGit,
    Pulled,
    NoBuildTools,
    Fallback,
    NetworkOff,
    NotIsolated,
    ComputerPrograms,
    CargoTarget,
    GitOutside,
}

/// The app's own Git over the folder is isolated by bubblewrap only (`chat::code`'s `folder_git`).
const GIT_OUTSIDE: &str = "The commands of this folder run in a container, but the app's own Git \
     (restore points, changes, commits) runs directly on this computer, because bubblewrap does \
     not work here.";

#[derive(Debug, Default)]
pub(crate) struct Told(Mutex<HashSet<(PathBuf, Notice)>>);

impl Told {
    /// `text` the first time `notice` comes up for `worktree`.
    fn once(&self, worktree: &Path, notice: Notice, text: String, out: &mut Vec<String>) {
        let mut told = self.0.lock().unwrap_or_else(|p| p.into_inner());
        if told.insert((worktree.to_path_buf(), notice)) {
            out.push(text);
        }
    }
}

/// A container to remove, with its environment file, once the command ends or times out.
pub(crate) struct Container {
    prefix: Vec<OsString>,
    name: String,
    env_file: PathBuf,
}

impl Container {
    /// Removes the container if it is still there (a timeout) and the environment file.
    pub(crate) async fn finish(&self, stop: bool) {
        let _ = std::fs::remove_file(&self.env_file);
        if stop {
            let mut c = tokio::process::Command::new(&self.prefix[0]);
            without_open_files(&mut c);
            c.args(&self.prefix[1..])
                .args(["rm", "--force", "--ignore", "--time", "0", &self.name])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            let _ = c.status().await;
        }
    }
}

/// A command ready to run.
pub(crate) struct Prepared {
    pub(crate) linked: Option<task_shell::Linked>,
    /// None: run on the host, as before.
    pub(crate) command: Option<tokio::process::Command>,
    pub(crate) isolation: Isolation,
    pub(crate) notices: Vec<String>,
    pub(crate) container: Option<Container>,
    /// The container's image, for the hint when a command is not found.
    pub(crate) image: Option<ChosenImage>,
    pub(crate) after: Option<After>,
}

/// Where to build or name an image with more tools: one place for the notice and the hint.
const MORE_TOOLS: &str =
    "build the agent workbench (Settings → Agents → Agent workbench), or name \
                          an image under Settings → Tools → Container image for code task commands";

/// What is said once about the image chosen: that it was downloaded, and that the plain image
/// has no build tools (so `npm test` or `cargo test` would not be found).
fn image_notices(chosen: &ChosenImage) -> Vec<(Notice, String)> {
    let mut out = Vec::new();
    if chosen.pulled {
        out.push((
            Notice::Pulled,
            format!(
                "Downloaded the container image {} for the commands of this folder.",
                chosen.image
            ),
        ));
    }
    if chosen.kind == ImageKind::Plain {
        out.push((
            Notice::NoBuildTools,
            format!(
                "The commands of this folder run in a plain Fedora image without build tools (no \
                 Node.js, Python libraries or compilers): to have them, {MORE_TOOLS}."
            ),
        ));
    }
    out
}

/// The hint added to a result whose command was not found (exit code 127) in an isolated run,
/// so the model reports the missing tool instead of trying it again and again.
pub(crate) fn not_found_hint(isolation: Isolation, image: Option<&ChosenImage>) -> Option<String> {
    match isolation {
        Isolation::Container => {
            let (name, fix) = match image {
                // The workbench is already there: only another image can add the tool.
                Some(i) if i.kind == ImageKind::Workbench => (
                    i.image.as_str(),
                    "name an image that has it under Settings → Tools → Container image for code \
                     task commands"
                        .to_string(),
                ),
                Some(i) => (i.image.as_str(), MORE_TOOLS.to_string()),
                None => ("in use", MORE_TOOLS.to_string()),
            };
            Some(format!(
                "Exit code 127: the command was not found in the container image {name}, which \
                 does not have that tool. Do not retry it: tell the user, who can {fix}."
            ))
        }
        Isolation::Bubblewrap => Some(
            "Exit code 127: the command was not found among this computer's system programs, the \
             only ones an isolated command can see (tools installed in the home folder are \
             hidden). Do not retry it: tell the user which tool is missing."
                .into(),
        ),
        Isolation::None => None,
    }
}

/// What a command prints when it needs something isolation leaves out: the network, Git's own
/// files, or a repository that starts above the folder.
const LEFT_OUT: &[&str] = &[
    "Read-only file system",
    "not a git repository",
    "Could not resolve",
    "Name or service not known",
    "name resolution",
    "etwork is unreachable",
    "getaddrinfo",
    "EAI_AGAIN",
    "ENOTFOUND",
];

/// The hint added to `report`, the result of an isolated command: in a chat's Code folder
/// (`folder`), how to run it on this computer when it needed that; else [`not_found_hint`].
pub(super) fn hint(
    isolation: Isolation,
    image: Option<&ChosenImage>,
    folder: bool,
    report: &serde_json::Value,
) -> Option<String> {
    let missing = report["exit_code"] == 127;
    let said = |text: &str| {
        ["stdout", "stderr"].iter().any(|stream| {
            report[*stream]
                .as_str()
                .is_some_and(|out| out.contains(text))
        })
    };
    if !folder || isolation == Isolation::None {
        return missing.then(|| not_found_hint(isolation, image)).flatten();
    }
    (missing || LEFT_OUT.iter().any(|text| said(text))).then(|| {
        format!(
            "This command ran isolated: only this folder can change, Git can be read but not \
             changed, and there is no home folder and no network. If it needs one of those, run \
             it again with `{}` set to true; the user is asked first.",
            super::ON_COMPUTER
        )
    })
}

/// Why isolated commands cannot run in a folder, and, in a person's own, how to run them.
pub(super) fn refused(why: String, made_here: bool) -> ToolError {
    ToolError::AccessDenied(match made_here {
        true => why,
        false => format!(
            "{why} To run a command here, set `{}` to true; the user is asked first.",
            super::ON_COMPUTER
        ),
    })
}

/// Said of a folder whose commands build with Cargo, or may do so through `make`: their caches are
/// kept apart, so the built program is not where the project's own files say.
const CARGO_TARGET: &str = "Isolated commands of this folder that build with Cargo build into the \
     folder named by `$CARGO_TARGET_DIR`, not into `target`: run what they built from there, in \
     an isolated command.";

/// [`CARGO_TARGET`], when `line` names a program that builds with Cargo or may do so.
pub(crate) fn cargo_note(line: &str) -> Option<&'static str> {
    let in_a_word = |c: char| c.is_alphanumeric() || "_-./+".contains(c);
    line.split(|c: char| !in_a_word(c))
        .filter_map(|word| word.rsplit('/').next())
        .any(|program| matches!(program, "cargo" | "make" | "gmake"))
        .then_some(CARGO_TARGET)
}

fn cargo_note_of(program: &Program<'_>) -> Option<&'static str> {
    match program {
        Program::Shell(line) => cargo_note(line),
        Program::Argv(name, args) => {
            cargo_note(name).or_else(|| args.iter().find_map(|arg| cargo_note(arg)))
        }
    }
}

/// What one command needs to know.
#[derive(Clone, Copy)]
pub(crate) struct Request<'a> {
    /// The folder the command works in, held since it was checked.
    pub(crate) folder: &'a Folder,
    /// A code task's worktree, which the app made; else the person's own folder.
    pub(crate) made_here: bool,
    pub(crate) workdir: &'a Path,
    pub(crate) program: Program<'a>,
    /// The session's rule (on only for an agent with `code_network`) or the user's setting.
    pub(crate) network: bool,
    pub(crate) timeout_secs: u64,
}

/// What a command in `folder` finds mounted, for it to be compared with what is held here.
pub(super) fn mounted(
    folder: &Folder,
    git: Option<&KeptGit>,
) -> Result<Vec<task_shell::Place>, ToolError> {
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::MetadataExt;
        let place = |relative: &Path| {
            let meta = folder.hold(relative).and_then(|held| held.metadata());
            let meta = meta.map_err(|_| {
                let (path, why) = (folder.path().display(), Refused::Replaced);
                ToolError::AccessDenied(format!("{path}: {why}"))
            })?;
            Ok(task_shell::Place {
                path: folder.path_of(relative),
                device: meta.dev(),
                inode: meta.ino(),
            })
        };
        let git = git.map(|_| Path::new(".git"));
        std::iter::once(Path::new(""))
            .chain(git)
            .map(place)
            .collect()
    }
    // Containers run in a virtual machine there, where the numbers are others.
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (folder, git);
        Ok(Vec::new())
    }
}

/// Whether an isolated command did not start because something else was mounted.
pub(super) fn found_another(code: Option<i32>, stderr: &[u8]) -> bool {
    code == Some(126) && String::from_utf8_lossy(stderr).trim() == Refused::Replaced.to_string()
}

/// Builds the command for `request` on the best backend there is.
pub(crate) async fn prepare(
    places: &Places,
    backends: &Backends,
    told: &Told,
    request: &Request<'_>,
) -> Result<Prepared, ToolError> {
    let settings = crate::chat::code::load_settings(&places.config_dir);
    let network = request.network;
    let tree = request.folder.path();
    let mut spec = TaskShell {
        worktree: tree,
        made_here: request.made_here,
        workdir: request.workdir,
        network,
        program: request.program,
        timeout_secs: request.timeout_secs,
        checked: Checked::default(),
    };
    let git = match backends.any() {
        true => spec.check(&notes_dir(&places.cache_dir)),
        false => spec.check_paths().map(|()| None),
    }
    .map_err(|why| refused(why, request.made_here))?;
    let mounted = mounted(request.folder, git.as_ref())?;
    let otherwise = Refused::Replaced.to_string();
    spec.checked = Checked {
        places: &mounted,
        otherwise: &otherwise,
    };
    let mut notices = Vec::new();
    if let Some(note) = cargo_note_of(&request.program).filter(|_| backends.any()) {
        told.once(tree, Notice::CargoTarget, note.into(), &mut notices);
    }
    // Secrets the user granted to the chat's agent, as for every command; nothing else of the
    // app's environment.
    let mut vars = task_shell::environment(tree);
    vars.extend(crate::chat::vault::current());

    let mut fallback = None;
    if let (Some(bwrap), Some(prefix)) = (&backends.bwrap, &backends.podman) {
        if computer_programs_first(prefix, &settings, network).await {
            told.once(
                tree,
                Notice::ComputerPrograms,
                format!(
                    "The commands of this folder run with this computer's programs under \
                     bubblewrap (only this folder writable, no home folder, no network), because \
                     the container image has no build tools; to run them in a container, \
                     {MORE_TOOLS}."
                ),
                &mut notices,
            );
            return bubblewrap(places, bwrap, &spec, git, vars, notices, told);
        }
    }
    if let Some(prefix) = &backends.podman {
        let mount = git.as_ref().map(KeptGit::path);
        match podman(places, prefix, &settings, &spec, mount, &vars).await {
            Ok((command, container, chosen)) => {
                let kept = git.filter(KeptGit::is_empty_one).map(|git| {
                    git.in_container(&container.name);
                    After::Container(KeptByContainer {
                        prefix: prefix.clone(),
                        name: container.name.clone(),
                        git: Some(git),
                    })
                });
                for (notice, text) in image_notices(&chosen) {
                    told.once(tree, notice, text, &mut notices);
                }
                if backends.bwrap.is_none() {
                    told.once(tree, Notice::GitOutside, GIT_OUTSIDE.into(), &mut notices);
                }
                return Ok(Prepared {
                    linked: None,
                    command: Some(command),
                    isolation: Isolation::Container,
                    notices,
                    container: Some(container),
                    image: Some(chosen),
                    after: kept,
                });
            }
            Err(reason) => fallback = Some(reason),
        }
    }
    if let Some(bwrap) = &backends.bwrap {
        let reason = fallback.unwrap_or_else(|| "Podman is not available".into());
        told.once(
            tree,
            Notice::Fallback,
            format!(
                "{}, so the commands of this folder run under bubblewrap instead of a container.",
                reason.trim_end_matches('.')
            ),
            &mut notices,
        );
        if network {
            told.once(
                tree,
                Notice::NetworkOff,
                "The network is off for commands under bubblewrap.".into(),
                &mut notices,
            );
        }
        return bubblewrap(places, bwrap, &spec, git, vars, notices, told);
    }
    let mut text = String::from(
        "The commands of this folder are not isolated: neither Podman nor bubblewrap can do it \
         here, so they run directly on this computer.",
    );
    if let Some(reason) = fallback {
        text = format!("{} ({reason})", text.trim_end_matches('.')) + ".";
    }
    told.once(tree, Notice::NotIsolated, text, &mut notices);
    Ok(Prepared {
        linked: None,
        command: None,
        isolation: Isolation::None,
        notices,
        container: None,
        image: None,
        after: None,
    })
}

/// Whether an offline command should skip the plain container for this computer's programs
/// under bubblewrap (design D2 of `code-run-in-worktree`): the user left the choice to the app,
/// named no image, and the agent workbench is not built, so the only image would be the plain
/// Fedora, where `python3 -m pytest` or `npm test` is not found. With the network on, the
/// container stays: bubblewrap has no network.
async fn computer_programs_first(
    prefix: &[OsString],
    settings: &TaskSettings,
    network: bool,
) -> bool {
    if network
        || settings.shell_programs != ShellPrograms::Computer
        || settings.configured_image().is_some()
    {
        return false;
    }
    let prefix = prefix.to_vec();
    let workbench = crate::chat::workbench::image_tag();
    tokio::task::spawn_blocking(move || {
        task_shell::workbench_built(&PrefixRunner(&prefix), &workbench)
    })
    .await
    .ok()
    .and_then(Result::ok)
    // Podman could not answer: the container path below says why and falls back.
    .is_some_and(|built| !built)
}

fn task_git(
    tree: &Path,
    cache: &Path,
    record: Option<(PathBuf, String, String)>,
    told: &Told,
    notices: &mut Vec<String>,
) -> Option<task_shell::Linked> {
    let (repo, branch, base) = record?;
    match task_shell::Linked::prepare(&repo, tree, &branch, &base, cache) {
        Ok(view) => Some(view),
        Err(_) => {
            told.once(
                tree,
                Notice::NoGit,
                "Task Git is unavailable. The command runs without access to the repository history.".into(),
                notices,
            );
            None
        }
    }
}

/// The bubblewrap command (design D4 of `task-bash-container`): the system read-only, the
/// worktree and the cache writable, nothing else, the network off.
fn bubblewrap(
    places: &Places,
    bwrap: &Path,
    spec: &TaskShell<'_>,
    git: Option<KeptGit>,
    vars: Vec<(String, String)>,
    mut notices: Vec<String>,
    told: &Told,
) -> Result<Prepared, ToolError> {
    let cache = places.shell_dir().join("cache");
    std::fs::create_dir_all(&cache)
        .map_err(|e| ToolError::ExecutionFailed(format!("Could not make the cache: {e}")))?;
    let view = crate::chat::sandbox::command_mounts()
        .map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;
    let mount = git.as_ref().map(KeptGit::path);
    let mut args = task_shell::bwrap_args(spec, mount, &cache, view);
    task_shell::add_mounts(&mut args, task_shell::development_tools(spec.worktree));
    let linked = task_git(
        spec.worktree,
        &places.shell_dir(),
        crate::chat::code::task_repository(&places.config_dir, spec.worktree),
        told,
        &mut notices,
    );
    if let Some(view) = &linked {
        task_shell::add_mounts(&mut args, view.mounts());
    }
    let mut command = tokio::process::Command::new(bwrap);
    without_open_files(&mut command);
    let after = keep_until_end(&mut command, git).map(After::Sandbox);
    command.args(args).env_clear().envs(vars);
    Ok(Prepared {
        linked,
        command: Some(command),
        isolation: Isolation::Bubblewrap,
        notices,
        container: None,
        image: None,
        after,
    })
}

/// The Podman command: the image chosen (the user's, else the workbench's when built, else the
/// plain one, pulled once when missing), the environment
/// file written owner-only, the container named so it can be removed. Err: why Podman cannot
/// be used now, said when falling back.
async fn podman(
    places: &Places,
    prefix: &[OsString],
    settings: &TaskSettings,
    spec: &TaskShell<'_>,
    git: Option<&Path>,
    vars: &[(String, String)],
) -> Result<(tokio::process::Command, Container, ChosenImage), String> {
    let configured = settings.configured_image().map(str::to_string);
    let workbench = crate::chat::workbench::image_tag();
    let runner_prefix = prefix.to_vec();
    let chosen = tokio::task::spawn_blocking(move || {
        task_shell::choose_image(
            &PrefixRunner(&runner_prefix),
            configured.as_deref(),
            &workbench,
        )
    })
    .await
    .map_err(|e| e.to_string())??;
    let dir = places.shell_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("Could not prepare the command: {e}"))?;
    let name = format!("cortex-task-{}", uuid::Uuid::new_v4().simple());
    let env_file = dir.join(format!("{name}.env"));
    crate::chat::workbench::write_env_file(&env_file, vars).map_err(String::from)?;
    let mut command = tokio::process::Command::new(&prefix[0]);
    command.args(&prefix[1..]).args(task_shell::podman_args(
        spec,
        git,
        &chosen.image,
        &name,
        &env_file,
    ));
    without_open_files(&mut command);
    Ok((
        command,
        Container {
            prefix: prefix.to_vec(),
            name,
            env_file,
        },
        chosen,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn places() -> (tempfile::TempDir, Places) {
        let dir = tempfile::tempdir().unwrap();
        let places = Places {
            config_dir: dir.path().join("config"),
            cache_dir: dir.path().join("cache"),
        };
        (dir, places)
    }

    #[test]
    fn the_plain_image_says_once_that_build_tools_are_missing() {
        let chosen = |kind, pulled| ChosenImage {
            image: "img".into(),
            kind,
            pulled,
        };
        let plain = image_notices(&chosen(ImageKind::Plain, true));
        assert_eq!(plain.len(), 2);
        assert!(plain[0].1.contains("Downloaded the container image img"));
        let (notice, text) = &plain[1];
        assert_eq!(*notice, Notice::NoBuildTools);
        assert!(text.contains("without build tools") && text.contains("Agent workbench"));
        assert!(text.contains("Container image for code task commands"));
        // One sentence.
        assert_eq!(text.matches(". ").count(), 0, "{text}");
        assert!(image_notices(&chosen(ImageKind::Workbench, false)).is_empty());
        assert!(image_notices(&chosen(ImageKind::Configured, false)).is_empty());
        // Said once per worktree.
        let told = Told::default();
        let mut out = Vec::new();
        for _ in 0..2 {
            for (notice, text) in image_notices(&chosen(ImageKind::Plain, false)) {
                told.once(Path::new("/w"), notice, text, &mut out);
            }
        }
        assert_eq!(out.len(), 1);
    }

    #[test]
    fn a_command_not_found_gets_one_hint_with_the_fix() {
        let image = |kind| ChosenImage {
            image: "img".into(),
            kind,
            pulled: false,
        };
        let plain = not_found_hint(Isolation::Container, Some(&image(ImageKind::Plain))).unwrap();
        assert!(plain.contains("img") && plain.contains("Do not retry"));
        assert!(plain.contains("Agent workbench"));
        // In the workbench already, the fix is another image, not the workbench.
        let bench = not_found_hint(Isolation::Container, Some(&image(ImageKind::Workbench)));
        let bench = bench.unwrap();
        assert!(!bench.contains("Agent workbench"));
        assert!(bench.contains("Container image for code task commands"));
        assert!(not_found_hint(Isolation::Bubblewrap, None)
            .unwrap()
            .contains("Do not retry"));
        assert_eq!(not_found_hint(Isolation::None, None), None);
    }

    #[tokio::test]
    async fn without_a_backend_the_command_runs_as_before_and_says_so_once() {
        let (_dir, places) = places();
        let tree = tempfile::tempdir().unwrap();
        let tree = tree.path().canonicalize().unwrap();
        let told = Told::default();
        let request = Request {
            folder: &Folder::open(&tree).unwrap(),
            made_here: true,
            workdir: &tree,
            program: Program::Shell("true"),
            network: false,
            timeout_secs: 5,
        };
        let first = prepare(&places, &Backends::default(), &told, &request)
            .await
            .unwrap();
        assert!(first.command.is_none());
        assert_eq!(first.isolation, Isolation::None);
        assert_eq!(first.notices.len(), 1);
        assert!(first.notices[0].contains("not isolated"));
        let second = prepare(&places, &Backends::default(), &told, &request)
            .await
            .unwrap();
        assert!(second.notices.is_empty());
    }

    #[tokio::test]
    async fn bubblewrap_is_the_fallback_with_its_reasons_said_once() {
        let (_dir, places) = places();
        let tree = tempfile::tempdir().unwrap();
        let tree = tree.path().canonicalize().unwrap();
        let told = Told::default();
        let backends = Backends {
            podman: None,
            bwrap: Some("/usr/bin/bwrap".into()),
        };
        let request = Request {
            folder: &Folder::open(&tree).unwrap(),
            made_here: true,
            workdir: &tree,
            program: Program::Shell("true"),
            network: true,
            timeout_secs: 5,
        };
        let first = prepare(&places, &backends, &told, &request).await.unwrap();
        assert_eq!(first.isolation, Isolation::Bubblewrap);
        assert_eq!(first.notices.len(), 2, "{:?}", first.notices);
        assert!(first.notices[0].starts_with("Podman is not available, so"));
        assert!(first.notices[1].contains("network is off"));
        let command = first.command.unwrap();
        let std = command.as_std();
        assert_eq!(std.get_program(), "/usr/bin/bwrap");
        // Only the built environment: nothing of the app's own (its provider keys).
        let envs: Vec<_> = std
            .get_envs()
            .filter_map(|(k, v)| v.map(|_| k.to_string_lossy().into_owned()))
            .collect();
        assert!(envs.contains(&"HOME".to_string()));
        assert!(!envs.iter().any(|k| k.contains("API_KEY")));
        let again = prepare(&places, &backends, &told, &request).await.unwrap();
        assert!(again.notices.is_empty());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn unsupported_git_layout_still_runs_and_warns_once() {
        use std::process::Command;
        if !Command::new("bwrap")
            .args(["--ro-bind", "/", "/", "--unshare-all", "true"])
            .status()
            .is_ok_and(|s| s.success())
        {
            assert_ne!(
                std::env::var("CORTEX_REQUIRE_BWRAP").as_deref(),
                Ok("1"),
                "Bubblewrap required but unavailable"
            );
            eprintln!("SKIP: bubblewrap unavailable");
            return;
        }
        let tmp = tempfile::tempdir().unwrap();
        let tree = tmp.path().join("tree");
        std::fs::create_dir(&tree).unwrap();
        std::fs::write(tree.join(".git"), "gitdir: ../relative\n").unwrap();
        let told = Told::default();
        for count in [1, 0] {
            let mut notices = Vec::new();
            assert!(task_git(
                &tree,
                tmp.path(),
                Some((tmp.path().into(), "cortex/test".into(), "0".repeat(40))),
                &told,
                &mut notices
            )
            .is_none());
            assert_eq!(notices.len(), count);
        }
        let spec = TaskShell {
            worktree: &tree,
            made_here: true,
            workdir: &tree,
            network: false,
            program: Program::Shell("if git status; then exit 1; fi; echo ran"),
            timeout_secs: 5,
            checked: Checked::default(),
        };
        let cache = tempfile::tempdir().unwrap();
        let args = task_shell::bwrap_args(
            &spec,
            spec.check(&tmp.path().join("notes"))
                .unwrap()
                .as_ref()
                .map(KeptGit::path),
            cache.path(),
            task_shell::system_mounts(&task_shell::host_entry),
        );
        let out = Command::new("bwrap")
            .args(args)
            .env_clear()
            .envs(task_shell::environment(&tree))
            .output()
            .unwrap();
        assert!(out.status.success());
        assert_eq!(out.stdout, b"ran\n");
    }

    #[tokio::test]
    async fn a_task_folder_with_a_colon_is_refused_before_anything_runs() {
        let (_dir, places) = places();
        let base = tempfile::tempdir().unwrap();
        let tree = base.path().canonicalize().unwrap().join("a:b");
        std::fs::create_dir_all(&tree).unwrap();
        let request = Request {
            folder: &Folder::open(&tree).unwrap(),
            made_here: true,
            workdir: &tree,
            program: Program::Shell("true"),
            network: false,
            timeout_secs: 5,
        };
        let backends = Backends::default();
        for made_here in [true, false] {
            let request = Request {
                made_here,
                ..request
            };
            let refused = prepare(&places, &backends, &Told::default(), &request).await;
            let Err(ToolError::AccessDenied(why)) = refused else {
                panic!("a folder with a colon runs isolated");
            };
            // A chat can run it on this computer; a task cannot ask for that.
            assert_eq!(why.contains(super::super::ON_COMPUTER), !made_here, "{why}");
        }
    }

    #[tokio::test]
    async fn a_command_that_builds_with_cargo_says_once_where_the_build_is() {
        for (line, says) in [
            ("(cd app; cargo build)", true),
            ("~/.cargo/bin/cargo test", true),
            ("make build || true", true),
            ("cat cargo.toml", false),
            ("grep -r makefile .", false),
        ] {
            assert_eq!(cargo_note(line).is_some(), says, "{line}");
        }
        let (_dir, places) = places();
        let tree = tempfile::tempdir().unwrap();
        let tree = tree.path().canonicalize().unwrap();
        let told = Told::default();
        let backends = Backends {
            podman: None,
            bwrap: Some("/usr/bin/bwrap".into()),
        };
        let mut said = Vec::new();
        for line in ["ls", "cd app && cargo build", "cargo test"] {
            let request = Request {
                folder: &Folder::open(&tree).unwrap(),
                made_here: false,
                workdir: &tree,
                program: Program::Shell(line),
                network: false,
                timeout_secs: 5,
            };
            let ran = prepare(&places, &backends, &told, &request).await.unwrap();
            let where_it_is = |text: &&String| text.contains("CARGO_TARGET_DIR");
            said.push(ran.notices.iter().filter(where_it_is).count());
        }
        assert_eq!(said, [0, 1, 0]);
    }
}
