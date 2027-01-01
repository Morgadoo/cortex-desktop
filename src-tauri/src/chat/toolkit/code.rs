//! Coding sessions: what the model is told about the repository it works in, the working tree's
//! changes for the Changes panel, and the Código pillar's repositories and code tasks.
//!
//! Like Mistral Vibe and other coding agents, a session reads the project's own agent
//! instructions (`AGENTS.md`, `CLAUDE.md`, ...) and knows its git branch and status, so the
//! model starts oriented instead of spending steps to find out.

use std::path::Path;
use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::chat::error::ChatError;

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

pub(in crate::chat) fn git(dir: &Path, args: &[&str]) -> Option<String> {
    git_output(folder_git::git_in(dir, args, &[]).ok()?)
}

/// [`git`], which also fetches nothing that is missing in a partial clone.
#[cfg_attr(
    not(target_os = "linux"),
    allow(dead_code, reason = "only Linux has the package store")
)]
pub(in crate::chat) fn git_offline(dir: &Path, args: &[&str]) -> Option<String> {
    let env = [("GIT_ALLOW_PROTOCOL", std::ffi::OsStr::new("none"))];
    git_output(folder_git::git_in(dir, args, &env).ok()?)
}

fn repository_top(
    path: &Path,
    _approved: &[crate::tools::allowed_folder::AllowedFolder],
) -> Option<String> {
    let lookup = cortex_machines::task_shell::worktree_git(path, &["rev-parse", "--show-toplevel"]);
    // Selection may start below a repository. Let this read-only lookup reach the
    // approved root, keeping the stricter per-directory ceiling for mutations.
    #[cfg(test)]
    let lookup = {
        let mut lookup = lookup;
        if let Some(parent) = path
            .ancestors()
            .find(|dir| _approved.iter().any(|root| root.path == *dir))
            .and_then(Path::parent)
        {
            lookup.env("GIT_CEILING_DIRECTORIES", parent);
        }
        lookup
    };
    git_output(lookup)
}

/// A program's own words, marked as such: the window shows them under Details, below its own
/// sentence for the action (`ui/failure.ts` reads the mark). `advice` is the app's part, above it.
pub(in crate::chat) fn said(program: &str, words: &[u8], advice: Option<&str>) -> String {
    let words = String::from_utf8_lossy(words);
    let marked = format!("[said:{program}]\n{}", words.trim());
    match advice {
        Some(advice) => format!("{advice}\n{marked}"),
        None => marked,
    }
}

/// What Git with `args` said in `dir` when it failed, marked, under what the person can do, if
/// that is known.
pub(in crate::chat) fn git_said(
    dir: &Path,
    args: &[&str],
    stderr: &[u8],
    ui_text: &dyn Fn(&str) -> String,
) -> String {
    let words = String::from_utf8_lossy(stderr);
    let advice = what_to_do(dir, args, words.trim(), ui_text);
    said("git", stderr, advice.as_deref())
}

/// What the person can do when Git with `args` failed in `dir`, from what it `said`: a filter did
/// not run, or something it needs is not here.
pub(in crate::chat) fn what_to_do(
    dir: &Path,
    args: &[&str],
    said: &str,
    ui_text: &dyn Fn(&str) -> String,
) -> Option<String> {
    let filter = cortex_machines::task_shell::missing_filter(said);
    if filter.is_some() || said.contains("transport 'http") {
        if let Some(setting) = cortex_machines::task_shell::unclear_setting(dir, &[]) {
            return Some(unclear_note(ui_text).replace("{0}", &setting));
        }
    }
    let Some(name) = filter else {
        return folder_git::way_out(dir, args, said, ui_text);
    };
    Some(filter_note(ui_text).replace("{0}", name))
}

fn unclear_note(ui_text: &dyn Fn(&str) -> String) -> String {
    ui_text("Cortex stopped here because this project’s own Git settings have {0}, which can change where your data goes or who can read it: if you trust it, move it to your own Git settings with “git config --global” and try again.")
}

fn filter_note(ui_text: &dyn Fn(&str) -> String) -> String {
    ui_text("Cortex does not run the filter “{0}” that this project sets up for its files. If you trust it, add it to your own Git settings with “git config --global” and try again.")
}

/// `error` with the advice of [`git_said`] in the person's language, for what runs Git far
/// from where the language is known: task creation, restore points and merge.
pub(in crate::chat) fn in_their_words(config_dir: &Path, error: ChatError) -> ChatError {
    let ChatError::Invalid(said) = error else {
        return error;
    };
    let notes = |ui_text: &dyn Fn(&str) -> String| {
        let mut notes = folder_git::notes(ui_text);
        notes.extend([filter_note(ui_text), unclear_note(ui_text)]);
        notes
    };
    let theirs = notes(&crate::chat::ui_language::shown_text(config_dir));
    let notes = notes(&str::to_string);
    let said = notes
        .iter()
        .zip(&theirs)
        .fold(said, |said, (note, theirs)| reworded(said, note, theirs));
    ChatError::Invalid(said)
}

