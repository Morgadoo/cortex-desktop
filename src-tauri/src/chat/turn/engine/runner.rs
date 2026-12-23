//! Running one tool call: policy, approval, hooks, the call itself and what is recorded.

use super::*;
use crate::tools::connectors::bash::Place;
use crate::tools::session_scope::RootOrigin;

mod background;
mod code;
#[cfg(test)]
pub(super) use background::{start_gate, StartGate};

/// The tools that ask with a card of their own (review, scores, access).
fn asks_with_its_own_card(name: &str) -> bool {
    #[cfg(feature = "self-improvement")]
    if name == crate::chat::proposals::PROPOSE_CHANGE {
        return true;
    }
    matches!(
        name,
        builtins::SAVE_SKILL
            | crate::chat::script_tools::PROMOTE_TOOL
            | crate::chat::script_tools::REQUEST_CAPABILITY
    )
}

// Read-only connectors can still transmit their arguments. Admit only engine handlers
// with local inputs/outputs; delegation separately checks the actual worker model.
fn local_call(name: &str) -> bool {
    matches!(
        name,
        builtins::READ_CHAT
            | builtins::SEARCH_CHATS
            | builtins::SEARCH_PROJECT
            | builtins::READ_DOCUMENT
            | builtins::KNOWLEDGE_READ
            | builtins::KNOWLEDGE_SEARCH
            | builtins::MEMORY_SEARCH
            | builtins::LIST_TODOS
            | builtins::DELEGATE
            | READ_TOOL_OUTPUT
    )
}

/// Runs one tool call, `run`, the way every loop that calls tools must: between the user's
/// `before_tool` and `after_tool` hooks, with `agent`'s vault secrets reaching the processes it
/// starts and masked in what comes back, and recorded in the activity log. Once `gate` has let
/// confidential content through to the turn's model, the log keeps only ids and hashes.
#[allow(clippy::too_many_arguments)]
pub(crate) async fn guarded_call<F>(
    config_dir: &std::path::Path,
    conversation_id: &str,
    trace: Option<&str>,
    agent: Option<&agents::Agent>,
    workdir: Option<&std::path::Path>,
    name: &str,
    arguments: &Value,
    gate: &Gate,
    run: F,
) -> tools::Outcome
where
    F: std::future::Future<Output = tools::Outcome>,
{
    if gate.read_confidential() {
        if !local_call(name) {
            return tools::Outcome::err(crate::chat::artifact_gate::KEPT_IN);
        }
    } else if let Some(reason) =
        crate::chat::hooks::before_tool(config_dir, conversation_id, name, arguments, workdir).await
    {
        return tools::Outcome::err(format!("A hook blocked this call: {reason}"));
    }
    // The agent's vault secrets reach the processes this call starts, and never the model.
    let secrets =
        crate::chat::vault::env_for(config_dir, agent.map(|a| a.secrets.as_slice())).await;
    let started = std::time::Instant::now();
    // A written tool records its runs itself, in this run's trace.
    let run = crate::chat::script_tools::in_run(trace.unwrap_or_default().to_string(), run);
    let mut outcome = crate::chat::vault::scope(secrets.clone(), run).await;
    if !secrets.is_empty() {
        outcome.text = crate::chat::vault::mask(&outcome.text, &secrets);
    }
    {
        use crate::chat::audit::{self, Entry, Kind, Outcome};
        let ended = if outcome.is_error {
            Outcome::Error
        } else {
            Outcome::Ok
        };
        let mut entry = Entry {
            agent: agent.map(|a| a.name.clone()),
            millis: started.elapsed().as_millis() as u64,
            run: trace.map(str::to_string),
            ..Entry::new(Kind::Tool, ended, conversation_id, name)
        };
        if gate.read_confidential() {
            audit::record_confidential_tool(config_dir, entry, arguments, &outcome.text);
        } else {
            entry.arguments = if secrets.is_empty() {
                arguments.to_string()
            } else {
                crate::chat::vault::mask(&arguments.to_string(), &secrets)
            };
            entry.detail = outcome.text.clone();
            audit::record(config_dir, entry);
        }
    }
    if let Some(trace) = trace {
        if name.starts_with("script__") {
            // A written tool records its own runs where it actually ran (also when another tool
            // calls it), so a refusal before it runs (declined, nobody to approve, a changed or
            // unapproved tool, the rate limit) is not counted against it as a failure. A run that
            // fails, a lapsed grant's denial included, is.
            if !outcome.is_error {
                crate::chat::traces::attribute(config_dir, trace, "tool", name, true);
            }
        } else {
            crate::chat::traces::tool_call(
                config_dir,
                trace,
                name,
                started.elapsed().as_millis() as u64,
                !outcome.is_error,
            );
        }
    }
    if !outcome.is_error && crate::chat::traces::empty_result(&outcome.text) {
        crate::chat::traces::signal(config_dir, conversation_id, None, "empty_result");
    }
    // This very call may have been the first confidential read.
    if gate.read_confidential() {
        return outcome;
    }
    let notes = crate::chat::hooks::after_tool(
        config_dir,
        conversation_id,
        name,
        arguments,
        &outcome.text,
        outcome.is_error,
        workdir,
    )
    .await;
    if !notes.is_empty() {
        outcome.text.push_str(&format!(
            "\n\n[From the user's hooks]\n{}",
            notes.join("\n")
        ));
    }
    outcome
}

