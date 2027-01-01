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
use std::process::Stdio;
use std::time::Duration;

use chrono::Utc;

use super::worktrees::run;
use super::{
    compare_page, find_repo, link_from_push, load_task, parse_gh_pr, parse_glab_mr,
    remote_location, save_task, Check, CheckState, CodeTask, PrStatus, Repo, TaskState,
};
use crate::chat::egress::{Pass, Purpose};
use crate::chat::error::ChatError;

mod types;
pub use types::*;

/// The forge CLIs to run; tests point them at scripts.
#[derive(Clone)]
pub(crate) struct Forges {
    pub gh: String,
    pub glab: String,
    /// Asked before each run of one, for what nobody asked for ([`Forges::by_itself`]).
    pub may: Option<(Pass, String)>,
}

impl Default for Forges {
    fn default() -> Self {
        Self {
            gh: "gh".into(),
            glab: "glab".into(),
            may: None,
        }
    }
}

impl Forges {
    /// For what the app reads by itself about `url`: nothing with Private on.
    pub(crate) fn by_itself(config_dir: &Path, url: &str) -> Self {
        let pass = Pass::new(config_dir, Purpose::Connector);
        Self {
            may: Some((pass, url.into())),
            ..Self::default()
        }
    }

    /// When to look again after waiting `wait`, while the gate lets nothing be read: that says nothing
    /// of the forge.
    pub(crate) fn paused(&self, wait: Duration) -> Option<Duration> {
        let (pass, url) = self.may.as_ref()?;
        pass.check(url).is_err().then(|| wait.max(POLL_MIN))
    }

    fn program(&self, forge: Forge) -> &str {
        match forge {
            Forge::Github => &self.gh,
            Forge::Gitlab => &self.glab,
        }
    }