/// `said` with the text `note` in it as `theirs` has it, for the same name where both have `{0}`.
fn reworded(said: String, note: &str, theirs: &str) -> String {
    let Some((head, tail)) = note.split_once("{0}") else {
        return said.replace(note, theirs);
    };
    let found = said.split_once(head).and_then(|(before, rest)| {
        let (name, after) = match tail {
            "" => rest.split_at(rest.find('\n').unwrap_or(rest.len())),
            _ => rest.split_once(tail)?,
        };
        Some(format!("{before}{}{after}", theirs.replace("{0}", name)))
    });
    found.unwrap_or(said)
}

fn git_output(mut command: Command) -> Option<String> {
    command.env("GIT_OPTIONAL_LOCKS", "0").env("LC_ALL", "C");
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

/// The paths that differ between the trees `before` and `after` (from [`capture`]) in the
/// repository at `dir`; `None` when git could not tell.
pub(in crate::chat) fn changed_paths(dir: &Path, before: &str, after: &str) -> Option<Vec<String>> {
    let out = git(
        dir,
        &[
            "diff",
            "--name-only",
            "-z",
            "--no-renames",
            before,
            after,
            "--",
        ],
    )?;
    Some(
        out.split('\0')
            .filter(|p| !p.is_empty())
            .map(str::to_owned)
            .collect(),
    )
}

fn checkout_branches(dir: &Path) -> (Option<String>, Option<String>) {
    let branch = |name, prefix| {
        git(dir, &["symbolic-ref", "-q", name])?
            .trim()
            .strip_prefix(prefix)
            .map(str::to_owned)
    };
    let current = branch("HEAD", "refs/heads/");
    let base = branch("refs/remotes/origin/HEAD", "refs/remotes/origin/")
        .or_else(|| current.clone())
        .or_else(|| {
            git(
                dir,
                &[
                    "for-each-ref",
                    "--count=1",
                    "--sort=refname",
                    "--format=%(refname:strip=2)",
                    "refs/heads/",
                ],
            )?
            .lines()
            .next()
            .map(str::to_owned)
        });
    (current, base)
}

/// The system-prompt section for a coding session in `dir`.
#[cfg(test)]
fn prompt(dir: &str) -> String {
    session_prompt(dir, false)
}

pub(crate) fn session_prompt(dir: &str, task: bool) -> String {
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
    } else if let Some(test) = usual_test_command(path) {
        out.push_str(&format!(
            " Its files suggest the tests run with `{test}`; one file or one test runs faster."
        ));
    }
    if let Some(root) = git(path, &["rev-parse", "--show-toplevel"]) {
        let (current, base) = checkout_branches(path);
        let state = current.map_or_else(|| "detached HEAD".into(), |b| format!("on branch `{b}`"));
        out.push_str(&format!(
            "\n\nGit: repository root `{}`, {state}, base/default branch `{}`. Do not assume `main` exists. Work in this checkout.",
            root.trim_end(), base.as_deref().unwrap_or("unknown")
        ));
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
        if !task {
            out.push_str("\nDo not commit, push or rewrite history unless the user asks.");
        }
    }
    if let Some((name, text)) = instructions(path) {
        let text: String = crate::support::text::clip(&text, INSTRUCTION_CHARS);
        out.push_str(&format!(
            "\n\nThe project's instructions for coding agents, from `{name}` (follow them):\n<project_instructions>\n{}\n</project_instructions>",
            text.trim()
        ));
    }
    if task {
        out.push_str("\nBefore declaring this Code task done, run the project's checks yourself with the available shell or terminal tools. For long commands use terminal_start and terminal_read when available; wait for exit and inspect results. Follow AGENTS.md and CONTRIBUTING.md for exact commands. Fix failures caused by your changes and rerun. Unless the user requests otherwise, review the diff, stage only your changes and git commit them on the task branch after checks pass. Never push or rewrite history without explicit instructions. Report checks and commit hash, or explain any blocker.");
        if let Some(scripts) = path
            .canonicalize()
            .ok()
            .and_then(|root| read_instructions(&root, "package.json"))
            .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        {
            let manager = if path.join("pnpm-lock.yaml").is_file() {
                "pnpm"
            } else if path.join("yarn.lock").is_file() {
                "yarn"
            } else {
                "npm"
            };
            for name in ["check", "typecheck", "lint", "build", "test"] {
                if scripts["scripts"][name].is_string() {
                    out.push_str(&format!(" `{manager} run {name}`"));
                }
            }
        }
        if path.join("Cargo.toml").is_file() {
            out.push_str(" Rust checks: `cargo fmt --all --check`, `cargo clippy --all-targets`, `cargo test`.");
        }
    }
    out
}

