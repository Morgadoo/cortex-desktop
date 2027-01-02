//! Running one tool call: policy, approval, hooks, the call itself and what is recorded.

use super::stopped::Made;
use super::*;
use crate::chat::scheduled_runs::FILE_NOT_WRITTEN;
use crate::tools::connectors::bash;
use cortex_kernel::approval::{decide::Raised, NO_CLEAR_ANSWER};
use futures::future::BoxFuture;

mod background;
mod outside;
mod private;
use private::PRIVATE_NOTES;
pub(super) use private::READ_CONFIDENTIAL;
#[cfg(test)]
pub(super) use private::{PRIVATE_IMAGE, PRIVATE_OFFLINE};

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
    let run = crate::chat::audit::in_run(trace.unwrap_or_default().to_string(), run);
    let run = crate::chat::vault::scope(secrets.clone(), run);
    let mut outcome = run.await;
    // A command's error may mark a program's words for the page. Here it becomes a tool result,
    // for the model, the hooks and the activity log: the words stay, the mark goes.
    if outcome.is_error {
        outcome.text = crate::chat::error::unmarked(&outcome.text);
    }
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
            services_logged: name == builtins::WEB_SEARCH,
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

/// What the model can still do with the text of a file that it may not write with nobody there.
pub(super) const IN_A_DOCUMENT: &str =
    " Do not lose the work: a document in Cortex needs no approval. Save \
    what you would have written with the `canvas` tool, with `kind` \"document\", and say in your \
    answer that the file was not written and the title of the document that has the text.";
const IN_THE_ANSWER: &str = " Do not lose the work: put what you would have written in your \
    answer, and say there that the file was not written.";

/// What one tool call needs to run, shared by the calls of a step.
pub(super) struct Runner<'a> {
    /// Pin the picker grant across steps and approval, outside model-controlled arguments.
    pub(super) note_source: Option<&'a str>,
    pub(super) auto_notes: tools::code_auto::Notes,
    pub(super) worker_usage: std::sync::Mutex<context::UsageTotals>,
    /// What the turn has left, which the workers it starts share as they spend it.
    pub(super) shared: Arc<crate::chat::turn::shared_budget::SharedBudget>,
    pub(super) host: &'a Arc<dyn Host>,
    /// When the turn began: an app is tried only in the turn that made or changed it.
    pub(super) began: std::time::SystemTime,
    /// The trace this turn records into.
    pub(super) run: &'a str,
    pub(super) config_dir: &'a std::path::Path,
    pub(super) offered: &'a [ChatTool],
    pub(super) images: &'a media::ImageTurn,
    pub(super) model: &'a DynModel<Completion>,
    /// Its name: another than the request's once the backup took over.
    pub(super) model_ref: &'a str,
    pub(super) request: &'a TurnRequest,
    pub(super) id: &'a str,
    pub(super) agent: Option<&'a agents::Agent>,
    /// The context of the turn's model.
    pub(super) window: u64,
    /// The chat's folder, where hooks run.
    pub(super) workdir: Option<String>,
    /// What the turn's tools may use.
    pub(super) scope: &'a crate::tools::session_scope::SessionScope,
    /// Who the pages this turn reads are recorded for; `None` in a temporary chat.
    pub(super) reads: Option<crate::chat::page_reads::Session>,
    /// The app makes these calls itself, so nobody is asked about them.
    pub(super) quiet: bool,
    /// This turn's restore point of the task's worktree was saved.
    pub(super) restore_point: bool,
    /// What the turn's model may read from artifacts and other chats (R5.10).
    pub(super) gate: &'a crate::chat::artifact_gate::Gate,
}

/// Whether a call works on the chat's files or its apps. What one of these leaves is what the next
/// one finds, so in one step they are made in the order the model gave them.
fn makes(call: &ToolCall) -> bool {
    [builtins::CANVAS, sandbox::RUN_CODE].contains(&call.function.name.as_str())
}

