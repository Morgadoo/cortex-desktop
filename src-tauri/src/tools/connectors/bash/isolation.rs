//! A code task's shell commands, isolated (roadmap R6.9, decision C1, report 08 §5.5): a fresh
//! rootless Podman container, else bubblewrap with the same rules, else the host as before,
//! behind the same approval prompt. The command lines are `cortex_machines::task_shell`'s; this
//! module picks the backend, writes the environment file, and says once, in one sentence, when
//! a task's commands fall back. Design D2–D8 of the change `task-bash-container`.

use std::collections::HashSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Mutex;

use cortex_machines::task_shell::{self, ImageReady, PrefixRunner, Program, TaskShell};

use crate::chat::code::TaskSettings;
use crate::tools::error::ToolError;

/// Where the connector finds the code tasks' settings and keeps the caches and environment
/// files of the bubblewrap and Podman runs.
#[derive(Debug, Clone)]
pub(crate) struct Places {
    pub(crate) config_dir: PathBuf,
    pub(crate) cache_dir: PathBuf,
}

impl Places {
    fn shell_dir(&self) -> PathBuf {
        self.cache_dir.join("task-shell")
    }
}

/// How a command ran, reported in its result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Isolation {
    Container,
    Bubblewrap,
    None,
}

impl Isolation {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Isolation::Container => "container",
            Isolation::Bubblewrap => "bubblewrap",
            Isolation::None => "none",
        }
    }
}

/// The backends this computer has: Podman's command prefix (here, or the host's from a toolbox)
/// and a bubblewrap that runs.
#[derive(Debug, Clone, Default)]
pub(crate) struct Backends {
    pub(crate) podman: Option<Vec<OsString>>,
    pub(crate) bwrap: Option<PathBuf>,
}

impl Backends {
    /// The workbench's and `run_code`'s answers, kept for the life of the process. Blocks the
    /// first time (it asks Podman for its version).
    pub(crate) fn detect() -> Self {
        Self {
            podman: crate::chat::workbench::podman_prefix().map(<[OsString]>::to_vec),
            bwrap: crate::chat::sandbox::bubblewrap()
                .filter(|_| task_shell::bwrap_possible(&task_shell::host_entry))
                .cloned(),
        }
    }
}

/// One-time sentences, per worktree, remembered by the connector (not process-wide).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Notice {
    Pulled,
    Fallback,
    NetworkOff,
    NotIsolated,
}

#[derive(Debug, Default)]
pub(crate) struct Told(Mutex<HashSet<(PathBuf, Notice)>>);

impl Told {
    /// `text` the first time `notice` comes up for `worktree`.
    fn once(&self, worktree: &Path, notice: Notice, text: String, out: &mut Vec<String>) {
        let mut told = self.0.lock().unwrap_or_else(|p| p.into_inner());
        if told.insert((worktree.to_path_buf(), notice)) {
            out.push(text);
        }
    }
}

/// A container to remove, with its environment file, once the command ends or times out.
pub(crate) struct Container {
    prefix: Vec<OsString>,
    name: String,
    env_file: PathBuf,
}

impl Container {
    /// Removes the container if it is still there (a timeout) and the environment file.
    pub(crate) async fn finish(&self, stop: bool) {
        let _ = std::fs::remove_file(&self.env_file);
        if stop {
            let mut c = tokio::process::Command::new(&self.prefix[0]);
            c.args(&self.prefix[1..])
                .args(["rm", "--force", "--ignore", "--time", "0", &self.name])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            let _ = c.status().await;
        }
    }
}

/// A command ready to run.
pub(crate) struct Prepared {
    /// None: run on the host, as before.
    pub(crate) command: Option<tokio::process::Command>,
    pub(crate) isolation: Isolation,
    pub(crate) notices: Vec<String>,
    pub(crate) container: Option<Container>,
}

