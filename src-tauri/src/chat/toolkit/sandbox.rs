//! Code execution: the model runs Python, JavaScript or shell code in a workspace of its own.
//!
//! Each conversation has a workspace folder, so files one run writes (a CSV, a chart) are there
//! for the next and for the user. Runs are isolated with bubblewrap where it is available: a run
//! sees the programs and system files it needs and its own folder, the network is off and only
//! the workspace is writable. Without it, the run still gets a cleared environment (no API keys)
//! and a time limit, and the user approves each run unless they allowed them all.

use crate::chat::error::ChatError;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant, SystemTime};

use serde::Serialize;
use serde_json::{json, Value};

use crate::chat::store::{chat_dir, valid_id};
use crate::chat::workbench::Bench;
use crate::support::child::{gone, keep_sandbox};
use crate::support::folder::{is_link, Folder};
use cortex_kernel::approval::ApprovalMode;
use cortex_kernel::tool::{ChatTool, Outcome};
use cortex_machines::task_shell::Keeper;

mod files;
mod limits;
mod mounts;
#[cfg(feature = "media-extra")]
pub(in crate::chat) mod render;
mod serving;
pub(in crate::chat) use files::Workspace;
use limits::*;
pub(crate) use mounts::command_mounts;
pub(crate) use serving::*;

pub const RUN_CODE: &str = "run_code";

/// Seconds a run may take unless the model asks for more, and the most it may ask for: long
/// enough for real work such as a Blender render or a build, which the model asks for by name.
const DEFAULT_TIMEOUT: u64 = 30;
const MAX_TIMEOUT: u64 = 600;
/// Characters kept of each output stream (its end, which matters when a run fails). A long
/// output is saved whole by the engine and shown to the model by its start and end.
const OUTPUT_CHARS: usize = 300_000;
/// Files listed back to the model after a run.
const MAX_FILES: usize = 40;

fn settings_path(config_dir: &Path) -> PathBuf {
    chat_dir(config_dir).join("sandbox.json")
}

/// Whether code runs without asking: "Always allow" on a run, or the switch in Settings. Saved
/// in `chat/sandbox.json`, read on each run.
pub(crate) fn always_allowed(config_dir: &Path) -> bool {
    crate::chat::at_rest::read_to_string(settings_path(config_dir))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v.get("alwaysAllow").and_then(Value::as_bool))
        .unwrap_or(false)
}

pub(in crate::chat) fn set_always_allowed(
    config_dir: &Path,
    allowed: bool,
) -> Result<(), ChatError> {
    crate::chat::store::write_json(
        &settings_path(config_dir),
        &json!({ "alwaysAllow": allowed }),
    )?;
    Ok(())
}

struct Language {
    name: &'static str,
    programs: &'static [&'static str],
    ext: &'static str,
}

const LANGUAGES: &[Language] = &[
    Language {
        name: "python",
        programs: &["python3", "python"],
        ext: "py",
    },
    Language {
        name: "javascript",
        programs: &["node", "deno", "bun"],
        ext: "js",
    },
    Language {
        name: "bash",
        programs: &["bash", "sh"],
        ext: "sh",
    },
];

pub(in crate::chat) fn find_program(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path).find_map(|dir| {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
        let exe = dir.join(format!("{name}.exe"));
        exe.is_file().then_some(exe)
    })
}

/// The interpreters on this machine, by language.
fn interpreters() -> &'static HashMap<&'static str, PathBuf> {
    static FOUND: OnceLock<HashMap<&'static str, PathBuf>> = OnceLock::new();
    FOUND.get_or_init(|| {
        LANGUAGES
            .iter()
            .filter_map(|l| {
                l.programs
                    .iter()
                    .find_map(|p| find_program(p))
                    .map(|path| (l.name, path))
            })
            .collect()
    })
}

/// What separates a run from the rest of the computer, besides what it sees.
const ISOLATION: [&str; 3] = ["--unshare-all", "--die-with-parent", "--new-session"];

/// Whether bubblewrap runs here (it needs user namespaces, which some systems turn off).
pub(crate) fn bubblewrap() -> Option<&'static PathBuf> {
    static BWRAP: OnceLock<Option<PathBuf>> = OnceLock::new();
    BWRAP
        .get_or_init(|| {
            if !cfg!(target_os = "linux") {
                return None;
            }
            let bwrap = find_program("bwrap")?;
            // The probe mounts what a real run mounts: some hosts (containers, CI runners) let
            // bubblewrap start but refuse a fresh /dev or /proc, and there a run would fail
            // every time. Such a host, or one whose system folders are not where a run looks for
            // them, counts as having no sandbox, so code asks before it runs.
            let mounts = mounts::probe(&mounts::Host::here()).ok()?;
            let works = std::process::Command::new(&bwrap)
                .args(mounts)
                .args(ISOLATION)
                .args(["--", "true"])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|s| s.success());
            works.then_some(bwrap)
        })
        .as_ref()
}