/// What one tool call needs to run, shared by the calls of a step.
pub(super) struct Runner<'a> {
    /// Pin the picker grant across steps and approval, outside model-controlled arguments.
    pub(super) note_source: Option<&'a str>,
    pub(super) auto_notes: tools::code_auto::Notes,
    pub(super) worker_usage: std::sync::Mutex<context::UsageTotals>,
    /// What the turn has left, which the workers it starts share as they spend it.
    pub(super) shared: Arc<crate::chat::turn::shared_budget::SharedBudget>,
    pub(super) host: &'a Arc<dyn Host>,
    /// The trace this turn records into.
    pub(super) run: &'a str,
    pub(super) config_dir: &'a std::path::Path,
    pub(super) offered: &'a [ChatTool],
    pub(super) images: &'a media::ImageTurn,
    pub(super) model: &'a DynModel<Completion>,
    pub(super) request: &'a TurnRequest,
    pub(super) id: &'a str,
    pub(super) agent: Option<&'a agents::Agent>,
    /// The chat's folder, where hooks run.
    pub(super) workdir: Option<String>,
    /// What the turn's tools may use.
    pub(super) scope: &'a crate::tools::session_scope::SessionScope,
    /// Who the pages this turn reads are recorded for; `None` in a temporary chat.
    pub(super) reads: Option<crate::chat::page_reads::Session>,
    /// What the turn's model may read from artifacts and other chats (R5.10).
    pub(super) gate: &'a crate::chat::artifact_gate::Gate,
}

