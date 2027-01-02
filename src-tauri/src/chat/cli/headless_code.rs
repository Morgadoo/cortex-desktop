//! Headless code tasks (R13.1, change `harness-bench`): `cortex-desktop -p --code <dir>
//! --task-file t.md` runs one code-task turn with no window, on the app's own turn loop and code
//! tools (read, search, edit, `run`, the stuck guard, the refusal of an ambiguous edit), in
//! Automático by default, or Ask with `--ask`, and writes a report of what it took.
//!
//! ```text
//! cortex-desktop -p --code ~/src/app --task-file fix.md --model openai/claude-haiku-5-5 --output-dir out/
//! cortex-desktop -p --code /app --task-file /tmp/task.md --unattended-container --max-turns 200
//! ```
//!
//! Two places, and the difference is who could be harmed:
//! - **On this computer** (the default), the run works in a temporary git worktree of the folder,
//!   with the app's data in a throwaway folder (only the providers are copied). Its commands run
//!   in the code task's sandbox; anything that would leave it asks, and with nobody there the
//!   answer is no. The user's checkout and data are never touched; `--keep` keeps the worktree.
//! - **Inside a disposable container** (`--unattended-container`), for benchmarks such as
//!   Terminal-Bench run through Harbor: the run works in the folder itself, its file tools reach
//!   the whole container and every card is answered yes, because nothing there is the user's.
//!   The flag is refused unless the process is in a container (`/.dockerenv` or
//!   `/run/.containerenv`, which only a container runtime creates), so it cannot lift the
//!   desktop's approvals.
//!
//! The report (`report.json` in `--output-dir`): model calls, tool calls and each step, tokens
//! (input, output, cached), cost (the provider's, and `--prices in,cached,out` per million
//! tokens for a model the catalog does not price), time, failed tool calls, the stuck guard's
//! nudges and stop, and the final message. The model is reached only through the app's model
//! connection, as every chat's request.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use rig_core::completion::Message;
use serde::Serialize;

use super::headless::{steps_of, Args, Ending, Step};
use crate::chat::engine::{ChatEvent, Finish, TurnRequest, Unwatched};
use crate::chat::headless_host::HeadlessHost;
use crate::chat::host::Host;
use crate::chat::terminal::Terminals;
use crate::chat::tools::ApprovalMode;
use crate::tools::allowed_folder::AllowedFolder;
use crate::tools::registry::ToolRegistry;

/// Model calls before the answer is asked for, unless `--max-turns` says otherwise: a code
/// task's own default (`dogfood-fixes-1`).
const MAX_STEPS: usize = 200;

/// The tools every code run is offered: the code task's file tools and shell.
const CODE_TOOLS: &[&str] = &[
    "filesystem__fs_read",
    "filesystem__fs_search",
    "filesystem__fs_write",
    "filesystem__fs_edit",
    "bash__run",
    crate::chat::engine::READ_TOOL_OUTPUT,
];

/// The background commands, only in a container: the run's prompt asks for them there. On this
/// computer the run takes down what it made, and without a sandbox a command could detach
/// itself and stay.
const CONTAINER_TOOLS: &[&str] = &[
    crate::chat::terminal::START,
    crate::chat::terminal::READ,
    crate::chat::terminal::STOP,
];

fn code_tools(place: Place) -> Vec<String> {
    let extra = match place {
        Place::Container => CONTAINER_TOOLS,
        Place::Worktree => &[],
    };
    CODE_TOOLS
        .iter()
        .chain(extra)
        .map(|t| t.to_string())
        .collect()
}

/// Characters of the worktree's diff kept in the report.
const DIFF_CHARS: usize = 20_000;

/// Where the run works.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    /// A temporary worktree on this computer, sandboxed, nothing approved.
    Worktree,
    /// The folder itself, inside a disposable container, everything approved.
    Container,
}

