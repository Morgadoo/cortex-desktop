//! The command of one run: where it runs, its environment, and what ends it.

use std::sync::Arc;

use cortex_machines::task_shell::Keeper;

use super::*;
use crate::support::child::{gone, keep_sandbox};

/// Where a run's files are: its workspace and the program; and the name its container gets.
pub(super) struct RunFiles<'a> {
    pub(super) dir: &'a Path,
    pub(super) script: &'a Path,
    pub(super) name: &'a str,
}

/// A program's command, whether it runs isolated, and what ends it then.
pub(super) struct Ready {
    pub(super) isolated: bool,
    pub(super) command: tokio::process::Command,
    pub(super) keeper: Option<Arc<Keeper>>,
}

/// Waits until nothing of an isolated run is left, after its command ended or ran out of time.
pub(super) async fn end_run(keeper: Option<Arc<Keeper>>, timed_out: bool) {
    let Some(keeper) = keeper else { return };
    match timed_out {
        true => keeper.stop(),
        false => keeper.ended(),
    }
    gone(&keeper).await;
}

/// The command that runs the program: in the workbench's container when it is ready, else under
/// bubblewrap where there is one, else on this machine as it is. Its environment is cleared and
/// set for the run. `bench` is whether the workbench's GPU works, and the file its container's
/// environment goes in.
pub(super) fn run_command(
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
                    "The isolated space for code cannot be reached.".into(),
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
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    if keeper.is_none() {
        command.stdin(Stdio::null()).kill_on_drop(true);
        crate::support::child::without_open_files(&mut command);
    }
    Ok(Ready {
        isolated,
        command,
        keeper,
    })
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
pub(super) fn in_scope(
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