/// The files of the repository at `dir` that are changed or new and not committed, as
/// `git status --short` lists them; `None` where `dir` is not in a git repository.
pub(crate) fn uncommitted(dir: &Path) -> Option<Vec<String>> {
    git(dir, &["status", "--porcelain=v1"])
        .map(|status| status.lines().map(str::to_string).collect())
}

/// The commit `dir`'s repository is at; `None` where it is not a git repository with one.
pub(crate) fn head(dir: &Path) -> Option<String> {
    git(dir, &["rev-parse", "HEAD"]).map(|head| head.trim().to_string())
}

/// What changed in `dir`'s tracked files since the commit `base`, committed or not.
pub(crate) fn diff_since(dir: &Path, base: &str) -> Option<String> {
    git(dir, &["diff", "--no-color", "--no-ext-diff", base])
}

/// The command that runs the tests of the project in `dir`: the one its `cortex.json` names,
/// or the usual one for its files.
pub(crate) fn tests_command(dir: &Path) -> Option<String> {
    test_command(dir).or_else(|| usual_test_command(dir).map(str::to_string))
}

/// The command that usually runs the tests of a project with these files at its root, for a
/// repository whose `cortex.json` names none (change `harness-uplift-1`): what a developer
/// knows at a glance, and a model otherwise spends calls finding or never runs.
fn usual_test_command(dir: &Path) -> Option<&'static str> {
    let has = |name: &str| dir.join(name).is_file();
    let script = || {
        let package = std::fs::read_to_string(dir.join("package.json")).ok()?;
        let package: serde_json::Value = serde_json::from_str(&package).ok()?;
        package.get("scripts")?.get("test")?.as_str().map(|_| ())
    };
    if has("go.mod") {
        Some("go test ./...")
    } else if has("Cargo.toml") {
        Some("cargo test")
    } else if has("package.json") && script().is_some() {
        Some(if has("pnpm-lock.yaml") {
            "pnpm test"
        } else if has("yarn.lock") {
            "yarn test"
        } else {
            "npm test"
        })
    } else if [
        "pyproject.toml",
        "pytest.ini",
        "tox.ini",
        "setup.cfg",
        "setup.py",
    ]
    .iter()
    .any(|name| has(name))
    {
        Some("python -m pytest")
    } else if has("pom.xml") {
        Some("mvn test")
    } else if has("gradlew") {
        Some("./gradlew test")
    } else {
        None
    }
}

/// How to work in a coding session (change `dogfood-fixes-1`), in about 250 tokens: the harness
/// study found a short prompt that says only what the model has (Oppi's, ~230 tokens) does
/// better than a long one, above all with weaker models. Each line answers a failure from the
/// dogfood: asking the user to run commands, proposing tasks instead of doing them, editing the
/// plan unasked, repeating a failed edit, and claiming an edit that failed. The line on notes
/// is from `harness-uplift-1`: a model that keeps what it learned only in its reasoning, which
/// is not sent back to it, read the same files again once their results were cut. So is
/// "tests first, and after each change": the weak model ran the tests half as often as the
/// reference harness's did, late or never, where a strong one reads the test helpers within
/// its first steps. `has_run`:
/// the shell tool is on offer, so the prompt never names a tool the model does not have.
pub(crate) fn work_rules(has_run: bool) -> String {
    let mut rules = String::from(
        "\n\nHow to work here:\n\
         - Do what was asked until it is done; do not stop to ask permission for work that is \
         part of the request, nor answer with a list of proposed tasks.\n\
         - Explore first: search file contents for the names you need. Read a file you will \
         work on whole, once; do not read again what you have in view.\n\
         - Before each tool call, note in a line what you learned and what is next; older \
         results get cut.\n\
         - Edit with exact text copied from what you read (without the line numbers). Put \
         all changes to a file in one call, in `edits`. A successful edit shows the \
         changed lines. If an edit \
         fails, read the lines it shows and fix old_string; never repeat the same call.\n\
         - If a step fails twice, think of other causes before the next try.\n\
         - Keep changes focused; do not edit plans, changelogs or other files you were not asked \
         to change.\n",
    );
    if has_run {
        rules.push_str(
            "- Read the existing tests before changing code; after each change run the tests, \
             build and type checks with `run` and fix what fails; never ask the user to run a \
             command. Commands that only read run without asking.\n",
        );
    }
    rules.push_str(
        "- End with a short summary: what you changed, what you checked, and anything \
         left undone. Never say a change was made when its tool call failed.",
    );
    rules
}

