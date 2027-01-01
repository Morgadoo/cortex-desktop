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
use std::sync::OnceLock;
use std::time::{Duration, Instant, SystemTime};

use serde::Serialize;
use serde_json::{json, Value};

use crate::chat::store::{chat_dir, valid_id};
use crate::chat::workbench::Bench;
use crate::support::folder::{is_link, Folder};
use cortex_kernel::tool::{ChatTool, Outcome};

mod command;
mod files;
mod lent;
mod limits;
mod mounts;
#[cfg(feature = "media-extra")]
pub(in crate::chat) mod render;
mod serving;
use command::*;
pub(in crate::chat) use files::Workspace;
pub(crate) use lent::clear_what_was_left;
use lent::Lent;
pub(in crate::chat) use lent::{attached_in, Attachments, ATTACHED};
#[cfg(target_os = "linux")]
pub(in crate::chat) use limits::limit_memory_of;
use limits::*;
pub(crate) use mounts::command_mounts;
#[cfg(target_os = "linux")]
pub(in crate::chat) use mounts::git_mounts;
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
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|s| s.success());
            works.then_some(bwrap)
        })
        .as_ref()
}

/// Whether a test of isolated commands can run here. It cannot in a task of Cortex itself, which
/// is isolated already and may make no sandbox of its own; CI says that it has to be there.
#[cfg(test)]
pub(crate) fn here_for_test() -> bool {
    let here = bubblewrap().is_some();
    assert!(
        here || std::env::var("CORTEX_REQUIRE_BWRAP").as_deref() != Ok("1"),
        "Bubblewrap required but unavailable"
    );
    if !here {
        cortex_machines::testing::skipped("bubblewrap unavailable");
    }
    here
}

/// Whether bubblewrap mounts a folder that it is given open (`--bind-fd`), and not only by its
/// path. It is asked once what it can do. Blocks the first time.
pub(crate) fn mounts_open_folders() -> bool {
    static OPEN: OnceLock<bool> = OnceLock::new();
    *OPEN.get_or_init(|| {
        let help = bubblewrap().and_then(|bwrap| {
            let mut asked = std::process::Command::new(bwrap);
            asked.arg("--help").stdin(Stdio::null()).output().ok()
        });
        help.is_some_and(|out| says_it_mounts_open(&[out.stdout, out.stderr].concat()))
    })
}

fn says_it_mounts_open(help: &[u8]) -> bool {
    let help = String::from_utf8_lossy(help);
    let has = |option| help.split_whitespace().any(|word| word == option);
    has("--bind-fd") && has("--ro-bind-fd")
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

/// Python's packages here, asked once, and the advice on charts that goes with them. Nothing is
/// known off Linux, where `python3` can be a stand-in that opens the system's installer.
fn python_notes() -> &'static (&'static str, String) {
    static FOUND: OnceLock<(&'static str, String)> = OnceLock::new();
    FOUND.get_or_init(|| {
        // `-I` leaves out the person's own folder, which a run does not see.
        let ask = "from importlib.util import find_spec as f; print(*[p for p in ('numpy', 'pandas', 'matplotlib', 'scipy', 'openpyxl', 'PIL') if f(p)], sep=', ')";
        let python = interpreters().get("python").filter(|_| cfg!(target_os = "linux"));
        let out = python.and_then(|python| {
            let mut asked = std::process::Command::new(python);
            asked.args(["-I", "-c", ask]).stdin(Stdio::null()).output().ok()
        });
        let out = out.filter(|out| out.status.success());
        python_note(out.map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string()))
    })
}

