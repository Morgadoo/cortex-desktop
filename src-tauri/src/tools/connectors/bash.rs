//! The Shell connector: the model's `run` tool, a command in a folder of the session's scope. The
//! commands of a code task and of a chat in a Code folder run isolated (`isolation`, R6.9);
//! other sessions' run on this computer, each behind the approval prompt (`place`, `host`).

mod background;
mod caches;
mod host;
mod isolation;
#[cfg(all(test, target_os = "linux"))]
mod package_tests;
mod place;
mod refusals;
mod run;
#[cfg(all(test, target_os = "linux"))]
mod stop_tests;

#[cfg(test)]
pub(crate) use background::in_task_sandbox;
pub(crate) use background::{in_task_sandbox_apart, Isolated};
pub(crate) use caches::{remove_built, tidy_caches};
pub(crate) use host::{on_their_path, shell_line};
pub(crate) use isolation::Backends;
pub(crate) use isolation::{cargo_note, remove_left};
#[cfg(test)]
pub(crate) use place::task_sandboxed;
pub(crate) use place::{
    added_folder, always_online, changed_folder, on_computer_property, on_this_computer, place,
    sandbox_available, Place, ISOLATED_ONLY, ON_COMPUTER, SCRIPT,
};

use super::filesystem::sanitize_user_path;
use crate::account::AccountId;
use crate::chat::sandbox::NOW_PRIVATE;
use crate::settings::{load_account_settings, FolderUse};
use crate::support::child::gone;
use crate::support::folder::{Folder, Held};
use crate::tools::allowed_folder::{AllowedFolder, Refused};
use crate::tools::auth::{AuthMechanism, Readiness};
use crate::tools::connector_state::ToolPolicy;
use crate::tools::error::ToolError;
use crate::tools::icons::bundled_icon_data_uri;
use crate::tools::registry::{Connector, ConnectorDescriptor, ToolDefinition};
use crate::tools::session_scope::{Network, SessionScope};
use async_trait::async_trait;
use cortex_machines::task_shell::Program;
pub(crate) use cortex_machines::task_shell::NOT_DOWNLOADED;
use place::{asks_for_computer, online, task_root, work_root};
use refusals::NOT_ISOLATED;
pub(crate) use refusals::{is_not_isolated, is_timeout};
use run::execute;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::RwLock;
use tauri::AppHandle;

/// A command's time limit when the call names none, and the most a call may ask for (change
/// `harness-uplift-1`). They were 30 s and 2 min: a build or a test suite of a real repository
/// takes longer, and the model had no way to give it the time.
const DEFAULT_TIMEOUT_MS: u64 = 120_000;
const MAX_TIMEOUT_MS: u64 = 1_800_000;
const MAX_OUTPUT_BYTES: usize = 256 * 1024;
/// Characters of each stream's end shown when a command is stopped at its time limit.
const TIMEOUT_TAIL_CHARS: usize = 3_000;

pub struct BashConnector {
    enabled: RwLock<bool>,
    allowed_roots: RwLock<Vec<AllowedFolder>>,
    /// Where a code task's isolated commands find their settings and caches; None when the
    /// app's folders are unknown, and then a task's command does not run.
    places: Option<isolation::Places>,
    /// The one-time sentences already said, per worktree.
    told: isolation::Told,
    /// Whether the app runs inside a disposable container, whose variables its commands keep.
    in_container: bool,
}

impl BashConnector {
    pub fn new(enabled: bool, allowed_roots: Vec<PathBuf>) -> Self {
        Self {
            enabled: RwLock::new(enabled),
            allowed_roots: RwLock::new(allowed_roots.into_iter().map(Into::into).collect()),
            places: None,
            told: isolation::Told::default(),
            in_container: false,
        }
    }

    /// A connector for a run with no window (`cortex-desktop -p --code`, change
    /// `harness-bench`): `allowed_roots` open to every session when `enabled`, and a code task's
    /// settings and caches under `config_dir` and `cache_dir`, as the app keeps them.
    pub(crate) fn headless(
        enabled: bool,
        allowed_roots: Vec<PathBuf>,
        config_dir: &Path,
        cache_dir: &Path,
    ) -> Self {
        Self {
            places: Some(isolation::Places {
                config_dir: config_dir.to_path_buf(),
                cache_dir: cache_dir.to_path_buf(),
                packages: crate::chat::packages::shop(),
            }),
            ..Self::new(enabled, allowed_roots)
        }
    }

    /// This connector for a run inside a disposable container.
    pub(crate) fn in_container(self) -> Self {
        Self {
            in_container: true,
            ..self
        }
    }

    pub fn from_settings(app_handle: &AppHandle, account: &AccountId) -> Self {
        use tauri::Manager;
        let (enabled, allowed_roots) = load_bash_settings(app_handle, account);
        let places = crate::settings::get_config_dir(app_handle)
            .ok()
            .zip(app_handle.path().app_cache_dir().ok())
            .map(|(config_dir, cache_dir)| isolation::Places {
                config_dir,
                cache_dir,
                packages: crate::chat::packages::shop(),
            });
        Self {
            places,
            allowed_roots: RwLock::new(allowed_roots),
            ..Self::new(enabled, Vec::new())
        }
    }

    /// The folders a command in `scope` may start in: the session's own that allow the shell,
    /// then the ones open to every chat when the account allows shell commands. The first is
    /// the default working directory, so a Code chat's commands start in its folder.
    fn shell_roots(&self, scope: &SessionScope) -> Vec<AllowedFolder> {
        // One that is refused is kept: the command says why.
        let there = |folder: &AllowedFolder| folder.check() != Err(Refused::Missing);
        // A code task's commands run in its worktree and nowhere else, and a chat's in its Code
        // folder: another folder would be a way out of the isolation.
        if let Some(root) = work_root(scope) {
            return Some(root.folder.clone())
                .filter(there)
                .into_iter()
                .collect();
        }
        let mut roots: Vec<AllowedFolder> = scope
            .roots
            .iter()
            .filter(|root| root.shell)
            .map(|root| root.folder.clone())
            .collect();
        let enabled = *self
            .enabled
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if scope.global_roots && enabled {
            roots.extend(
                self.allowed_roots
                    .read()
                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                    .iter()
                    .cloned(),
            );
        }
        roots.retain(there);
        roots
    }

