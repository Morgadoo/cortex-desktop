//! Starting a background command (`terminal_start`): where it runs and how it meets the approval
//! mode. In a code task it runs in the task's sandbox (change `sandboxed-background`): only the
//! worktree writable, no home folder, no network, under the same approval as the task's `run`,
//! so one yes covers the task's next commands. On this computer (outside a task, the advanced
//! choice, or where bubblewrap cannot run) it goes through the mode's gate as before, and in a
//! task it asks every time, since it runs outside the sandbox (R1.4).

use super::*;
use crate::chat::approval::Why;
use crate::chat::code::TaskBackground;
use crate::chat::turn::approval_risk;
use crate::tools::session_scope::RootOrigin;
use cortex_kernel::approval::Level;

/// What the model is told when the user declines a background command.
const DECLINED: &str =
    "The user declined to start this command. Do not retry it; ask what they would like instead.";

/// How a background command meets the approval mode.
#[derive(Debug, PartialEq)]
pub(in crate::chat::turn::engine) enum StartGate {
    /// Not started; the model is told why.
    Refuse(String),
    Run,
    /// Auto mode: the Decisor and the harness look at it, and either can ask.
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
        let in_task = self
            .scope
            .roots
            .iter()
            .any(|r| r.shell && r.origin == RootOrigin::Worktree);
        // A code task's ports, so its servers do not collide with another task's; never its env
        // files' variables, which are for the processes the user starts.
        let env = store::load_conversation(self.config_dir, self.id)
            .map(|c| crate::chat::code::process_env(self.config_dir, &c))
            .unwrap_or_default();
        let sandbox = match in_task {
            true => match self.task_sandbox(&command, &env).await {
                Ok(sandbox) => sandbox,
                Err(e) => return fail(&e.to_string()),
            },
            false => None,
        };
        let sandboxed = sandbox.is_some();
        // Smart-approve: a command that is hard to undo, or that names the app's own data, asks
        // even in Full auto. So does a code task's command on this computer: it has the user's own
        // access (R1.4), so a scheduled run never starts one and a card always says so.
        let risky = tools::risk_here(Some(self.config_dir), &gate, arguments)
            .or((in_task && !sandboxed).then_some(cortex_kernel::approval::OUTSIDE_SANDBOX));
        // In the sandbox, a grant of the task's chat answers the card, as for the task's `run`.
        // So does a command that only reads (change `dogfood-fixes-1`).
        let granted = sandboxed
            && risky.is_none()
            && (cortex_kernel::read_only::reads_only(&command)
                || [tools::TASK_GRANT, gate.name.as_str()]
                    .iter()
                    .any(|tool| crate::chat::grants::allowed(self.config_dir, self.id, tool)));
        let pauses = tools::pauses_for_approval(&**self.host, self.id);
        let mode = agents::mode_for(self.agent, terminal::START, self.request.approval);
        let why = match start_gate(mode, risky, pauses) {
            StartGate::Refuse(text) => return fail(&text),
            StartGate::Run => None,
            // Auto: the Decisor can ask; on this computer the harness's check too. In the sandbox
            // there is no check, as for the task's `run`: the sandbox holds what it would weigh.
            // Automatic in the sandbox: nothing to check, as for the task's `run` (change
            // `dogfood-fixes-1`); what is hard to undo already asked above.
            StartGate::Check if sandboxed => None,
            StartGate::Check => {
                let decisor = approval_risk::decisor(Some(self.config_dir), self.reads.is_some());
                let assessed = approval_risk::assess(
                    decisor,
                    Level::Allow,
                    &gate,
                    arguments,
                    ApprovalMode::Auto,
                )
                .await;
                match assessed.decisor {
                    Some(level) => Some(Why {
                        decisor: Some(level),
                        task: sandboxed,
                        ..Why::default()
                    }),
                    None => self
                        .auto_check(terminal::START, arguments)
                        .await
                        .map(|r| Why::note(Some(&r))),
                }
            }
            StartGate::Ask if granted => None,
            StartGate::Ask => Some(Why {
                always: risky,
                task: sandboxed && risky.is_none(),
                // On this computer a task's command asks every time: nothing could keep a yes.
                once_only: in_task && !sandboxed,
                ..Why::default()
            }),
        };
        if let Some(why) = why {
            if !self.allowed(&gate, arguments, &why, sandboxed).await {
                return fail(DECLINED);
            }
        }
        let started = match sandbox {
            Some(process) => self
                .terminals()
                .start_process(self.id, &command, process, false),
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

    /// The card for a background command; false when the user declines. A yes to a sandboxed
    /// one is kept in the task's chat as the task's `run` keeps it: any yes covers the task's
    /// next sandboxed commands, and "Always allow" is also kept for background commands, listed
    /// and revoked in Settings like every grant (R6.11).
    async fn allowed(
        &self,
        gate: &ChatTool,
        arguments: &Value,
        why: &Why,
        sandboxed: bool,
    ) -> bool {
        let said = self.host.approve_why(gate, arguments, why).await;
        if said == ApprovalDecision::Deny {
            return false;
        }
        if sandboxed && why.always.is_none() {
            if said == ApprovalDecision::Always {
                crate::chat::grants::grant(self.config_dir, self.id, &gate.name, None);
            }
            crate::chat::grants::grant(self.config_dir, self.id, tools::TASK_GRANT, None);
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
        if crate::chat::code::load_settings(self.config_dir).background == TaskBackground::Computer
        {
            return Ok(None);
        }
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