/// What one task command needs to know.
pub(crate) struct Request<'a> {
    pub(crate) worktree: &'a Path,
    pub(crate) workdir: &'a Path,
    pub(crate) program: Program<'a>,
    /// The session's rule (on only for an agent with `code_network`) or the user's setting.
    pub(crate) network: bool,
    pub(crate) timeout_secs: u64,
}

/// Builds the command for `request` on the best backend there is.
pub(crate) async fn prepare(
    places: &Places,
    backends: &Backends,
    told: &Told,
    request: &Request<'_>,
) -> Result<Prepared, ToolError> {
    let settings = crate::chat::code::load_settings(&places.config_dir);
    let network = request.network;
    let spec = TaskShell {
        worktree: request.worktree,
        workdir: request.workdir,
        network,
        program: request.program,
        timeout_secs: request.timeout_secs,
    };
    let git = spec.check().map_err(ToolError::AccessDenied)?;
    let mut notices = Vec::new();
    let tree = request.worktree;
    // Secrets the user granted to the chat's agent, as for every command; nothing else of the
    // app's environment.
    let mut vars = task_shell::environment();
    vars.extend(crate::chat::vault::current());

    let mut fallback = None;
    if let Some(prefix) = &backends.podman {
        match podman(places, prefix, &settings, &spec, git.as_deref(), &vars).await {
            Ok((command, container, pulled)) => {
                if pulled {
                    told.once(
                        tree,
                        Notice::Pulled,
                        format!(
                            "Downloaded the container image {} for this task's commands.",
                            settings.image()
                        ),
                        &mut notices,
                    );
                }
                return Ok(Prepared {
                    command: Some(command),
                    isolation: Isolation::Container,
                    notices,
                    container: Some(container),
                });
            }
            Err(reason) => fallback = Some(reason),
        }
    }
    if let Some(bwrap) = &backends.bwrap {
        let reason = fallback.unwrap_or_else(|| "Podman is not available".into());
        told.once(
            tree,
            Notice::Fallback,
            format!(
                "{}, so this task's commands run under bubblewrap instead of a container.",
                reason.trim_end_matches('.')
            ),
            &mut notices,
        );
        if network {
            told.once(
                tree,
                Notice::NetworkOff,
                "The network is off for commands under bubblewrap.".into(),
                &mut notices,
            );
        }
        let cache = places.shell_dir().join("cache");
        std::fs::create_dir_all(&cache)
            .map_err(|e| ToolError::ExecutionFailed(format!("Could not make the cache: {e}")))?;
        let args = task_shell::bwrap_args(&spec, git.as_deref(), &cache, &task_shell::host_entry);
        let mut command = tokio::process::Command::new(bwrap);
        command.args(args).env_clear().envs(vars);
        return Ok(Prepared {
            command: Some(command),
            isolation: Isolation::Bubblewrap,
            notices,
            container: None,
        });
    }
    let mut text = String::from(
        "Commands in this task are not isolated: neither Podman nor bubblewrap is available, so \
         they run directly on this computer.",
    );
    if let Some(reason) = fallback {
        text = format!("{} ({reason})", text.trim_end_matches('.')) + ".";
    }
    told.once(tree, Notice::NotIsolated, text, &mut notices);
    Ok(Prepared {
        command: None,
        isolation: Isolation::None,
        notices,
        container: None,
    })
}

