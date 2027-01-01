//! Reconcile task outcomes on list refresh without making the window wait for the network.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use chrono::Utc;
use cortex_machines::task_shell::worktree_git;

use super::{
    git, list_repos, list_tasks, load_task, save_task, task_pr, CodeTask, Forge, Forges, MergeVia,
    Merged, PrState, Repo, TaskState,
};
use crate::chat::egress::{Pass, Purpose};

/// The folders of the active tasks of the repository at `main`, and those that its others had.
pub(crate) fn task_folders(config_dir: &Path, main: &Path) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let is_it = |path: &Path| super::main_checkout(path).as_deref().unwrap_or(path) == main;
    let (active, gone): (Vec<_>, Vec<_>) = list_repos(config_dir)
        .into_iter()
        .filter(|repo| is_it(Path::new(&repo.path)))
        .flat_map(|repo| list_tasks(config_dir, Some(&repo.id)))
        .partition(|task| task.state == TaskState::Active);
    let folders = |tasks: Vec<CodeTask>| tasks.into_iter().map(|t| t.worktree.into()).collect();
    (folders(active), folders(gone))
}

#[derive(Default)]
pub(in crate::chat) struct TaskRefresh(Mutex<HashMap<String, Instant>>);

fn pending(task: &CodeTask) -> bool {
    task.state != TaskState::Archived && task.merged.is_none()
}

pub(super) fn observe_tip(config: &Path, task: &mut CodeTask) {
    if let Ok(repo) = super::find_repo(config, &task.repo_id) {
        if let Some(tip) = super::integration::tip(Path::new(&repo.path), &task.branch) {
            task.last_tip = Some(tip);
        }
    }
}

/// A manual commit can be merged and its branch deleted before the next list refresh.
pub(in crate::chat) fn remember_tip(config: &Path, id: &str) {
    if let Ok(mut task) = load_task(config, id) {
        observe_tip(config, &mut task);
        let _ = save_task(config, &mut task);
    }
}

impl TaskRefresh {
    pub(in crate::chat) fn due(&self, config: &Path, tasks: &[CodeTask]) -> Vec<Repo> {
        let repos = list_repos(config);
        let mut last = self.0.lock().unwrap_or_else(|e| e.into_inner());
        repos
            .into_iter()
            .filter(|repo| {
                if !tasks.iter().any(|t| t.repo_id == repo.id && pending(t))
                    || last
                        .get(&repo.id)
                        .is_some_and(|at| at.elapsed() < Duration::from_secs(180))
                {
                    return false;
                }
                last.insert(repo.id.clone(), Instant::now());
                true
            })
            .collect()
    }

    pub(in crate::chat) fn check(config: &Path, repo: &Repo) -> Vec<CodeTask> {
        let dir = Path::new(&repo.path);
        if !dir.join(".git").exists() {
            return vec![];
        }
        let branch = default_branch(dir, repo);
        let remote = git(dir, &["remote", "get-url", "origin"])
            .map(|url| super::without_credentials(url.trim()))
            .filter(|url| Pass::new(config, Purpose::Connector).check(url).is_ok());
        if remote.is_some() {
            fetch(dir, &branch, FETCH_LIMIT);
        }
        // Snapshot tasks first: a new task created after reading refs would look deleted.
        let tasks = list_tasks(config, Some(&repo.id));
        let Some(refs) = git(
            dir,
            &[
                "for-each-ref",
                "--format=%(symref) %(refname) %(objectname)",
                "refs/heads",
                "refs/remotes/origin",
            ],
        ) else {
            return vec![];
        };
        // A symbolic tracking ref pointing to the task itself is not evidence of a merge.
        let refs: HashMap<_, _> = refs
            .lines()
            .filter_map(|s| s.strip_prefix(' ')?.split_once(' '))
            .collect();
        let targets: HashSet<_> = [
            format!("refs/heads/{branch}"),
            format!("refs/remotes/origin/{branch}"),
        ]
        .iter()
        .filter_map(|r| refs.get(r.as_str()).copied())
        .collect();
        let mut patches = HashMap::new();
        let mut requests = None;
        let mut changed = Vec::new();
        for task in tasks.into_iter().filter(pending) {
            let local = refs
                .get(format!("refs/heads/{}", task.branch).as_str())
                .copied();
            let tip = local
                .or(task
                    .last_tip
                    .as_deref()
                    .filter(|tip| *tip != task.base_commit))
                .or_else(|| task.pr.as_ref()?.head.as_deref())
                .or_else(|| {
                    refs.get(format!("refs/remotes/origin/{}", task.branch).as_str())
                        .copied()
                });
            let merged = tip
                .filter(|tip| *tip != task.base_commit && task.branch != branch)
                .filter(|tip| {
                    targets
                        .iter()
                        .any(|target| integrated(dir, &task.base_commit, tip, target, &mut patches))
                })
                .map(|tip| Merged {
                    via: MergeVia::Elsewhere,
                    commit: tip.into(),
                    into: branch.clone(),
                    at: Utc::now(),
                    result: None,
                });
            let closed = merged.is_none()
                && (local.is_none()
                    || tip.is_some_and(|tip| {
                        if tip == task.base_commit {
                            return false;
                        }
                        let known = task
                            .pr
                            .as_ref()
                            .filter(|pr| pr.head.as_deref().is_none_or(|head| head == tip));
                        let found = requests.get_or_insert_with(|| {
                            remote.as_deref().and_then(|url| {
                                forge_heads(dir, url, &Forges::by_itself(config, url))
                            })
                        });
                        found
                            .as_ref()
                            .and_then(|heads| heads.get(tip))
                            .copied()
                            .unwrap_or_else(|| match known {
                                Some(pr) => pr.state == PrState::Closed,
                                None => task.closed && task.last_tip.as_deref() == Some(tip),
                            })
                    }));
            let outcome = merged.is_some() || closed != task.closed;
            if !outcome && tip == task.last_tip.as_deref() {
                continue;
            }
            // A run, archive or PR refresh may have finished during the Git reads.
            let Ok(mut current) = load_task(config, &task.id) else {
                continue;
            };
            if current.updated_at != task.updated_at || !pending(&current) {
                continue;
            }
            current.last_tip = tip.map(str::to_owned);
            current.merged = merged;
            current.closed = closed;
            if save_task(config, &mut current).is_ok() && outcome {
                changed.push(current);
            }
        }
        changed
    }
}