/// Whether a call only opens an app out of sight or reads a part of it: several in a row can go
/// at once, as none of them changes what another finds.
fn only_looks(call: &ToolCall) -> bool {
    let changes = ["content", "edits", "files", "page"];
    call.function.name.as_str() == builtins::CANVAS
        && !changes
            .iter()
            .any(|field| call.function.arguments.contains_key(*field))
}

/// Which calls of a step run one at a time after the others: those that wait on the user, and what
/// follows one of them on the same files.
pub(super) fn after_the_rest(calls: &[ToolCall], waits: &[bool]) -> Vec<bool> {
    let mut held = false;
    calls
        .iter()
        .zip(waits)
        .map(|(call, waits)| {
            held |= makes(call) && *waits;
            *waits || (held && makes(call))
        })
        .collect()
}

impl Runner<'_> {
    /// Makes `calls` in their order, those in a row that only look at once.
    async fn in_order(&self, calls: Vec<(usize, &ToolCall)>, made: &[Made]) {
        for row in calls.chunk_by(|(_, a), (_, b)| only_looks(a) && only_looks(b)) {
            let row = row.iter().map(|&(i, c)| made[i].by(self.run(c)));
            futures::future::join_all(row).await;
        }
    }

    /// Each call's result, or what is known of it when the reply was stopped before it had one.
    pub(super) async fn run_batch(
        &self,
        calls: &[ToolCall],
        sequential: &[bool],
        cancel: &mut watch::Receiver<bool>,
    ) -> Vec<tools::Outcome> {
        let made: Vec<Made> = calls.iter().map(|_| Made::default()).collect();
        let (making, others): (Vec<_>, Vec<_>) = calls
            .iter()
            .enumerate()
            .filter(|(i, _)| !sequential[*i])
            .partition(|(_, call)| makes(call));
        if !*cancel.borrow() {
            let others = others.into_iter().map(|(i, c)| made[i].by(self.run(c)));
            let others = futures::future::join_all(others);
            // The calls first: one that has ended keeps its result.
            tokio::select! {
                biased;
                _ = async { tokio::join!(self.in_order(making, &made), others) } => {}
                _ = cancelled(cancel) => {}
            }
        }
        for (i, call) in calls.iter().enumerate().filter(|(i, _)| sequential[*i]) {
            if *cancel.borrow() {
                break;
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
                    biased;
                    _ = made[i].by(self.run(call)) => continue,
                    _ = cancelled(cancel) => break,
                }
            };
            made[i].by(async { outcome }).await;
        }
        let known = made.into_iter().zip(calls).map(|(made, call)| {
            let input = Value::Object(call.function.arguments.clone());
            let (name, registry) = (call.function.name.as_str(), self.host.registry());
            made.told(|| stopped::reads(registry, name, &input))
        });
        known.collect()
    }

    /// Attach the batch's notes to the message that requested the tools.
    pub(super) fn record_auto_notes(&self, conversation: &mut Conversation) {
        for text in self
            .auto_notes
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .drain(..)
        {
            // What Privado keeps offline is said once in a chat.
            let said = |(_, said): &(usize, String)| *said == text;
            if PRIVATE_NOTES.contains(&text.as_str()) && conversation.notices.iter().any(said) {
                continue;
            }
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
        let open = !self.gate.read_confidential();
        let outcome = guarded_call(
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
        .await;
        if open && self.gate.read_confidential() {
            self.note(READ_CONFIDENTIAL);
        }
        outcome
    }

    /// `manage_agents`: a manager agent changes its organization, then the page's agent list
    /// refreshes.
    pub(super) async fn manage_agents(&self, arguments: &Value) -> tools::Outcome {
        let refuse = |text: &str| tools::Outcome::err(text);
        let Some(agent) = self.agent else {
            return refuse("Only agents can manage agents.");
        };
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
            return super::cut_call::unreadable(name, raw);
        }
        // Only what this turn offered runs: an agent's allowed tools, a worker's or eval's
        // `only_tools`, the composer's tools turned off, a temporary chat's missing memory tools.
        // A model that names anything else, from an injected page or a guess, is refused.
        if !self.offered.iter().any(|t| t.name == name) {
            return tools::Outcome::err(format!("There is no tool named {name} here."));
        }
        if let Some(handler) = handlers::find(name) {
            if let Some(why) = handlers::cannot_be_made(self, name) {
                return tools::Outcome::err(why);
            }
            // One gate for every tool: a connector's asks in [`tools::execute`], these here.
            if !handlers::decides_itself(name) {
                if let Err(told) = self.admitted(name, &arguments, false).await {
                    return told;
                }
            }
            let origin = arguments.get("call_id").cloned();
            let outcome = handler(self, call, arguments).await;
            self.count_outside(name, origin.as_ref(), &outcome);
            return outcome;
        }
        let arguments = self.placed(name, arguments);
        match self.offered.iter().find(|t| t.name == name) {
            Some(tool) => self.connector(tool, &arguments).await,
            None => tools::Outcome::err(format!("There is no tool named {name}.")),
        }
    }
}

