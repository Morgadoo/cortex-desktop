//! A code task's pull (or merge) request, from its draft to its merge (report 08 §5.3 points 6
//! and 7): the title and body drafted from the task, pushing its branch, opening the PR with the
//! forge's own CLI (`gh`, `glab`) the user installed and signed in to, reading its state and CI
//! checks, the state machine that paces that reading, the failing checks for "Corrigir CI", and
//! merging through the CLI. Merging without a forge and cleaning up are in
//! [`super::integration`].
//!
//! Nothing here runs by itself: each step is a button the user pressed, or the polling of a PR
//! the user opened from the app. The CLIs run as the user, in the task's worktree.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::worktrees::run;
use super::{
    compare_page, find_repo, link_from_push, load_task, parse_gh_pr, parse_glab_mr,
    remote_location, save_task, Check, CheckState, CodeTask, PrStatus, Repo, TaskState,
};
use crate::chat::error::ChatError;

/// The forge whose CLI opened a task's PR.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum Forge {
    Github,
    Gitlab,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum PrState {
    Open,
    Draft,
    Merged,
    Closed,
}

/// A PR's checks taken together.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum CiState {
    /// No check reported (yet).
    None,
    Running,
    Passing,
    Failing,
}

/// A task's PR as the forge last reported it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct TaskPr {
    pub forge: Forge,
    #[cfg_attr(feature = "typescript", ts(type = "number"))]
    pub number: u64,
    pub url: String,
    pub title: String,
    pub state: PrState,
    pub checks: Vec<Check>,
    pub ci: CiState,
    /// The PR's head commit: merging the PR merges this and what is before it.
    pub head: Option<String>,
    pub checked_at: DateTime<Utc>,
}

/// How a task's branch got merged.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum MergeVia {
    /// Its PR, merged from the app or on the forge.
    Forge,
    /// Into the default branch on this computer, from the app.
    Local,
    /// Found in the default branch when the app started.
    Outside,
}

/// That a task's branch is merged, and what is known merged: cleanup deletes nothing beyond it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct Merged {
    pub at: DateTime<Utc>,
    pub via: MergeVia,
    /// A commit whose history holds all that was merged (a squash merge's is the PR's head).
    pub commit: String,
    /// The branch it went into.
    pub into: String,
    /// The commit on `into` that holds the merge, when the app made it on this computer.
    #[serde(default)]
    pub result: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum MergeMethod {
    /// A merge commit.
    Merge,
    Squash,
    Rebase,
}

/// Which way a task's PR can go.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum PrRoute {
    /// A forge CLI is installed that can open it.
    Forge,
    /// A remote but no CLI: push, then finish on the host's page.
    Browser,
    /// No remote: no PR, a local merge instead.
    Local,
}

/// What "Abrir PR" shows before anything is sent.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct PrDraft {
    pub title: String,
    pub body: String,
    pub branch: String,
    /// The branch the PR goes into.
    pub base: String,
    pub route: PrRoute,
    /// `origin`'s address, without credentials.
    pub remote: Option<String>,
    /// Commits on the branch since its base.
    pub commits: u32,
    /// Files with uncommitted changes, which the PR leaves out.
    pub uncommitted: u32,
    /// Commits the remote does not have yet.
    pub unpushed: u32,
}

/// What opening a PR did.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct Opened {
    /// The task; its `pr` is set when a CLI opened the PR.
    pub task: CodeTask,
    /// Where to see it, or the host's page to finish it.
    pub url: Option<String>,
    /// Why no CLI opened it, when one was tried.
    pub note: Option<String>,
}

/// A failing check, for "Corrigir CI".
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct FailedCheck {
    pub name: String,
    pub url: String,
    /// The end of its log, when the forge gives it.
    pub log: Option<String>,
}

/// The failing checks of a task's PR.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct CiFailures {
    #[cfg_attr(feature = "typescript", ts(type = "number"))]
    pub number: u64,
    pub url: String,
    pub checks: Vec<FailedCheck>,
}

/// The forge CLIs to run; tests point them at scripts.
#[derive(Debug, Clone)]
pub(crate) struct Forges {
    pub gh: String,
    pub glab: String,
}

impl Default for Forges {
    fn default() -> Self {
        Self {
            gh: "gh".into(),
            glab: "glab".into(),
        }
    }
}

impl Forges {
    fn program(&self, forge: Forge) -> &str {
        match forge {
            Forge::Github => &self.gh,
            Forge::Gitlab => &self.glab,
        }
    }