/// The languages a run may use, for the tool description; empty when none is installed.
pub(in crate::chat) fn languages() -> Vec<&'static str> {
    LANGUAGES
        .iter()
        .map(|l| l.name)
        .filter(|n| interpreters().contains_key(n))
        .collect()
}

/// Whether `run_code` runs isolated here: in the workbench container, or under bubblewrap. Where
/// it does not (macOS, Windows, a Linux without user namespaces), code runs on the user's machine,
/// and every run asks first.
pub(in crate::chat) fn isolated(bench: &Bench, config_dir: &Path) -> bool {
    #[cfg(test)]
    if unsandboxed_here(config_dir) {
        return false;
    }
    bubblewrap().is_some()
        || (crate::chat::workbench::enabled(config_dir)
            && matches!(
                crate::chat::workbench::status_now(bench),
                Some(crate::chat::workbench::Status::Ready { .. })
            ))
}

#[cfg(test)]
fn unsandboxed_here(config_dir: &Path) -> bool {
    unsandboxed_for_test()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .iter()
        .any(|d| d == config_dir)
}

/// Data folders whose runs a test treats as unsandboxed, as on a machine without bubblewrap.
#[cfg(test)]
pub(crate) fn unsandboxed_for_test() -> &'static std::sync::Mutex<Vec<PathBuf>> {
    static DIRS: OnceLock<std::sync::Mutex<Vec<PathBuf>>> = OnceLock::new();
    DIRS.get_or_init(Default::default)
}