/// What a chat that somebody reads is told of the two things a person writes there (change
/// `one-answer-per-question`): told only to do the work, a model changed the file it was asked
/// about, and ended the answer to a question with a report of what it had not changed.
pub(crate) const QUESTION_OR_CHANGE: &str = "\n\nA question gets its answer and changes no file: \
     offer the change, and make it when the user says so. The answer needs no summary, nor a word \
     about files left as they were. A request for a change gets the change, made with the tools and \
     not only described.";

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

/// The instruction file `name` of the folder `root`.
fn read_instructions(root: &Path, name: &str) -> Option<String> {
    read_confined(root, name, INSTRUCTION_BYTES)
}

/// `name` under the canonical folder `root`, when it is a plain file of it. The folders on the
/// way must be real ones; on Unix the file is then opened once without following a final link
/// (`O_NOFOLLOW`) and the open file itself is checked and read: a regular file with no other
/// name (a hard link to a secret has two), so nothing can be swapped in between the check and
/// the read. Elsewhere the path is checked, then read. Text of at most `max` bytes.
pub(in crate::chat) fn read_confined(root: &Path, name: &str, max: u64) -> Option<String> {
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
        if !meta.file_type().is_file() || meta.nlink() != 1 || meta.len() > max {
            return None;
        }
        handle
    };
    #[cfg(not(unix))]
    let handle = {
        let meta = std::fs::symlink_metadata(&file).ok()?;
        let plain = meta.file_type().is_file()
            && meta.len() <= max
            && file.canonicalize().is_ok_and(|real| real == file);
        if !plain {
            return None;
        }
        std::fs::File::open(&file).ok()?
    };
    let mut bytes = Vec::new();
    handle.take(max).read_to_end(&mut bytes).ok()?;
    String::from_utf8(bytes).ok()
}

fn parse(numstat: &str, names: &str) -> Vec<ChangedFile> {
    // With -z a rename has an empty third field followed by two literal paths.
    let mut stats = numstat.split_terminator('\0');
    let mut counts = std::collections::HashMap::new();
    while let Some(record) = stats.next() {
        let mut fields = record.splitn(3, '\t');
        let mut number = || fields.next().and_then(|n| n.parse().ok()).unwrap_or(0);
        let lines = (number(), number());
        let Some(mut path) = fields.next() else { break };
        if path.is_empty() {
            let Some(new) = stats.nth(1) else { break };
            path = new;
        }
        counts.insert(path, lines);
    }
    let mut names = names.split_terminator('\0');
    std::iter::from_fn(|| {
        let code = names.next()?.chars().next()?;
        let from = if matches!(code, 'R' | 'C') {
            Some(names.next()?.to_owned())
        } else {
            None
        };
        let path = names.next()?;
        let status = match code {
            'A' | 'C' => "added",
            'D' => "deleted",
            'R' => "renamed",
            _ => "modified",
        };
        let (additions, deletions) = counts.get(path).copied().unwrap_or_default();
        Some(ChangedFile {
            path: path.into(),
            status: status.into(),
            additions,
            deletions,
            from,
            submodule: false,
        })
    })
    .collect()
}

mod agent_runs;
mod attempt_check;
mod checkpoints;
mod deliverables;
mod environment;
mod folder_git;
mod folders;
mod generated;
mod head;
mod integration;
mod lfs;
mod overlaps;
mod pull_requests;
mod repo_graph;
mod staging;
mod submodules;
mod task_pr;
mod task_runs;
mod task_status;
mod tasks;
mod unsaved;
mod workspace;
mod worktrees;
pub(in crate::chat) use agent_runs::{
    record as record_agent_run, session_for as agent_session, AgentRun,
};
pub use agent_runs::{AgentSession, AgentUsage};
pub use attempt_check::*;
pub use checkpoints::*;
pub use deliverables::*;
pub(in crate::chat) use environment::{
    approve as approve_environment, hidden_files, process_env, seed, start as start_task_command,
    user_env, view as environment_view,
};
pub use environment::{SetupState, TaskCommand, TaskEnvironmentView};
pub(in crate::chat) use folder_git::{git_at, git_in};
pub use folders::*;
pub(in crate::chat) use head::unseen;
pub use integration::*;
pub use overlaps::*;
pub use pull_requests::*;
pub use repo_graph::*;
pub(in crate::chat) use staging::apart;
pub use task_pr::*;
pub use task_runs::*;
pub(crate) use task_status::task_folders;
pub(in crate::chat) use task_status::{remember_tip, TaskRefresh};
pub use tasks::*;
pub(in crate::chat) use unsaved::unsaved;
pub use unsaved::Lost;
pub use workspace::*;
pub use worktrees::*;

#[cfg(all(test, unix))]
mod folder_programs_tests;
#[cfg(test)]
mod head_tests;
#[cfg(test)]
mod prompt_tests;
#[cfg(test)]
mod submodule_tests;
#[cfg(test)]
mod testing;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod unsaved_tests;
