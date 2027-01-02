//! The background command (`terminal_start`: a dev server, a watcher, a long test run) of a code
//! task, and of a chat in a Code folder, isolated (change `sandboxed-background`, D1). The same
//! bubblewrap arguments as their `run`: only the folder and the cache writable, the system
//! read-only, the home folder and every other folder absent, no network. Bubblewrap and not
//! Podman: it starts at once and needs no image. No time limit: it runs until it ends, is stopped,
//! or the app is gone.

use std::path::Path;
use std::sync::Arc;

use cortex_machines::task_shell::{self, Keeper, Program, TaskShell};

use crate::chat::packages::{Shop, Words};
use crate::support::folder::Folder;
use crate::tools::allowed_folder::Refused;
use crate::tools::error::ToolError;
use crate::tools::session_scope::SessionScope;

/// An isolated command that is ready to start, and what ends it.
pub(crate) struct Isolated {
    pub(crate) process: tokio::process::Command,
    pub(crate) keeper: Arc<Keeper>,
    /// Of the package store, when the command has a way to it.
    pub(crate) words: Option<Words>,
}

/// [`in_task_sandbox`] on a thread where it may block. The command's way to the package store asks
/// what may leave the chat that this is called for.
pub(crate) async fn in_task_sandbox_apart(
    scope: &SessionScope,
    (config_dir, cache_dir): (&Path, &Path),
    command: &str,
    env: Vec<(String, String)>,
    packages: Option<Arc<Shop>>,
) -> Result<Option<Isolated>, ToolError> {
    let (scope, command) = (scope.clone(), command.to_string());
    let (config, cache) = (config_dir.to_path_buf(), cache_dir.to_path_buf());
    let start = crate::chat::egress::on_another_thread(move || {
        in_task_sandbox(&scope, &config, &cache, &command, &env, packages.as_deref())
    });
    let started = tokio::task::spawn_blocking(start).await;
    started.map_err(|e| ToolError::ExecutionFailed(e.to_string()))?
}

/// The process that runs `command` isolated in the session's folder, with an environment of its own
/// (no variable of the app's) and `env` (a task's ports, the secrets granted to the chat's
/// agent). `None` where the session has no such folder or bubblewrap cannot run here: the
/// caller then asks as for a command on this computer. Blocks the first time (it looks for
/// bubblewrap and Podman). `config_dir` and `cache_dir` are the app's folders, and `packages` its
/// package store.
pub(crate) fn in_task_sandbox(
    scope: &SessionScope,
    config_dir: &Path,
    cache_dir: &Path,
    command: &str,
    env: &[(String, String)],
    packages: Option<&Shop>,
) -> Result<Option<Isolated>, ToolError> {
    let Some(root) = super::work_root(scope) else {
        return Ok(None);
    };
    let backends = super::isolation::Backends::for_folder(config_dir, &root.folder.path);
    let Some(bwrap) = backends.bwrap else {
        return Ok(None);
    };
    let folder = Folder::allowed(&root.folder).map_err(|why| super::refused(&root.folder, why))?;
    let worktree = folder.path();
    let packages = packages.filter(|shop| shop.is_on());
    let way = packages.map(|shop| super::caches::way(shop, &folder));
    let (way, words) = way.transpose()?.unzip();
    let way = way.flatten();
    let mut spec = TaskShell {
        worktree,
        made_here: super::task_root(scope).is_some(),
        workdir: worktree,
        network: false,
        program: Program::Shell(command.trim()),
        // Not used by bubblewrap's arguments: a background command has no time limit.
        timeout_secs: 0,
        checked: task_shell::Checked::default(),
        packages: way.as_ref().map(|way| way.folder()),
    };
    let held = folder
        .hold(Path::new(""))
        .map_err(super::isolation::not_started)?;
    let git = spec
        .check(held.at(), &super::isolation::notes_dir(cache_dir))
        .map_err(|why| super::isolation::refused(why, spec.made_here))?;
    let mounted = super::isolation::mounted(&folder, git.as_ref(), backends.mounts_open)?;
    let otherwise = Refused::Replaced.to_string();
    spec.checked = task_shell::Checked {
        places: &mounted.places,
        otherwise: &otherwise,
    };
    // Those of `run` under bubblewrap.
    let cache = super::caches::of(cache_dir, &folder, super::isolation::Isolation::Bubblewrap)?;
    let mut vars = task_shell::environment(worktree);
    vars.extend(env.iter().cloned());
    if way.is_some() {
        vars.extend(task_shell::packages::variables());
    }
    let mut process = tokio::process::Command::new(bwrap);
    let view = crate::chat::sandbox::command_mounts()
        .map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;
    let mount = git.as_ref().map(task_shell::KeptGit::path);
    let mut args = task_shell::bwrap_args(&spec, mount, &cache, view);
    task_shell::add_mounts(
        &mut args,
        task_shell::development_tools(worktree, spec.packages.is_some()),
    );
    let keeper = crate::support::child::keep_sandbox(&mut process, git)
        .map_err(super::isolation::not_started)?;
    mounted.give(&mut process);
    process
        .args(args)
        .current_dir(worktree)
        .env_clear()
        .envs(vars);
    if let Some(way) = way {
        keeper.hold(Box::new(way));
    }
    Ok(Some(Isolated {
        process,
        keeper,
        words,
    }))
}