/// What a `run_code` call needs before it runs.
#[derive(Debug, PartialEq)]
pub enum CodeGate {
    Refuse(&'static str),
    /// Ask the user, with the reason when there is one beyond the mode.
    Ask(Option<&'static str>),
    Run,
}

pub(in crate::chat) use crate::chat::approval::UNSANDBOXED;

impl CodeGate {
    pub(in crate::chat) fn check_auto(self, mode: ApprovalMode, input: &Value) -> Self {
        if self == Self::Run && mode == ApprovalMode::Auto {
            if let Some(reason) = cortex_kernel::approval::command_risk(input) {
                return Self::Ask(Some(reason));
            }
        }
        self
    }
}

/// The kernel's second tier for native code: isolated runs follow the approval mode; a run that
/// would not be isolated always asks, whatever the mode, and never runs unattended. A scheduled
/// run that `pauses` for approval (R6.19) asks on a card instead of refusing, as its task promises.
pub(in crate::chat) fn code_gate(
    mode: ApprovalMode,
    isolated: bool,
    always_allowed: bool,
    pauses: bool,
) -> CodeGate {
    match mode {
        ApprovalMode::Unattended | ApprovalMode::Autonomous if pauses && !isolated => {
            CodeGate::Ask(Some(UNSANDBOXED))
        }
        ApprovalMode::Unattended if pauses && always_allowed => CodeGate::Run,
        ApprovalMode::Unattended if pauses => CodeGate::Ask(None),
        ApprovalMode::Unattended => CodeGate::Refuse(
            "This scheduled run may not run code; the user can allow changes for this task.",
        ),
        ApprovalMode::Plan => {
            CodeGate::Refuse("Plan mode: code is not run yet. Put this step in your plan instead.")
        }
        ApprovalMode::Autonomous if !isolated => CodeGate::Refuse(
            "This code would run on this computer without a sandbox, and nobody is watching this \
             run to approve it. Describe what you would have run instead.",
        ),
        _ if !isolated => CodeGate::Ask(Some(UNSANDBOXED)),
        ApprovalMode::Autonomous | ApprovalMode::Auto => CodeGate::Run,
        _ if always_allowed => CodeGate::Run,
        _ => CodeGate::Ask(None),
    }
}

/// The `run_code` tool, when an interpreter is installed (or the workbench is ready).
#[cfg(test)]
pub(crate) fn definition(bench: &Bench, config_dir: &Path) -> Option<ChatTool> {
    definition_with(bench, crate::chat::workbench::enabled(config_dir))
}

/// [`definition`], with whether the workbench is turned on already known.
pub(crate) fn definition_with(bench: &Bench, workbench_on: bool) -> Option<ChatTool> {
    // The workbench is checked in the background the first time; until then, and wherever it is
    // off or not built, runs use what this machine has.
    let bench = if workbench_on {
        match crate::chat::workbench::status_now(bench) {
            Some(crate::chat::workbench::Status::Ready { gpu }) => Some(gpu),
            None => {
                let bench = bench.clone();
                tauri::async_runtime::spawn(async move {
                    crate::chat::workbench::status(&bench).await;
                });
                None
            }
            _ => None,
        }
    } else {
        None
    };
    let langs: Vec<&str> = if bench.is_some() {
        LANGUAGES.iter().map(|l| l.name).collect()
    } else {
        languages()
    };
    if langs.is_empty() {
        return None;
    }
    let isolation = match bench {
        Some(gpu) => crate::chat::workbench::description(gpu),
        None if bubblewrap().is_some() => "It runs isolated: no network, the user's files are hidden, and only the workspace is writable.".to_string(),
        None => "It runs on the user's machine with a cleared environment.".to_string(),
    };
    Some(ChatTool {
        name: RUN_CODE.into(),
        description: format!(
            "Run code and get its output: for calculations, data analysis, parsing files, \
             converting formats and making charts. Runs in this conversation's workspace folder, \
             which keeps files between runs; save charts or results there as files (for Python \
             charts, matplotlib with plt.savefig('chart.png')) and they are shown to the user. \
             An app or page for the user goes in `canvas`, not here: files left here do not open. \
             Print what you need to see. {isolation} Languages: {}.",
            langs.join(", ")
        ),
        parameters: json!({
            "type": "object",
            "properties": {
                "language": { "type": "string", "enum": langs },
                "code": { "type": "string", "description": "The complete program." },
                "timeout_seconds": { "type": "integer", "minimum": 1, "maximum": MAX_TIMEOUT, "default": DEFAULT_TIMEOUT, "description": "Raise it for long jobs (a render, a build, a large dataset)." }
            },
            "required": ["language", "code"]
        }),
        connector_id: None,
        tool_name: RUN_CODE.into(),
        read_only: false,
    })
}

/// A conversation's workspace folder.
pub(in crate::chat) fn workspace(
    config_dir: &Path,
    conversation_id: &str,
) -> Result<PathBuf, ChatError> {
    if !valid_id(conversation_id) {
        return Err(ChatError::Invalid("invalid conversation id".into()));
    }
    Ok(chat_dir(config_dir).join("sandbox").join(conversation_id))
}

#[derive(Debug, Serialize)]
struct FileInfo {
    name: String,
    bytes: u64,
    /// Written or changed by this run.
    new: bool,
}

fn snapshot(dir: &Path) -> HashMap<String, (u64, Option<SystemTime>)> {
    walkdir::WalkDir::new(dir)
        .max_depth(3)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_file())
        .filter_map(|e| {
            let rel = e
                .path()
                .strip_prefix(dir)
                .ok()?
                .to_string_lossy()
                .replace('\\', "/");
            if rel.starts_with('.') {
                return None;
            }
            let meta = e.metadata().ok()?;
            Some((rel, (meta.len(), meta.modified().ok())))
        })
        .collect()
}

fn tail(text: &[u8]) -> String {
    let text = String::from_utf8_lossy(text);
    let count = text.chars().count();
    if count <= OUTPUT_CHARS {
        return text.into_owned();
    }
    let kept: String = text.chars().skip(count - OUTPUT_CHARS).collect();
    format!(
        "[… {} earlier characters cut]\n{kept}",
        count - OUTPUT_CHARS
    )
}

/// Runs `code`, returning a JSON report of its exit, output and files.
/// An agent's own environment (Osaurus's machine per agent): a home folder that keeps its files
/// and installed packages across all its chats, apart from other agents', and, when the user
/// allows it, the network (to install packages).
#[derive(Debug, Clone, PartialEq)]
pub struct AgentEnv {
    pub home: PathBuf,
    pub network: bool,
}

/// The environment of agent `id`, made on first use.
pub(in crate::chat) fn agent_env(
    config_dir: &Path,
    id: &str,
    network: bool,
) -> Result<AgentEnv, ChatError> {
    if !valid_id(id) {
        return Err(ChatError::Invalid("invalid agent id".into()));
    }
    let home = chat_dir(config_dir).join("agent-envs").join(id);
    let folder = std::fs::create_dir_all(&home)
        .and_then(|()| home.canonicalize())
        .and_then(|real| Folder::open(&real))
        .map_err(ChatError::internal)?;
    match folder.make_folders(Path::new(".local/bin")) {
        // The home is the agent's: a link it put there stays, and nothing is made through it.
        Err(e) if !is_link(&e) => return Err(ChatError::internal(e)),
        _ => {}
    }
    Ok(AgentEnv { home, network })
}

/// Forgets an agent's environment: its files and packages.
pub(in crate::chat) fn reset_agent_env(config_dir: &Path, id: &str) -> Result<(), ChatError> {
    if !valid_id(id) {
        return Err(ChatError::Invalid("invalid agent id".into()));
    }
    match std::fs::remove_dir_all(chat_dir(config_dir).join("agent-envs").join(id)) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(ChatError::Invalid(e.to_string())),
    }
}

pub async fn run(bench: &Bench, config_dir: &Path, conversation_id: &str, args: &Value) -> Outcome {
    run_in(bench, config_dir, conversation_id, args, None).await
}