impl Runner<'_> {
    pub(super) async fn run_batch(
        &self,
        calls: &[ToolCall],
        sequential: &[bool],
        cancel: &mut watch::Receiver<bool>,
    ) -> Vec<Option<tools::Outcome>> {
        let mut outcomes = vec![];
        outcomes.resize_with(calls.len(), || None);
        let concurrent = futures::future::join_all(
            calls
                .iter()
                .enumerate()
                .filter(|(i, _)| !sequential[*i])
                .map(|(i, c)| async move { (i, self.run(c).await) }),
        );
        let finished = tokio::select! {
            _ = cancelled(cancel) => None,
            done = concurrent => Some(done),
        };
        if let Some(done) = finished {
            for (i, outcome) in done {
                outcomes[i] = Some(outcome);
            }
        }
        for (i, call) in calls.iter().enumerate() {
            if outcomes[i].is_some() || !sequential[i] || *cancel.borrow() {
                continue;
            }
            let outcome = if call.function.name.as_str() == ASK_USER
                && self.gate.read_confidential()
            {
                tools::Outcome::err(crate::chat::artifact_gate::KEPT_IN)
            } else if call.function.name.as_str() == ASK_USER && self.request.approval.unattended()
            {
                tools::Outcome::ok("Nobody is available to answer during this scheduled run; continue with your best judgement and state your assumptions.")
            } else if call.function.name.as_str() == ASK_USER {
                ask_user(self.host.as_ref(), self.id, call, cancel).await
            } else {
                tokio::select! {
                    _ = cancelled(cancel) => cancelled_outcome(),
                    outcome = self.run(call) => outcome,
                }
            };
            outcomes[i] = Some(outcome);
        }

        outcomes
    }

    /// Attach the batch's notes to the message that requested the tools.
    pub(super) fn record_auto_notes(&self, conversation: &mut Conversation) {
        for text in self
            .auto_notes
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .drain(..)
        {
            conversation
                .notices
                .push((conversation.messages.len(), text));
        }
    }

    /// Merge after concurrent calls have finished, before the next budget check.
    pub(super) fn account_workers(self, parent: &mut context::UsageTotals, window: u64) {
        let usage = self
            .worker_usage
            .into_inner()
            .unwrap_or_else(|e| e.into_inner());
        if usage != context::UsageTotals::default() {
            parent.add_worker(&usage);
            self.host.emit(ChatEvent::Usage {
                conversation_id: self.id.into(),
                usage: parent.clone(),
                context_window: window,
            });
        }
    }

    /// The workbench's state, in the app's state.
    fn bench(&self) -> std::sync::Arc<crate::chat::workbench::Bench> {
        self.host
            .chat_state()
            .part::<crate::chat::workbench::Bench>()
    }

    /// The background commands, in the app's state (a worker's parent's, [`Host::terminals`]).
    pub(super) fn terminals(&self) -> std::sync::Arc<terminal::Terminals> {
        self.host.terminals()
    }

    /// Runs a call between the user's `before_tool` and `after_tool` hooks.
    pub(super) async fn run(&self, call: &ToolCall) -> tools::Outcome {
        if self.agent.is_some_and(|a| a.machine.is_some())
            && crate::chat::machines::host_only_tool(&call.function.name)
        {
            return tools::Outcome::err(crate::chat::machines::HOST_TOOLS_UNAVAILABLE);
        }
        let arguments = Value::Object(call.function.arguments.clone());
        guarded_call(
            self.config_dir,
            self.id,
            Some(self.run),
            self.agent,
            self.workdir.as_deref().map(std::path::Path::new),
            call.function.name.as_str(),
            &arguments,
            self.gate,
            self.run_inner(call),
        )
        .await
    }

    /// A change made outside the connectors (the organization, a scheduled task, a saved skill)
    /// under the approval mode; see [`change_gate`]. `Err` carries the refusal for the model.
    /// `connector` labels the approval card; `None` shows the tool on its own.
    pub(super) async fn confirm_change(
        &self,
        name: &str,
        connector: Option<String>,
        arguments: &Value,
        asked: bool,
        in_plan: &str,
        unattended: &str,
    ) -> Result<(), tools::Outcome> {
        let refuse = |text: &str| Err(tools::Outcome::err(text));
        let gate = change_gate(
            self.request.approval,
            asked || crate::chat::grants::allowed(self.config_dir, self.id, name),
        );
        // A scheduled run that pauses for approval asks instead (R6.19).
        let gate = match gate {
            ChangeGate::RefuseUnattended if tools::pauses_for_approval(&**self.host, self.id) => {
                ChangeGate::Ask
            }
            gate => gate,
        };
        match gate {
            ChangeGate::Run => Ok(()),
            ChangeGate::RefuseInPlan => refuse(in_plan),
            ChangeGate::RefuseUnattended => refuse(unattended),
            ChangeGate::Ask => {
                let gate = ChatTool {
                    name: name.into(),
                    description: String::new(),
                    parameters: Value::Null,
                    connector_id: connector,
                    tool_name: name.into(),
                    read_only: false,
                };
                match self.host.approve(&gate, arguments, None).await {
                    ApprovalDecision::Deny => refuse(
                        "The user declined this change. Do not retry it; ask what they would like instead.",
                    ),
                    // "Always allow" lasts for this conversation, as in Vibe, until revoked.
                    ApprovalDecision::Always => {
                        crate::chat::grants::grant(
                            self.config_dir,
                            self.id,
                            name,
                            self.agent.map(|a| a.name.as_str()),
                        );
                        Ok(())
                    }
                    ApprovalDecision::Once => Ok(()),
                }
            }
        }
    }

    /// `manage_agents`: a manager agent changes its organization, under the approval mode (it
    /// asks in Ask, is refused in Plan and in scheduled runs nobody watches), then the page's
    /// agent list refreshes.
    pub(super) async fn manage_agents(&self, arguments: &Value, asked: bool) -> tools::Outcome {
        let refuse = |text: &str| tools::Outcome::err(text);
        let Some(agent) = self.agent else {
            return refuse("Only agents can manage agents.");
        };
        if crate::chat::org::changes(arguments) {
            if let Err(refused) = self
                .confirm_change(
                    crate::chat::org::MANAGE_AGENTS,
                    Some(agent.name.clone()),
                    arguments,
                    asked,
                    "Plan mode changes nothing: describe the agents you would create or change, and the user can switch modes to go ahead.",
                    "Nobody is watching this scheduled run to approve changes to your organization; make them in a chat.",
                )
                .await
            {
                return refused;
            }
        }
        match crate::chat::org::apply(self.config_dir, &agent.id, arguments) {
            Ok((text, changed)) => {
                if changed {
                    if let Some(app) = self.host.app() {
                        let _ = app.emit("chat://agents-changed", ());
                    }
                }
                tools::Outcome {
                    text,
                    is_error: false,
                }
            }
            Err(e) => refuse(&e.to_string()),
        }
    }

    pub(super) async fn run_inner(&self, call: &ToolCall) -> tools::Outcome {
        let name = call.function.name.as_str();
        let arguments = Value::Object(call.function.arguments.clone());
        if let Some(raw) = &call.function.invalid_arguments {
            return tools::Outcome::err(format!("The arguments were not a JSON object: {raw}"));
        }
        // Only what this turn offered runs: an agent's allowed tools, a worker's or eval's
        // `only_tools`, the composer's tools turned off, a temporary chat's missing memory tools.
        // A model that names anything else, from an injected page or a guess, is refused.
        if !self.offered.iter().any(|t| t.name == name) {
            return tools::Outcome::err(format!("There is no tool named {name} here."));
        }
        // The agent's "ask first" policy covers every tool, reading ones too, except those that
        // always ask with their own fuller card, not a plain one.
        let mut asked = false;
        let kept = self.agent_grant(name, &arguments).await;
        let allowed = |key: &str| crate::chat::grants::allowed(self.config_dir, self.id, key);
        if !asks_with_its_own_card(name)
            && self.agent.is_some_and(|a| agents::asks_first(a, name))
            && !allowed(name)
            && !allowed(&kept)
        {
            // A scheduled run asks when its task pauses for approval (R6.19), else refuses.
            if self.request.approval.unattended()
                && !tools::pauses_for_approval(&**self.host, self.id)
            {
                return tools::Outcome { text: format!("{name} asks first under this agent's policy, and nobody is watching this scheduled run to approve it."), is_error: true };
            }
            let gate = ChatTool {
                name: name.into(),
                description: String::new(),
                parameters: Value::Null,
                connector_id: Some(
                    self.agent
                        .map_or_else(|| "agent".to_string(), |a| a.name.clone()),
                ),
                tool_name: name.into(),
                read_only: false,
            };
            // A local read earlier in this batch may not have reached the saved chat yet.
            let why = crate::chat::approval::Why {
                confidential: self.gate.read_confidential(),
                always: self.asks_for_computer(name, &arguments).await,
                computer: match name {
                    "bash__run" => kept == name,
                    terminal::START => !self.starts_isolated(&arguments).await,
                    sandbox::RUN_CODE => !self.code_isolated(&arguments).await,
                    _ => false,
                },
                ..Default::default()
            };
            match self.host.approve_why(&gate, &arguments, &why).await {
                ApprovalDecision::Deny => {
                    return tools::Outcome::err("The user declined this tool call. Do not retry it; ask what they would like instead.");
                }
                // "Always allow" lasts for this conversation, as in Vibe, until revoked.
                ApprovalDecision::Always => crate::chat::grants::grant(
                    self.config_dir,
                    self.id,
                    &kept,
                    self.agent.map(|a| a.name.as_str()),
                ),
                ApprovalDecision::Once => {}
            }
            asked = true;
        }
        if let Some(handler) = handlers::find(name) {
            return handler(self, call, arguments, asked).await;
        }
        let arguments = self.placed(name, arguments);
        match self.offered.iter().find(|t| t.name == name) {
            // Approved just now under the agent's policy: do not ask a second time.
            Some(tool) if asked => {
                tools::execute(
                    &self.auto_notes,
                    self.host.as_ref(),
                    tool,
                    arguments,
                    ApprovalMode::Auto,
                    true,
                    self.id,
                    self.scope,
                    self.reads.as_ref(),
                    &self.screen_target(),
                )
                .await
            }
            Some(tool) => {
                let mode = agents::mode_for(self.agent, name, self.request.approval);
                // Auto: what Ask mode would confirm gets a quick check against the request.
                let mut checked = false;
                // Inside the agent's machine, what Ask would not confirm needs no check either.
                let effects = match tool.connector_id.as_deref() {
                    Some(crate::chat::computer::CONNECTOR) => self.screen_target().effects(),
                    _ => cortex_kernel::approval::Effects::Host,
                };
                let code = tool.connector_id.as_deref() == Some("bash")
                    || (tool.connector_id.as_deref() == Some("filesystem") && !tool.read_only);
                let mandatory = tools::risk_here(Some(self.config_dir), tool, &arguments).is_some();
                let local = tools::code_auto::enabled(mode, self.scope, self.config_dir);
                let local_gate = local
                    && (matches!(tool.connector_id.as_deref(), Some("bash" | "filesystem"))
                        || (tool.connector_id.as_deref() == Some("browser")
                            && tool.tool_name == "fetch")
                        || cortex_kernel::approval::sends_or_pays(&tool.tool_name).is_some());
                if mode == ApprovalMode::Auto
                    && self.request.unwatched != Some(Unwatched::Container)
                    && self.asks_for_computer(name, &arguments).await.is_none()
                    && ((code && self.review_code(local))
                        || (!local_gate
                            && !tools::in_task(self.scope)
                            && !mandatory
                            && tools::needs_approval_in(
                                tool,
                                &arguments,
                                ApprovalMode::Ask,
                                effects,
                            )))
                {
                    if let Some(reason) = self
                        .auto_check(name, &arguments)
                        .await
                        .filter(|_| !mandatory)
                    {
                        if self.host.approve(tool, &arguments, Some(&reason)).await
                            == ApprovalDecision::Deny
                        {
                            return tools::Outcome::err("The user declined this tool call. Do not retry it; ask what they would like instead.");
                        }
                        // A reviewer cannot waive the local risk gate.
                        checked = !local_gate;
                    }
                }
                tools::execute(
                    &self.auto_notes,
                    self.host.as_ref(),
                    tool,
                    arguments,
                    mode,
                    checked,
                    self.id,
                    self.scope,
                    self.reads.as_ref(),
                    &self.screen_target(),
                )
                .await
            }
            None => tools::Outcome::err(format!("There is no tool named {name}.")),
        }
    }
}

