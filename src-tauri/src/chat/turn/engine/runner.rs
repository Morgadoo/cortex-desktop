//! Running one tool call: policy, approval, hooks, the call itself and what is recorded.

use super::*;
use crate::chat::approval::Why;
use crate::chat::turn::approval_risk;
use crate::tools::session_scope::RootOrigin;
use cortex_kernel::approval::Level;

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
    gate: Option<&crate::chat::artifact_gate::Gate>,
    run: F,
) -> tools::Outcome
where
    F: std::future::Future<Output = tools::Outcome>,
{
    if let Some(reason) =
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
    let shown_args = if secrets.is_empty() {
        arguments.to_string()
    } else {
        crate::chat::vault::mask(&arguments.to_string(), &secrets)
    };
    {
        use crate::chat::audit::{Entry, Kind, Outcome};
        let (kept_args, kept_result) = if gate.is_some_and(|g| g.read_confidential()) {
            crate::chat::audit::withheld(arguments, &outcome.text)
        } else {
            (shown_args, outcome.text.clone())
        };
        let ended = if outcome.is_error {
            Outcome::Error
        } else {
            Outcome::Ok
        };
        crate::chat::audit::record(
            config_dir,
            Entry {
                agent: agent.map(|a| a.name.clone()),
                arguments: kept_args,
                detail: kept_result,
                millis: started.elapsed().as_millis() as u64,
                run: trace.map(str::to_string),
                ..Entry::new(Kind::Tool, ended, conversation_id, name)
            },
        );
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
    pub(super) host: &'a Arc<dyn Host>,
    /// The trace this turn records into.
    pub(super) run: &'a str,
    pub(super) config_dir: &'a std::path::Path,
    pub(super) offered: &'a [ChatTool],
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
    /// The background commands, in the app's state.
    /// The workbench's state, in the app's state.
    fn bench(&self) -> std::sync::Arc<crate::chat::workbench::Bench> {
        self.host
            .chat_state()
            .part::<crate::chat::workbench::Bench>()
    }

    fn terminals(&self) -> std::sync::Arc<terminal::Terminals> {
        self.host.chat_state().part::<terminal::Terminals>()
    }

    /// Runs a call between the user's `before_tool` and `after_tool` hooks.
    pub(super) async fn run(&self, call: &ToolCall) -> tools::Outcome {
        let arguments = Value::Object(call.function.arguments.clone());
        guarded_call(
            self.config_dir,
            self.id,
            Some(self.run),
            self.agent,
            self.workdir.as_deref().map(std::path::Path::new),
            call.function.name.as_str(),
            &arguments,
            Some(self.gate),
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
        // The agent's "ask first" policy covers every tool, built-in and reading ones included,
        // except those that always ask with their own fuller card (review, scores, access): asking
        // first would replace that card with a plain one.
        let mut asked = false;
        let asks_with_its_own_card = matches!(
            name,
            builtins::SAVE_SKILL
                | crate::chat::script_tools::PROMOTE_TOOL
                | crate::chat::script_tools::REQUEST_CAPABILITY
                | crate::chat::proposals::PROPOSE_CHANGE
        );
        if !asks_with_its_own_card
            && self.agent.is_some_and(|a| agents::asks_first(a, name))
            && !crate::chat::grants::allowed(self.config_dir, self.id, name)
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
            match self.host.approve(&gate, &arguments, None).await {
                ApprovalDecision::Deny => {
                    return tools::Outcome::err("The user declined this tool call. Do not retry it; ask what they would like instead.");
                }
                // "Always allow" lasts for this conversation, as in Vibe, until revoked.
                ApprovalDecision::Always => crate::chat::grants::grant(
                    self.config_dir,
                    self.id,
                    name,
                    self.agent.map(|a| a.name.as_str()),
                ),
                ApprovalDecision::Once => {}
            }
            asked = true;
        }
        if let Some(handler) = handlers::find(name) {
            return handler(self, call, arguments, asked).await;
        }
        match self.offered.iter().find(|t| t.name == name) {
            // Approved just now under the agent's policy: do not ask a second time.
            Some(tool) if asked => {
                tools::execute(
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
                if mode == ApprovalMode::Auto
                    && tools::risk_here(Some(self.config_dir), tool, &arguments).is_none()
                    && tools::needs_approval_in(tool, &arguments, ApprovalMode::Ask, effects)
                {
                    if let Some(reason) = self.auto_check(name, &arguments).await {
                        if self.host.approve(tool, &arguments, Some(&reason)).await
                            == ApprovalDecision::Deny
                        {
                            return tools::Outcome::err("The user declined this tool call. Do not retry it; ask what they would like instead.");
                        }
                        checked = true;
                    }
                }
                tools::execute(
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
            _ => {
                // The session's own folder as its scope has it: a folder the chat was not
                // granted (an imported session's, say) starts nothing.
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
                // Smart-approve: a command that is hard to undo, or that names the app's own
                // data, asks even in Full auto. So does any in a code task: its `run` is
                // sandboxed, but a background command runs on this computer with the user's own
                // access (R1.4), so a scheduled run never starts one and a card always says so.
                let in_task = self
                    .scope
                    .roots
                    .iter()
                    .any(|r| r.shell && r.origin == RootOrigin::Worktree);
                let risky = tools::risk_here(Some(self.config_dir), &gate, arguments)
                    .or(in_task.then_some(cortex_kernel::approval::OUTSIDE_SANDBOX));
                let pauses = tools::pauses_for_approval(&**self.host, self.id);
                let mode = agents::mode_for(self.agent, terminal::START, self.request.approval);
                match start_gate(mode, risky, pauses) {
                    StartGate::Refuse(text) => return fail(&text),
                    StartGate::Run => {}
                    // Auto: the Decisor, then the harness, evaluate the command; either can ask.
                    StartGate::Check => {
                        let decisor =
                            approval_risk::decisor(Some(self.config_dir), self.reads.is_some());
                        let assessed = approval_risk::assess(
                            decisor,
                            Level::Allow,
                            &gate,
                            arguments,
                            ApprovalMode::Auto,
                        )
                        .await;
                        let why = match assessed.decisor {
                            Some(level) => Some(Why {
                                decisor: Some(level),
                                ..Why::default()
                            }),
                            None => self
                                .auto_check(terminal::START, arguments)
                                .await
                                .map(|r| Why::note(Some(&r))),
                        };
                        if let Some(why) = why {
                            if self.host.approve_why(&gate, arguments, &why).await
                                == ApprovalDecision::Deny
                            {
                                return fail("The user declined to start this command. Do not retry it; ask what they would like instead.");
                            }
                        }
                    }
                    StartGate::Ask => {
                        let why = Why {
                            always: risky,
                            ..Why::default()
                        };
                        if self.host.approve_why(&gate, arguments, &why).await
                            == ApprovalDecision::Deny
                        {
                            return fail("The user declined to start this command. Do not retry it; ask what they would like instead.");
                        }
                    }
                }
                // A code task's ports, so its servers do not collide with another task's; never
                // its env files' variables, which are for the processes the user starts.
                let env = store::load_conversation(self.config_dir, self.id)
                    .map(|c| crate::chat::code::process_env(self.config_dir, &c))
                    .unwrap_or_default();
                match self
                    .terminals()
                    .start(self.id, &dir, &arg("command"), &env, false)
                {
                    Ok(id) => {
                        // A moment for the first lines (a server's address, an early error).
                        tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
                        let view = self.terminals().get(&id);
                        tools::Outcome {
                            text: format!(
                                "Started in the background with id {id}. Status: {}.\n{}",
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
        }
    }

    /// Auto mode's judgement on one change: `None` to go ahead, or why to ask the user.
    pub(super) async fn auto_check(&self, tool: &str, arguments: &Value) -> Option<String> {
        let conversation = store::load_conversation(self.config_dir, self.id).ok()?;
        let request = store::last_prompt(&conversation)
            .and_then(|i| conversation.messages.get(i))
            .map(crate::chat::context::message_text)
            .unwrap_or_default();
        let prompt = tools::auto_check_prompt(&request, tool, arguments);
        let call = rig_core::completion::CompletionRequest::new(Message::user(prompt));
        crate::chat::connect::record_egress(
            self.config_dir,
            "auto check",
            self.id,
            Some(self.run),
            &self.request.model,
            &call,
            Vec::new(),
        );
        match self.model.call(call).await {
            Ok(response) => tools::auto_check_verdict(&response.text()),
            // No answer: asking is the safe side.
            Err(e) => Some(format!(
                "the safety check could not run ({})",
                crate::chat::context::short_error(&e.to_string())
            )),
        }
    }

    /// Runs code once the user allows it: every run in "ask" modes, unless they allowed all, and
    /// every run in every mode where it would not be isolated.
    pub(super) async fn run_code(&self, arguments: &Value, asked: bool) -> tools::Outcome {
        if let Some(done) = self.run_code_in_task(arguments, asked).await {
            return done;
        }
        let gate = sandbox::code_gate(
            self.request.approval,
            sandbox::isolated(&self.bench(), self.config_dir),
            sandbox::always_allowed(self.config_dir),
            tools::pauses_for_approval(&**self.host, self.id),
        );
        match gate {
            sandbox::CodeGate::Refuse(text) => return tools::Outcome::err(text),
            sandbox::CodeGate::Run => {}
            sandbox::CodeGate::Ask(reason) => {
                let Some(tool) = self.offered.iter().find(|t| t.name == sandbox::RUN_CODE) else {
                    return tools::Outcome::err("Running code is not available.");
                };
                let gate = ChatTool {
                    connector_id: Some("sandbox".into()),
                    ..tool.clone()
                };
                match self.host.approve(&gate, arguments, reason).await {
                    ApprovalDecision::Deny => {
                        return tools::Outcome::err("The user declined to run this code. Do not retry it; ask what they would like instead.")
                    }
                    // "Always" covers isolated runs; an unsandboxed one asks every time.
                    ApprovalDecision::Always if reason.is_none() => {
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
                                        sandbox::RUN_CODE,
                                    )
                                },
                            ),
                        }
                    }
                    ApprovalDecision::Always | ApprovalDecision::Once => {}
                }
            }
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

/// How a background command meets the approval mode.
#[derive(Debug, PartialEq)]
pub(super) enum StartGate {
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
pub(super) fn start_gate(mode: ApprovalMode, risky: Option<&str>, pauses: bool) -> StartGate {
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
    /// In a code task, code runs where the task's commands do: the Shell connector's `run`, in
    /// the task's worktree and its sandbox, under the same approval (change
    /// `code-run-in-worktree`, D1). Not a code task: `None`, and code runs in the chat's own
    /// workspace as before.
    async fn run_code_in_task(&self, arguments: &Value, asked: bool) -> Option<tools::Outcome> {
        let worktree = self
            .scope
            .roots
            .iter()
            .any(|r| r.shell && r.origin == RootOrigin::Worktree);
        if !worktree {
            return None;
        }
        let shell =
            |t: &&ChatTool| t.connector_id.as_deref() == Some("bash") && t.tool_name == "run";
        let Some(run) = self.offered.iter().find(shell) else {
            return Some(tools::Outcome::err(
                "In a code task, code runs in the task's folder through the Shell tool `run`, \
                 which is turned off in this chat. Tell the user.",
            ));
        };
        let input = match tools::from_run_code(arguments) {
            Ok(input) => input,
            Err(e) => return Some(tools::Outcome::err(e.to_string())),
        };
        // Approved a moment ago under the agent's policy: not a second card.
        let mode = if asked {
            ApprovalMode::Auto
        } else {
            agents::mode_for(self.agent, &run.name, self.request.approval)
        };
        // Auto checks it against the request as it checks `run` (see `run_inner`).
        let mut checked = asked;
        if mode == ApprovalMode::Auto
            && !asked
            && tools::risk_here(Some(self.config_dir), run, &input).is_none()
        {
            if let Some(reason) = self.auto_check(&run.name, &input).await {
                if self.host.approve(run, &input, Some(&reason)).await == ApprovalDecision::Deny {
                    return Some(tools::Outcome::err("The user declined this tool call. Do not retry it; ask what they would like instead."));
                }
                checked = true;
            }
        }
        let scope = self.scope;
        let target = self.screen_target();
        let outcome = tools::execute(
            self.host.as_ref(),
            run,
            input,
            mode,
            checked,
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
