//! Starting a background command (`terminal_start`): where it runs once the gate lets it. In a
//! code task it runs in the task's sandbox (change `sandboxed-background`): only the worktree
//! writable, no home folder, no network, under the same approval as the task's `run`, so one yes
//! covers the task's next commands. On this computer (outside a task, the advanced choice, or
//! where bubblewrap cannot run) it is decided as any command there.

use super::*;
use crate::chat::code::{TaskBackground, WithoutIsolation};

impl Runner<'_> {
    /// Starts the background command in `arguments` in the session's folder, after the gate.
    pub(super) async fn start_background(&self, arguments: &Value) -> tools::Outcome {
        let fail = |text: &str| tools::Outcome::err(text);
        let command = arguments
            .get("command")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .trim()
            .to_string();
        // The session's own folder as its scope has it: a folder the chat was not granted (an
        // imported session's, say) starts nothing.
        let Some(dir) = crate::chat::scope::shell_folder(self.scope)
            .map(|dir| dir.to_string_lossy().into_owned())
        else {
            return fail("Background commands need a coding session with a folder.");
        };
        // A code task's ports, so its servers do not collide with another task's; never its env
        // files' variables, which are for the processes the user starts.
        let env = store::load_conversation(self.config_dir, self.id)
            .map(|c| crate::chat::code::process_env(self.config_dir, &c))
            .unwrap_or_default();
        let sandbox = match self.background_in_sandbox() {
            true => match self.task_sandbox(&command, &env).await {
                Ok(sandbox) => sandbox,
                Err(e) => return fail(&e.to_string()),
            },
            false => None,
        };
        let sandboxed = sandbox.is_some();
        // The gate decides about this very launch: isolated, or on this computer.
        let admitted = match self.admitted(terminal::START, arguments, sandboxed).await {
            Ok(admitted) => admitted,
            Err(told) => return told,
        };
        // Taken back while the card waited.
        if crate::chat::scope::shell_folder(&admitted.scope).is_none() {
            return fail("This command was not started: its folder is not this chat's any more.");
        }
        let started = match sandbox {
            Some(process) => self
                .terminals()
                .start_process(self.id, &command, process, false),
            // In a disposable container what the task wants left running must outlive the run.
            None if self.outlives_the_run() => self
                .terminals()
                .start_detached(self.id, &dir, &command, &env),
            None => self.terminals().start(self.id, &dir, &command, &env, false),
        };
        match started {
            Ok(id) => {
                if !sandboxed && admitted.facts.held.without_isolation {
                    self.terminals().started_under_grant(&id);
                    // Taken back while it started.
                    let chat = store::owner_chat(self.id);
                    let key = crate::chat::grants::WITHOUT_ISOLATION;
                    let everywhere = crate::chat::code::load_settings(self.config_dir)
                        .without_isolation
                        == WithoutIsolation::Never;
                    if !everywhere && !crate::chat::grants::allowed(self.config_dir, chat, key) {
                        let _ = self.terminals().stop(&id);
                        return fail("This command was stopped: this chat may no longer work without isolation.");
                    }
                }
                self.read_from_shell();
                // A moment for the first lines (a server's address, an early error).
                tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
                let view = self.terminals().get(&id);
                let place = if sandboxed {
                    " in the task's sandbox (only the task's folder can change; no network, so \
                     a server there answers only inside it)"
                } else {
                    ""
                };
                tools::Outcome {
                    text: format!(
                        "Started in the background{place} with id {id}. Status: {}.\n{}",
                        view.as_ref().map_or("running", |v| v.status.as_str()),
                        view.as_ref()
                            .map(|v| terminal::tail(v, 2000))
                            .unwrap_or_default()
                    ),
                    is_error: false,
                }
            }
            Err(e) => fail(&e.to_string()),
        }
    }

    /// Whether a background command goes to a sandbox here: a code task's does, unless the person
    /// chose this computer.
    pub(super) fn background_in_sandbox(&self) -> bool {
        tools::in_task(self.scope)
            && crate::chat::code::load_settings(self.config_dir).background
                != TaskBackground::Computer
    }

    /// Whether this run is inside a disposable container nobody watches, where a background
    /// command is left running when the run ends (change `harness-uplift-1`).
    fn outlives_the_run(&self) -> bool {
        self.request.unwatched == Some(Unwatched::Container)
    }

    /// The process that runs `command` in this code task's sandbox, or `None` to run it on this
    /// computer: the user chose that (advanced), or bubblewrap cannot run here.
    async fn task_sandbox(
        &self,
        command: &str,
        env: &[(String, String)],
    ) -> Result<Option<tokio::process::Command>, ChatError> {
        #[cfg(test)]
        if crate::chat::sandbox::unsandboxed_for_test()
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .iter()
            .any(|d| d == self.config_dir)
        {
            return Ok(None);
        }
        let cache = self
            .host
            .app()
            .and_then(|app| tauri::Manager::path(app).app_cache_dir().ok())
            .unwrap_or_else(|| self.config_dir.join("cache"));
        // The agent's secrets reach the command, as they reach the task's `run`; read here,
        // where the call's secrets are.
        let mut env = env.to_vec();
        env.extend(crate::chat::vault::current());
        let (scope, command) = (self.scope.clone(), command.to_string());
        tokio::task::spawn_blocking(move || {
            crate::tools::connectors::bash::in_task_sandbox(&scope, &cache, &command, &env)
        })
        .await
        .map_err(|e| ChatError::Invalid(e.to_string()))?
        .map_err(|e| ChatError::Invalid(e.to_string()))
    }
}