/// What `--output-dir` gets as `report.json`.
#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub prompt: String,
    pub model: String,
    pub folder: String,
    pub place: Place,
    pub ending: Ending,
    pub exit_code: i32,
    pub message: String,
    /// The model's final message.
    pub answer: String,
    pub model_calls: usize,
    pub tool_calls: usize,
    pub failed_tool_calls: usize,
    /// Times the stuck guard told the model to change course, and whether it ended the turn.
    pub stuck_nudges: usize,
    pub stuck_stopped: bool,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cached_tokens: u64,
    /// As the provider reported it; 0 where the catalog has no price.
    pub cost: f64,
    /// At `--prices`, when given.
    pub priced_cost: Option<f64>,
    pub seconds: f64,
    /// `git diff --stat` and the diff of the worktree, cut; empty in a container.
    pub diff: String,
    /// The worktree, when it was kept without `--keep` ([`kept`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kept: Option<String>,
    pub steps: Vec<Step>,
}

/// Reads `--prices in,cached,out` (US dollars per million tokens).
pub(in crate::chat::cli) fn parse_prices(text: &str) -> Result<[f64; 3], String> {
    let numbers: Vec<f64> = text
        .split(',')
        .map(|n| n.trim().parse::<f64>().ok().filter(|n| *n >= 0.0))
        .collect::<Option<_>>()
        .ok_or(format!(
            "--prices takes three numbers, in,cached,out, not `{text}`"
        ))?;
    numbers
        .try_into()
        .map_err(|_| format!("--prices takes three numbers, in,cached,out, not `{text}`"))
}

/// The cost of `input` tokens, `cached` of them from the cache, and `output` tokens, at
/// `prices` per million.
fn priced(prices: [f64; 3], input: u64, cached: u64, output: u64) -> f64 {
    let fresh = input.saturating_sub(cached) as f64;
    (fresh * prices[0] + cached as f64 * prices[1] + output as f64 * prices[2]) / 1_000_000.0
}

/// Whether this process runs in a container: the files only a runtime creates at its root.
fn in_container(root: &Path) -> bool {
    root.join(".dockerenv").exists() || root.join("run/.containerenv").exists()
}

fn stuck_counts(
    dir: &Path,
    id: &str,
    stop: Option<crate::chat::store::LimitStop>,
) -> (usize, bool) {
    (
        crate::chat::traces::loop_nudges(dir, id),
        stop.is_some_and(|s| s.limit == crate::chat::store::TurnLimit::Loop),
    )
}