/// Runs code in the conversation's workspace, inside an agent's environment when given.
pub(in crate::chat) async fn run_in(
    bench: &Bench,
    config_dir: &Path,
    conversation_id: &str,
    args: &Value,
    env: Option<&AgentEnv>,
) -> Outcome {
    let err = |text: String| Outcome {
        text,
        is_error: true,
    };
    let language = language_of(args);
    let Some(code) = args
        .get("code")
        .and_then(Value::as_str)
        .filter(|c| !c.trim().is_empty())
    else {
        return err("Give the code to run.".into());
    };
    let Some(lang) = LANGUAGES.iter().find(|l| l.name == language) else {
        return err(format!(
            "Unknown language `{language}`. Use one of: {}.",
            languages().join(", ")
        ));
    };
    // In the workbench (when it is on and built) the image has every language.
    let bench = crate::chat::workbench::ready(bench, config_dir).await;
    let program = interpreters().get(lang.name);
    if bench.is_none() && program.is_none() {
        return err(format!("{} is not installed on this computer.", lang.name));
    }
    let timeout = args
        .get("timeout_seconds")
        .and_then(Value::as_u64)
        .unwrap_or(DEFAULT_TIMEOUT)
        .clamp(1, MAX_TIMEOUT);
    let dir = match workspace(config_dir, conversation_id) {
        Ok(d) => d,
        Err(e) => return err(e.to_string()),
    };
    let files = match Workspace::open(config_dir, conversation_id) {
        Ok(files) => files,
        Err(e) => return err(format!("Could not create the workspace: {e}")),
    };
    let cell = format!(".cell.{}", lang.ext);
    if let Err(e) = files.save(&cell, code.as_bytes()) {
        return err(format!("Could not write the program: {e}"));
    }
    let before = snapshot(&dir);

    let run_name = format!("cortex-run-{}", uuid::Uuid::new_v4().simple());
    // Gone when this ends, however it ends.
    let env_file = match bench.map(|_| crate::chat::workbench::env_file(config_dir)) {
        Some(Err(e)) => return err(format!("Could not prepare the run: {e}")),
        Some(Ok(file)) => Some(file),
        None => None,
    };
    let Ready {
        isolated,
        mut command,
        keeper,
    } = match run_command(
        lang,
        program,
        bench.zip(env_file.as_deref()),
        &RunFiles {
            dir: &dir,
            script: &dir.join(&cell),
            name: &run_name,
        },
        timeout,
        env,
    ) {
        Ok(built) => built,
        Err(e) => return err(e.to_string()),
    };
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    if keeper.is_none() {
        command.stdin(Stdio::null()).kill_on_drop(true);
        crate::support::child::without_open_files(&mut command);
    }
    // The workbench's container has limits of its own.
    #[cfg(target_os = "linux")]
    let memory_limit = bench.is_none().then(|| {
        let bytes = memory_limit();
        limit_memory(&mut command, bytes);
        bytes
    });
    #[cfg(not(target_os = "linux"))]
    let memory_limit: Option<u64> = None;

    let started = Instant::now();
    let child = match command.spawn() {
        Ok(c) => c,
        Err(e) => return err(format!("Could not start {}: {e}", lang.name)),
    };
    drop(command);
    // A workbench run stops itself (`timeout` inside the container); the wait here allows for
    // the container starting and stopping.
    let limit = if bench.is_some() {
        timeout + 60
    } else {
        timeout
    };
    let (exit_code, stdout, stderr, timed_out) =
        match tokio::time::timeout(Duration::from_secs(limit), child.wait_with_output()).await {
            Ok(Ok(out)) => (
                out.status.code(),
                tail(&out.stdout),
                tail(&out.stderr),
                // `timeout` exits with 124 when it stopped the program.
                bench.is_some() && out.status.code() == Some(124),
            ),
            Ok(Err(e)) => return err(format!("The run failed: {e}")),
            // Dropping the future kills the process; an isolated one is ended below.
            Err(_) => (None, String::new(), String::new(), true),
        };
    if let Some(keeper) = &keeper {
        match timed_out {
            true => keeper.stop(),
            false => keeper.ended(),
        }
        gone(keeper).await;
    }
    let _ = files.remove(&cell);
    // Earlier versions kept the workbench's environment here.
    let _ = files.remove(".cell.env");

    let files = changed_files(&before, &snapshot(&dir));

    let report = json!({
        "language": lang.name,
        "exit_code": exit_code,
        "timed_out": timed_out,
        "seconds": (started.elapsed().as_millis() as f64 / 1000.0),
        "stdout": stdout,
        "stderr": stderr,
        "files": files,
        "isolated": isolated,
        "workbench": bench.is_some(),
        "gpu": bench == Some(true),
        "memory_limit_mb": memory_limit.map(|bytes| bytes >> 20),
    });
    let failed = timed_out || exit_code != Some(0);
    let mut text = serde_json::to_string_pretty(&report).unwrap_or_default();
    if timed_out {
        text.push_str(&format!("\n\nThe run was stopped after {timeout} seconds."));
    }
    Outcome {
        text,
        is_error: failed,
    }
}