    fn installed(&self, forge: Forge) -> bool {
        cli(self.program(forge), Path::new("."), &["--version"]).is_ok()
    }
}

/// Commits and files listed in a drafted body at most, and characters of a body sent.
const BODY_LINES: usize = 30;
const BODY_CHARS: usize = 20_000;
/// Lines and characters of a failing check's log sent to the agent.
const LOG_LINES: usize = 80;
const LOG_CHARS: usize = 6_000;
/// The shortest and longest wait between two reads of a PR.
pub(crate) const POLL_MIN: Duration = Duration::from_secs(10);
pub(crate) const POLL_MAX: Duration = Duration::from_secs(300);

/// Runs a forge CLI in `dir`, never waiting on a prompt; its output, or its error message.
fn cli(program: &str, dir: &Path, args: &[&str]) -> Result<String, ChatError> {
    let mut command = Command::new(program);
    command
        .current_dir(dir)
        .args(args)
        .stdin(Stdio::null())
        .env("GH_PROMPT_DISABLED", "1")
        .env("GH_NO_UPDATE_NOTIFIER", "1")
        .env("GLAB_NO_PROMPT", "1")
        .env("NO_COLOR", "1");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    // A program just written (a test's script, a CLI being updated) can be briefly busy.
    let mut tries = 0;
    let out = loop {
        match command.output() {
            Err(e) if e.raw_os_error() == Some(26) && tries < 50 => {
                tries += 1;
                std::thread::sleep(Duration::from_millis(20));
            }
            other => break other.map_err(|e| ChatError::Invalid(format!("{program}: {e}")))?,
        }
    };
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(ChatError::Invalid(if err.is_empty() {
            format!("{program} failed.")
        } else {
            err
        }))
    }
}

/// The checks taken together.
pub(crate) fn ci_of(checks: &[Check]) -> CiState {
    let any = |s: CheckState| checks.iter().any(|c| c.state == s);
    if any(CheckState::Failed) {
        CiState::Failing
    } else if any(CheckState::Running) || any(CheckState::Pending) {
        CiState::Running
    } else if checks.is_empty() {
        CiState::None
    } else {
        CiState::Passing
    }
}

/// Whether a PR is still open (or a draft).
pub(crate) fn is_open(pr: &TaskPr) -> bool {
    matches!(pr.state, PrState::Open | PrState::Draft)
}

/// Whether a PR will not change without someone acting: merged, closed, or every check done.
pub(crate) fn terminal(pr: &TaskPr) -> bool {
    matches!(pr.state, PrState::Merged | PrState::Closed)
        || matches!(pr.ci, CiState::Passing | CiState::Failing)
}

/// How long to wait before reading a PR again, or `None` to stop: after `previous` (none on the
/// first read), when the read before gave `before` and this one `now` (none when it failed).
/// Anything that changed brings the shortest wait back; otherwise the wait doubles up to
/// [`POLL_MAX`], where a PR with no checks, or reads that keep failing, stop.
pub(crate) fn next_poll(
    previous: Option<Duration>,
    before: Option<&TaskPr>,
    now: Option<&TaskPr>,
) -> Option<Duration> {
    if now.is_some_and(terminal) {
        return None;
    }
    let Some(previous) = previous else {
        return Some(POLL_MIN);
    };
    let changed = match (before, now) {
        (Some(b), Some(n)) => b.state != n.state || b.ci != n.ci || b.checks != n.checks,
        _ => false,
    };
    if changed {
        return Some(POLL_MIN);
    }
    let gives_up = now.is_none_or(|n| n.ci == CiState::None);
    if previous >= POLL_MAX && gives_up {
        return None;
    }
    Some((previous * 2).min(POLL_MAX))
}

/// The branch a task's PR or merge goes into: the one it started from, else the repository's
/// default.
pub(crate) fn target_branch(task: &CodeTask, repo: &Repo) -> String {
    task.base_branch
        .clone()
        .or_else(|| repo.default_branch.clone())
        .unwrap_or_else(|| "main".into())
}

/// Where git runs for a task: its worktree, or the repository when the worktree is gone.
fn folder(task: &CodeTask, repo: &Repo) -> PathBuf {
    let worktree = PathBuf::from(&task.worktree);
    if worktree.is_dir() {
        worktree
    } else {
        PathBuf::from(&repo.path)
    }
}