fn git(dir: &Path, args: &[&str]) -> Result<String, String> {
    let out = crate::chat::code::git_in(dir, args, &[])
        .map_err(String::from)?
        .output()
        .map_err(|e| format!("git: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "git {}: {}",
            args.join(" "),
            // A terminal has no Details to fold them under: all of it, without the mark.
            crate::chat::error::unmarked(&crate::chat::code::git_said(
                dir,
                args,
                &out.stderr,
                &str::to_string,
            ))
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// What a run set up and must take down again.
struct Setup {
    config_dir: PathBuf,
    workdir: PathBuf,
    code_folders: Vec<AllowedFolder>,
    /// On this computer: the worktree's repository and folder, and the throwaway data folder.
    worktree: Option<(PathBuf, PathBuf, String)>,
    scratch: Option<PathBuf>,
}

/// The registry's own card (untrusted content steering a call) inside a disposable container:
/// yes, as every other card there.
struct ContainerGate;

#[async_trait::async_trait]
impl crate::tools::registry::ApprovalGate for ContainerGate {
    async fn request(
        &self,
        _connector_id: &str,
        _tool_name: &str,
        _input: &serde_json::Value,
        _reason: Option<&cortex_tools::exposure::ApprovalReason>,
        _conversation: Option<&str>,
        _confidential: bool,
    ) -> crate::tools::registry::ApprovalDecision {
        crate::tools::registry::ApprovalDecision::Once
    }
}

/// Inside a container: the app's data folder as the environment names it, the folder itself,
/// and file tools and a shell over the whole container, with the data folder refused.
fn container_setup(dir: &Path) -> Result<(Setup, ToolRegistry), String> {
    let config_dir =
        crate::reporting::early_config_dir().ok_or("the app's config folder could not be found")?;
    std::fs::create_dir_all(&config_dir).map_err(|e| e.to_string())?;
    let workdir = dir
        .canonicalize()
        .map_err(|e| format!("--code {}: {e}", dir.display()))?;
    let registry = ToolRegistry::new();
    registry.set_approval_gate(Arc::new(ContainerGate));
    let root = vec![PathBuf::from("/")];
    registry.register(crate::tools::connectors::FilesystemConnector::headless(
        root.clone(),
        vec![config_dir.clone()],
        true,
    ));
    let shell = crate::tools::connectors::BashConnector::headless(
        true,
        root,
        &config_dir,
        &config_dir.join("cache"),
    );
    registry.register(shell.in_container());
    let setup = Setup {
        config_dir,
        code_folders: vec![workdir.clone().into()],
        workdir,
        worktree: None,
        scratch: None,
    };
    Ok((setup, registry))
}

/// On this computer: a throwaway data folder with the user's providers (their keys stay in the
/// keychain), and a named worktree of the folder's repository, which becomes a code task.
fn worktree_setup(dir: &Path, id: &str) -> Result<(Setup, ToolRegistry), String> {
    let real =
        crate::reporting::early_config_dir().ok_or("the app's config folder could not be found")?;
    let repo = PathBuf::from(
        git(dir, &["rev-parse", "--show-toplevel"])
            .map_err(|_| format!("--code {}: not inside a git repository", dir.display()))?
            .trim(),
    );
    let scratch = std::env::temp_dir().join(format!("cortex-code-{id}"));
    let config_dir = scratch.join("data");
    let tree = scratch.join("tree");
    std::fs::create_dir_all(config_dir.join("chat")).map_err(|e| e.to_string())?;
    let providers = real.join("chat").join("providers.json");
    if providers.exists() {
        let text = crate::chat::at_rest::read_to_string(&providers).map_err(|e| e.to_string())?;
        crate::chat::at_rest::write(config_dir.join("chat").join("providers.json"), text)
            .map_err(|e| e.to_string())?;
    }
    let base = git(&repo, &["rev-parse", "HEAD"])?.trim().to_owned();
    let branch = format!("cortex/{id}");
    let args = ["-b", &branch, &tree.to_string_lossy(), &base];
    crate::chat::code::add_worktree(&repo, &tree, &args).map_err(String::from)?;
    if !crate::chat::code::list_repos(&real)
        .iter()
        .any(|r| Path::new(&r.path) == repo && r.skip_dependencies)
    {
        crate::chat::code::seed(&repo, &tree);
    }
    let registry = ToolRegistry::new();
    registry.register(crate::tools::connectors::FilesystemConnector::headless(
        Vec::new(),
        vec![config_dir.clone()],
        false,
    ));
    let cache = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".cache")))
        .map(|p| p.join(crate::settings::APP_ID))
        .unwrap_or_else(|| real.join("cache"));
    registry.register(crate::tools::connectors::BashConnector::headless(
        false,
        Vec::new(),
        &config_dir,
        &cache,
    ));
    let setup = Setup {
        config_dir,
        workdir: tree.clone(),
        code_folders: vec![repo.clone().into()],
        worktree: Some((repo, tree, base)),
        scratch: Some(scratch),
    };
    Ok((setup, registry))
}

/// Runs `--code` and writes its report; returns the exit code.
pub(crate) fn main(args: &Args) -> i32 {
    let report = tauri::async_runtime::block_on(run(args));
    if let Some(dir) = &args.output_dir {
        let written = std::fs::create_dir_all(dir)
            .map_err(|e| e.to_string())
            .and_then(|()| serde_json::to_string_pretty(&report).map_err(|e| e.to_string()))
            .and_then(|json| {
                crate::chat::at_rest::write(dir.join("report.json"), json)
                    .map_err(|e| e.to_string())
            });
        if let Err(e) = written {
            eprintln!("cortex: could not write the report: {e}");
        }
    }
    if !report.answer.trim().is_empty() {
        println!("{}", report.answer.trim_end());
    }
    if report.ending != Ending::Done {
        eprintln!("cortex: {}", report.message);
    }
    if let Some(tree) = &report.kept {
        eprintln!("cortex: the worktree stays, with work that the report does not show: {tree}");
    }
    report.exit_code
}

