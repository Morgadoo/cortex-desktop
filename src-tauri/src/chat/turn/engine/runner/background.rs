//! Starting a background command (`terminal_start`): where it runs and how it meets the approval
//! mode. In a code task it runs in the task's sandbox (change `sandboxed-background`): only the
//! worktree writable, no home folder, no network, under the same approval as the task's `run`,
//! so one yes covers the task's next commands. On this computer (outside a task, the advanced
//! choice, or where bubblewrap cannot run), interactive Code Auto checks the effects instead.

use super::*;
use crate::chat::approval::Why;
use crate::chat::code::{ShellNetwork, TaskBackground};
use crate::tools::session_scope::Network;

/// What the model is told when the user declines a background command.
const DECLINED: &str =
    "The user declined to start this command. Do not retry it; ask what they would like instead.";

/// What a scheduled run is told when a background command would need the network: nobody was
/// asked, and nobody is there to approve it.
const NO_NETWORK_UNWATCHED: &str = "This command was not started: it asks for the network, and \
     nobody is watching this scheduled run to approve that. Start it without the network, or \
     leave it for the person to start later.";

/// How a background command meets the approval mode.
#[derive(Debug, PartialEq)]
pub(in crate::chat::turn::engine) enum StartGate {
    /// Not started; the model is told why.
    Refuse(String),
    Run,
    /// Automatic checks the requested effects and network access.
    Check,
    Ask,
}

/// The gate for a background command under `mode` (already raised by an agent's "ask first"),
/// with why it is hard to undo (`risky`) and whether its scheduled run `pauses` for approval
/// (R6.19): such a run asks on a card instead of refusing, but what is hard to undo is still
/// refused where nobody is known to be watching (R6.4).
pub(in crate::chat::turn::engine) fn start_gate(
    mode: ApprovalMode,
    risky: Option<&str>,
    pauses: bool,
) -> StartGate {
    match (mode, risky) {
        (ApprovalMode::Plan, _) => StartGate::Refuse(
            "Plan mode: nothing is started yet. Put this command in your plan.".into(),
        ),
        (ApprovalMode::Unattended, _) if !pauses => {
            StartGate::Refuse("This scheduled run may not start commands.".into())
        }
        (ApprovalMode::Autonomous | ApprovalMode::Unattended, Some(why)) => {
            StartGate::Refuse(format!(
                "This command was not started: {why}, and nobody is watching this scheduled run \
                 to approve it."
            ))
        }
        (ApprovalMode::Autonomous, None) => StartGate::Run,
        (ApprovalMode::Auto, None) => StartGate::Check,
        _ => StartGate::Ask,
    }
}

