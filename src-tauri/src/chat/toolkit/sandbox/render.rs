//! A renderer's run (`make_animation`): a program that draws a page or a scene a model wrote.
//!
//! It runs under the bubblewrap rules of a code task's commands (`cortex_machines::task_shell`):
//! no network, no home folder and nothing of the user's, only the system, the programs it needs
//! (read-only), the animation's own folder and scratch space of its own. `run_code`'s limits on
//! memory and processes apply. Whether it may run at all is [`super::code_gate`]'s to say.

use cortex_machines::task_shell::{self, Program, TaskShell};

use super::*;

/// Processes and threads one render may have: several browsers draw frames side by side, and
/// each alone has over a hundred threads. The same cap as a workbench run's.
const RENDER_TASKS: u32 = 4096;

/// Whether a renderer can run isolated here. The workbench does not count: its image has none of
/// the renderers, so where bubblewrap is missing a render runs on this computer and always asks.
pub(in crate::chat) fn isolated(config_dir: &Path) -> bool {
    #[cfg(test)]
    if unsandboxed_here(config_dir) {
        return false;
    }
    let _ = config_dir;
    bubblewrap().is_some() && task_shell::bwrap_possible(&task_shell::host_entry)
}

/// Where the program sees the scratch folder.
pub(in crate::chat) fn scratch_seen(isolated: bool, scratch: &Path) -> PathBuf {
    if isolated {
        PathBuf::from(task_shell::CACHE)
    } else {
        scratch.to_path_buf()
    }
}

/// One render.
pub(in crate::chat) struct Render<'a> {
    /// The animation's folder, canonical: where the program starts, and the only folder of the
    /// user's it sees.
    pub folder: &'a Path,
    /// Its scratch space, canonical, seen at [`scratch_seen`].
    pub scratch: &'a Path,
    pub program: &'a Path,
    pub args: &'a [String],
    /// Files and folders outside the system's that the program is made of, read-only.
    pub programs: &'a [PathBuf],
    /// The whole environment: nothing of the app's own is passed on.
    pub vars: &'a [(String, String)],
}

/// The command for `render`: under bubblewrap when `isolated`, and never outside it then.
pub(in crate::chat) fn command(
    isolated: bool,
    render: &Render<'_>,
) -> Result<tokio::process::Command, ChatError> {
    let mut command = if isolated {
        let bwrap = bubblewrap()
            .ok_or_else(|| ChatError::Invalid("The sandbox cannot run on this computer.".into()))?;
        bubblewrapped(bwrap, render)?
    } else {
        let mut c = tokio::process::Command::new(render.program);
        c.args(render.args).current_dir(render.folder);
        c
    };
    command.env_clear().envs(render.vars.iter().cloned());
    if isolated && task_scope().is_some() {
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
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    crate::support::child::without_open_files(&mut command);
    #[cfg(target_os = "linux")]
    limit_memory(&mut command, memory_limit());
    Ok(command)
}

fn bubblewrapped(bwrap: &Path, render: &Render<'_>) -> Result<tokio::process::Command, ChatError> {
    let program = render
        .program
        .to_str()
        .ok_or_else(|| ChatError::Invalid("The renderer's path is not valid text.".into()))?;
    let shell = TaskShell {
        worktree: render.folder,
        made_here: true,
        workdir: render.folder,
        network: false,
        program: Program::Argv(program, render.args),
        timeout_secs: 0,
        checked: task_shell::Checked::default(),
    };
    let view = super::command_mounts()?;
    let mut args = task_shell::bwrap_args(&shell, None, render.scratch, view);
    let mounts = render
        .programs
        .iter()
        .flat_map(|p| ["--ro-bind".into(), p.into(), p.into()])
        .collect();
    task_shell::add_mounts(&mut args, mounts);
    let mut c = match task_scope() {
        Some(systemd_run) => {
            let mut c = tokio::process::Command::new(systemd_run);
            c.args(scope_args(RENDER_TASKS)).arg(bwrap);
            for var in SCOPE_VARS {
                c.args(["--unsetenv", var]);
            }
            c
        }
        None => tokio::process::Command::new(bwrap),
    };
    c.args(args);
    Ok(c)
}