/// Where a run's files are: its workspace and the program; and the name its container gets.
struct RunFiles<'a> {
    dir: &'a Path,
    script: &'a Path,
    name: &'a str,
}

/// A program's command, whether it runs isolated, and what ends it then.
struct Ready {
    isolated: bool,
    command: tokio::process::Command,
    keeper: Option<Arc<Keeper>>,
}

/// The command that runs the program: in the workbench's container when it is ready, else under
/// bubblewrap where there is one, else on this machine as it is. Its environment is cleared and
/// set for the run. `bench` is whether the workbench's GPU works, and
/// the file its container's environment goes in.
fn run_command(
    lang: &Language,
    program: Option<&PathBuf>,
    bench: Option<(bool, &Path)>,
    files: &RunFiles<'_>,
    timeout: u64,
    env: Option<&AgentEnv>,
) -> Result<Ready, ChatError> {
    let RunFiles {
        dir,
        script,
        name: run_name,
    } = *files;
    let (mut command, keeper) = if let Some((gpu, env_file)) = bench {
        let interpreter = match lang.name {
            "python" => "python3",
            "javascript" => "node",
            _ => "bash",
        };
        let run = crate::chat::workbench::Run {
            workspace: dir,
            agent_home: env.map(|e| e.home.as_path()),
            network: env.is_some_and(|e| e.network),
            gpu,
            interpreter,
            script,
            timeout_seconds: timeout,
            env_file,
            name: run_name,
        };
        match crate::chat::workbench::command(&run) {
            Some(started) => {
                let (command, keeper) = started.map_err(ChatError::internal)?;
                (command, Some(keeper))
            }
            None => {
                return Err(ChatError::Invalid(
                    "The agent workbench cannot be reached.".into(),
                ))
            }
        }
    } else {
        let program = program.expect("checked above");
        match bubblewrap() {
            Some(bwrap) => {
                let (command, keeper) = bubblewrap_command(bwrap, program, dir, script, env)?;
                (command, Some(keeper))
            }
            None => {
                let mut c = tokio::process::Command::new(program);
                c.arg(script).current_dir(dir);
                (c, None)
            }
        }
    };
    let isolated = keeper.is_some();
    let mut vars = run_vars(dir, env, bench.is_some(), isolated);
    // Vault secrets granted to the chat's agent (also reaching the user's own tools).
    vars.extend(crate::chat::vault::current());
    if let Some((_, env_file)) = bench {
        // The container gets them from a file; Podman itself keeps its own environment.
        if let Err(e) = crate::chat::workbench::write_env_file(env_file, &vars) {
            return Err(ChatError::Invalid(format!(
                "Could not prepare the run: {e}"
            )));
        }
    } else {
        command.env_clear().envs(vars);
        if bubblewrap().is_some() && task_scope().is_some() {
            for var in SCOPE_VARS {
                if let Some(value) = std::env::var_os(var) {
                    command.env(var, value);
                }
            }
        }
        #[cfg(windows)]
        for key in ["SYSTEMROOT", "WINDIR", "COMSPEC", "PATHEXT"] {
            if let Some(v) = std::env::var_os(key) {
                command.env(key, v);
            }
        }
    }
    Ok(Ready {
        isolated,
        command,
        keeper,
    })
}

/// The language a run asks for, by the names models use for it.
pub(in crate::chat) fn language_of(args: &Value) -> String {
    let language = args
        .get("language")
        .and_then(Value::as_str)
        .unwrap_or("python")
        .to_ascii_lowercase();
    match language.as_str() {
        "py" | "python3" => "python".to_string(),
        "js" | "node" | "typescript" => "javascript".to_string(),
        "sh" | "shell" => "bash".to_string(),
        _ => language,
    }
}

/// The run under bubblewrap: it sees the programs and system files it needs ([`mounts`]) and its
/// own folder, and only that folder (and the agent's home) is writable. No network unless the
/// agent's environment allows it.
fn bubblewrap_command(
    bwrap: &Path,
    program: &Path,
    dir: &Path,
    script: &Path,
    env: Option<&AgentEnv>,
) -> Result<(tokio::process::Command, Arc<Keeper>), ChatError> {
    let others: Vec<&Path> = interpreters().values().map(PathBuf::as_path).collect();
    let mounts = mounts::for_run(&mounts::Host::here(), program, &others, dir, env)?;
    // Where a systemd user session can hold it, the run gets a scope of its own with a
    // cap on its processes and threads, so a fork bomb stops at the cap.
    let (mut c, keeper) = in_scope(bwrap, MAX_TASKS)?;
    c.args(&mounts.args).arg("--chdir").arg(dir).args(ISOLATION);
    if env.is_some_and(|e| e.network) {
        c.arg("--share-net");
    }
    c.arg("--").arg(&mounts.program).arg(script);
    Ok((c, keeper))
}