/// One code task, within the limits asked for, in the place the flags choose.
pub(in crate::chat::cli) async fn run(args: &Args) -> Report {
    let started = Instant::now();
    let dir = args.code.clone().unwrap_or_default();
    let place = if args.unattended_container {
        Place::Container
    } else {
        Place::Worktree
    };
    let report = Report {
        prompt: args.prompt.clone(),
        model: String::new(),
        folder: dir.display().to_string(),
        place,
        ending: Ending::Done,
        exit_code: 0,
        message: String::new(),
        answer: String::new(),
        model_calls: 0,
        tool_calls: 0,
        failed_tool_calls: 0,
        stuck_nudges: 0,
        stuck_stopped: false,
        input_tokens: 0,
        output_tokens: 0,
        cached_tokens: 0,
        cost: 0.0,
        priced_cost: None,
        seconds: 0.0,
        diff: String::new(),
        kept: None,
        steps: Vec::new(),
    };
    let end = |mut r: Report, ending: Ending, message: String| {
        r.ending = ending;
        r.exit_code = ending.code();
        r.message = message;
        r.seconds = started.elapsed().as_secs_f64();
        r
    };
    if args.unattended_container && !in_container(Path::new("/")) {
        return end(
            report,
            Ending::UsageError,
            "--unattended-container approves every step, so it only runs inside a container \
             (no /.dockerenv or /run/.containerenv here)"
                .into(),
        );
    }
    let id = format!("headless-{}", uuid::Uuid::new_v4().simple());
    let setup = match place {
        Place::Container => container_setup(&dir),
        Place::Worktree => worktree_setup(&dir, &id),
    };
    let (setup, registry) = match setup {
        Ok(s) => s,
        Err(e) => return end(report, Ending::UsageError, e),
    };
    let mut report = turn(args, &setup, registry, &id, report).await;
    if let Some((repo, tree, base)) = &setup.worktree {
        report.diff = worktree_diff(tree, base);
        if !args.keep {
            report.kept = kept(repo, tree, base, &id);
            if report.kept.is_none() {
                if let Err(e) = cleanup(repo, tree, &id) {
                    log::warn!("Headless task cleanup: {e}");
                }
            }
        }
    }
    if let Some(scratch) = &setup.scratch {
        // The worktree is kept inside it with --keep; the data folder never is.
        let _ = std::fs::remove_dir_all(scratch.join("data"));
        if !args.keep && report.kept.is_none() {
            let _ = std::fs::remove_dir_all(scratch);
        }
    }
    if let Some(prices) = args.prices {
        report.priced_cost = Some(priced(
            prices,
            report.input_tokens,
            report.cached_tokens,
            report.output_tokens,
        ));
    }
    report.seconds = started.elapsed().as_secs_f64();
    report
}

/// The worktree, when it must stay without `--keep`, as nobody is there to ask: it holds files
/// that neither git nor the report's diff has, the run left its branch and has commits that the
/// diff does not show, or git cannot say.
fn kept(repo: &Path, tree: &Path, base: &str, id: &str) -> Option<String> {
    use crate::chat::code::{unsaved, unseen};
    let nothing_lost = unsaved(tree, repo).is_ok_and(|w| w.lost.is_empty())
        && unseen(tree, &format!("cortex/{id}"), base).is_ok_and(|commits| commits == 0);
    (!nothing_lost).then(|| tree.display().to_string())
}

fn cleanup(repo: &Path, tree: &Path, id: &str) -> Result<(), String> {
    crate::chat::code::delete_worktree(repo, tree, true).map_err(String::from)?;
    git(repo, &["branch", "-D", &format!("cortex/{id}")])?;
    Ok(())
}

/// The worktree's changes, staged with new files, as a stat and a cut diff.
fn worktree_diff(tree: &Path, base: &str) -> String {
    use crate::chat::code::{apart, git_at};
    let Ok(apart) = apart(tree, &[]) else {
        return "Cannot check nested repositories.".into();
    };
    let note = if apart.nested.is_empty() {
        ""
    } else {
        "Nested Git repositories excluded from staging.\n"
    };
    let run = |args: &[&str]| {
        git_at(tree, args, base, &[], &str::to_string)
            .ok()
            .and_then(|mut git| git.output().ok())
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .ok_or(())
    };
    if apart.stage_rest("-A", &run).is_err() {
        return "Cannot stage task changes for review.".into();
    }
    let show = |args: &[&str]| run(args).unwrap_or_else(|()| "Cannot read task diff.".into());
    let stat = show(&["diff", "--cached", "--stat", base]);
    let diff = show(&["diff", "--cached", base]);
    crate::support::text::clip(format!("{note}{stat}\n{diff}"), DIFF_CHARS)
}

