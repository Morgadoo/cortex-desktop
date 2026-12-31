//! Starting a background command (`terminal_start`): where it runs once the gate lets it. In a
//! code task, and in a chat with a Code folder, it runs isolated (change `sandboxed-background`):
//! only the folder writable, no home folder, no network, under the same approval as the folder's
//! `run`, so one yes covers the next commands. On this computer (the chat's command asks for it,
//! the advanced choice, or where bubblewrap cannot run) it is decided as any command there.

use std::path::Path;

use super::*;
use crate::chat::code::{TaskBackground, WithoutIsolation};
use crate::tools::connectors::bash;
use crate::tools::session_scope::RootOrigin;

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
        let sandbox = match self.background_in_sandbox(arguments) {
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
        // What it changes is the request's until it ends, whatever the command is.
        bash::save_before(&admitted.scope).await;
        let started = match sandbox {
            Some(isolated) => self.terminals().start_isolated(self.id, &command, isolated),
            None => {
                let line = bash::shell_line(&command, Some(Path::new(&dir)), self.in_container());
                let mut process = bash::on_their_path(line).await;
                process.envs(env);
                // In a disposable container what the task wants left running must outlive the run.
                if self.in_container() {
                    self.terminals().start_detached(self.id, &command, process)
                } else {
                    let terminals = self.terminals();
                    terminals.start_process(self.id, &command, process, false)
                }
            }
        };
        let id = match started {
            Ok(id) => id,
            Err(e) => return fail(&e.to_string()),
        };
        if !sandboxed && admitted.facts.held.without_isolation {
            self.terminals()
                .started_under_grant(&id, crate::chat::grants::WITHOUT_ISOLATION);
            // Taken back while it started.
            let chat = store::owner_chat(self.id);
            let key = crate::chat::grants::WITHOUT_ISOLATION;
            let settings = crate::chat::code::load_settings(self.config_dir);
            let everywhere = settings.without_isolation == WithoutIsolation::Never;
            if !everywhere && !crate::chat::grants::allowed(self.config_dir, chat, key) {
                let _ = self.terminals().stop(&id);
                return fail(
                    "This command was stopped: this chat may no longer work without isolation.",
                );
            }
        }
        let mut roots = admitted.scope.roots.iter();
        let folder = roots.find(|r| r.shell && r.origin == RootOrigin::AddedToChat);
        if let Some(folder) = folder {
            let key = crate::chat::grants::CHANGE_FOLDER;
            self.terminals().started_under_grant(&id, key);
            // Taken back while it started.
            let mut held = granted(self.config_dir, self.id).into_iter();
            if !held.any(|g| g.is_for(&folder.folder.path)) {
                let _ = self.terminals().stop(&id);
                return fail("This command was stopped: this chat may only read the folder now.");
            }
        }
        let note = sandboxed.then(|| bash::cargo_note(&command)).flatten();
        self.started(&id, sandboxed, note).await
    }

    /// What the assistant is told of the command `id`, once it ended or had a moment for its first
    /// lines (a server's address, an early error).
    async fn started(&self, id: &str, sandboxed: bool, note: Option<&str>) -> tools::Outcome {
        self.read_from_shell();
        let moment = std::time::Duration::from_millis(1500);
        self.terminals().settled(id, moment).await;
        let view = self.terminals().get(id);
        let place = match (sandboxed, tools::in_task(self.scope)) {
            (true, true) => {
                " in the task's sandbox (only the task's folder can change; no network, so a \
                 server there answers only inside it)"
            }
            (true, false) => {
                " isolated (only this folder can change; no network, so a server there answers \
                 only inside it: for one the user can open in a browser, stop this and start it \
                 with `on_computer` set to true)"
            }
            (false, _) => "",
        };
        let note = note.map(|text| format!(" {text}")).unwrap_or_default();
        tools::Outcome::ok(format!(
            "Started in the background{place} with id {id}. Status: {}.{note}\n{}",
            view.as_ref().map_or("running", |v| v.status.as_str()),
            view.as_ref()
                .map(|v| terminal::tail(v, 2000))
                .unwrap_or_default()
        ))
    }

    /// Whether a background command goes to the isolation of its folder here: in a code task, and
    /// in a chat with a Code folder, it does, unless the person chose this computer or the run is
    /// in a container that isolates it. That isolation has no network, so a chat's command that
    /// asks for one asks for this computer; a task's settings say where its commands run.
    pub(super) fn background_in_sandbox(&self, arguments: &Value) -> bool {
        let asks = |key: &str| arguments.get(key).is_some_and(|v| v != false);
        let leaves = !tools::in_task(self.scope) && (asks(bash::ON_COMPUTER) || asks("network"));
        let settings = crate::chat::code::load_settings(self.config_dir);
        !leaves && !self.in_container() && settings.background != TaskBackground::Computer
    }

    /// Whether this run is inside a disposable container nobody watches: it is the isolation of
    /// every command, and a background one is left running when the run ends (change
    /// `harness-uplift-1`).
    pub(super) fn in_container(&self) -> bool {
        self.request.unwatched == Some(Unwatched::Container)
    }

    /// The process that runs `command` isolated in this session's folder, or `None` where
    /// bubblewrap cannot do it here.
    async fn task_sandbox(
        &self,
        command: &str,
        env: &[(String, String)],
    ) -> Result<Option<bash::Isolated>, ChatError> {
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
        let config = self.config_dir.to_path_buf();
        tokio::task::spawn_blocking(move || {
            let packages = crate::chat::packages::shop();
            let packages = packages.as_deref();
            bash::in_task_sandbox(&scope, &config, &cache, &command, &env, packages)
        })
        .await
        .map_err(|e| ChatError::Invalid(e.to_string()))?
        .map_err(|e| ChatError::Invalid(e.to_string()))
    }
}