/// Bubblewrap without its arguments yet, in a scope with a cap on its processes and threads where
/// there is one, and what ends its sandbox.
fn in_scope(
    bwrap: &Path,
    max_tasks: u32,
) -> Result<(tokio::process::Command, Arc<Keeper>), ChatError> {
    let mut c = match task_scope() {
        Some(systemd_run) => {
            let mut c = tokio::process::Command::new(systemd_run);
            c.args(scope_args(max_tasks)).arg(bwrap);
            // systemd-run needs the session bus; the program inside does not get it.
            for var in SCOPE_VARS {
                c.args(["--unsetenv", var]);
            }
            c
        }
        None => tokio::process::Command::new(bwrap),
    };
    let keeper = keep_sandbox(&mut c, None).map_err(ChatError::internal)?;
    Ok((c, keeper))
}

/// The environment a run gets, cleared of the app's own: where to install, a plain locale, and
/// output that is not buffered or coloured.
fn run_vars(
    dir: &Path,
    env: Option<&AgentEnv>,
    in_workbench: bool,
    isolated: bool,
) -> Vec<(String, String)> {
    let home = env.map_or_else(|| dir.to_path_buf(), |e| e.home.clone());
    // Inside the workbench, the image's own programs; here, this machine's.
    let base_path = if in_workbench {
        std::ffi::OsString::from("/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin")
    } else {
        std::env::var_os("PATH").unwrap_or_default()
    };
    let path = match env {
        // The agent's own installed commands come first.
        Some(e) => {
            let mut p = std::ffi::OsString::from(e.home.join(".local").join("bin"));
            p.push(if cfg!(windows) { ";" } else { ":" });
            p.push(&base_path);
            p
        }
        None => base_path,
    };
    let text = |p: &Path| p.to_string_lossy().into_owned();
    vec![
        ("PATH".into(), path.to_string_lossy().into_owned()),
        ("HOME".into(), text(&home)),
        ("PYTHONUSERBASE".into(), text(&home.join(".local"))),
        (
            "PIP_USER".into(),
            if env.is_some() { "1" } else { "0" }.into(),
        ),
        ("NPM_CONFIG_PREFIX".into(), text(&home.join(".local"))),
        (
            "TMPDIR".into(),
            if isolated {
                "/tmp".into()
            } else {
                text(&std::env::temp_dir())
            },
        ),
        ("LANG".into(), "C.UTF-8".into()),
        ("MPLBACKEND".into(), "Agg".into()),
        ("PYTHONDONTWRITEBYTECODE".into(), "1".into()),
        ("PYTHONUNBUFFERED".into(), "1".into()),
        ("NO_COLOR".into(), "1".into()),
    ]
}

/// The workspace's files after a run, the new and changed first.
fn changed_files(
    before: &HashMap<String, (u64, Option<SystemTime>)>,
    after: &HashMap<String, (u64, Option<SystemTime>)>,
) -> Vec<FileInfo> {
    let mut files: Vec<FileInfo> = after
        .iter()
        .map(|(name, (bytes, modified))| FileInfo {
            name: name.clone(),
            bytes: *bytes,
            new: before
                .get(name)
                .is_none_or(|(b, m)| b != bytes || m != modified),
        })
        .collect();
    files.sort_by(|a, b| b.new.cmp(&a.new).then(a.name.cmp(&b.name)));
    files.truncate(MAX_FILES);
    files
}

fn dirs_home() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute() && p != Path::new("/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn runs_code_in_the_workspace_and_lists_its_files() {
        if !languages().contains(&"python") {
            // In CI the runner has Python, so a skip there would hide a failure.
            assert!(
                std::env::var_os("CI").is_none(),
                "CI needs Python for this test"
            );
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let out = run(&Bench::default(), dir.path(), "conv", &json!({
            "language": "python",
            "code": "import os\nopen('out.csv','w').write('a,b\\n1,2\\n')\nprint(sum(range(10)))\nprint('KEY' in ''.join(os.environ))"
        }))
        .await;
        assert!(!out.is_error, "{}", out.text);
        let report: Value = serde_json::from_str(&out.text).unwrap();
        assert_eq!(report["stdout"], "45\nFalse\n");
        assert_eq!(report["files"][0]["name"], "out.csv");
        assert_eq!(report["files"][0]["new"], true);
        // The program file itself is not left behind.
        assert!(!workspace(dir.path(), "conv")
            .unwrap()
            .join(".cell.py")
            .exists());

        let served = serve_range(dir.path(), "conv/out.csv", None);
        assert_eq!(served.status(), 200);
        assert_eq!(served.body(), b"a,b\n1,2\n");
        assert_eq!(
            serve_range(dir.path(), "conv/../conv/out.csv", None).status(),
            404
        );
        assert_eq!(serve_range(dir.path(), "../x/out.csv", None).status(), 404);

        let failed = run(
            &Bench::default(),
            dir.path(),
            "conv",
            &json!({ "language": "python", "code": "raise SystemExit(3)" }),
        )
        .await;
        assert!(failed.is_error);
        let slow = run(&Bench::default(), dir.path(), "conv", &json!({ "language": "python", "code": "import time\ntime.sleep(5)", "timeout_seconds": 1 })).await;
        assert!(slow.is_error && slow.text.contains("\"timed_out\": true"));
    }

    #[test]
    fn decodes_file_names() {
        assert_eq!(percent_decode("my%20chart.png"), "my chart.png");
        assert_eq!(percent_decode("100%"), "100%");
    }
}