impl Runner<'_> {
    /// Return the card reason and whether the interactive Code policy applies.
    async fn background_risk(
        &self,
        gate: &ChatTool,
        arguments: &Value,
        mode: ApprovalMode,
        sandboxed: bool,
    ) -> Result<(Option<&'static str>, bool), tools::Outcome> {
        use cortex_kernel::approval::code_auto::Decision;
        let code = tools::code_auto::enabled(mode, self.scope, self.config_dir)
            .then(|| {
                tools::code_auto::decision(
                    self.scope,
                    self.config_dir,
                    self.id,
                    gate,
                    arguments,
                    sandboxed,
                )
            })
            .flatten();
        let risky = match code {
            Some(Decision::Ask(reason)) => Some(reason),
            Some(_)
                if tools::code_auto::names_protected(self.config_dir, self.id, gate, arguments) =>
            {
                Some(cortex_kernel::approval::PROTECTED)
            }
            Some(Decision::Review) => {
                // Until this command asks at the shared gate, a sure warning stops it.
                let guard = crate::chat::turn::approval_risk::decisor(
                    Some(self.config_dir),
                    self.reads.is_some(),
                );
                tools::code_auto::review(
                    &self.auto_notes,
                    &**self.host,
                    guard,
                    self.id,
                    gate,
                    arguments,
                )
                .await
                .map(|_| "it is hard to undo")
            }
            Some(Decision::Run) => None,
            None => tools::risk_here(Some(self.config_dir), gate, arguments)
                .or((!sandboxed).then_some(cortex_kernel::approval::OUTSIDE_SANDBOX)),
        };
        Ok((risky, code.is_some()))
    }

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
        let gate = ChatTool {
            name: "terminal__start".into(),
            description: String::new(),
            parameters: Value::Null,
            connector_id: Some("terminal".into()),
            tool_name: "start".into(),
            read_only: false,
        };
        let in_task = tools::in_task(self.scope);
        let settings = crate::chat::code::load_settings(self.config_dir);
        // A network request must never silently turn into a host launch. Even after
        // approval, the background sandbox itself remains offline.
        let network = self.scope.network == Network::Open
            || settings.shell_network == ShellNetwork::Always
            || arguments.get("network").is_some_and(|v| v != false);
        // A code task's ports, so its servers do not collide with another task's; never its env
        // files' variables, which are for the processes the user starts.
        let env = store::load_conversation(self.config_dir, self.id)
            .map(|c| crate::chat::code::process_env(self.config_dir, &c))
            .unwrap_or_default();
        let sandbox = match in_task && settings.background != TaskBackground::Computer {
            true => match self.task_sandbox(&command, &env).await {
                Ok(sandbox) => sandbox,
                Err(e) => return fail(&e.to_string()),
            },
            false => None,
        };
        let sandboxed = sandbox.is_some();
        let mode = agents::mode_for(self.agent, terminal::START, self.request.approval);
        let (risky, auto) = match self
            .background_risk(&gate, arguments, mode, sandboxed)
            .await
        {
            Ok(result) => result,
            Err(blocked) => return blocked,
        };
        let ordinary = risky.is_none()
            && if auto {
                arguments.get("network").is_none_or(|v| v == false)
            } else {
                sandboxed && !network
            };
        let granted = ordinary
            && [tools::TASK_GRANT, gate.name.as_str()]
                .iter()
                .any(|tool| crate::chat::grants::allowed(self.config_dir, self.grant_chat(), tool));
        let pauses = tools::pauses_for_approval(&**self.host, self.id);
        let note = if mode == ApprovalMode::Auto && self.review_code(auto) {
            self.auto_check(&gate.name, arguments).await
        } else {
            None
        };
        let why = match start_gate(mode, risky, pauses) {
            StartGate::Refuse(text) => return fail(&text),
            StartGate::Run | StartGate::Check if ordinary && note.is_none() => None,
            // Only a network request is left here: the sandboxed and the risky are decided.
            StartGate::Run => return fail(NO_NETWORK_UNWATCHED),
            StartGate::Ask if granted => None,
            StartGate::Ask | StartGate::Check => Some(Why {
                note,
                always: risky,
                task: ordinary,
                once_only: !ordinary,
                ..Why::default()
            }),
        };
        if let Some(why) = why {
            if !self.allowed(&gate, arguments, &why).await {
                return fail(DECLINED);
            }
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

    /// The chat whose grants answer this turn's cards: a `delegate` worker's are its parent's,
    /// since its own temporary conversation is deleted when it reports.
    fn grant_chat(&self) -> &str {
        store::owner_chat(self.id)
    }

    /// Whether this run is inside a disposable container nobody watches, where a background
    /// command is left running when the run ends (change `harness-uplift-1`).
    fn outlives_the_run(&self) -> bool {
        self.request.unwatched == Some(Unwatched::Container)
    }

    /// The card for a background command; false when the user declines. A yes to a sandboxed
    /// one is kept in the task's chat as the task's `run` keeps it: any yes covers the task's
    /// next sandboxed commands, and "Always allow" is also kept for background commands, listed
    /// and revoked in Settings like every grant (R6.11).
    async fn allowed(&self, gate: &ChatTool, arguments: &Value, why: &Why) -> bool {
        let said = self.host.approve_why(gate, arguments, why).await;
        if said == ApprovalDecision::Deny {
            return false;
        }
        if why.task {
            if said == ApprovalDecision::Always {
                crate::chat::grants::grant(self.config_dir, self.grant_chat(), &gate.name, None);
            }
            crate::chat::grants::grant(self.config_dir, self.grant_chat(), tools::TASK_GRANT, None);
        }
        true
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