impl Runner<'_> {
    /// Whose screen `computer` reaches in this turn: the agent's machine when it has one, and
    /// then never the person's screen.
    fn screen_target(&self) -> crate::chat::computer::Target {
        crate::chat::computer::Target::of_agent(
            self.agent.map(|a| (a.id.as_str(), a.machine.is_some())),
        )
    }

    /// Background commands in the session's folder; starting one asks like any shell command.
    pub(super) async fn terminal(&self, name: &str, arguments: &Value) -> tools::Outcome {
        let fail = |text: &str| tools::Outcome::err(text);
        let arg = |k: &str| {
            arguments
                .get(k)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .trim()
                .to_string()
        };
        match name {
            // Never a command the user started with the task's local settings (`for_model`).
            terminal::READ => match self.terminals().for_model(&arg("id"), self.id) {
                Ok(view) => {
                    self.read_from_shell();
                    let chars = arguments
                        .get("chars")
                        .and_then(Value::as_u64)
                        .unwrap_or(4000)
                        .clamp(200, 20_000) as usize;
                    tools::Outcome {
                        text: format!(
                            "Status: {}{}\n\n{}",
                            view.status,
                            view.exit_code
                                .map(|c| format!(" (exit {c})"))
                                .unwrap_or_default(),
                            terminal::tail(&view, chars)
                        ),
                        is_error: false,
                    }
                }
                Err(e) => fail(&e.to_string()),
            },
            terminal::STOP => match self.terminals().for_model(&arg("id"), self.id) {
                Ok(view) => match self.terminals().stop(&view.id) {
                    Ok(()) => tools::Outcome::ok("Stopped."),
                    Err(e) => fail(&e.to_string()),
                },
                Err(e) => fail(&e.to_string()),
            },
            _ => self.start_background(arguments).await,
        }
    }

    /// Interactive Code already has a local reviewer. Only add an explicitly configured
    /// reviewer there, so routine commands never depend on a second chat completion.
    fn review_code(&self, local: bool) -> bool {
        self.request.unwatched != Some(Unwatched::Container)
            && (!local
                || handlers::reviewer_reference(self.config_dir, &self.request.model)
                    .is_some_and(|reference| self.gate.fallback_allowed(&reference)))
    }

    /// Auto mode's judgement on one change: `None` to go ahead, or why to ask the user.
    pub(super) async fn auto_check(&self, tool: &str, arguments: &Value) -> Option<String> {
        let request = store::load_conversation(self.config_dir, self.id)
            .ok()
            .and_then(|conversation| {
                store::last_prompt(&conversation)
                    .and_then(|i| conversation.messages.get(i))
                    .map(crate::chat::context::message_text)
            })
            .unwrap_or_default();
        let prompt = tools::auto_check_prompt(&request, tool, arguments);
        tools::auto_check_verdict(&handlers::independent_review(self, &prompt).await)
    }

    /// Runs code once the user allows it ([`Runner::confirm_code`]).
    pub(super) async fn run_code(&self, arguments: &Value, asked: bool) -> tools::Outcome {
        if let Some(done) = self.run_code_in_task(arguments, asked).await {
            return done;
        }
        let isolated = sandbox::isolated(&self.bench(), self.config_dir);
        if let Err(refused) = self
            .confirm_code(sandbox::RUN_CODE, arguments, asked, isolated)
            .await
        {
            return refused;
        }
        // An agent's code runs in its own environment (home, packages), kept across its chats;
        // whether it reaches the network is the session's to say.
        let network = self.scope.network == crate::tools::session_scope::Network::Open;
        let env = self
            .agent
            .and_then(|a| sandbox::agent_env(self.config_dir, &a.id, network).ok());
        sandbox::run_in(
            &self.bench(),
            self.config_dir,
            self.id,
            arguments,
            env.as_ref(),
        )
        .await
    }
}