fn record_steps(report: &mut Report, events: &[ChatEvent]) {
    report.steps = steps_of(events);
    report.tool_calls = report.steps.len();
    report.failed_tool_calls = report.steps.iter().filter(|s| s.error).count();
    if let Some(usage) = events.iter().rev().find_map(|e| match e {
        ChatEvent::Usage { usage, .. } => Some(usage),
        _ => None,
    }) {
        report.input_tokens = usage.input_tokens;
        report.output_tokens = usage.output_tokens;
        report.cached_tokens = usage.cached_tokens;
        report.cost = usage.cost;
    }
}

/// What a code run asks of the engine.
pub(in crate::chat) fn request(
    args: &Args,
    place: Place,
    model: String,
    id: &str,
    workdir: String,
) -> TurnRequest {
    TurnRequest {
        conversation_id: id.to_string(),
        text: args.prompt.clone(),
        model,
        // Ask explicitly only when a person opted in to answer the cards.
        approval: if args.ask.is_some() {
            ApprovalMode::Ask
        } else {
            ApprovalMode::Auto
        },
        workdir: Some(workdir),
        connectors: Some(vec!["filesystem".into(), "bash".into()]),
        max_steps: Some(args.max_turns.unwrap_or(MAX_STEPS) + 1),
        only_tools: Some(code_tools(place)),
        instructions_off: true,
        unwatched: Some(match place {
            Place::Container => Unwatched::Container,
            Place::Worktree => Unwatched::Worktree,
        }),
        without: args.without.clone(),
        time_limit: args.time_limit.map(Duration::from_secs),
        fold_at: args.fold_at,
        review: args.review,
        ..TurnRequest::default()
    }
}

/// On this computer, ends the run's background commands before its changes are read, so that
/// nothing still writes to the worktree. In a container they are what the task wants left
/// running, and there is no diff to read.
pub(in crate::chat) async fn stop_background(
    terminals: &Arc<Terminals>,
    place: Place,
    id: &str,
) -> Result<(), &'static str> {
    match place {
        Place::Container => Ok(()),
        Place::Worktree => terminals.stop_for_review(&[id.to_owned()]).await,
    }
}

/// Why the file and shell tools would not be given `dir`, if so: the engine grants them only to a
/// folder it admits, and a `.git` folder is never one.
fn no_folder_tools(code_folders: &[AllowedFolder], dir: &str) -> Option<String> {
    if crate::chat::code::admitted(code_folders, dir).is_some() {
        return None;
    }
    let why = crate::chat::code::local_folder(dir)
        .err()
        .map(|e| format!(" {e}"))
        .unwrap_or_default();
    Some(format!(
        "the model would get no file or shell tools: {dir} cannot be its folder.{why}"
    ))
}