/// `origin`'s address, as git has it.
fn origin(dir: &Path) -> Option<String> {
    run(dir, &["remote", "get-url", "origin"], &[])
        .ok()
        .map(|u| u.trim().to_string())
        .filter(|u| !u.is_empty())
}

/// The forges whose CLI could open a PR on `remote`, in the order to try them: the one its host
/// names, else both, since each CLI knows the hosts it is signed in to.
fn candidates(remote: &str) -> Vec<Forge> {
    let host = remote_location(remote).map(|(host, _)| host);
    match host.as_deref() {
        Some("github.com") => vec![Forge::Github],
        Some(h) if h.contains("gitlab") => vec![Forge::Gitlab],
        _ => vec![Forge::Github, Forge::Gitlab],
    }
}

/// Which way a PR to `remote` (none: no remote) can go.
pub(crate) fn route(remote: Option<&str>, tools: &Forges) -> PrRoute {
    match remote {
        None => PrRoute::Local,
        Some(r) if candidates(r).into_iter().any(|f| tools.installed(f)) => PrRoute::Forge,
        Some(_) => PrRoute::Browser,
    }
}

fn count(dir: &Path, args: &[&str]) -> u32 {
    run(dir, args, &[])
        .ok()
        .and_then(|n| n.trim().parse().ok())
        .unwrap_or(0)
}

/// Whether `name` (a ref or a commit) exists.
pub(crate) fn exists(dir: &Path, name: &str) -> bool {
    run(
        dir,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("{name}^{{commit}}"),
        ],
        &[],
    )
    .is_ok()
}

/// Commits of the task's branch that `origin` does not have.
fn unpushed(dir: &Path, task: &CodeTask) -> u32 {
    let tracking = format!("refs/remotes/origin/{}", task.branch);
    let from = if exists(dir, &tracking) {
        tracking
    } else {
        task.base_commit.clone()
    };
    count(
        dir,
        &[
            "rev-list",
            "--count",
            &format!("{from}..refs/heads/{}", task.branch),
        ],
    )
}

/// A PR's body: the task's title, its commits (oldest first), the files changed with their
/// added and removed lines, and where it was made. English, as forge text usually is; the user
/// edits it before sending.
pub(crate) fn pr_body(
    task: &CodeTask,
    base: &str,
    commits: &[(String, String)],
    files: &[super::ChangedFile],
) -> String {
    let mut body = format!("{}.\n", task.title.trim_end_matches('.'));
    if !commits.is_empty() {
        body.push_str("\n## Commits\n");
        for (hash, subject) in commits.iter().take(BODY_LINES) {
            body.push_str(&format!("- {hash} {subject}\n"));
        }
        if commits.len() > BODY_LINES {
            body.push_str(&format!("- … and {} more\n", commits.len() - BODY_LINES));
        }
    }
    if !files.is_empty() {
        let added: u32 = files.iter().map(|f| f.additions).sum();
        let removed: u32 = files.iter().map(|f| f.deletions).sum();
        let n = files.len();
        body.push_str(&format!(
            "\n## Changes\n{n} file{} changed, +{added} −{removed}\n",
            if n == 1 { "" } else { "s" }
        ));
        for f in files.iter().take(BODY_LINES) {
            body.push_str(&format!(
                "- `{}` (+{} −{})\n",
                f.path, f.additions, f.deletions
            ));
        }
        if n > BODY_LINES {
            body.push_str(&format!("- … and {} more\n", n - BODY_LINES));
        }
    }
    let short: String = task.base_commit.chars().take(7).collect();
    body.push_str(&format!(
        "\n---\nMade with Cortex from the task branch `{}` (base `{base}` at `{short}`).\n",
        task.branch
    ));
    body
}

/// The task's commits since its base, oldest first, and the files they change.
fn work_of(dir: &Path, task: &CodeTask) -> (Vec<(String, String)>, Vec<super::ChangedFile>) {
    let range = format!("{}..refs/heads/{}", task.base_commit, task.branch);
    let commits = run(dir, &["log", "--reverse", "--format=%h%x09%s", &range], &[])
        .unwrap_or_default()
        .lines()
        .filter_map(|l| l.split_once('\t'))
        .map(|(h, s)| (h.to_string(), s.to_string()))
        .collect();
    let diff = format!("{}...refs/heads/{}", task.base_commit, task.branch);
    let numstat = run(dir, &["diff", "--numstat", "-M", &diff], &[]).unwrap_or_default();
    let names = run(dir, &["diff", "--name-status", "-M", &diff], &[]).unwrap_or_default();
    (commits, super::parse(&numstat, &names))
}

