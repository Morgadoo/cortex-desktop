//! Coding sessions: what the model is told about the repository it works in, the working tree's
//! changes for the Changes panel, and the Código pillar's repositories and code tasks.
//!
//! Like Mistral Vibe and other coding agents, a session reads the project's own agent
//! instructions (`AGENTS.md`, `CLAUDE.md`, ...) and knows its git branch and status, so the
//! model starts oriented instead of spending steps to find out.

use std::path::Path;
use std::process::Command;

use serde::{Deserialize, Serialize};

/// Files a project keeps its instructions for coding agents in, read in this order.
const INSTRUCTION_FILES: &[&str] = &[
    "AGENTS.md",
    "CLAUDE.md",
    ".github/copilot-instructions.md",
    "VIBE.md",
];
/// Characters of project instructions put in the prompt.
const INSTRUCTION_CHARS: usize = 10_000;
/// Bytes of an instruction file read at most.
const INSTRUCTION_BYTES: u64 = 1024 * 1024;
/// Status lines put in the prompt.
const STATUS_LINES: usize = 30;
/// Bytes of diff sent to the Changes panel.
const DIFF_BYTES: usize = 400_000;

fn git(dir: &Path, args: &[&str]) -> Option<String> {
    let mut command = Command::new("git");
    command
        .args([
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "core.fsmonitor=false",
        ])
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("LC_ALL", "C");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let out = command.output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// The system-prompt section for a coding session in `dir`.
pub(crate) fn prompt(dir: &str) -> String {
    let path = Path::new(dir);
    let mut out = format!(
        "\n\nThis is a coding session in the folder `{dir}`. Commands and file tools start in \
         it: use paths relative to it (`src/main.rs`), never this folder's full path."
    );
    if let Some(test) = test_command(path) {
        out.push_str(&format!(
            " The repository's `{}` names its test command: `{test}`.",
            environment::CONFIG_FILE
        ));
    }
    if let Some(branch) = git(path, &["rev-parse", "--abbrev-ref", "HEAD"]) {
        out.push_str(&format!("\n\nGit: on branch `{}`.", branch.trim()));
        let status = git(path, &["status", "--porcelain=v1"]).unwrap_or_default();
        let lines: Vec<&str> = status.lines().collect();
        if lines.is_empty() {
            out.push_str(" The working tree is clean.");
        } else {
            out.push_str(&format!(" Uncommitted changes ({} files):\n", lines.len()));
            for line in lines.iter().take(STATUS_LINES) {
                out.push_str(&format!("{line}\n"));
            }
            if lines.len() > STATUS_LINES {
                out.push_str(&format!("… and {} more\n", lines.len() - STATUS_LINES));
            }
        }
        if let Some(log) =
            git(path, &["log", "--oneline", "-5", "--no-decorate"]).filter(|l| !l.trim().is_empty())
        {
            out.push_str(&format!("\nRecent commits:\n{}", log.trim_end()));
        }
        out.push_str("\nDo not commit, push or rewrite history unless the user asks.");
    }
    if let Some((name, text)) = instructions(path) {
        let text: String = crate::support::text::clip(&text, INSTRUCTION_CHARS);
        out.push_str(&format!(
            "\n\nThe project's instructions for coding agents, from `{name}` (follow them):\n<project_instructions>\n{}\n</project_instructions>",
            text.trim()
        ));
    }
    out
}

/// How to work in a coding session (change `dogfood-fixes-1`), in about 250 tokens: the harness
/// study found a short prompt that says only what the model has (Oppi's, ~230 tokens) does
/// better than a long one, above all with weaker models. Each line answers a failure from the
/// dogfood: asking the user to run commands, proposing tasks instead of doing them, editing the
/// plan unasked, repeating a failed edit, and claiming an edit that failed. `has_run`: the shell
/// tool is on offer, so the prompt never names a tool the model does not have.
pub(crate) fn work_rules(has_run: bool) -> String {
    let mut rules = String::from(
        "\n\nHow to work here:\n\
         - Do what was asked until it is done; do not stop to ask permission for work that is \
         already part of the request, and do not answer with a list of proposed tasks instead of \
         doing them.\n\
         - Explore first: search file contents for the names you need, then read the lines around \
         each hit by line number.\n\
         - Edit with exact text copied from what you read (without the line numbers). An edit \
         that succeeds shows the changed lines, so there is no need to read the file again. If \
         an edit fails, read the lines it shows and fix old_string; never repeat the same call.\n\
         - If a step fails twice, stop and think of other causes before trying something else.\n\
         - Keep changes focused; do not edit plans, changelogs or other files you were not asked \
         to change.\n",
    );
    if has_run {
        rules.push_str(
            "- Run the project's checks (tests, type checks, build) yourself with `run` and fix \
             what fails; never ask the user to run a command. Commands that only read run \
             without asking.\n",
        );
    }
    rules.push_str(
        "- End with a short summary: what you changed, what you checked and how, and anything \
         left undone. Never say a change was made when its tool call failed.",
    );
    rules
}

/// The test command `cortex.json` in `dir` names (R3.5's Testes), when the file is a valid plain
/// file; its first line, as the model is told it.
fn test_command(dir: &Path) -> Option<String> {
    let test = environment::read_config(dir).ok()??.test?;
    Some(test.lines().next()?.trim().to_string()).filter(|t| !t.is_empty())
}

/// The first of the project's instruction files in `dir` that is a regular file of the folder
/// itself: not a link, nor reached through a linked folder, nor a hard link, so a repository
/// (or a command the model ran) cannot point `AGENTS.md` at a secret (a key, a task's copied
/// `.env`) and have it put in the prompt.
fn instructions(dir: &Path) -> Option<(&'static str, String)> {
    let root = dir.canonicalize().ok()?;
    INSTRUCTION_FILES
        .iter()
        .find_map(|name| Some((*name, read_instructions(&root, name)?)))
}

/// `name` under the canonical folder `root`, when it is a plain file of it. The folders on the
/// way must be real ones; on Unix the file is then opened once without following a final link
/// (`O_NOFOLLOW`) and the open file itself is checked and read: a regular file with no other
/// name (a hard link to a secret has two), so nothing can be swapped in between the check and
/// the read. Elsewhere the path is checked, then read.
fn read_instructions(root: &Path, name: &str) -> Option<String> {
    use std::io::Read as _;
    let file = root.join(name);
    let parent = file.parent()?;
    if parent.canonicalize().ok()? != parent {
        return None;
    }
    #[cfg(unix)]
    let handle = {
        use std::os::unix::fs::{MetadataExt as _, OpenOptionsExt as _};
        let handle = std::fs::OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(&file)
            .ok()?;
        let meta = handle.metadata().ok()?;
        if !meta.file_type().is_file() || meta.nlink() != 1 || meta.len() > INSTRUCTION_BYTES {
            return None;
        }
        handle
    };
    #[cfg(not(unix))]
    let handle = {
        let meta = std::fs::symlink_metadata(&file).ok()?;
        let plain = meta.file_type().is_file()
            && meta.len() <= INSTRUCTION_BYTES
            && file.canonicalize().is_ok_and(|real| real == file);
        if !plain {
            return None;
        }
        std::fs::File::open(&file).ok()?
    };
    let mut bytes = Vec::new();
    handle
        .take(INSTRUCTION_BYTES)
        .read_to_end(&mut bytes)
        .ok()?;
    String::from_utf8(bytes).ok()
}

fn parse(numstat: &str, names: &str) -> Vec<ChangedFile> {
    // `R100\told\tnew` for a rename, `M\tpath` for the rest.
    let statuses: Vec<(String, &str, Option<String>)> = names
        .lines()
        .filter_map(|line| {
            let mut parts = line.split('\t');
            let code = parts.next()?;
            let first = parts.next()?;
            let path = parts.next_back().unwrap_or(first);
            let status = match code.chars().next()? {
                'A' => "added",
                'D' => "deleted",
                'R' => "renamed",
                _ => "modified",
            };
            let from = (status == "renamed").then(|| first.to_string());
            Some((path.to_string(), status, from))
        })
        .collect();
    numstat
        .lines()
        .filter_map(|line| {
            let mut parts = line.splitn(3, '\t');
            let additions = parts.next()?.parse().unwrap_or(0);
            let deletions = parts.next()?.parse().unwrap_or(0);
            let raw = parts.next()?;
            // A rename reads `old => new` or `dir/{old => new}/file`.
            let path = if let (Some(open), Some(close)) = (raw.find('{'), raw.find('}')) {
                let inner = &raw[open + 1..close];
                let new = inner.split(" => ").last().unwrap_or(inner);
                format!("{}{}{}", &raw[..open], new, &raw[close + 1..]).replace("//", "/")
            } else {
                raw.split(" => ").last().unwrap_or(raw).to_string()
            };
            let (status, from) = statuses
                .iter()
                .find(|(p, ..)| *p == path)
                .map_or(("modified", None), |(_, s, from)| (*s, from.clone()));
            Some(ChangedFile {
                path,
                status: status.to_string(),
                additions,
                deletions,
                from,
            })
        })
        .collect()
}

mod agent_runs;
mod checkpoints;
mod deliverables;
mod environment;
mod folders;
mod generated;
mod integration;
mod overlaps;
mod pull_requests;
mod task_pr;
mod task_runs;
mod tasks;
mod workspace;
mod worktrees;
pub(in crate::chat) use agent_runs::{
    record as record_agent_run, session_for as agent_session, AgentRun,
};
pub use agent_runs::{AgentSession, AgentUsage};
pub use checkpoints::*;
pub use deliverables::*;
pub(in crate::chat) use environment::{
    approve as approve_environment, hidden_files, process_env, seed, start as start_task_command,
    user_env, view as environment_view,
};
pub use environment::{SetupState, TaskCommand, TaskEnvironmentView};
pub use folders::*;
pub use integration::*;
pub use overlaps::*;
pub use pull_requests::*;
pub use task_pr::*;
pub use task_runs::*;
pub use tasks::*;
pub use workspace::*;
pub use worktrees::*;

#[cfg(test)]
mod prompt_tests;
#[cfg(test)]
mod testing;
#[cfg(test)]
mod tests;