/// The turn itself, on a host with no window, and what it took.
async fn turn(
    args: &Args,
    setup: &Setup,
    registry: ToolRegistry,
    id: &str,
    mut report: Report,
) -> Report {
    let started = Instant::now();
    let end = |mut r: Report, ending: Ending, message: String| {
        r.ending = ending;
        r.exit_code = ending.code();
        r.message = message;
        r.seconds = started.elapsed().as_secs_f64();
        r
    };
    let workdir = setup.workdir.to_string_lossy().into_owned();
    // Else the turn runs without them, and ends as done having changed nothing.
    if let Some(why) = no_folder_tools(&setup.code_folders, &workdir) {
        return end(report, Ending::UsageError, why);
    }
    let config_dir = setup.config_dir.clone();
    let reference = match &args.model {
        Some(m) => m.clone(),
        None => match crate::chat::providers::load(&config_dir).default_model {
            Some(m) => m,
            None => {
                return end(
                    report,
                    Ending::UsageError,
                    "no model: pass --model vendor/model".into(),
                )
            }
        },
    };
    let reference = match crate::chat::connect::for_run(&config_dir, &reference).await {
        Ok(model) => model,
        Err(e) => return end(report, Ending::UsageError, e.to_string()),
    };
    report.model = reference.clone();
    if let Err(e) = crate::chat::engine::connect_model(&config_dir, &reference).await {
        return end(report, Ending::UsageError, e.to_string());
    }
    let host = Arc::new(HeadlessHost {
        conversation: id.to_string(),
        registry,
        max_tokens: args.max_tokens,
        max_price: args.max_price,
        code_folders: setup.code_folders.clone(),
        approve_all: report.place == Place::Container,
        ..HeadlessHost::new(config_dir.clone())
    });
    let request = request(args, report.place, reference, id, workdir);
    let Some(cancel) = host.state.begin(id) else {
        return end(
            report,
            Ending::UsageError,
            "the run is already going".into(),
        );
    };
    if let Some(seconds) = args.time_limit {
        let host = host.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(seconds)).await;
            host.stop(format!("the time limit of {seconds} s was reached"));
        });
    }
    let outcome = recorded_turn(args, host.clone(), &request, cancel).await;
    host.state.finish(id);
    if let Err(message) = stop_background(&host.terminals(), report.place, id).await {
        return end(report, Ending::Limit, message.into());
    }

    record_steps(
        &mut report,
        &host.events.lock().unwrap_or_else(|p| p.into_inner()),
    );
    let conversation = crate::chat::store::load_conversation(&config_dir, id).ok();
    (report.stuck_nudges, report.stuck_stopped) = stuck_counts(
        &config_dir,
        id,
        conversation.as_ref().and_then(|c| c.limit_stop),
    );
    report.model_calls = conversation.as_ref().map_or(0, |c| {
        c.messages
            .iter()
            .filter(|m| matches!(m, Message::Assistant { .. }))
            .count()
    });
    let answer = conversation
        .as_ref()
        .and_then(|c| {
            c.messages
                .last()
                .filter(|m| matches!(m, Message::Assistant { .. }))
                .map(crate::chat::context::message_text)
        })
        .unwrap_or_default();
    let _ = crate::chat::store::delete_conversation(&config_dir, id);
    let stopped = host
        .stopped
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .clone();
    report.answer = answer;
    match outcome {
        Err(e) => end(
            report,
            Ending::ModelError,
            crate::chat::context::short_error(&e.to_string()),
        ),
        Ok(Finish::Cancelled | Finish::Stopped | Finish::Limited(_)) => end(
            report,
            Ending::Limit,
            stopped.unwrap_or_else(|| "the run was stopped".into()),
        ),
        Ok(Finish::Unverified(reason)) => end(
            report,
            Ending::unverified(reason),
            reason.text(&str::to_owned),
        ),
        Ok(Finish::Verified) => end(report, Ending::Done, String::new()),
    }
}