/// The active task, with its repository; refused for any other.
fn active(config_dir: &Path, task_id: &str) -> Result<(CodeTask, Repo), ChatError> {
    let task = load_task(config_dir, task_id)?;
    if task.state != TaskState::Active {
        return Err(ChatError::Invalid(
            "This task has no worktree; restore it first.".into(),
        ));
    }
    let repo = find_repo(config_dir, &task.repo_id)?;
    Ok((task, repo))
}

/// "Abrir PR", before anything is sent: the drafted title and body, the way it would go, and
/// what the user should know (uncommitted files are left out, commits to push).
pub(in crate::chat) fn draft(
    config_dir: &Path,
    task_id: &str,
    tools: &Forges,
) -> Result<PrDraft, ChatError> {
    let (task, repo) = active(config_dir, task_id)?;
    let dir = folder(&task, &repo);
    let base = target_branch(&task, &repo);
    let remote = origin(&dir);
    let (commits, files) = work_of(&dir, &task);
    let uncommitted = run(&dir, &["status", "--porcelain"], &[])
        .unwrap_or_default()
        .lines()
        .filter(|l| !l.trim().is_empty())
        .count() as u32;
    Ok(PrDraft {
        title: task.title.clone(),
        body: pr_body(&task, &base, &commits, &files),
        branch: task.branch.clone(),
        route: route(remote.as_deref(), tools),
        remote: remote.as_deref().map(super::without_credentials),
        base,
        commits: commits.len() as u32,
        uncommitted,
        unpushed: unpushed(&dir, &task),
    })
}

