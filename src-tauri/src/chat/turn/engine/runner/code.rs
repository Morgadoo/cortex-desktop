//! Code a model wrote: where it runs, and its approval before it does. `run_code`'s programs and
//! `make_animation`'s pages and scenes are under one gate ([`sandbox::code_gate`]).

use super::*;

impl Runner<'_> {
    /// Lets the call `name` run its code, or gives the refusal for the model: every run asks in
    /// "ask" modes, unless the user allowed them all, and every run asks in every mode where it
    /// would not be `isolated`.
    pub(in crate::chat::turn::engine) async fn confirm_code(
        &self,
        name: &str,
        arguments: &Value,
        asked: bool,
        isolated: bool,
    ) -> Result<(), tools::Outcome> {
        let gate = sandbox::code_gate(
            self.request.approval,
            isolated,
            sandbox::always_allowed(self.config_dir),
            tools::pauses_for_approval(&**self.host, self.id),
        )
        .check_auto(self.request.approval, arguments);

        let review = if self.request.approval == ApprovalMode::Auto && !asked {
            self.auto_check(name, arguments).await
        } else {
            None
        };
        let gate = match gate {
            sandbox::CodeGate::Run if review.is_some() => sandbox::CodeGate::Ask(None),
            other => other,
        };
        let reason = match gate {
            sandbox::CodeGate::Refuse(text) => return Err(tools::Outcome::err(text)),
            sandbox::CodeGate::Run => return Ok(()),
            sandbox::CodeGate::Ask(reason) => reason,
        };
        let Some(tool) = self.offered.iter().find(|t| t.name == name) else {
            return Err(tools::Outcome::err("Running code is not available."));
        };
        let gate = ChatTool {
            connector_id: Some("sandbox".into()),
            ..tool.clone()
        };
        let why = crate::chat::approval::Why {
            computer: !isolated,
            ..crate::chat::approval::Why::note(reason.or(review.as_deref()))
        };
        match self.host.approve_why(&gate, arguments, &why).await {
            ApprovalDecision::Deny => {
                return Err(tools::Outcome::err("The user declined to run this code. Do not retry it; ask what they would like instead."))
            }
            // "Always" covers isolated runs; an unsandboxed one asks every time.
            ApprovalDecision::Always if reason.is_none() && review.is_none() => {
                match sandbox::set_always_allowed(self.config_dir, true) {
                    Err(e) => warn!("could not save the code-run permission: {e}"),
                    // Every chat's isolated runs: recorded, and turned off in Settings.
                    Ok(()) => crate::chat::audit::record(
                        self.config_dir,
                        crate::chat::audit::Entry {
                            detail: "isolated code runs in every chat".into(),
                            ..crate::chat::audit::Entry::new(
                                crate::chat::audit::Kind::Grant,
                                crate::chat::audit::Outcome::Granted,
                                self.id,
                                name,
                            )
                        },
                    ),
                }
            }
            ApprovalDecision::Always | ApprovalDecision::Once => {}
        }
        Ok(())
    }

    fn in_worktree(&self) -> bool {
        let mut roots = self.scope.roots.iter();
        roots.any(|r| r.shell && r.origin == RootOrigin::Worktree)
    }

    fn code_in_folder(&self) -> bool {
        self.in_worktree()
            || tools::code_auto::enabled(self.request.approval, self.scope, self.config_dir)
    }

    fn shell_run(&self) -> Option<&ChatTool> {
        let mut offered = self.offered.iter();
        offered.find(|t| t.connector_id.as_deref() == Some("bash") && t.tool_name == "run")
    }

    /// Whether the code of `arguments` runs isolated, wherever [`Runner::run_code`] runs it.
    pub(super) async fn code_isolated(&self, arguments: &Value) -> bool {
        let shell = self.shell_run().filter(|_| self.code_in_folder());
        let Some((run, input)) = shell.zip(tools::from_run_code(arguments).ok()) else {
            return sandbox::isolated(&self.bench(), self.config_dir);
        };
        let input = self.placed(&run.name, input);
        let place = tools::place(run, &input, self.scope, Some(self.config_dir)).await;
        place != Some(Place::Computer)
    }

    /// Tasks and interactive Code Auto use the Shell connector so scripts run in the same
    /// admitted folder, with the same approval policy as commands. Other chats keep their
    /// native workspace and isolation gate.
    pub(super) async fn run_code_in_task(
        &self,
        arguments: &Value,
        asked: bool,
    ) -> Option<tools::Outcome> {
        if !self.code_in_folder() {
            return None;
        }
        let Some(run) = self.shell_run() else {
            if !self.in_worktree() {
                return None;
            }
            return Some(tools::Outcome::err(
                "In a code task, code runs in the task's folder through the Shell tool `run`, \
                 which is turned off in this chat. Tell the user.",
            ));
        };
        let input = match tools::from_run_code(arguments) {
            Ok(input) => input,
            Err(e) => return Some(tools::Outcome::err(e.to_string())),
        };
        let input = self.placed(&run.name, input);
        // Approved a moment ago under the agent's policy: not a second card.
        let mode = if asked {
            ApprovalMode::Auto
        } else {
            agents::mode_for(self.agent, &run.name, self.request.approval)
        };
        let local = tools::code_auto::enabled(mode, self.scope, self.config_dir);
        if mode == ApprovalMode::Auto
            && !asked
            && self.review_code(local)
            && self.asks_for_computer(&run.name, &input).await.is_none()
        {
            let review = self.auto_check(&run.name, &input).await;
            if let Some(reason) =
                review.filter(|_| tools::risk_here(Some(self.config_dir), run, &input).is_none())
            {
                if self.host.approve(run, &input, Some(&reason)).await == ApprovalDecision::Deny {
                    return Some(tools::Outcome::err("The user declined this tool call. Do not retry it; ask what they would like instead."));
                }
            }
        }
        let scope = self.scope;
        let target = self.screen_target();
        let outcome = tools::execute(
            &self.auto_notes,
            self.host.as_ref(),
            run,
            input,
            mode,
            asked,
            self.id,
            scope,
            self.reads.as_ref(),
            &target,
        );
        Some(outcome.await)
    }
}