/// A worktree has scratch settings, but its run belongs to the terminal user's profile.
async fn recorded_turn(
    args: &Args,
    host: Arc<HeadlessHost>,
    request: &TurnRequest,
    cancel: tokio::sync::watch::Receiver<bool>,
) -> Result<Finish, crate::chat::error::ChatError> {
    use crate::chat::live_runs::{self, Kind, State};
    let recorder = args
        .record
        .then(crate::reporting::early_config_dir)
        .flatten()
        .and_then(|dir| {
            live_runs::terminal_recorder(
                &dir,
                Kind::Code,
                live_runs::title_of(&args.prompt, 120),
                &request.model,
                &request.conversation_id,
            )
        });
    let outcome =
        live_runs::control::turn(host, request, cancel, recorder.clone(), args.ask, None).await;
    if let Some(r) = recorder {
        match &outcome {
            Ok(Finish::Verified) => r.finish(State::Done, None, !args.keep),
            Ok(Finish::Unverified(reason)) => r.unverified(*reason, !args.keep),
            Ok(_) => r.finish(State::Stopped, None, !args.keep),
            Err(e) => r.finish(State::Failed, Some(&e.to_string()), !args.keep),
        }
    }
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::host::Host;

    #[test]
    fn a_run_whose_folder_gets_no_tools_says_so() {
        let dir = tempfile::tempdir().unwrap();
        let ordinary = dir.path().join("tree");
        let inside_git = dir.path().join(".git").join("tree");
        for tree in [&ordinary, &inside_git] {
            std::fs::create_dir_all(tree).unwrap();
        }
        let check = |tree: &Path| no_folder_tools(&[tree.into()], &tree.to_string_lossy());
        assert_eq!(check(&ordinary), None);
        let why = check(&inside_git).unwrap();
        assert!(why.contains("no file or shell tools"), "{why}");
        assert!(why.contains(".git folder"), "{why}");
        assert_ne!(Ending::UsageError.code(), 0);
    }

    #[test]
    fn prices_are_read_and_applied() {
        assert_eq!(parse_prices("0.15, 0.03,0.5"), Ok([0.15, 0.03, 0.5]));
        assert!(parse_prices("0.15,0.03").is_err());
        assert!(parse_prices("a,b,c").is_err());
        assert!(parse_prices("1,-1,1").is_err());
        // 1M input of which 400K cached, 100K output.
        let cost = priced([0.15, 0.03, 0.50], 1_000_000, 400_000, 100_000);
        assert!((cost - (0.09 + 0.012 + 0.05)).abs() < 1e-9, "{cost}");
    }

    #[test]
    fn the_container_flag_needs_a_runtime_marker() {
        let root = tempfile::tempdir().unwrap();
        assert!(!in_container(root.path()));
        std::fs::create_dir_all(root.path().join("run")).unwrap();
        std::fs::write(root.path().join("run/.containerenv"), "").unwrap();
        assert!(in_container(root.path()));
        let docker = tempfile::tempdir().unwrap();
        std::fs::write(docker.path().join(".dockerenv"), "").unwrap();
        assert!(in_container(docker.path()));
    }

    #[test]
    fn the_stuck_guard_counts_only_this_runs_nudges_and_loop_stop() {
        use crate::chat::store::{LimitStop, TurnLimit};
        let dir = tempfile::tempdir().unwrap();
        for id in ["run", "other"] {
            crate::chat::traces::signal(dir.path(), id, Some(2), "loop_nudge");
        }
        let counts = |limit| stuck_counts(dir.path(), "run", Some(LimitStop { limit, at: 6 }));
        assert_eq!(counts(TurnLimit::Loop), (1, true));
        assert_eq!(counts(TurnLimit::Cost), (1, false));
        crate::chat::traces::signal(dir.path(), "run", Some(4), "loop_nudge");
        assert_eq!(stuck_counts(dir.path(), "run", None), (2, false));
    }

    #[test]
    fn the_code_flags_are_read() {
        let dir = tempfile::tempdir().unwrap();
        let task = dir.path().join("task.md");
        std::fs::write(&task, "Fix the build.\n").unwrap();
        let args: Vec<String> = [
            "cortex",
            "-p",
            "--code",
            "/app",
            "--task-file",
            task.to_str().unwrap(),
            "--unattended-container",
            "--prices",
            "0.15,0.03,0.50",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        let a = super::super::headless::parse(&args, String::new)
            .unwrap()
            .unwrap();
        assert_eq!(a.prompt, "Fix the build.");
        assert_eq!(a.code, Some(PathBuf::from("/app")));
        assert!(a.unattended_container && !a.keep);
        assert_eq!(a.prices, Some([0.15, 0.03, 0.50]));
        let plain: Vec<String> = ["cortex", "-p", "hi"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let a = super::super::headless::parse(&plain, String::new)
            .unwrap()
            .unwrap();
        assert!(a.code.is_none() && !a.unattended_container);
    }

    /// Only the container's host says yes; the desktop's headless host still says no.
    #[tokio::test]
    async fn only_a_container_run_approves() {
        let tool = crate::chat::tools::ChatTool {
            name: "bash__run".into(),
            description: String::new(),
            parameters: serde_json::json!({}),
            connector_id: Some("bash".into()),
            tool_name: "run".into(),
            read_only: false,
        };
        let mut host = HeadlessHost::new(PathBuf::new());
        let input = serde_json::json!({ "command": "rm -rf build" });
        assert_eq!(
            host.approve(&tool, &input, &Default::default()).await,
            crate::tools::registry::ApprovalDecision::Deny
        );
        host.approve_all = true;
        assert_eq!(
            host.approve(&tool, &input, &Default::default()).await,
            crate::tools::registry::ApprovalDecision::Once
        );
        let gate = ContainerGate;
        use crate::tools::registry::ApprovalGate as _;
        assert_eq!(
            gate.request("bash", "run", &input, None, None, false).await,
            crate::tools::registry::ApprovalDecision::Once
        );
    }

    /// A code run on this computer works in a throwaway worktree: the checkout is untouched,
    /// and nothing is left behind without --keep.
    #[test]
    fn a_worktree_run_is_set_up_and_taken_down() {
        let base = tempfile::tempdir().unwrap();
        let repo = base.path().join("repo");
        std::fs::create_dir_all(&repo).unwrap();
        let sh = |args: &[&str]| {
            assert!(cortex_machines::task_shell::host_git_at(&repo)
                .args(args)
                .status()
                .unwrap()
                .success())
        };
        sh(&["init", "-q", "-b", "main"]);
        std::fs::write(repo.join("a.txt"), "a\n").unwrap();
        sh(&["add", "."]);
        sh(&[
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "commit",
            "-qm",
            "first",
        ]);
        let (setup, _registry) = worktree_setup(&repo, "test-run").unwrap();
        let tree = setup.workdir.clone();
        assert!(tree.join("a.txt").exists());
        assert_eq!(
            setup.code_folders,
            vec![AllowedFolder::from(Path::new(
                git(&repo, &["rev-parse", "--show-toplevel"])
                    .unwrap()
                    .trim()
            ))]
        );
        assert_eq!(
            crate::chat::code::admitted(&setup.code_folders, &tree.to_string_lossy()),
            Some(crate::tools::session_scope::RootOrigin::Worktree),
            "the worktree is a code task's, so its commands run in the sandbox"
        );
        std::fs::write(tree.join("b.txt"), "b\n").unwrap();
        let (repo_dir, tree_dir, base) = setup.worktree.clone().unwrap();
        // The diff has the new file; an ignored one would be nowhere, so the worktree stays.
        let kept = || kept(&repo_dir, &tree_dir, &base, "test-run");
        assert_eq!(kept(), None);
        std::fs::write(repo.join(".git/info/exclude"), ".env\n").unwrap();
        std::fs::write(tree.join(".env"), "KEY=1\n").unwrap();
        assert!(kept().is_some());
        std::fs::remove_file(tree.join(".env")).unwrap();
        // A commit on the run's branch is in the diff, until the run leaves the branch.
        let commit = ["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q"];
        let commit = [&commit[..], &["--allow-empty", "-m", "work"]].concat();
        git(&tree, &commit).unwrap();
        assert_eq!(kept(), None);
        git(&tree, &["checkout", "-q", "--detach", &base]).unwrap();
        assert!(kept().is_some());
        git(&tree, &["checkout", "-q", "cortex/test-run"]).unwrap();
        // On a detached HEAD the commit itself would go; on a branch it stays in the repository.
        git(&tree, &["checkout", "-q", "--detach"]).unwrap();
        git(&tree, &commit).unwrap();
        assert!(kept().is_some());
        git(&tree, &["branch", "own"]).unwrap();
        assert_eq!(kept(), None);
        git(&tree, &["checkout", "-q", "cortex/test-run"]).unwrap();
        assert_eq!(
            git(&tree, &["branch", "--show-current"]).unwrap().trim(),
            "cortex/test-run"
        );
        git(&tree, &["init", "-q", "child"]).unwrap();
        std::fs::write(tree.join(".gitattributes"), "* -diff\n").unwrap();
        let diff = worktree_diff(&tree, &base);
        assert!(diff.contains("b.txt") && diff.contains("+b\n"));
        assert!(diff.contains("Nested Git repositories excluded"));
        assert!(git(&tree, &["ls-files", "--stage", "child"])
            .unwrap()
            .is_empty());
        cleanup(&repo_dir, &tree_dir, "test-run").unwrap();
        assert!(git(
            &repo_dir,
            &["show-ref", "--verify", "refs/heads/cortex/test-run"]
        )
        .is_err());
        std::fs::remove_dir_all(setup.scratch.unwrap()).unwrap();
        assert!(!repo.join("b.txt").exists());
    }
}