/// `git push -u origin <branch>`; what git printed (hosts print a new-PR link there).
fn push_branch(dir: &Path, branch: &str) -> Result<String, ChatError> {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["push", "-u", "origin", branch])
        .env("LC_ALL", "C")
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .output()
        .map_err(ChatError::internal)?;
    let text = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    if out.status.success() {
        Ok(text)
    } else {
        Err(ChatError::Invalid(format!(
            "Pushing {branch} failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )))
    }
}

/// A PR as the task keeps it, from what the forge reported.
fn task_pr(forge: Forge, status: PrStatus) -> TaskPr {
    let state = match status.state.as_str() {
        "open" => PrState::Open,
        "draft" => PrState::Draft,
        "merged" => PrState::Merged,
        _ => PrState::Closed,
    };
    TaskPr {
        forge,
        number: status.number,
        url: status.url,
        title: status.title,
        state,
        ci: ci_of(&status.checks),
        checks: status.checks,
        head: status.head,
        checked_at: Utc::now(),
    }
}

/// The PR with this number, as its forge reports it now.
fn view(dir: &Path, forge: Forge, number: u64, tools: &Forges) -> Result<TaskPr, ChatError> {
    let n = number.to_string();
    let (out, parse): (String, fn(&str) -> Option<PrStatus>) = match forge {
        Forge::Github => (
            cli(
                &tools.gh,
                dir,
                &[
                    "pr",
                    "view",
                    &n,
                    "--json",
                    "number,title,url,state,isDraft,reviewDecision,statusCheckRollup,headRefOid",
                ],
            )?,
            parse_gh_pr,
        ),
        Forge::Gitlab => (
            cli(&tools.glab, dir, &["mr", "view", &n, "-F", "json"])?,
            parse_glab_mr,
        ),
    };
    parse(&out)
        .map(|status| task_pr(forge, status))
        .ok_or_else(|| ChatError::Invalid("The forge's answer could not be read.".into()))
}

/// The PR number at the end of a PR's address (`…/pull/12`, `…/merge_requests/7`).
pub(crate) fn number_in(url: &str) -> Option<u64> {
    url.trim()
        .trim_end_matches('/')
        .rsplit('/')
        .next()?
        .parse()
        .ok()
}

/// Creates the PR with one forge's CLI; returns it as the forge then reports it.
fn create(
    dir: &Path,
    forge: Forge,
    tools: &Forges,
    branch: &str,
    base: &str,
    title: &str,
    body: &str,
) -> Result<TaskPr, ChatError> {
    let out = match forge {
        Forge::Github => cli(
            &tools.gh,
            dir,
            &[
                "pr", "create", "--head", branch, "--base", base, "--title", title, "--body", body,
            ],
        )?,
        Forge::Gitlab => cli(
            &tools.glab,
            dir,
            &[
                "mr",
                "create",
                "--source-branch",
                branch,
                "--target-branch",
                base,
                "--title",
                title,
                "--description",
                body,
                "--yes",
            ],
        )?,
    };
    let url = out
        .split_whitespace()
        .rev()
        .find(|w| w.starts_with("https://") || w.starts_with("http://"))
        .map(str::to_string)
        .ok_or_else(|| ChatError::Invalid("The CLI did not say where the PR is.".into()))?;
    let number = number_in(&url)
        .ok_or_else(|| ChatError::Invalid("The CLI did not say the PR's number.".into()))?;
    Ok(view(dir, forge, number, tools).unwrap_or_else(|_| TaskPr {
        forge,
        number,
        url,
        title: title.to_string(),
        state: PrState::Open,
        checks: Vec::new(),
        ci: CiState::None,
        head: None,
        checked_at: Utc::now(),
    }))
}

/// Pushes the task's branch and opens its PR with the edited `title` and `body`: through the
/// first forge CLI that can, recorded in the task; else the host's page to finish it, and why
/// no CLI could. The user confirmed the push.
pub(in crate::chat) fn open_pr(
    config_dir: &Path,
    task_id: &str,
    title: &str,
    body: &str,
    tools: &Forges,
) -> Result<Opened, ChatError> {
    let title = title.trim();
    if title.is_empty() {
        return Err(ChatError::Invalid("Give the pull request a title.".into()));
    }
    let body = crate::support::text::clip(body, BODY_CHARS);
    let (mut task, repo) = active(config_dir, task_id)?;
    if task
        .pr
        .as_ref()
        .is_some_and(|pr| matches!(pr.state, PrState::Open | PrState::Draft))
    {
        return Err(ChatError::Invalid(
            "This task already has an open pull request.".into(),
        ));
    }
    let dir = folder(&task, &repo);
    let remote = origin(&dir).ok_or_else(|| {
        ChatError::Invalid("This repository has no remote; merge the task locally instead.".into())
    })?;
    let base = target_branch(&task, &repo);
    let pushed = push_branch(&dir, &task.branch)?;
    let mut errors = Vec::new();
    for forge in candidates(&remote) {
        if !tools.installed(forge) {
            continue;
        }
        match create(&dir, forge, tools, &task.branch, &base, title, &body) {
            Ok(pr) => {
                let url = Some(pr.url.clone());
                task.pr = Some(pr);
                save_task(config_dir, &mut task)?;
                return Ok(Opened {
                    task,
                    url,
                    note: None,
                });
            }
            Err(e) => errors.push(String::from(e)),
        }
    }
    let url = compare_page(&remote, &base, &task.branch).or_else(|| link_from_push(&pushed));
    Ok(Opened {
        task,
        url,
        note: (!errors.is_empty()).then(|| errors.join("\n")),
    })
}

/// Pushes the task's branch again (after new commits), as the user confirmed.
pub(in crate::chat) fn push(config_dir: &Path, task_id: &str) -> Result<CodeTask, ChatError> {
    let (task, repo) = active(config_dir, task_id)?;
    let dir = folder(&task, &repo);
    if origin(&dir).is_none() {
        return Err(ChatError::Invalid("This repository has no remote.".into()));
    }
    push_branch(&dir, &task.branch)?;
    Ok(task)
}

/// Commits on the task's branch that `origin` does not have; 0 without a remote or worktree.
pub(in crate::chat) fn unpushed_of(config_dir: &Path, task_id: &str) -> u32 {
    let Ok((task, repo)) = active(config_dir, task_id) else {
        return 0;
    };
    let dir = folder(&task, &repo);
    if origin(&dir).is_none() {
        return 0;
    }
    unpushed(&dir, &task)
}

/// Reads the task's PR from its forge and keeps what it says; a PR found merged marks the task
/// merged, with the PR's head as what was merged.
pub(in crate::chat) fn refresh_pr(
    config_dir: &Path,
    task_id: &str,
    tools: &Forges,
) -> Result<CodeTask, ChatError> {
    let mut task = load_task(config_dir, task_id)?;
    let repo = find_repo(config_dir, &task.repo_id)?;
    let old = task
        .pr
        .clone()
        .ok_or_else(|| ChatError::Invalid("This task has no pull request.".into()))?;
    let dir = folder(&task, &repo);
    let pr = view(&dir, old.forge, old.number, tools)?;
    if pr.state == PrState::Merged && task.merged.is_none() {
        let tip = run(
            Path::new(&repo.path),
            &[
                "rev-parse",
                "--verify",
                "--quiet",
                &format!("refs/heads/{}", task.branch),
            ],
            &[],
        )
        .ok()
        .map(|t| t.trim().to_string());
        task.merged = Some(Merged {
            at: Utc::now(),
            via: super::MergeVia::Forge,
            commit: pr
                .head
                .clone()
                .or(tip)
                .unwrap_or_else(|| task.base_commit.clone()),
            into: target_branch(&task, &repo),
            result: None,
        });
    }
    task.pr = Some(pr);
    save_task(config_dir, &mut task)?;
    Ok(task)
}

/// Merges the task's open PR on its forge with `method`, then reads it again. The branch is
/// not deleted here: cleanup does that after its checks.
pub(in crate::chat) fn merge_pr(
    config_dir: &Path,
    task_id: &str,
    method: MergeMethod,
    tools: &Forges,
) -> Result<CodeTask, ChatError> {
    let task = load_task(config_dir, task_id)?;
    let repo = find_repo(config_dir, &task.repo_id)?;
    let pr = task
        .pr
        .clone()
        .filter(|pr| matches!(pr.state, PrState::Open | PrState::Draft))
        .ok_or_else(|| ChatError::Invalid("This task has no open pull request.".into()))?;
    let dir = folder(&task, &repo);
    let n = pr.number.to_string();
    match pr.forge {
        Forge::Github => {
            let flag = match method {
                MergeMethod::Merge => "--merge",
                MergeMethod::Squash => "--squash",
                MergeMethod::Rebase => "--rebase",
            };
            cli(&tools.gh, &dir, &["pr", "merge", &n, flag])?;
        }
        Forge::Gitlab => {
            let mut args = vec!["mr", "merge", n.as_str(), "--yes"];
            match method {
                MergeMethod::Merge => {}
                MergeMethod::Squash => args.push("--squash"),
                MergeMethod::Rebase => args.push("--rebase"),
            }
            cli(&tools.glab, &dir, &args)?;
        }
    }
    refresh_pr(config_dir, task_id, tools)
}

/// The id of a GitHub Actions job in a check's address (`…/actions/runs/1/job/2`).
fn job_id(url: &str) -> Option<&str> {
    let (_, rest) = url.split_once("/job/")?;
    let id = rest.split(['/', '?', '#']).next()?;
    (!id.is_empty() && id.chars().all(|c| c.is_ascii_digit())).then_some(id)
}

/// The end of a log: its last [`LOG_LINES`] lines, at most [`LOG_CHARS`] characters.
pub(crate) fn log_tail(log: &str) -> String {
    let lines: Vec<&str> = log.lines().collect();
    let tail = lines[lines.len().saturating_sub(LOG_LINES)..].join("\n");
    let chars: Vec<char> = tail.chars().collect();
    chars[chars.len().saturating_sub(LOG_CHARS)..]
        .iter()
        .collect()
}

/// The failing checks of the task's PR, read again from the forge, with the end of each log
/// GitHub keeps for an Actions job. The page sends them to the task's agent when the user asks.
pub(in crate::chat) fn ci_failures(
    config_dir: &Path,
    task_id: &str,
    tools: &Forges,
) -> Result<CiFailures, ChatError> {
    let task = refresh_pr(config_dir, task_id, tools)?;
    let repo = find_repo(config_dir, &task.repo_id)?;
    let pr = task
        .pr
        .clone()
        .ok_or_else(|| ChatError::Invalid("This task has no pull request.".into()))?;
    let dir = folder(&task, &repo);
    let checks: Vec<FailedCheck> = pr
        .checks
        .iter()
        .filter(|c| c.state == CheckState::Failed)
        .map(|c| FailedCheck {
            name: c.name.clone(),
            url: c.url.clone(),
            log: match (pr.forge, job_id(&c.url)) {
                (Forge::Github, Some(job)) => cli(
                    &tools.gh,
                    &dir,
                    &["run", "view", "--job", job, "--log-failed"],
                )
                .ok()
                .map(|log| log_tail(&log))
                .filter(|log| !log.trim().is_empty()),
                _ => None,
            },
        })
        .collect();
    if checks.is_empty() {
        return Err(ChatError::Invalid(
            "No check of this pull request is failing.".into(),
        ));
    }
    Ok(CiFailures {
        number: pr.number,
        url: pr.url,
        checks,
    })
}

#[cfg(test)]
mod tests;
