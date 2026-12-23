//! The approval of code a model wrote, before it runs on this computer: `run_code`'s programs and
//! `make_animation`'s pages and scenes, under one gate ([`sandbox::code_gate`]).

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
}