    /// Whether isolated commands of `scope` may use the network ([`online`]).
    fn network(&self, scope: &SessionScope) -> bool {
        match &self.places {
            Some(places) => online(scope, &places.config_dir),
            None => scope.network == Network::Open,
        }
    }

    /// Whether the commands of a chat in a Code folder run isolated here. Blocks the first time.
    fn isolates_folder(&self, scope: &SessionScope) -> bool {
        self.places
            .as_ref()
            .is_some_and(|places| place(scope, &places.config_dir, &Value::Null) != Place::Computer)
    }

    /// Where a command starts: its real path, and the folder itself, held.
    fn resolve_workdir(
        &self,
        workdir: Option<&str>,
        roots: &[AllowedFolder],
    ) -> Result<(PathBuf, Held), ToolError> {
        let Some(first) = roots.first() else {
            return Err(ToolError::AccessDenied(
                "no allowed directories configured for shell commands".into(),
            ));
        };

        let candidate = match workdir {
            Some(path) => sanitize_user_path(path)?,
            None => first.path.clone(),
        };

        let resolved = if candidate.is_absolute() {
            candidate
        } else {
            first.path.join(candidate)
        };
        let not_used = |else_: ToolError| {
            roots
                .iter()
                .filter(|root| root.within(&resolved).is_some())
                .find_map(|root| Some(refused(root, root.check().err()?)))
                .unwrap_or(else_)
        };

        let canonical = resolved
            .canonicalize()
            .map_err(|e| not_used(ToolError::AccessDenied(format!("invalid workdir: {e}"))))?;

        if !canonical.is_dir() {
            return Err(ToolError::InvalidInput(format!(
                "workdir is not a directory: {}",
                canonical.display()
            )));
        }

        for root in roots {
            let (Ok(below), Ok(())) = (canonical.strip_prefix(&root.path), root.check()) else {
                continue;
            };
            let held = Folder::allowed(root)
                .map_err(|why| not_used(refused(root, why)))?
                .hold(below)
                .map_err(|_| not_used(refused(root, Refused::Replaced)))?;
            return Ok((canonical, held));
        }

        Err(not_used(ToolError::AccessDenied(format!(
            "workdir outside allowed roots: {}",
            canonical.display()
        ))))
    }
}

#[cfg(test)]
impl BashConnector {
    /// A connector whose code-task commands read their settings from `config_dir` and keep
    /// their caches under `cache_dir`, as the app's does.
    pub(crate) fn for_tests(config_dir: &Path, cache_dir: &Path) -> Self {
        Self {
            places: Some(isolation::Places {
                config_dir: config_dir.to_path_buf(),
                cache_dir: cache_dir.to_path_buf(),
                packages: None,
            }),
            ..Self::new(false, Vec::new())
        }
    }
}

fn load_bash_settings(app_handle: &AppHandle, account: &AccountId) -> (bool, Vec<AllowedFolder>) {
    let settings = load_account_settings(app_handle, account).unwrap_or_default();
    (
        settings.bash_enabled,
        settings.folders(FolderUse::EveryChat),
    )
}

/// Why no command runs in `folder`.
fn refused(folder: &AllowedFolder, why: Refused) -> ToolError {
    ToolError::AccessDenied(format!("{}: {why}", folder.path.display()))
}

fn format_allowed_roots_block(roots: &[String]) -> String {
    if roots.is_empty() {
        return "Configure allowed folders under Filesystem before enabling shell commands.".into();
    }
    let listed = roots
        .iter()
        .map(|root| format!("- {root}"))
        .collect::<Vec<_>>()
        .join("\n");
    format!("Commands may only run with a working directory under:\n{listed}")
}

fn bash_description(roots: &[String]) -> String {
    format!(
        "Run a shell command on this device. {}\n\
         Use `workdir` to choose a starting directory under an allowed root; defaults to the first allowed root. \
         Give `git push` a command of its own, with `workdir` instead of `cd`. \
         Returns exit code, stdout, and stderr. A command is stopped after {} seconds unless \
         `timeout` gives it longer (milliseconds, up to {MAX_TIMEOUT_MS}): give a build, an \
         install or a test suite the time it needs.",
        format_allowed_roots_block(roots),
        DEFAULT_TIMEOUT_MS / 1000
    )
}

/// What a code task's commands are told about where they run.
fn task_description(roots: &[String], network: bool) -> String {
    format!(
        "{} In this code task, commands run isolated, in a container (or bubblewrap) from the agent \
         workbench's image when it is built, else a small Linux image without build tools: only this folder and the package caches under /cache are writable, there is \
         no home folder, other folders of this computer are not there, and git cannot see the \
         repository from inside (the app tracks the task's changes). The network is {}. A tool \
         the image lacks is reported as not found.",
        bash_description(roots),
        if network { "on" } else { "off" }
    )
}

/// What the commands of a chat in a Code folder are told about where they run.
fn folder_description(roots: &[String], network: bool) -> String {
    format!(
        "{} In this folder, commands run isolated: only this folder and the package caches under \
         /cache are writable, Git can be read but not changed, there is no home folder, and other \
         folders of this computer are not there. The network is {}. When a command needs more \
         (`git commit` or `git push`, installing packages, a tool from the home folder), set \
         `{ON_COMPUTER}` to true: it then runs directly on this computer, and the user is asked \
         first.",
        bash_description(roots),
        if network { "on" } else { "off" }
    )
}