pub(super) fn default_branch(dir: &Path, repo: &Repo) -> String {
    git(dir, &["symbolic-ref", "-q", "refs/remotes/origin/HEAD"])
        .and_then(|s| {
            s.trim()
                .strip_prefix("refs/remotes/origin/")
                .map(str::to_owned)
        })
        .or_else(|| repo.default_branch.clone())
        .unwrap_or_else(|| "main".into())
}

/// How long the fetch may take: less than the time between two of them.
const FETCH_LIMIT: Duration = Duration::from_secs(120);

/// An explicit destination and empty refmap prevent a configured wildcard from updating other refs.
fn fetch(dir: &Path, branch: &str, limit: Duration) {
    // A symbolic tracking ref could redirect the fetch into a local branch.
    let dest = format!("refs/remotes/origin/{branch}");
    if git(dir, &["check-ref-format", &dest]).is_none()
        || git(dir, &["symbolic-ref", "-q", &dest]).is_some()
    {
        return;
    }
    let spec = format!("+refs/heads/{branch}:refs/remotes/origin/{branch}");
    let mut git = worktree_git(
        dir,
        &[
            "fetch",
            "--quiet",
            "--no-tags",
            "--no-prune",
            "--no-recurse-submodules",
            "--no-write-fetch-head",
            "--refmap=",
            "origin",
            &spec,
        ],
    );
    git.env("GIT_TERMINAL_PROMPT", "0")
        .env("GCM_INTERACTIVE", "never")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if let Err(e) = run_within(&mut git, limit) {
        log::warn!("the project's remote was not read: {e}");
    }
}