fn python_note(found: Option<String>) -> (&'static str, String) {
    let charts = " (for Python charts, matplotlib with plt.savefig('chart.png'))";
    let Some(found) = found else {
        return (charts, String::new());
    };
    let charts = found.contains("matplotlib").then_some(charts);
    let note = match found.is_empty() {
        true => " Python has only its standard library: no numpy, pandas or matplotlib.".into(),
        false => format!(" Besides its standard library Python has only {found}."),
    };
    (charts.unwrap_or_default(), note)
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
    // The workbench's own text lists what its image has.
    let (charts, python) = match bench {
        Some(_) => &python_note(None),
        None => python_notes(),
    };
    Some(ChatTool {
        name: RUN_CODE.into(),
        description: format!(
            "Run code and get its output: for calculations, data analysis, parsing files, \
             converting formats and making charts. Runs in this conversation's workspace folder, \
             which keeps files between runs; save charts or results there as files{charts} \
             and they are shown to the user. \
             An app or page for the user goes in `canvas`, not here: files left here do not open. \
             Print what you need to see. {isolation}{python} Languages: {}.",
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

/// Said when Privado was turned on after a run was let through with the network.
pub(crate) const NOW_PRIVATE: &str =
    "Private was turned on, so this did not start with the network. Run it again to run it offline.";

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

/// Runs a code block the person pressed Run on. `None`, with nothing run, where nothing isolates it
/// and they have not said yes to this computer (`on_computer`).
pub(in crate::chat) async fn run_snippet(
    bench: &Bench,
    config_dir: &Path,
    args: &Value,
    on_computer: bool,
) -> Option<Outcome> {
    // Looked at first, so that `isolated` counts it.
    crate::chat::workbench::ready(bench, config_dir).await;
    if !on_computer && !isolated(bench, config_dir) {
        return None;
    }
    let attached = Attachments::default();
    let run = run_in(
        bench,
        config_dir,
        "snippets",
        args,
        None,
        !on_computer,
        &attached,
    );
    Some(run.await)
}

#[cfg(test)]
pub async fn run(bench: &Bench, config_dir: &Path, conversation_id: &str, args: &Value) -> Outcome {
    let attached = Attachments::default();
    run_in(
        bench,
        config_dir,
        conversation_id,
        args,
        None,
        false,
        &attached,
    )
    .await
}

/// Runs code in the conversation's workspace, inside an agent's environment when given. The
/// `attached` files are there for as long as it runs.
pub(in crate::chat) async fn run_in(
    bench: &Bench,
    config_dir: &Path,
    conversation_id: &str,
    args: &Value,
    env: Option<&AgentEnv>,
    isolated_only: bool,
    attached: &Attachments,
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
    let timeout = timeout_of(args);
    let dir = match workspace(config_dir, conversation_id) {
        Ok(d) => d,
        Err(e) => return err(e.to_string()),
    };
    let run_id = uuid::Uuid::new_v4().simple().to_string();
    let run_name = format!("cortex-run-{run_id}");
    // Gone when this ends, however it ends.
    let lent = match Lent::put(
        config_dir,
        conversation_id,
        &run_id,
        lang.ext,
        code,
        attached,
    ) {
        Ok(lent) => lent,
        Err(e) => return err(format!("Could not prepare the run's files: {e}")),
    };
    let before = lent.not_attached(snapshot(&dir));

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
            script: &dir.join(lent.program()),
            name: &run_name,
        },
        timeout,
        env,
    ) {
        Ok(built) => built,
        Err(e) => return err(e.to_string()),
    };
    // What was decided as isolated never runs on this computer as it is.
    if isolated_only && !isolated {
        return err("This code was not run: its sandbox is gone.".into());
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

    // It was let through before the files were lent and the container's state asked for.
    if env.is_some_and(|e| e.network) && crate::chat::egress::private_in(config_dir) {
        drop(command);
        end_run(keeper, true).await;
        return err(NOW_PRIVATE.into());
    }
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
        match output_of(child, limit, bench.is_some()).await {
            Ok(ended) => ended,
            Err(e) => return err(format!("The run failed: {e}")),
        };
    end_run(keeper, timed_out).await;
    let files = changed_files(&before, &lent.not_attached(snapshot(&dir)));

    let mut report = json!({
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
    lent.tell(&mut report);
    drop(lent);
    let failed = timed_out || exit_code != Some(0);
    let mut text = serde_json::to_string_pretty(&report).unwrap_or_default();
    if timed_out {
        text.push_str(&stopped_note(timeout, stdout.trim().is_empty()));
    }
    Outcome {
        text,
        is_error: failed,
    }
}

/// The exit code, output and errors of a run that has at most `limit` seconds, and whether it was
/// stopped for its time.
async fn output_of(
    child: tokio::process::Child,
    limit: u64,
    in_workbench: bool,
) -> std::io::Result<(Option<i32>, String, String, bool)> {
    match tokio::time::timeout(Duration::from_secs(limit), child.wait_with_output()).await {
        Ok(out) => out.map(|out| {
            let code = out.status.code();
            // `timeout` exits with 124 when it stopped the program.
            let stopped = in_workbench && code == Some(124);
            (code, tail(&out.stdout), tail(&out.stderr), stopped)
        }),
        // Dropping the future kills the process; an isolated one is ended by the caller.
        Err(_) => Ok((None, String::new(), String::new(), true)),
    }
}

/// What follows the report of a run that reached its limit. One that had printed nothing leaves
/// nothing to go on, and the same program with more time mostly ends the same way.
fn stopped_note(timeout: u64, silent: bool) -> String {
    let stopped = format!("\n\nThe run was stopped after {timeout} seconds.");
    match silent {
        true => format!(
            "{stopped} It had printed nothing, so nothing is known from it. Before you give it more \
             time, change it: print what it has as it goes, have it end by itself before the limit \
             with the best it found, or work part of it out first so that less is left to try."
        ),
        false => stopped,
    }
}

/// How long the program may run, in seconds.
fn timeout_of(args: &Value) -> u64 {
    let asked = args.get("timeout_seconds").and_then(Value::as_u64);
    asked.unwrap_or(DEFAULT_TIMEOUT).clamp(1, MAX_TIMEOUT)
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

    #[test]
    fn bubblewrap_says_whether_it_mounts_an_open_folder() {
        let old = "    --bind SRC DEST   Bind mount\n    --bind-data FD DEST   Copy\n";
        let new = "    --bind-fd FD DEST   Bind open\n    --ro-bind-fd FD DEST   The same\n";
        assert!(!says_it_mounts_open(old.as_bytes()));
        assert!(says_it_mounts_open([old, new].concat().as_bytes()));
    }

    #[test]
    fn the_description_says_which_packages_python_has() {
        let (charts, none) = python_note(Some(String::new()));
        assert!(charts.is_empty() && none.contains("only its standard library"));
        let (charts, some) = python_note(Some("numpy, matplotlib".into()));
        assert!(charts.contains("plt.savefig") && some.ends_with("only numpy, matplotlib."));
        assert!(python_note(None).1.is_empty(), "nothing is known");
        if cfg!(target_os = "linux") && languages().contains(&"python") {
            let text = definition_with(&Bench::default(), false)
                .unwrap()
                .description;
            assert!(text.contains("standard library"), "{text}");
        }
    }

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
        assert_eq!(programs_left(dir.path()), 0);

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
        assert_eq!(programs_left(dir.path()), 0);
    }

    /// "Run" on a code block: where nothing isolates it, only a yes to this computer runs it.
    #[tokio::test]
    async fn a_code_block_runs_on_this_computer_only_after_a_yes() {
        if !languages().contains(&"bash") {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let bench = Bench::default();
        let code = json!({ "language": "bash", "code": "echo ran > ran.txt" });
        let ran = workspace(dir.path(), "snippets").unwrap().join("ran.txt");
        let mark = |on: bool| {
            let mut without = unsandboxed_for_test().lock().unwrap();
            without.retain(|d| d != dir.path());
            if on {
                without.push(dir.path().to_path_buf());
            }
        };
        mark(true);
        let asked = run_snippet(&bench, dir.path(), &code, false).await;
        assert!(asked.is_none() && !ran.exists(), "it ran without a yes");
        let outcome = run_snippet(&bench, dir.path(), &code, true).await.unwrap();
        assert!(!outcome.is_error && ran.exists(), "{}", outcome.text);
        mark(false);
        if cfg!(target_os = "linux") && here_for_test() {
            let outcome = run_snippet(&bench, dir.path(), &code, false).await.unwrap();
            assert!(
                outcome.text.contains("\"isolated\": true"),
                "{}",
                outcome.text
            );
        }
    }

    /// How many program files the chat's workspace holds.
    fn programs_left(config_dir: &Path) -> usize {
        std::fs::read_dir(workspace(config_dir, "conv").unwrap())
            .unwrap()
            .filter(|entry| {
                let name = entry.as_ref().unwrap().file_name();
                name.to_string_lossy().starts_with(".cell")
            })
            .count()
    }

    /// A model may start independent programs in one step, and those run at once.
    #[tokio::test]
    async fn two_programs_of_one_step_each_report_their_own_output() {
        let bench = Bench::default();
        for (language, code) in [
            ("python", "import time\ntime.sleep(0.2)\nprint('SAYS')"),
            ("javascript", "setTimeout(() => console.log('SAYS'), 200)"),
            ("bash", "sleep 0.2\necho SAYS"),
        ] {
            if !languages().contains(&language) {
                continue;
            }
            let dir = tempfile::tempdir().unwrap();
            let program =
                |says: &str| json!({ "language": language, "code": code.replace("SAYS", says) });
            let (first, second) = (program("first"), program("second"));
            let (a, b) = tokio::join!(
                run(&bench, dir.path(), "conv", &first),
                run(&bench, dir.path(), "conv", &second)
            );
            for (out, says) in [(a, "first\n"), (b, "second\n")] {
                assert!(!out.is_error, "{language}: {}", out.text);
                let report: Value = serde_json::from_str(&out.text).unwrap();
                assert_eq!(report["stdout"], says, "{language}");
            }
            assert_eq!(programs_left(dir.path()), 0, "{language}");
        }
    }

    #[tokio::test]
    async fn a_stopped_run_leaves_no_program() {
        if !languages().contains(&"bash") {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let bench = Bench::default();
        let args = json!({ "language": "bash", "code": "touch started\nsleep 20" });
        let started = workspace(dir.path(), "conv").unwrap().join("started");
        // Stop drops the run where it is.
        tokio::select! {
            out = run(&bench, dir.path(), "conv", &args) => panic!("it ended: {}", out.text),
            () = async {
                while !started.exists() {
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
                assert_eq!(programs_left(dir.path()), 1);
            } => {}
        }
        assert_eq!(programs_left(dir.path()), 0);
    }

    #[test]
    fn decodes_file_names() {
        assert_eq!(percent_decode("my%20chart.png"), "my chart.png");
        assert_eq!(percent_decode("100%"), "100%");
    }
}

#[cfg(all(test, target_os = "linux"))]
mod limit_tests {
    use super::*;

    #[test]
    fn only_a_stopped_run_that_said_nothing_is_told_how_to_go_on() {
        let (silent, spoke) = (stopped_note(30, true), stopped_note(30, false));
        assert!(silent.starts_with(&spoke));
        assert!(silent.contains("print what it has as it goes"), "{silent}");
        assert_eq!(spoke, "\n\nThe run was stopped after 30 seconds.");
    }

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
    async fn code_does_not_start_with_the_network_once_privado_is_on() {
        let dir = crate::chat::egress::private_folder(false);
        let env = agent_env(dir.path(), "agent-a", true).unwrap();
        let args = json!({ "language": "bash", "code": "echo started" });
        let attached = Attachments::default();
        let bench = Bench::default();
        let run = |env| run_in(&bench, dir.path(), "c1", &args, env, false, &attached);
        let refused = run(Some(&env)).await;
        assert!(
            refused.is_error && refused.text == NOW_PRIVATE,
            "{}",
            refused.text
        );
    }

    #[tokio::test]
    async fn agents_keep_their_own_environment() {
        // On Linux the runs of this test are isolated or refused.
        if !interpreters().contains_key("bash") || cfg!(target_os = "linux") && !here_for_test() {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let a = agent_env(dir.path(), "agent-a", false).unwrap();
        let b = agent_env(dir.path(), "agent-b", false).unwrap();
        let write = json!({"language": "bash", "code": "echo kept > \"$HOME/note.txt\"; echo $PYTHONUSERBASE"});
        let out = run_in(
            &Bench::default(),
            dir.path(),
            "chat-1",
            &write,
            Some(&a),
            true,
            &Attachments::default(),
        )
        .await;
        assert!(!out.is_error, "{}", out.text);
        assert!(out.text.contains("agent-a/.local"), "{}", out.text);
        // Another chat of the same agent sees the file; another agent does not.
        let read = json!({"language": "bash", "code": "cat \"$HOME/note.txt\" 2>/dev/null || echo missing"});
        assert!(run_in(
            &Bench::default(),
            dir.path(),
            "chat-2",
            &read,
            Some(&a),
            true,
            &Attachments::default()
        )
        .await
        .text
        .contains("kept"));
        assert!(run_in(
            &Bench::default(),
            dir.path(),
            "chat-3",
            &read,
            Some(&b),
            true,
            &Attachments::default()
        )
        .await
        .text
        .contains("missing"));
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