impl Runner<'_> {
    /// Runs a connector's tool, once the gate lets it.
    pub(super) async fn connector(&self, tool: &ChatTool, input: &Value) -> tools::Outcome {
        let target = self.screen_target();
        let call = self.call(tool, input, &target);
        let opinions = self.opinions(&tool.name, input);
        let mut done =
            tools::execute(&call, self.scope, opinions, self.reads.as_ref(), false).await;
        if done.is_error && done.text == FILE_NOT_WRITTEN {
            let has = self.offered.iter().any(|t| t.name == builtins::CANVAS);
            let asks = |a: &agents::Agent| agents::asks_first(a, builtins::CANVAS);
            done.text += match has && !self.agent.is_some_and(asks) {
                true => IN_A_DOCUMENT,
                false => IN_THE_ANSWER,
            };
        }
        self.note_private(tool, input, &done);
        done
    }

    /// Whether the call may wait on the user: a question, or one that the rules ask about. Those
    /// run one at a time, after the rest have run at once, so the yes to one can answer the next.
    pub(super) async fn waits_on_user(&self, call: &ToolCall) -> bool {
        let name = call.function.name.as_str();
        if name == ASK_USER {
            return true;
        }
        let input = Value::Object(call.function.arguments.clone());
        let command = (name == sandbox::RUN_CODE)
            .then(|| self.code_as_command(&input))
            .flatten();
        let (tool, input) = match &command {
            Some(Ok((tool, input))) => (*tool, input),
            Some(Err(_)) => return false,
            None => match self.offered.iter().find(|t| t.name == name) {
                Some(tool) => (tool, &input),
                None => return false,
            },
        };
        let target = self.screen_target();
        // A background command says where it starts; other code is isolated where a sandbox runs.
        let isolated = name != terminal::START || self.background_in_sandbox(input);
        tools::may_ask(&self.call(tool, input, &target), self.scope, isolated).await
    }

    /// Lets one of the engine's own tools run, once the gate lets it. `isolated`: what it is
    /// about to start is isolated. `Err` is what the model is told instead.
    pub(super) async fn admitted(
        &self,
        name: &str,
        input: &Value,
        isolated: bool,
    ) -> Result<tools::Admitted, tools::Outcome> {
        let Some(tool) = self.offered.iter().find(|t| t.name == name) else {
            return Err(tools::Outcome::err(format!(
                "There is no tool named {name}."
            )));
        };
        let target = self.screen_target();
        let call = tools::Call {
            isolated,
            ..self.call(tool, input, &target)
        };
        let opinions = self.opinions(name, input);
        // A command left running meets the check for untrusted content as the Shell's do, and a
        // page the engine opens as the browser connector's.
        let gate = match name {
            terminal::START => Some(("bash", "run")),
            crate::chat::webpage::BROWSER_VIEW => Some(("browser", "navigate")),
            _ => None,
        };
        let context = crate::tools::registry::CallContext {
            conversation: Some(self.id),
            whole: true,
            ..Default::default()
        };
        let registry = self.host.registry();
        let untrusted = |scope: &crate::tools::session_scope::SessionScope| {
            let context = crate::tools::registry::CallContext {
                scope: Some(scope),
                ..context
            };
            let (connector, tool) = gate?;
            registry.untrusted_reason(connector, tool, None, input, &context)
        };
        let admitted = tools::admit(&call, self.scope, Some(opinions), &untrusted, None).await?;
        if let (Some(("browser", tool)), false) = (gate, admitted.asked) {
            registry.count_page(tool, input, &context);
        }
        Ok(admitted)
    }

    /// Records that the model read what a background command printed, which anyone can have
    /// written, as the output of `run` is recorded.
    pub(super) fn read_from_shell(&self) {
        let chat = cortex_tools::exposure::Scope::of(None, Some(self.id));
        let registry = self.host.registry();
        registry.record_exposure("bash", "run", chat, None);
    }

    /// [`Runner::admitted`] for a call whose card shows more than its arguments: `card` makes it,
    /// once the call is known to need one. Returns what the person saw.
    pub(super) async fn admitted_with(
        &self,
        name: &str,
        input: &Value,
        card: tools::Card<'_>,
    ) -> Result<Value, tools::Outcome> {
        let Some(tool) = self.offered.iter().find(|t| t.name == name) else {
            return Err(tools::Outcome::err(format!(
                "There is no tool named {name}."
            )));
        };
        let target = self.screen_target();
        let call = self.call(tool, input, &target);
        let admitted = tools::admit(&call, self.scope, None, &|_| None, Some(card)).await?;
        Ok(admitted.shown)
    }

    /// `tool` with `input` as this turn makes the call.
    fn call<'b>(
        &'b self,
        tool: &'b ChatTool,
        input: &'b Value,
        target: &'b crate::chat::computer::Target,
    ) -> tools::Call<'b> {
        tools::Call {
            host: self.host.as_ref(),
            dir: self.config_dir,
            chat: self.id,
            tool,
            input,
            mode: self.request.approval,
            target,
            restore_point: self.restore_point,
            unsaved: None,
            repository: false,
            isolated: false,
            quiet: self.quiet,
            confidential: self.gate.stays(self.config_dir),
            pin: None,
        }
    }

    /// Who may ask for a card about a call that the rules let run.
    fn opinions<'b>(&'b self, name: &'b str, input: &'b Value) -> tools::Opinions<'b> {
        let review: Option<BoxFuture<'b, _>> =
            if self.request.approval == ApprovalMode::Auto && self.has_reviewer() {
                Some(Box::pin(self.auto_check(name, input)))
            } else {
                None
            };
        tools::Opinions {
            notes: &self.auto_notes,
            decisor: crate::chat::turn::approval_risk::decisor(
                Some(self.config_dir),
                self.reads.is_some(),
            ),
            review,
        }
    }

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
            terminal::READ => match self.ended_or_waited(&arg("id"), arguments).await {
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

    /// The background command `id`, once it has ended or `wait` seconds have passed. Stopping the
    /// reply ends the wait, as it ends every call.
    async fn ended_or_waited(
        &self,
        id: &str,
        arguments: &Value,
    ) -> Result<terminal::CommandView, ChatError> {
        let view = self.terminals().for_model(id, self.id)?;
        let wait = arguments.get("wait").and_then(Value::as_u64).unwrap_or(0);
        if wait == 0 {
            return Ok(view);
        }
        let limit = std::time::Duration::from_secs(wait.min(terminal::MAX_WAIT_SECS));
        self.terminals().settled(&view.id, limit).await;
        self.terminals().for_model(id, self.id)
    }

    /// Whether the person chose a reviewer model that may see this turn's calls. A run in a
    /// container of its own has nothing of the person's to protect.
    fn has_reviewer(&self) -> bool {
        self.request.unwatched != Some(Unwatched::Container)
            && handlers::reviewer_reference(self.config_dir, &self.request.model)
                .is_some_and(|reference| self.gate.fallback_allowed(self.config_dir, &reference))
    }

    /// Whether that reviewer asks for a card about one change, and why the card says so.
    async fn auto_check(&self, tool: &str, arguments: &Value) -> Option<Raised> {
        let request = store::load_conversation(self.config_dir, self.id)
            .ok()
            .and_then(|conversation| {
                store::last_prompt(&conversation)
                    .and_then(|i| conversation.messages.get(i))
                    .map(crate::chat::context::message_text)
            })
            .unwrap_or_default();
        let prompt = tools::auto_check_prompt(&request, tool, arguments);
        let mut answer = handlers::independent_answer(self, &prompt).await;
        // A model that thinks can spend the whole reply on that.
        if answer.as_deref() == Some("") {
            answer = handlers::independent_answer(self, &prompt).await;
        }
        let asks = tools::auto_check_verdict(&answer.unwrap_or_default())?;
        // Its words stay out of the card: a model wrote them, perhaps about text someone else wrote.
        Some(match asks == NO_CLEAR_ANSWER {
            true => Raised::NoClearAnswer,
            false => Raised::Reviewer,
        })
    }

    /// Runs code once the gate lets it.
    pub(super) async fn run_code(&self, arguments: &Value) -> tools::Outcome {
        match self.code_as_command(arguments) {
            Some(Ok((run, input))) => return self.connector(run, &input).await,
            Some(Err(told)) => return told,
            None => {}
        }
        let isolated = sandbox::isolated(&self.bench(), self.config_dir);
        let admitted = match self.admitted(sandbox::RUN_CODE, arguments, isolated).await {
            Ok(admitted) => admitted,
            Err(told) => return told,
        };
        // An agent's code runs in its own environment (home, packages), kept across its chats;
        // whether it reaches the network is the session's to say.
        let network = admitted.scope.network == crate::tools::session_scope::Network::Open;
        if isolated {
            self.note_offline(false);
        }
        let env = self
            .agent
            .and_then(|a| sandbox::agent_env(self.config_dir, &a.id, network).ok());
        let attached = store::load_conversation(self.config_dir, self.id)
            .map(|chat| attached::listed(&chat.messages))
            .unwrap_or_default();
        let (attached, from_library) = attached::read(attached, self.config_dir, self.gate);
        if from_library {
            // As when the model reads the document itself.
            let registry = self.host.registry();
            registry.record_found(self.id, cortex_tools::exposure::FOUND_SHARED, None);
        }
        sandbox::run_in(
            &self.bench(),
            self.config_dir,
            self.id,
            arguments,
            env.as_ref(),
            isolated,
            &attached,
        )
        .await
    }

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

    /// In tasks and interactive Code Auto, `run_code` as the Shell command it becomes: scripts run
    /// in the same admitted folder, under the same decision as commands. Other chats keep their
    /// native workspace: `None`.
    fn code_as_command(
        &self,
        arguments: &Value,
    ) -> Option<Result<(&ChatTool, Value), tools::Outcome>> {
        let worktree = tools::in_task(self.scope);
        if !tools::code_runs_in_folder(self.request.approval, self.scope, self.config_dir) {
            return None;
        }
        let shell =
            |t: &&ChatTool| t.connector_id.as_deref() == Some("bash") && t.tool_name == "run";
        let Some(run) = self.offered.iter().find(shell) else {
            if !worktree {
                return None;
            }
            return Some(Err(tools::Outcome::err(
                "In a code task, code runs in the task's folder through the Shell tool `run`, \
                 which is turned off in this chat. Tell the user.",
            )));
        };
        let input = tools::from_run_code(arguments).map_err(|e| tools::Outcome::err(e.to_string()));
        Some(input.map(|input| (run, self.placed(&run.name, input))))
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
            tools::Outcome::err(stopped::NOT_ANSWERED)
        }
        answer = answer => match answer {
            Ok(text) => tools::Outcome { text, is_error: false },
            Err(_) => tools::Outcome::err("The user dismissed the question."),
        }
    }
}