/// Runs `command` and, if it takes longer than `limit`, ends it and what it started: Git leaves a
/// transfer to other programs. First as a person would, so that Git takes its own files away.
fn run_within(command: &mut Command, limit: Duration) -> std::io::Result<()> {
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(command, 0);
    let mut child = command.spawn()?;
    let mut ended = |limit: Duration| -> std::io::Result<bool> {
        let start = Instant::now();
        while child.try_wait()?.is_none() {
            if start.elapsed() >= limit {
                return Ok(false);
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        Ok(true)
    };
    if ended(limit)? {
        return Ok(());
    }
    #[cfg(target_os = "linux")]
    {
        use rustix::process::{kill_process_group, Pid, Signal};
        // Not yet waited for, so its number is still its own.
        let group = Pid::from_child(&child);
        let _ = kill_process_group(group, Signal::TERM);
        std::thread::sleep(Duration::from_millis(500));
        let _ = kill_process_group(group, Signal::KILL);
    }
    child.kill()?;
    child.wait()?;
    Err(std::io::Error::new(
        std::io::ErrorKind::TimedOut,
        format!("no answer in {} s", limit.as_secs()),
    ))
}

/// Compare raw NUL-delimited paths, including both sides of renames. No pathspec expansion.
fn paths(dir: &Path, from: &str, to: &str) -> Option<HashSet<Vec<u8>>> {
    let out = worktree_git(
        dir,
        &[
            "diff",
            "--ignore-submodules=none",
            "--no-renames",
            "--name-only",
            "-z",
            from,
            to,
            "--",
        ],
    )
    .output()
    .ok()?;
    out.status.success().then(|| {
        out.stdout
            .split(|b| *b == 0)
            .filter(|p| !p.is_empty())
            .map(Vec::from)
            .collect()
    })
}

type Patches = HashSet<String>;

/// Stream raw patches directly between Git processes, including binary patches.
fn patch_ids(dir: &Path, range: &str) -> Option<Vec<String>> {
    let mut log = worktree_git(
        dir,
        &[
            "log",
            "--no-color",
            "--no-ext-diff",
            "--no-textconv",
            "--no-renames",
            "--ignore-submodules=none",
            "--binary",
            "--format=commit %H",
            "-p",
            range,
            "--",
        ],
    )
    .stdout(Stdio::piped())
    .stderr(Stdio::null())
    .spawn()
    .ok()?;
    let result = worktree_git(dir, &["patch-id", "--stable"])
        .stdin(log.stdout.take()?)
        .output();
    let success = log.wait().ok()?.success();
    let out = result.ok()?;
    (success && out.status.success()).then(|| {
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter_map(|line| line.split_once(' ').map(|(id, _)| id.to_owned()))
            .collect()
    })
}

fn integrated(
    dir: &Path,
    base: &str,
    tip: &str,
    target: &str,
    cache: &mut HashMap<String, Option<Patches>>,
) -> bool {
    // Only object IDs from the saved record may enter Git revision arguments.
    let oid = |s: &str| matches!(s.len(), 40 | 64) && s.bytes().all(|b| b.is_ascii_hexdigit());
    if target == base || !oid(base) || !oid(tip) {
        return false;
    }
    let range = format!("{base}..{tip}");
    let Some(count) = git(dir, &["rev-list", "--count", &range])
        .and_then(|s| s.trim().parse::<usize>().ok())
        .filter(|n| *n > 0)
    else {
        return false;
    };
    if git(dir, &["merge-base", "--is-ancestor", tip, target]).is_some() {
        return true;
    }
    if paths(dir, base, tip).is_some_and(|changed| {
        !changed.is_empty()
            && paths(dir, tip, target).is_some_and(|diff| changed.is_disjoint(&diff))
    }) {
        return true;
    }
    let Some(ours) = patch_ids(dir, &range).filter(|ids| ids.len() == count) else {
        return false;
    };
    let theirs = cache
        .entry(format!("{base}..{target}"))
        .or_insert_with_key(|range| patch_ids(dir, range).map(|ids| ids.into_iter().collect()));
    theirs
        .as_ref()
        .is_some_and(|ids| ours.iter().all(|id| ids.contains(id)))
}

/// Index PR heads once per repository. Matching the commit also covers renamed and deleted refs.
fn forge_heads(dir: &Path, remote: &str, tools: &Forges) -> Option<HashMap<String, bool>> {
    super::remote_location(remote)?;
    for forge in task_pr::candidates(remote) {
        let result = match forge {
            Forge::Github => task_pr::cli(
                tools,
                Forge::Github,
                dir,
                &[
                    "pr",
                    "list",
                    "--state",
                    "all",
                    "--limit",
                    "1000",
                    "--json",
                    "headRefName,headRefOid,state",
                ],
            ),
            Forge::Gitlab => task_pr::cli(
                tools,
                Forge::Gitlab,
                dir,
                &[
                    "mr",
                    "list",
                    "--all",
                    "--per-page",
                    "100",
                    "--output",
                    "json",
                ],
            ),
        };
        let Ok(json) = result else { continue };
        let rows: Vec<serde_json::Value> = serde_json::from_str(&json).ok()?;
        let mut heads = HashMap::new();
        for row in rows {
            let Some(head) = row["headRefOid"].as_str().or(row["sha"].as_str()) else {
                continue;
            };
            let closed = matches!(row["state"].as_str(), Some("CLOSED" | "closed"));
            *heads.entry(head.into()).or_insert(true) &= closed;
        }
        return Some(heads);
    }
    None
}

#[cfg(test)]
mod tests;