impl Runner<'_> {
    /// The Shell's command as this turn runs it: inside a disposable container, which is already
    /// its isolation, directly there.
    fn placed(&self, name: &str, mut arguments: Value) -> Value {
        if let (true, "bash__run", Some(map)) =
            (self.in_container(), name, arguments.as_object_mut())
        {
            map.insert(
                crate::tools::connectors::bash::ON_COMPUTER.into(),
                Value::Bool(true),
            );
        }
        arguments
    }

    /// What "Always allow" on the card of an agent that asks first is kept under: the tool, or,
    /// for a command that runs isolated, that permission alone.
    async fn agent_grant(&self, name: &str, arguments: &Value) -> String {
        let shell = self.offered.iter().find(|t| t.name == name);
        let Some(tool) = shell.filter(|_| self.agent.is_some_and(|a| agents::asks_first(a, name)))
        else {
            return name.to_string();
        };
        match tools::place(tool, arguments, self.scope, Some(self.config_dir)).await {
            Some(Place::Isolated) => tools::AGENT_GRANT.to_string(),
            Some(Place::Online) => {
                tools::grant_key(tool, self.scope, Some(Place::Online)).to_string()
            }
            Some(Place::Computer) | None => name.to_string(),
        }
    }

    /// Why the person will be asked before the Shell's command `name` runs on this computer, so
    /// that they get one card, with that reason.
    async fn asks_for_computer(&self, name: &str, arguments: &Value) -> Option<&'static str> {
        let tool = self.offered.iter().find(|t| t.name == name)?;
        let mode = agents::mode_for(self.agent, name, self.request.approval);
        let (scope, dir) = (self.scope, self.config_dir);
        tools::asks_for_computer(mode, tool, arguments, scope, dir, self.id).await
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
    async fn code_isolated(&self, arguments: &Value) -> bool {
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
    async fn run_code_in_task(&self, arguments: &Value, asked: bool) -> Option<tools::Outcome> {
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

/// Puts the model's question to the user and waits for the answer.
pub(super) async fn ask_user(
    host: &dyn Host,
    id: &str,
    call: &ToolCall,
    cancel: &mut watch::Receiver<bool>,
) -> tools::Outcome {
    let arguments = Value::Object(call.function.arguments.clone());
    let call_id = call.id.to_string();
    let question = arguments
        .get("question")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let options = arguments
        .get("options")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(String::from)
                .collect()
        })
        .unwrap_or_default();
    let state = host.chat_state();
    let answer = state.ask(&call_id);
    host.emit(ChatEvent::Question {
        conversation_id: id.into(),
        call_id: call_id.clone(),
        question,
        options,
    });
    tokio::select! {
        _ = cancelled(cancel) => {
            state.forget_question(&call_id);
            tools::Outcome::err("The user dismissed the question.")
        }
        answer = answer => match answer {
            Ok(text) => tools::Outcome { text, is_error: false },
            Err(_) => tools::Outcome::err("The user dismissed the question."),
        }
    }
}