    fn installed(&self, forge: Forge) -> bool {
        cli(self, forge, Path::new("."), &["--version"]).is_ok()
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
pub(super) fn cli(
    forges: &Forges,
    forge: Forge,
    dir: &Path,
    args: &[&str],
) -> Result<String, ChatError> {
    if let Some((pass, url)) = &forges.may {
        pass.check(url)?;
    }
    let program = forges.program(forge);
    let mut command = super::pull_requests::forge(program, dir);
    command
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
        Err(ChatError::Invalid(if out.stderr.trim_ascii().is_empty() {
            format!("{program} failed.")
        } else {
            super::said(program, &out.stderr, None)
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

/// `to` when a push from `dir` goes to those addresses alone, else an answer with those of now,
/// without credentials, for `push-to.ts`; one for large files of `branch` alone is after a tab.
pub(in crate::chat) fn agreed(
    dir: &Path,
    to: Option<Vec<String>>,
    branch: Option<&str>,
    ui_text: &dyn Fn(&str) -> String,
) -> Result<Vec<String>, ChatError> {
    // Git takes a group of that name before the remote, and `get-url` does not say so.
    if run(dir, &["config", "--get-all", "remotes.origin"], &[]).is_ok() {
        return Err(ChatError::Invalid(ui_text("This project’s Git settings have remotes.origin, which sends a push to other remotes than origin. Remove it and try again.")));
    }
    let mut now = Vec::new();
    let remotes = run(dir, &["remote"], &[])?;
    if remotes.lines().any(|name| name == "origin") {
        let all = ["remote", "get-url", "--push", "--all", "origin"];
        let read = run(dir, &all, &[])?;
        now.extend(read.split_terminator('\n').map(super::without_credentials));
        let files = branch.map(|branch| super::lfs::apart(dir, branch, ui_text));
        now.extend(files.transpose()?.flatten().map(|at| format!("\t{at}")));
    }
    to.filter(|to| *to == now)
        .ok_or_else(|| ChatError::Invalid(format!("[push-to]\n{}", now.join("\n"))))
}

/// [`agreed`] for the task's branch: a push of it, or its deletion by a clean-up.
pub(in crate::chat) fn push_agreed(
    config_dir: &Path,
    task_id: &str,
    to: Option<Vec<String>>,
    cleanup: bool,
) -> Result<Vec<String>, ChatError> {
    let task = load_task(config_dir, task_id)?;
    let repo = find_repo(config_dir, &task.repo_id)?;
    let dir = cleanup.then(|| PathBuf::from(&repo.path));
    let dir = dir.unwrap_or_else(|| folder(&task, &repo));
    let ui_text = crate::chat::ui_language::shown_text(config_dir);
    agreed(&dir, to, (!cleanup).then_some(&task.branch), &ui_text)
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
pub(super) fn candidates(remote: &str) -> Vec<Forge> {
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
            let what = if f.submodule { "submodule, " } else { "" };
            body.push_str(&format!(
                "- `{}` ({what}+{} −{})\n",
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

/// The task's commits since its base, oldest first.
fn commits_of(dir: &Path, task: &CodeTask) -> Result<Vec<(String, String)>, ChatError> {
    let range = format!("{}..refs/heads/{}", task.base_commit, task.branch);
    Ok(
        run(dir, &["log", "--reverse", "--format=%h%x09%s", &range], &[])?
            .lines()
            .filter_map(|l| l.split_once('\t'))
            .map(|(h, s)| (h.to_string(), s.to_string()))
            .collect(),
    )
}

pub(super) fn reviewed_files(
    dir: &Path,
    task: &CodeTask,
) -> Result<Vec<super::ChangedFile>, ChatError> {
    let range = format!("{}...refs/heads/{}", task.base_commit, task.branch);
    super::workspace::diff_files(dir, &[&range])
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
    let commits = commits_of(&dir, &task)?;
    let files = reviewed_files(&dir, &task)?;
    let uncommitted = run(&dir, &["status", "--porcelain"], &[])?
        .lines()
        .filter(|l| !l.trim().is_empty())
        .count() as u32;
    Ok(PrDraft {
        title: task.title.clone(),
        body: pr_body(&task, &base, &commits, &files),
        branch: task.branch.clone(),
        route: route(remote.as_deref(), tools),
        base,
        commits: commits.len() as u32,
        uncommitted,
        unpushed: unpushed(&dir, &task),
    })
}

/// `git push -u origin <branch>`, only to `to`; what git printed (hosts print a new-PR link).
fn push_branch(
    config_dir: &Path,
    dir: &Path,
    task: &CodeTask,
    to: Vec<String>,
) -> Result<String, ChatError> {
    let ui_text = crate::chat::ui_language::shown_text(config_dir);
    let range = super::lfs::Range::Made(Some(&task.base_commit));
    let to = agreed(dir, Some(to), Some(&task.branch), &ui_text)?;
    super::lfs::send(dir, &task.branch, range, &ui_text)?;
    agreed(dir, Some(to), Some(&task.branch), &ui_text)?;
    let branch = task.branch.as_str();
    let out = cortex_machines::task_shell::worktree_git(dir, &["push", "-u", "origin", branch])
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
        Err(ChatError::Invalid(super::git_said(
            dir,
            &["push"],
            &out.stderr,
            &str::to_string,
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
                tools,
                Forge::Github,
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
            cli(tools, Forge::Gitlab, dir, &["mr", "view", &n, "-F", "json"])?,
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
            tools,
            Forge::Github,
            dir,
            &[
                "pr", "create", "--head", branch, "--base", base, "--title", title, "--body", body,
            ],
        )?,
        Forge::Gitlab => cli(
            tools,
            Forge::Gitlab,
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
    to: Vec<String>,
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
    reviewed_files(&dir, &task)?;
    let pushed = push_branch(config_dir, &dir, &task, to)?;
    let mut errors = Vec::new();
    for forge in candidates(&remote) {
        if !tools.installed(forge) {
            continue;
        }
        match create(&dir, forge, tools, &task.branch, &base, title, &body) {
            Ok(pr) => {
                let url = Some(pr.url.clone());
                task.closed = false;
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
pub(in crate::chat) fn push(
    config_dir: &Path,
    task_id: &str,
    to: Vec<String>,
) -> Result<CodeTask, ChatError> {
    let (task, repo) = active(config_dir, task_id)?;
    let dir = folder(&task, &repo);
    if origin(&dir).is_none() {
        return Err(ChatError::Invalid("This repository has no remote.".into()));
    }
    reviewed_files(&dir, &task)?;
    push_branch(config_dir, &dir, &task, to)?;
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
    // Repository reconciliation or archiving may have finished during the forge request.
    task = load_task(config_dir, task_id)?;
    if task.pr.as_ref() != Some(&old) {
        return Ok(task);
    }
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
    task.closed = pr.state == PrState::Closed && task.merged.is_none();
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
    revision: &str,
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
            cli(
                tools,
                Forge::Github,
                &dir,
                &["pr", "merge", &n, flag, "--match-head-commit", revision],
            )?;
        }
        Forge::Gitlab => {
            let mut args = vec!["mr", "merge", n.as_str(), "--yes"];
            match method {
                MergeMethod::Merge => {}
                MergeMethod::Squash => args.push("--squash"),
                MergeMethod::Rebase => args.push("--rebase"),
            }
            args.extend(["--sha", revision]);
            cli(tools, Forge::Gitlab, &dir, &args)?;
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
                    tools,
                    Forge::Github,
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