#[cfg(test)]
mod gate_tests {
    use super::*;

    #[test]
    fn auto_allows_isolated_node_reads_but_checks_destructive_code() {
        let auto = ApprovalMode::Auto;
        let gate = |code: &str| {
            code_gate(auto, true, false, false).check_auto(auto, &serde_json::json!({"code":code}))
        };
        assert_eq!(
            gate("node <<'EOF'\nrequire('fs').readFileSync('game.js')\nEOF"),
            CodeGate::Run
        );
        assert_eq!(
            gate("node -e \"require('fs').readFileSync('game.js')\""),
            CodeGate::Run
        );
        assert!(matches!(gate("rm -rf game"), CodeGate::Ask(Some(_))));
    }

    /// Native code without a sandbox (macOS, Windows, no user namespaces) always asks, in Auto
    /// too, and never runs unwatched; isolated runs follow the mode.
    #[test]
    fn code_runs_unsandboxed_only_with_the_user() {
        use ApprovalMode::*;
        assert!(matches!(
            code_gate(Autonomous, false, true, false),
            CodeGate::Refuse(_)
        ));
        assert_eq!(
            code_gate(Auto, false, true, false),
            CodeGate::Ask(Some(UNSANDBOXED))
        );
        assert_eq!(
            code_gate(Ask, false, true, false),
            CodeGate::Ask(Some(UNSANDBOXED))
        );
        assert_eq!(code_gate(Autonomous, true, false, false), CodeGate::Run);
        assert_eq!(code_gate(Ask, true, true, false), CodeGate::Run);
        assert_eq!(code_gate(Ask, true, false, false), CodeGate::Ask(None));
        assert!(matches!(
            code_gate(Unattended, true, true, false),
            CodeGate::Refuse(_)
        ));
        assert!(matches!(
            code_gate(Plan, false, true, false),
            CodeGate::Refuse(_)
        ));
    }

    /// U2-01: a scheduled run whose task says "pause and tell me" asks before running code, never
    /// refuses; unsandboxed code asks with its reason, even when the task allows changes.
    #[test]
    fn a_paused_scheduled_run_asks_before_running_code() {
        use ApprovalMode::*;
        assert_eq!(
            code_gate(Unattended, true, false, true),
            CodeGate::Ask(None)
        );
        assert_eq!(code_gate(Unattended, true, true, true), CodeGate::Run);
        assert_eq!(
            code_gate(Unattended, false, true, true),
            CodeGate::Ask(Some(UNSANDBOXED))
        );
        assert_eq!(
            code_gate(Autonomous, false, true, true),
            CodeGate::Ask(Some(UNSANDBOXED))
        );
        assert_eq!(code_gate(Autonomous, true, false, true), CodeGate::Run);
        // Plan mode still describes instead of running, paused or not.
        assert!(matches!(
            code_gate(Plan, true, true, true),
            CodeGate::Refuse(_)
        ));
    }
}

#[cfg(all(test, target_os = "linux"))]
mod limit_tests {
    use super::*;