/// A command's output as the model gets it: progress bars drawn with `\r` reduced to their last
/// state, and when still too long, a third from its start and two thirds from its end, cut at
/// line ends, since a build's or a test run's errors are at its end (change `dogfood-fixes-1`).
fn truncate_output(text: String) -> (String, bool) {
    let text = if text.contains('\r') {
        collapse_carriage_returns(&text)
    } else {
        text
    };
    if text.len() <= MAX_OUTPUT_BYTES {
        return (text, false);
    }
    let head_end = text.floor_char_boundary(MAX_OUTPUT_BYTES / 3);
    let head_end = text[..head_end].rfind('\n').map_or(head_end, |at| at + 1);
    let tail_start = text.ceil_char_boundary(text.len() - MAX_OUTPUT_BYTES * 2 / 3);
    let tail_start = text[tail_start..]
        .find('\n')
        .map_or(tail_start, |at| tail_start + at + 1);
    let cut = tail_start - head_end;
    (
        format!(
            "{}[… {cut} bytes of output cut here …]\n{}",
            &text[..head_end],
            &text[tail_start..]
        ),
        true,
    )
}

/// Each line as a terminal would leave it: what follows its last `\r` (a `\r\n` ending stays a
/// line ending).
fn collapse_carriage_returns(text: &str) -> String {
    text.split('\n')
        .map(|line| {
            let line = line.strip_suffix('\r').unwrap_or(line);
            line.rsplit('\r').next().unwrap_or(line)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[async_trait]
impl Connector for BashConnector {
    fn id(&self) -> &str {
        "bash"
    }

    fn descriptor(&self) -> ConnectorDescriptor {
        ConnectorDescriptor {
            id: "bash".into(),
            display_name: "Shell".into(),
            description: None,
            version: "1.0.0".into(),
            icon: bundled_icon_data_uri("bash"),
            auth: AuthMechanism::None,
        }
    }

    fn tools(&self) -> Vec<ToolDefinition> {
        self.tools_in(&SessionScope::global())
    }

    fn tools_in(&self, scope: &SessionScope) -> Vec<ToolDefinition> {
        let roots: Vec<String> = self
            .shell_roots(scope)
            .iter()
            .filter(|folder| folder.check().is_ok())
            .map(|folder| folder.path.display().to_string())
            .collect();
        let folder = task_root(scope).is_none() && self.isolates_folder(scope);
        let mut properties = json!({
            "command": {
                "type": "string",
                "description": "The shell command to execute"
            },
            "timeout": {
                "type": "integer",
                "description": "Time limit in milliseconds; 120000 when absent",
                "minimum": 1,
                "maximum": MAX_TIMEOUT_MS
            },
            "workdir": {
                "type": "string",
                "description": "Working directory under an allowed root. Defaults to the first allowed root."
            }
        });
        if folder {
            properties[ON_COMPUTER] = on_computer_property();
        }
        vec![ToolDefinition {
            read_only: Some(false),
            open_world: None,
            policy: ToolPolicy::Ask,
            name: "run".into(),
            title: Some("Run Shell Command".into()),
            description: if task_root(scope).is_some() {
                task_description(&roots, self.network(scope))
            } else if folder {
                folder_description(&roots, self.network(scope))
            } else {
                bash_description(&roots)
            },
            input_schema: json!({
                "type": "object",
                "properties": properties,
                "required": ["command"]
            }),
            ui: None,
        }]
    }

    fn readiness(&self) -> Readiness {
        self.readiness_in(&SessionScope::global())
    }

    /// A code task's `run` runs in its sandbox, not on this computer, so the Shell switch, which
    /// is about commands on this computer, does not take it away where a sandbox runs (change
    /// `sandboxed-background`, D4). Blocks the first time (it asks Podman for its version).
    fn on_in(&self, scope: &SessionScope) -> bool {
        task_root(scope).is_some_and(|root| {
            self.places.as_ref().is_some_and(|places| {
                isolation::Backends::for_folder(&places.config_dir, &root.folder.path).any()
            })
        })
    }

    fn readiness_in(&self, scope: &SessionScope) -> Readiness {
        let enabled = *self
            .enabled
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if self
            .shell_roots(scope)
            .iter()
            .any(|folder| folder.check().is_ok())
        {
            Readiness::Ready
        } else if !enabled {
            Readiness::blocked("Enable shell access")
        } else {
            Readiness::blocked("Add folders first")
        }
    }

    async fn invoke(&self, tool_name: &str, input: Value) -> Result<Value, ToolError> {
        self.invoke_in(tool_name, input, &SessionScope::global())
            .await
    }

    async fn invoke_in(
        &self,
        tool_name: &str,
        input: Value,
        scope: &SessionScope,
    ) -> Result<Value, ToolError> {
        match tool_name {
            "run" => match work_root(scope) {
                Some(_) => self.run_task_command(input, scope).await,
                None => self.run_command(input, &self.shell_roots(scope)).await,
            },
            _ => Err(ToolError::UnknownTool(tool_name.into())),
        }
    }

    async fn invoke_read_only_in(
        &self,
        tool_name: &str,
        input: Value,
        scope: &SessionScope,
    ) -> Result<Value, ToolError> {
        self.check_read_only(tool_name)?;
        self.invoke_in(tool_name, input, scope).await
    }
}

/// What a `run` call asks for.
struct Call {
    /// The app's own argv for a program ([`SCRIPT`]), or None for a command line.
    script: Option<(String, Vec<String>)>,
    command: String,
    timeout_ms: u64,
    workdir: Option<String>,
}

impl Call {
    /// Whether it is known to change nothing, `isolated` or on this computer.
    fn only_reads(&self, isolated: bool) -> bool {
        self.script.is_none()
            && match isolated {
                true => cortex_kernel::read_only::reads_only(&self.command),
                false => cortex_kernel::read_only::reads_only_here(&self.command),
            }
    }
}

/// Has the session's own folders saved before a command that may change them, so that the person
/// can go back. It takes as long as the folders are big, and is not part of the command's time.
pub(crate) async fn save_before(scope: &SessionScope) {
    let folders: Vec<_> = (scope.roots.iter())
        .filter_map(|root| {
            Some((
                root.folder.clone(),
                scope.saves_in(&root.folder.path)?.clone(),
            ))
        })
        .collect();
    if folders.is_empty() {
        return;
    }
    let done = tokio::task::spawn_blocking(move || {
        for (folder, saves) in folders {
            saves.before_command(&folder);
        }
    });
    if let Err(e) = done.await {
        log::warn!("saving a folder for the restore point failed: {e}");
    }
}

fn parse_call(input: &Value) -> Result<Call, ToolError> {
    let script = input.get(SCRIPT);
    let command = input
        .get("command")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    if command.is_empty() && script.is_none() {
        return Err(ToolError::InvalidInput("command must not be empty".into()));
    }
    let timeout_ms = input
        .get("timeout")
        .and_then(Value::as_u64)
        .unwrap_or(DEFAULT_TIMEOUT_MS)
        .clamp(1, MAX_TIMEOUT_MS);
    let script = match script {
        None => None,
        // The app supplies argv, so a program's text never becomes shell code.
        // This is still the same permission-gated `run` operation.
        Some(script) => {
            let program = script
                .get("program")
                .and_then(Value::as_str)
                .filter(|program| {
                    matches!(
                        *program,
                        "python"
                            | "python3"
                            | "node"
                            | "sh"
                            | "bash"
                            | "zsh"
                            | "ruby"
                            | "perl"
                            | "pwsh"
                    )
                })
                .ok_or_else(|| ToolError::InvalidInput("Unsupported script interpreter".into()))?;
            let args = script
                .get("args")
                .and_then(Value::as_array)
                .ok_or_else(|| ToolError::InvalidInput("Script arguments are required".into()))?
                .iter()
                .map(|arg| {
                    arg.as_str().map(str::to_string).ok_or_else(|| {
                        ToolError::InvalidInput("Script arguments must be strings".into())
                    })
                })
                .collect::<Result<Vec<_>, _>>()?;
            Some((program.to_string(), args))
        }
    };
    Ok(Call {
        script,
        command,
        timeout_ms,
        workdir: input
            .get("workdir")
            .and_then(Value::as_str)
            .map(str::to_string),
    })
}

fn report(
    call: &Call,
    cwd: &Path,
    (status, stdout, stderr): (std::process::ExitStatus, Vec<u8>, Vec<u8>),
) -> Value {
    let stdout = String::from_utf8_lossy(&stdout).into_owned();
    let stderr = String::from_utf8_lossy(&stderr).into_owned();
    let (stdout, stdout_truncated) = truncate_output(stdout);
    let (stderr, stderr_truncated) = truncate_output(stderr);
    json!({
        "command": call.command,
        "workdir": cwd.display().to_string(),
        "exit_code": status.code(),
        "stdout": stdout,
        "stderr": stderr,
        "stdout_truncated": stdout_truncated,
        "stderr_truncated": stderr_truncated,
        "timed_out": false,
    })
}

impl BashConnector {
    async fn run_command(&self, input: Value, roots: &[AllowedFolder]) -> Result<Value, ToolError> {
        let call = parse_call(&input)?;
        let (cwd, held) = self.resolve_workdir(call.workdir.as_deref(), roots)?;
        let process = host::command(&call, held.at(), self.in_container).await;
        let ran = execute(process, call.timeout_ms, None, None).await?;
        Ok(report(&call, &cwd, ran))
    }

    /// A command of a code task or of a chat in a Code folder: isolated on the best backend there
    /// is (R6.9), or on this computer when a chat's command asks for that.
    async fn run_task_command(
        &self,
        input: Value,
        scope: &SessionScope,
    ) -> Result<Value, ToolError> {
        let data = self.places.as_ref().map(|places| places.config_dir.clone());
        let root = work_root(scope).map(|root| root.folder.path.clone());
        let detect = move || match data.zip(root) {
            Some((data, root)) => isolation::Backends::for_folder(&data, &root),
            None => isolation::Backends::default(),
        };
        let backends = tokio::task::spawn_blocking(detect)
            .await
            .map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;
        self.run_task_command_with(input, scope, &backends).await
    }

    async fn run_task_command_with(
        &self,
        input: Value,
        scope: &SessionScope,
        backends: &isolation::Backends,
    ) -> Result<Value, ToolError> {
        let call = parse_call(&input)?;
        let roots = self.shell_roots(scope);
        if work_root(scope).is_some_and(|root| asks_for_computer(root, &input)) {
            if !call.only_reads(false) {
                save_before(scope).await;
            }
            let mut out = self.run_command(input, &roots).await?;
            out["isolation"] = isolation::Isolation::None.as_str().into();
            return Ok(out);
        }
        let (cwd, held) = self.resolve_workdir(call.workdir.as_deref(), &roots)?;
        let Some(places) = &self.places else {
            return Err(ToolError::ExecutionFailed(
                "Cortex's data folder is unknown, so this command was not run.".into(),
            ));
        };
        let folder = Folder::allowed(&roots[0]).map_err(|why| refused(&roots[0], why))?;
        let program = match &call.script {
            Some((program, args)) => Program::Argv(program, args),
            None => Program::Shell(&call.command),
        };
        let request = isolation::Request {
            folder: &folder,
            made_here: task_root(scope).is_some(),
            workdir: &cwd,
            program,
            network: self.network(scope),
            timeout_secs: call.timeout_ms.div_ceil(1000),
        };
        let mut prepared = isolation::prepare(places, backends, &self.told, &request).await?;
        let process = match prepared.command {
            Some(command) => command,
            // Decided as isolated, which is not possible now: not on the host unasked.
            None if input.get(ISOLATED_ONLY) == Some(&Value::Bool(true)) => {
                let why = prepared.notices.join(" ");
                return Err(ToolError::AccessDenied(
                    match why.contains(NOT_DOWNLOADED) {
                        true => format!("{NOT_ISOLATED} {NOT_DOWNLOADED}."),
                        false => NOT_ISOLATED.into(),
                    },
                ));
            }
            None => host::command(&call, held.at(), self.in_container).await,
        };
        if !call.only_reads(prepared.isolation != isolation::Isolation::None) {
            save_before(scope).await;
        }
        let keeper = prepared.keeper.as_ref();
        // Choosing the image and saving the folder take time: Privado may be on by now.
        if request.network
            && prepared.isolation == isolation::Isolation::Container
            && crate::chat::egress::private_in(&places.config_dir)
        {
            drop(process);
            if let Some(keeper) = keeper {
                keeper.ended();
                gone(keeper).await;
            }
            return Err(ToolError::AccessDenied(NOW_PRIVATE.into()));
        }
        let ran = execute(process, call.timeout_ms, prepared.linked.as_ref(), keeper).await;
        if let Some(keeper) = keeper {
            // What it left running ends with it.
            keeper.ended();
            gone(keeper).await;
        }
        if let Some(view) = prepared.linked.filter(|_| ran.is_ok()) {
            if let Err(e) = view.finish() {
                prepared.notices.push(format!(
                    "Could not save task Git changes: {e}. Check the task branch before retrying."
                ));
            }
        }
        let ran = ran?;
        let (status, stdout, stderr) = &ran;
        if prepared.isolation != isolation::Isolation::None
            && isolation::found_another(status.code(), stderr)
        {
            return Err(refused(&roots[0], Refused::Replaced));
        }
        if let Some(words) = &prepared.words {
            let output = || [&stdout[..], b"\n", stderr].concat();
            let failed = (!status.success()).then(output);
            let failed = failed.map(|output| String::from_utf8_lossy(&output).into_owned());
            prepared.notices.extend(words.told(failed).await);
        }
        let mut out = report(&call, &cwd, ran);
        out["isolation"] = prepared.isolation.as_str().into();
        if !prepared.notices.is_empty() {
            out["notice"] = prepared.notices.join(" ").into();
        }
        let folder = task_root(scope).is_none();
        if let Some(hint) =
            isolation::hint(prepared.isolation, prepared.image.as_ref(), folder, &out)
        {
            out["hint"] = hint.into();
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[cfg(unix)]
    #[tokio::test]
    async fn timeout_stops_shell_and_descendant() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("run.sh"),
            "sleep 30 &\nprintf '%s %s' \"$$\" \"$!\" > pids\nwait\n",
        )
        .unwrap();
        let connector = BashConnector::new(true, vec![dir.path().to_path_buf()]);
        let error = connector
            .run_command(
                json!({ "command": "sh run.sh", "timeout": 500 }),
                &connector.shell_roots(&SessionScope::global()),
            )
            .await
            .unwrap_err();
        assert!(error.to_string().contains("command timed out after 500ms"));
        let pids = std::fs::read_to_string(dir.path().join("pids"))
            .expect("shell and descendant must have started before timeout");
        let pids: Vec<_> = pids.split_whitespace().collect();
        assert_eq!(pids.len(), 2);
        let mut surviving = Vec::new();
        // An orphan can briefly remain a zombie until its new parent reaps it.
        for _ in 0..100 {
            surviving.clear();
            for pid in &pids {
                let output = std::process::Command::new("ps")
                    .args(["-p", pid, "-o", "stat="])
                    .output()
                    .unwrap();
                assert!(output.stderr.is_empty(), "ps failed: {output:?}");
                let state = String::from_utf8(output.stdout).unwrap();
                if !state.trim().is_empty() && !state.trim().starts_with('Z') {
                    surviving.push(*pid);
                }
            }
            if surviving.is_empty() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        // Clean up even if a regression leaves a process alive.
        for pid in &surviving {
            let _ = std::process::Command::new("kill")
                .args(["-KILL", pid])
                .status();
        }
        assert!(
            surviving.is_empty(),
            "processes survived timeout: {surviving:?}"
        );
    }

    /// Change `harness-uplift-1`: what a command printed before its time limit is not lost,
    /// and the model is told how to give it longer.
    #[cfg(unix)]
    #[tokio::test]
    async fn a_timeout_keeps_the_output_and_says_what_to_do() {
        let dir = tempfile::tempdir().unwrap();
        let connector = BashConnector::new(true, vec![dir.path().to_path_buf()]);
        let error = connector
            .run_command(
                json!({ "command": "echo compiling step 1; echo warn >&2; sleep 30", "timeout": 700 }),
                &connector.shell_roots(&SessionScope::global()),
            )
            .await
            .unwrap_err()
            .to_string();
        assert!(error.contains("command timed out after 700ms"), "{error}");
        assert!(is_timeout(&error), "{error}");
        assert!(error.contains("larger `timeout`"), "{error}");
        assert!(
            error.contains("stdout until then:\ncompiling step 1"),
            "{error}"
        );
        assert!(error.contains("stderr until then:\nwarn"), "{error}");
    }

    /// A job the command leaves in the background keeps the pipes open; the call returns when
    /// the shell ends, with what was printed, and does not wait for the job or its time limit.
    #[cfg(unix)]
    #[tokio::test]
    async fn a_job_left_in_the_background_does_not_hold_the_call() {
        let dir = tempfile::tempdir().unwrap();
        let connector = BashConnector::new(true, vec![dir.path().to_path_buf()]);
        let started = std::time::Instant::now();
        let output = connector
            .run_command(
                json!({ "command": "sleep 31729 & echo started", "timeout": 15000 }),
                &connector.shell_roots(&SessionScope::global()),
            )
            .await
            .unwrap();
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "{:?}",
            started.elapsed()
        );
        assert_eq!(output["exit_code"], 0);
        assert_eq!(output["stdout"], "started\n");
        // It was stopped, and the model is told how to leave one running.
        let stderr = output["stderr"].as_str().unwrap();
        assert!(stderr.contains("send its output to a file"), "{stderr}");
        let survives = || {
            std::process::Command::new("pgrep")
                .args(["-f", "sleep 31729"])
                .output()
                .is_ok_and(|o| !o.stdout.is_empty())
        };
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while survives() && std::time::Instant::now() < deadline {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert!(!survives(), "the job left behind survived");

        // One that keeps its own output is left alone, and the call says nothing of it.
        let output = connector
            .run_command(
                json!({ "command": "sleep 2 > /dev/null 2>&1 & echo started" }),
                &connector.shell_roots(&SessionScope::global()),
            )
            .await
            .unwrap();
        assert_eq!(output["stderr"], "");
    }

    #[test]
    fn the_description_names_the_time_limits() {
        let text = bash_description(&["/work".to_string()]);
        assert!(text.contains("stopped after 120 seconds"), "{text}");
        assert!(text.contains("up to 1800000"), "{text}");
    }

    /// Both tools say it: with the Shell off, a chat has only the one for background commands.
    #[test]
    fn a_push_is_asked_for_in_a_command_of_its_own() {
        let started = crate::chat::terminal::definitions(true).remove(0);
        for text in [
            bash_description(&["/work".to_string()]),
            started.description,
        ] {
            let said = "Give `git push` a command of its own";
            assert!(text.contains(said), "{text}");
        }
    }

    #[test]
    fn a_network_share_is_never_a_workdir() {
        let dir = tempfile::tempdir().unwrap();
        let connector = BashConnector::new(true, vec![dir.path().to_path_buf()]);
        for workdir in [r"\\attacker.example\share", "//attacker.example/share"] {
            assert!(
                matches!(
                    connector.resolve_workdir(Some(workdir), &connector.shell_roots(&SessionScope::global())),
                    Err(ToolError::AccessDenied(message)) if message.contains("network")
                ),
                "{workdir}"
            );
        }
    }

    #[tokio::test]
    async fn command_captures_output_and_exit_status() {
        let dir = tempfile::tempdir().unwrap();
        let connector = BashConnector::new(true, vec![dir.path().to_path_buf()]);
        let command = if cfg!(windows) {
            "echo stdout & echo stderr >&2 & exit 7"
        } else {
            "echo stdout; echo stderr >&2; exit 7"
        };
        let result = connector
            .run_command(
                json!({ "command": command }),
                &connector.shell_roots(&SessionScope::global()),
            )
            .await
            .unwrap();
        assert_eq!(result["exit_code"], 7);
        assert!(result["stdout"].as_str().unwrap().contains("stdout"));
        assert!(result["stderr"].as_str().unwrap().contains("stderr"));
    }

    use crate::tools::session_scope::{RootOrigin, ScopedRoot};

    fn with_root(dir: &Path, shell: bool) -> SessionScope {
        SessionScope {
            roots: vec![ScopedRoot {
                folder: dir.into(),
                write: shell,
                shell,
                origin: if shell {
                    RootOrigin::ChatFolder
                } else {
                    RootOrigin::AddedToChat
                },
            }],
            ..SessionScope::global()
        }
    }

    #[test]
    fn the_shell_needs_a_shell_root() {
        let dir = tempfile::tempdir().unwrap();
        // Shell access is off for the folders open to every chat, and none is open.
        let connector = BashConnector::new(false, Vec::new());
        assert!(!connector.readiness().is_ready());
        // A folder added to a chat for reading does not open the shell.
        let reading = with_root(dir.path(), false);
        assert!(!connector.readiness_in(&reading).is_ready());
        assert!(matches!(
            connector.resolve_workdir(None, &connector.shell_roots(&reading)),
            Err(ToolError::AccessDenied(_))
        ));
        // A Code folder does, for its chat, and commands start there.
        let code = with_root(dir.path(), true);
        assert!(connector.readiness_in(&code).is_ready());
        assert_eq!(
            connector
                .resolve_workdir(None, &connector.shell_roots(&code))
                .unwrap()
                .0,
            dir.path().canonicalize().unwrap()
        );
        // The account's shell switch, off, keeps the shared folders out even in a Code chat.
        let shared = tempfile::tempdir().unwrap();
        let connector = BashConnector::new(false, vec![shared.path().to_path_buf()]);
        assert_eq!(connector.shell_roots(&code), vec![dir.path().into()]);
    }

    #[tokio::test]
    async fn workdir_outside_the_session_is_refused() {
        let (mine, other) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let connector = BashConnector::new(true, Vec::new());
        let scope = with_root(mine.path(), true);
        let ran = connector
            .invoke_in(
                "run",
                json!({ "command": "echo hi", "workdir": other.path() }),
                &scope,
            )
            .await;
        assert!(
            matches!(&ran, Err(ToolError::AccessDenied(m)) if m.contains("outside")),
            "{ran:?}"
        );
        // Another chat's folder is not reachable by a relative climb either.
        let climbed = connector
            .invoke_in(
                "run",
                json!({ "command": "echo hi", "workdir": "../x" }),
                &scope,
            )
            .await;
        assert!(matches!(climbed, Err(ToolError::AccessDenied(_))));
        // And with no session, a chat's folder is not a shell root at all.
        let global = connector
            .invoke(
                "run",
                json!({ "command": "echo hi", "workdir": mine.path() }),
            )
            .await;
        assert!(matches!(global, Err(ToolError::AccessDenied(_))));
    }

    #[test]
    fn output_limit_does_not_split_unicode() {
        // Both cuts land inside a crab: each moves to a character boundary.
        let text = "🦀".repeat(MAX_OUTPUT_BYTES / 4 + 1);
        let (output, truncated) = truncate_output(text);
        assert!(truncated);
        let kept: Vec<&str> = output.split("[… ").collect();
        assert!(kept[0].chars().all(|c| c == '🦀') && !kept[0].is_empty());
        assert!(output.ends_with('🦀'));
        assert_eq!(truncate_output("é🦀".into()), ("é🦀".into(), false));
    }

    #[test]
    fn long_output_keeps_more_of_its_end_cut_at_lines() {
        let text: String = (0..60_000).map(|i| format!("line {i}\n")).collect();
        let (output, truncated) = truncate_output(text.clone());
        assert!(truncated && output.len() <= MAX_OUTPUT_BYTES + 100);
        assert!(output.starts_with("line 0\n") && output.ends_with("line 59999\n"));
        let (head, tail) = output.split_once("[… ").unwrap();
        assert!(head.ends_with('\n'), "cut at a line end");
        assert!(
            tail.len() > head.len() * 3 / 2,
            "the end is the longer part"
        );
        // Progress bars keep their last state.
        let (bar, _) = truncate_output("10%\r50%\r100%\r\ndone\n".into());
        assert_eq!(bar, "100%\ndone\n");
    }

    pub(super) fn task_scope(tree: &Path, network: Network) -> SessionScope {
        SessionScope {
            roots: vec![ScopedRoot {
                folder: tree.into(),
                write: true,
                shell: true,
                origin: RootOrigin::Worktree,
            }],
            network,
            ..SessionScope::global()
        }
    }

    pub(super) fn with_places(connector: BashConnector, base: &Path) -> BashConnector {
        BashConnector {
            places: Some(isolation::Places {
                config_dir: base.join("config"),
                cache_dir: base.join("cache"),
                packages: None,
            }),
            ..connector
        }
    }

    /// A code task's commands run in its worktree only: the folders open to every chat are not
    /// a way out of the container, and neither is `..`.
    #[tokio::test]
    async fn a_task_command_runs_only_in_its_worktree() {
        let (tree, shared) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let connector = BashConnector::new(true, vec![shared.path().to_path_buf()]);
        let scope = task_scope(tree.path(), Network::Off);
        assert_eq!(connector.shell_roots(&scope), vec![tree.path().into()]);
        for workdir in [shared.path().to_str().unwrap(), "..", "/"] {
            let ran = connector
                .invoke_in(
                    "run",
                    json!({ "command": "true", "workdir": workdir }),
                    &scope,
                )
                .await;
            assert!(
                matches!(ran, Err(ToolError::AccessDenied(_))),
                "{workdir}: {ran:?}"
            );
        }
        // Without the app's folders a task's command does not run at all.
        let ran = connector
            .invoke_in("run", json!({ "command": "true" }), &scope)
            .await;
        assert!(matches!(ran, Err(ToolError::ExecutionFailed(m)) if m.contains("not run")));
        let tools = connector.tools_in(&scope);
        assert!(tools[0].description.contains("isolated"));
        assert!(tools[0].description.contains("The network is off"));
    }

    #[cfg(target_os = "linux")]
    fn write_probe(home: &Path, extra: &str) -> Value {
        std::fs::write(home.join("sentinel"), "hidden").unwrap();
        let probe = cortex_machines::task_shell::home_probe(home);
        json!({ (ISOLATED_ONLY): true, "command": format!("{probe}; echo in > inside.txt; {extra}") })
    }

    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn write_probe_never_falls_back_to_the_host() {
        let home = tempfile::tempdir().unwrap();
        let tree = tempfile::tempdir().unwrap();
        let connector = with_places(BashConnector::new(false, Vec::new()), home.path());
        let result = connector
            .run_task_command_with(
                write_probe(home.path(), "true"),
                &task_scope(tree.path(), Network::Off),
                &isolation::Backends::default(),
            )
            .await;
        let refused = result.unwrap_err().to_ipc_string();
        assert!(refused.contains("not run") && is_not_isolated(&refused));
        assert!(!tree.path().join("inside.txt").exists());
        assert!(!home.path().join("x").exists());
    }

    /// Choosing the image and saving the folder take time: Privado is read again before the start.
    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn a_container_with_the_network_does_not_start_once_privado_is_on() {
        use std::os::unix::fs::PermissionsExt;
        let (base, tree) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let connector = with_places(BashConnector::new(false, Vec::new()), base.path());
        let config = base.path().join("config");
        crate::chat::egress::set_private(&config, false);
        let private = crate::chat::egress::private_folder(false);
        // Podman that is asked whether the image is here while the person turns Privado on.
        let (podman, asked) = (base.path().join("podman"), base.path().join("asked"));
        let script = format!(
            "#!/bin/sh\necho \"$1\" >> '{}'\ncp -r '{}/.' '{}'\n",
            asked.display(),
            private.path().display(),
            config.display()
        );
        std::fs::write(&podman, script).unwrap();
        std::fs::set_permissions(&podman, PermissionsExt::from_mode(0o700)).unwrap();
        let backends = isolation::Backends {
            podman: Some(vec![podman.into()]),
            ..Default::default()
        };
        let ran = connector
            .run_task_command_with(
                json!({ "command": "touch x" }),
                &task_scope(tree.path(), Network::Open),
                &backends,
            )
            .await;
        assert!(crate::chat::egress::private_in(&config));
        let asked = std::fs::read_to_string(asked).unwrap();
        assert!(!asked.lines().any(|a| a == "run"), "{asked}{ran:?}");
        assert!(matches!(ran, Err(ToolError::AccessDenied(why)) if why == NOW_PRIVATE));
    }

    /// The bubblewrap fallback through the connector: a write outside the worktree fails, the
    /// home folder is not there, a write inside works. Skipped where bubblewrap cannot run.
    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn a_task_command_under_bubblewrap_writes_only_its_worktree() {
        let Some(bwrap) = crate::chat::sandbox::bubblewrap() else {
            assert_ne!(
                std::env::var("CORTEX_REQUIRE_BWRAP").as_deref(),
                Ok("1"),
                "Bubblewrap required but unavailable"
            );
            eprintln!("SKIP: bubblewrap unavailable");
            return;
        };
        let base = tempfile::tempdir().unwrap();
        let tree = tempfile::tempdir().unwrap();
        let canonical = tree.path().canonicalize().unwrap();
        let connector = with_places(BashConnector::new(false, Vec::new()), base.path());
        let backends = isolation::Backends {
            podman: None,
            bwrap: Some(bwrap.clone()),
            mounts_open: crate::chat::sandbox::mounts_open_folders(),
        };
        // Neither is what Cortex keeps to go back in the person's folders.
        let copy = base.path().join("config/chat/restore-points/f/copies/c");
        std::fs::create_dir_all(copy.parent().unwrap()).unwrap();
        std::fs::write(&copy, "a kept copy").unwrap();
        let extra = format!("env; cat '{}' || echo copy-hidden", copy.display());
        // The worktree can be below HOME, so its ancestors exist as empty mount points.
        let out = connector
            .run_task_command_with(
                write_probe(base.path(), &extra),
                &task_scope(tree.path(), Network::Open),
                &backends,
            )
            .await
            .unwrap();
        let stdout = out["stdout"].as_str().unwrap();
        assert_eq!(out["isolation"], "bubblewrap");
        assert!(!base.path().join("x").exists());
        assert!(stdout.contains("home-write-fails"), "{out}");
        assert!(stdout.contains("home-hidden"), "{out}");
        assert!(stdout.contains("copy-hidden"), "{out}");
        assert!(stdout.contains("/nonexistent"), "{out}");
        assert!(!stdout.contains("API_KEY"), "{out}");
        assert_eq!(
            std::fs::read_to_string(canonical.join("inside.txt")).unwrap(),
            "in\n"
        );
        let notice = out["notice"].as_str().unwrap();
        assert!(notice.contains("bubblewrap") && notice.contains("network is off"));
    }

    /// The container through the connector, against the host's rootless Podman: a write outside
    /// the worktree fails, one inside works, and a command past its limit leaves no container.
    /// Skipped where Podman cannot be reached or the image is not already here (a test never
    /// downloads one).
    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn a_task_command_in_podman_writes_only_its_worktree() {
        use cortex_machines::task_shell::{PrefixRunner, Runner, DEFAULT_IMAGE};
        let Some(prefix) = crate::chat::workbench::podman_prefix() else {
            return;
        };
        let runner = PrefixRunner(prefix);
        let here = |args: &[&str]| {
            runner
                .podman(args, Duration::from_secs(30))
                .is_ok_and(|f| f.ok)
        };
        if !here(&["image", "exists", DEFAULT_IMAGE]) {
            return;
        }
        // Under the user's cache, so the host's Podman sees the same path from a toolbox.
        let cache = std::path::PathBuf::from(std::env::var("HOME").unwrap()).join(".cache");
        let tree = tempfile::Builder::new()
            .prefix("cortex-bash-test")
            .tempdir_in(&cache)
            .unwrap();
        let base = tempfile::tempdir_in(&cache).unwrap();
        let connector = with_places(BashConnector::new(false, Vec::new()), base.path());
        let backends = isolation::Backends {
            podman: Some(prefix.to_vec()),
            ..Default::default()
        };
        let scope = task_scope(tree.path(), Network::Off);
        let result = connector
            .run_task_command_with(
                write_probe(base.path(), "echo y > /x || echo root-write-fails"),
                &scope,
                &backends,
            )
            .await;
        if matches!(&result, Err(ToolError::AccessDenied(m)) if m.contains("cannot be isolated")) {
            eprintln!("SKIP: container unavailable; probe refused");
            return;
        }
        let out = result.unwrap();
        assert!(!base.path().join("x").exists());
        assert_eq!(out["isolation"], "container", "{out}");
        let stdout = out["stdout"].as_str().unwrap();
        assert!(
            stdout.contains("home-write-fails") && stdout.contains("root-write-fails"),
            "{out}"
        );
        assert_eq!(
            std::fs::read_to_string(tree.path().join("inside.txt")).unwrap(),
            "in\n"
        );
        // The workbench image when built, else the plain one, which says so once. So does the
        // app's own Git, which no container isolates.
        let notice = out["notice"].as_str().unwrap();
        assert!(notice.contains("the app's own Git"), "{out}");
        let built = here(&["image", "exists", &crate::chat::workbench::image_tag()]);
        assert_eq!(notice.contains("plain Fedora image"), !built, "{out}");
        // A tool the image lacks: exit 127 and one hint, so the model does not loop.
        let missing = connector
            .run_task_command_with(
                json!({ "command": "no-such-tool-r69 --version" }),
                &scope,
                &backends,
            )
            .await
            .unwrap();
        assert_eq!(missing["exit_code"], 127, "{missing}");
        assert!(
            missing["hint"].as_str().unwrap().contains("Do not retry"),
            "{missing}"
        );
        assert!(missing.get("notice").is_none(), "said once: {missing}");
        // Past its limit: the error, and the container is gone. Other test runs on this
        // computer may share the host's Podman, so only containers that were not there before
        // and do not go away on their own count as left behind.
        let task_containers = || {
            let out = std::process::Command::new(&prefix[0])
                .args(&prefix[1..])
                .args([
                    "ps",
                    "--all",
                    "--filter",
                    "name=cortex-task-",
                    "--format",
                    "{{.Names}}",
                ])
                .output()
                .unwrap();
            String::from_utf8_lossy(&out.stdout)
                .lines()
                .map(str::to_owned)
                .collect::<std::collections::BTreeSet<String>>()
        };
        let before = task_containers();
        let late = connector
            .run_task_command_with(
                json!({ "command": "sleep 60", "timeout": 3000 }),
                &scope,
                &backends,
            )
            .await;
        assert!(
            matches!(&late, Err(ToolError::ExecutionFailed(m)) if m.contains("timed out")),
            "{late:?}"
        );
        let mut left_behind = Vec::new();
        for _ in 0..30 {
            left_behind = task_containers().difference(&before).cloned().collect();
            if left_behind.is_empty() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
        assert!(left_behind.is_empty(), "{left_behind:?}");
        // Nothing of the environment files is left either.
        let left = std::fs::read_dir(base.path().join("cache").join("task-shell")).unwrap();
        let left = left.flatten().map(|entry| entry.file_name());
        let left: Vec<_> = left
            .filter(|name| name.to_string_lossy().ends_with(".env"))
            .collect();
        assert!(left.is_empty(), "{left:?}");
    }
}