/// The Podman command: the image made sure of (pulled once when missing), the environment
/// file written owner-only, the container named so it can be removed. Err: why Podman cannot
/// be used now, said when falling back.
async fn podman(
    places: &Places,
    prefix: &[OsString],
    settings: &TaskSettings,
    spec: &TaskShell<'_>,
    git: Option<&Path>,
    vars: &[(String, String)],
) -> Result<(tokio::process::Command, Container, bool), String> {
    let image = settings.image().to_string();
    let runner_prefix = prefix.to_vec();
    let ready = tokio::task::spawn_blocking(move || {
        task_shell::ensure_image(&PrefixRunner(&runner_prefix), &image)
    })
    .await
    .map_err(|e| e.to_string())??;
    let dir = places.shell_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("Could not prepare the command: {e}"))?;
    let name = format!("cortex-task-{}", uuid::Uuid::new_v4().simple());
    let env_file = dir.join(format!("{name}.env"));
    crate::chat::workbench::write_env_file(&env_file, vars).map_err(String::from)?;
    let mut command = tokio::process::Command::new(&prefix[0]);
    command.args(&prefix[1..]).args(task_shell::podman_args(
        spec,
        git,
        settings.image(),
        &name,
        &env_file,
    ));
    Ok((
        command,
        Container {
            prefix: prefix.to_vec(),
            name,
            env_file,
        },
        ready == ImageReady::Pulled,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn places() -> (tempfile::TempDir, Places) {
        let dir = tempfile::tempdir().unwrap();
        let places = Places {
            config_dir: dir.path().join("config"),
            cache_dir: dir.path().join("cache"),
        };
        (dir, places)
    }

    #[tokio::test]
    async fn without_a_backend_the_command_runs_as_before_and_says_so_once() {
        let (_dir, places) = places();
        let tree = tempfile::tempdir().unwrap();
        let tree = tree.path().canonicalize().unwrap();
        let told = Told::default();
        let request = Request {
            worktree: &tree,
            workdir: &tree,
            program: Program::Shell("true"),
            network: false,
            timeout_secs: 5,
        };
        let first = prepare(&places, &Backends::default(), &told, &request)
            .await
            .unwrap();
        assert!(first.command.is_none());
        assert_eq!(first.isolation, Isolation::None);
        assert_eq!(first.notices.len(), 1);
        assert!(first.notices[0].contains("not isolated"));
        let second = prepare(&places, &Backends::default(), &told, &request)
            .await
            .unwrap();
        assert!(second.notices.is_empty());
    }

    #[tokio::test]
    async fn bubblewrap_is_the_fallback_with_its_reasons_said_once() {
        let (_dir, places) = places();
        let tree = tempfile::tempdir().unwrap();
        let tree = tree.path().canonicalize().unwrap();
        let told = Told::default();
        let backends = Backends {
            podman: None,
            bwrap: Some("/usr/bin/bwrap".into()),
        };
        let request = Request {
            worktree: &tree,
            workdir: &tree,
            program: Program::Shell("true"),
            network: true,
            timeout_secs: 5,
        };
        let first = prepare(&places, &backends, &told, &request).await.unwrap();
        assert_eq!(first.isolation, Isolation::Bubblewrap);
        assert_eq!(first.notices.len(), 2, "{:?}", first.notices);
        assert!(first.notices[0].starts_with("Podman is not available, so"));
        assert!(first.notices[1].contains("network is off"));
        let command = first.command.unwrap();
        let std = command.as_std();
        assert_eq!(std.get_program(), "/usr/bin/bwrap");
        // Only the built environment: nothing of the app's own (its provider keys).
        let envs: Vec<_> = std
            .get_envs()
            .filter_map(|(k, v)| v.map(|_| k.to_string_lossy().into_owned()))
            .collect();
        assert!(envs.contains(&"HOME".to_string()));
        assert!(!envs.iter().any(|k| k.contains("API_KEY")));
        let again = prepare(&places, &backends, &told, &request).await.unwrap();
        assert!(again.notices.is_empty());
    }

    #[tokio::test]
    async fn a_task_folder_with_a_colon_is_refused_before_anything_runs() {
        let (_dir, places) = places();
        let base = tempfile::tempdir().unwrap();
        let tree = base.path().canonicalize().unwrap().join("a:b");
        std::fs::create_dir_all(&tree).unwrap();
        let request = Request {
            worktree: &tree,
            workdir: &tree,
            program: Program::Shell("true"),
            network: false,
            timeout_secs: 5,
        };
        let refused = prepare(&places, &Backends::default(), &Told::default(), &request).await;
        assert!(matches!(refused, Err(ToolError::AccessDenied(_))));
    }
}