    /// With a user scope, a run cannot start more than its share of processes.
    #[tokio::test]
    async fn a_run_in_a_scope_cannot_start_unbounded_processes() {
        let (Some(_), true) = (task_scope(), languages().contains(&"bash")) else {
            return;
        };
        if bubblewrap().is_none() {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let out = run(
            &Bench::default(),
            dir.path(),
            "conv",
            &json!({
                "language": "bash",
                "code": "for i in $(seq 1 400); do sleep 5 & done 2>/dev/null; jobs -r | wc -l; kill $(jobs -p) 2>/dev/null; true"
            }),
        )
        .await;
        let report: Value = serde_json::from_str(&out.text).unwrap();
        let started: u32 = report["stdout"]
            .as_str()
            .unwrap()
            .trim()
            .parse()
            .unwrap_or(0);
        assert!(started < MAX_TASKS, "{started} processes started");
        // The session bus that systemd-run needed does not reach the program.
        let env = run(
            &Bench::default(),
            dir.path(),
            "conv",
            &json!({ "language": "bash", "code": "echo \"${DBUS_SESSION_BUS_ADDRESS:-none} ${XDG_RUNTIME_DIR:-none}\"" }),
        )
        .await;
        let report: Value = serde_json::from_str(&env.text).unwrap();
        assert_eq!(report["stdout"].as_str().unwrap().trim(), "none none");
    }

    /// The user's runtime folder (Podman's socket, the session bus) is not there under
    /// bubblewrap: a read-only mount would still let the run connect to them.
    #[tokio::test]
    async fn a_run_cannot_reach_the_users_sockets() {
        if bubblewrap().is_none() || !languages().contains(&"bash") {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let out = run(
            &Bench::default(),
            dir.path(),
            "conv",
            &json!({ "language": "bash", "code": "ls -A /run/user | wc -l" }),
        )
        .await;
        let report: Value = serde_json::from_str(&out.text).unwrap();
        assert_eq!(report["stdout"].as_str().unwrap().trim(), "0", "{report}");
    }

    #[test]
    fn a_run_gets_half_the_memory_and_at_least_a_gigabyte() {
        let limit = memory_limit();
        assert!(limit >= MIN_MEMORY);
        assert!(limit < u64::MAX / 2);
    }

    /// A program that allocates past its limit fails on its own, and one within it runs.
    #[tokio::test]
    async fn memory_beyond_the_limit_is_refused() {
        let Some(python) = interpreters().get("python").cloned() else {
            return;
        };
        let run = |megabytes: usize| {
            let mut command = tokio::process::Command::new(&python);
            command
                .arg("-c")
                .arg(format!("x = bytearray({megabytes} * 1024 * 1024)"))
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            limit_memory(&mut command, 256 << 20);
            command
        };
        assert!(run(32).status().await.unwrap().success());
        assert!(!run(512).status().await.unwrap().success());
    }
}

#[cfg(test)]
mod permission_tests {
    #[test]
    fn byte_ranges() {
        assert_eq!(super::byte_range("bytes=0-", 100), Some((0, 99)));
        assert_eq!(super::byte_range("bytes=10-19", 100), Some((10, 19)));
        assert_eq!(super::byte_range("bytes=90-500", 100), Some((90, 99)));
        assert_eq!(super::byte_range("bytes=-10", 100), Some((90, 99)));
        assert_eq!(super::byte_range("bytes=200-", 100), None);
        assert_eq!(super::byte_range("items=0-1", 100), None);
    }

    use super::*;

    #[cfg(unix)]
    #[tokio::test]
    async fn agents_keep_their_own_environment() {
        if !interpreters().contains_key("bash") {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let a = agent_env(dir.path(), "agent-a", false).unwrap();
        let b = agent_env(dir.path(), "agent-b", false).unwrap();
        let write = json!({"language": "bash", "code": "echo kept > \"$HOME/note.txt\"; echo $PYTHONUSERBASE"});
        let out = run_in(&Bench::default(), dir.path(), "chat-1", &write, Some(&a)).await;
        assert!(!out.is_error, "{}", out.text);
        assert!(out.text.contains("agent-a/.local"), "{}", out.text);
        // Another chat of the same agent sees the file; another agent does not.
        let read = json!({"language": "bash", "code": "cat \"$HOME/note.txt\" 2>/dev/null || echo missing"});
        assert!(
            run_in(&Bench::default(), dir.path(), "chat-2", &read, Some(&a))
                .await
                .text
                .contains("kept")
        );
        assert!(
            run_in(&Bench::default(), dir.path(), "chat-3", &read, Some(&b))
                .await
                .text
                .contains("missing")
        );
        reset_agent_env(dir.path(), "agent-a").unwrap();
        assert!(!a.home.exists());
        assert!(agent_env(dir.path(), "../x", false).is_err());
    }

    #[test]
    fn always_allow_is_saved() {
        let dir = tempfile::tempdir().unwrap();
        set_always_allowed(dir.path(), true).unwrap();
        let saved = crate::chat::at_rest::read_to_string(settings_path(dir.path())).unwrap();
        assert!(saved.contains("\"alwaysAllow\": true") || saved.contains("\"alwaysAllow\":true"));
        assert!(always_allowed(dir.path()));
        set_always_allowed(dir.path(), false).unwrap();
        assert!(!always_allowed(dir.path()));
    }

    #[test]
    fn always_allow_is_per_config_folder() {
        let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        assert!(!always_allowed(b.path()), "asked first, and nothing saved");
        set_always_allowed(a.path(), true).unwrap();
        assert!(always_allowed(a.path()));
        assert!(
            !always_allowed(b.path()),
            "another folder keeps its own answer"
        );
    }
}
