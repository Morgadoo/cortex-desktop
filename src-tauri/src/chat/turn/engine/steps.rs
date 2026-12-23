//! The state of a running turn and its steps for the kernel's loop: one model call, then the tools it called.

use super::limits::{note, note_warnings, stopped_unpaid};
use super::*;
use crate::chat::error::ChatError;
mod call;
use call::{
    count_broken, keep_reply, keep_streamed, price_and_trace, record_end, reply_of, sent_out,
    tell_usage,
};
mod loops;
mod pages;
use loops::{guard_call, stopped_stuck};

/// A turn's state across its steps, for the kernel's loop ([`cortex_kernel::agent_loop`]): each
/// step streams one model call, then runs the tools it called.
pub(super) struct TurnSteps<'a> {
    pub(super) evidence: super::verification::Evidence,
    pub(super) host: &'a Arc<dyn Host>,
    pub(super) request: &'a TurnRequest,
    pub(super) cancel: watch::Receiver<bool>,
    pub(super) conversation: Conversation,
    pub(super) model: DynModel<Completion>,
    pub(super) model_ref: String,
    pub(super) fallback: Option<String>,
    pub(super) redactions: privacy::Redactions,
    /// Where the turn stands with its summaries (see [`super::fold::Summaries`]).
    pub(super) summaries: super::fold::Summaries,
    pub(super) system: String,
    pub(super) offered: Vec<ChatTool>,
    pub(super) images: media::ImageTurn,
    pub(super) note_source: Option<String>,
    pub(super) defer: deferred::Deferral,
    pub(super) agent: Option<agents::Agent>,
    pub(super) config_dir: std::path::PathBuf,
    pub(super) id: &'a str,
    pub(super) window: u64,
    pub(super) filter: bool,
    pub(super) reasoning: bool,
    pub(super) run: &'a str,
    /// The tool calls of the step just made, for `run_calls`.
    pub(super) calls: Vec<ToolCall>,
    /// The folders, network and runtime this turn's tools may use.
    pub(super) scope: crate::tools::session_scope::SessionScope,
    /// Whether this turn already made (or tried) its restore point (see [`restore_point`]).
    pub(super) checkpointed: bool,
    /// A built-in model keeps its place on the graphics card until the turn ends (R5.5).
    pub(super) gpu: Option<crate::chat::local_models::gpu::Hold>,
    /// What this turn's model may read from artifacts (R5.10).
    pub(super) gate: Arc<crate::chat::artifact_gate::Gate>,
    /// Independent of cost and time policy.
    pub(super) stuck: cortex_kernel::stuck::StuckGuard,
    pub(super) canvas_failures: super::canvas_guard::Failures,
    /// Captured before the summary itself adds cost and time.
    pub(super) limit: Option<store::TurnLimit>,
    pub(super) budget: super::limits::TurnBudget,
    /// Reads the replies that call no tool (change `harness-uplift-1`, [`super::finish`]).
    pub(super) finish: cortex_kernel::finish::FinishGuard,
    /// Whether this turn has run a tool.
    pub(super) used_tools: bool,
    /// The reply just made was not the answer: the turn takes another step.
    pub(super) go_on: bool,
    /// What the next request tells the model about its last reply; not saved.
    pub(super) note: Option<String>,
    /// Work for the rest of the turn, told with the next request; not saved.
    pub(super) task: Option<String>,
    /// The work told so far, which every later request carries where it was told: a model that no
    /// longer reads it takes the first step that went well for the end of it.
    pub(super) tasks: Vec<context::PlacedNote>,
    /// A command the app ran after the last reply, and what it printed: for the next request only.
    pub(super) ran: Option<(ToolCall, String)>,
    /// The marks of the run's time the model was told of.
    pub(super) clock: cortex_kernel::clock::Clock,
    /// Starting HEAD, borrowed for review and consumed by the first accepted reply.
    pub(super) base: Option<String>,
    /// The file changes of this turn since its tests last ran ([`super::finish`]).
    pub(super) tests: cortex_kernel::verify::TestWatch,
    pub(super) pages: pages::Pages,
}

impl TurnSteps<'_> {
    async fn checkpoint_before_writes(&mut self) {
        if !self.checkpointed
            && self.conversation.code_task_id.is_some()
            && self.request.approval != ApprovalMode::Plan
            && self.calls.iter().any(|c| edits_files(c, &self.offered))
        {
            self.checkpointed = true;
            if let Err(text) = restore_point(&self.config_dir, &self.conversation).await {
                note(self.host, self.id, &mut self.conversation, text);
            }
        }
    }

    /// Before a model call: the notice at 80% of the cost cap, once, and, with the money gone,
    /// the end of the turn without the call (change `shared-turn-budget`). `true` when it ended.
    fn spend_checked(&mut self, last: bool) -> Result<bool, ChatError> {
        let cost_now = self.conversation.usage.charged();
        if let Some(text) = self.budget.warning(&self.config_dir, cost_now) {
            note(self.host, self.id, &mut self.conversation, text);
        }
        if !last {
            for text in self.budget.warnings(&self.config_dir, cost_now, None) {
                note(self.host, self.id, &mut self.conversation, text);
            }
        }
        if !(last && self.budget.out_of_money(cost_now)) {
            return Ok(false);
        }
        self.limit = stopped_unpaid(&self.budget, &self.config_dir, &mut self.conversation)?;
        Ok(true)
    }

    /// The built-in model moved to the processor for lack of card memory: said once.
    fn note_device(&mut self) {
        if let Some(text) = self.gpu.as_mut().and_then(|g| g.notice.take()) {
            note(self.host, self.id, &mut self.conversation, text.to_string());
        }
    }

    /// The request for this step: guidance sent meanwhile joins the conversation, older turns are
    /// compacted when the window is filling, and the system prompt and the newest message get
    /// what this step adds to them.
    async fn prepare_request(&mut self, last: bool) -> Result<CompletionRequest, ChatError> {
        let ran = self.ran.take();
        let check_over = self.check_over().filter(|_| last);
        if self.host.chat_state().has_steering(self.id) {
            self.new_guidance();
        }
        let (task, note_for_model) = (self.task.take(), self.note.take());
        let told = |text: String| {
            let place = self.conversation.messages.len();
            (place, cortex_kernel::finish::note(&text))
        };
        self.tasks.extend(task.map(told));
        let mut notes = self.tasks.clone();
        notes.extend(note_for_model.map(told));
        self.go_on = false;
        let TurnSteps {
            host,
            request,
            conversation,
            model,
            model_ref,
            fallback,
            redactions,
            summaries,
            system,
            offered,
            defer,
            agent,
            config_dir,
            id,
            window,
            filter,
            reasoning,
            gate,
            budget: self_budget,
            ..
        } = self;
        let (host, request, id) = (*host, *request, *id);
        let (defer, window, filter, reasoning) = (*defer, *window, *filter, *reasoning);
        let config_dir = config_dir.as_path();
        take_steering(host, id, conversation, config_dir)?;
        if !summaries.failed {
            match compact_if_needed(
                host.as_ref(),
                (model, model_ref),
                conversation,
                window,
                config_dir,
                request,
                summaries.fold_failures,
            )
            .await
            {
                Compaction::Failed => summaries.failed = true,
                Compaction::FoldFailed => summaries.fold_failures += 1,
                Compaction::Done | Compaction::NotNeeded => {}
            }
        }
        // Older tool results are cut only when the request outgrows its share of the window,
        // and then a batch at once, so the history the provider caches stays the same between.
        let summary = conversation.summary.as_ref();
        conversation.cleared_upto = cortex_kernel::clearing::clear_point(
            &conversation.messages,
            summary,
            conversation.cleared_upto,
            window,
        );
        // What the app itself adds belongs only to the request, never to the user's transcript.
        let plain = !request.is_without(WITHOUT_PLAIN_VIEW);
        let (messages, cleared) = (&conversation.messages, conversation.cleared_upto);
        let mut carried =
            context::request_messages_noted(messages, summary, cleared, plain, &notes);
        // Mentioned artifacts are filled in here, for this request only, through the gate.
        carried = super::mentions::expand(carried, config_dir, gate);
        if let Some((call, output)) = ran {
            cortex_kernel::finish::append_call(&mut carried, call, &output);
        }
        if gate.read_confidential() {
            conversation.confidential = true;
        }
        // What the gate left out of this request, said once before the reply.
        if let Some(left_out) = gate.news() {
            note(host, id, conversation, left_out);
        }
        // After confidential content went to a model here, only a model here takes over.
        if fallback
            .as_deref()
            .is_some_and(|f| !gate.fallback_allowed(f))
        {
            *fallback = None;
        }
        if filter {
            carried = privacy::redact_messages(&carried, redactions);
        }
        let Some((prompt, history)) = carried.split_last() else {
            return Err(ChatError::Invalid("empty conversation".into()));
        };
        let last_step = last;
        let mut step_system = match &conversation.summary {
            Some(summary) => format!(
                "{system}\n\nSummary of the earlier part of this conversation (those messages are no longer shown):\n{}",
                summary.text
            ),
            None => system.clone(),
        };
        if filter {
            step_system = redactions.redact(&step_system);
        }
        if let Some(over) = check_over {
            step_system.push_str(over);
        } else if last_step {
            self.limit = Some(
                self_budget
                    .which(conversation.usage.charged())
                    .unwrap_or(store::TurnLimit::Steps),
            );
            step_system.push_str(self_budget.last_note(conversation.usage.charged()));
        }
        // An agent's reminder rides on the newest message the user typed, every request; it is
        // not saved with the conversation.
        let mut prompt = prompt.clone();
        if let Some(reminder) = agent
            .as_ref()
            .map(|a| a.reminder.trim())
            .filter(|r| !r.is_empty())
        {
            if let Message::User { content } = &mut prompt {
                let typed = content.iter_mut().find_map(|c| match c {
                    rig_core::completion::message::UserContent::Text(t) => {
                        (!t.text.starts_with(cortex_kernel::finish::NOTE)).then_some(t)
                    }
                    _ => None,
                });
                if let Some(t) = typed {
                    t.text = format!("{}\n\n(Reminder: {reminder})", t.text);
                }
            }
        }
        let call = completion_request(
            prompt,
            history,
            step_system,
            last_step,
            offered,
            defer,
            conversation,
            config_dir,
            request,
            reasoning,
        );
        Ok(call)
    }

    /// Runs `calls` as the model's: under the agent's policy, the approval mode, the hooks and
    /// the sandbox, recorded in the activity log. What they noted and spent joins the turn.
    pub(super) async fn run_batch(&mut self, calls: &[ToolCall]) -> Vec<Option<tools::Outcome>> {
        let agent = self.agent.as_ref();
        // Decided once: an approval given during the step ("Always allow") must not move a call
        // out of the sequential queue after it was kept out of the concurrent batch.
        let sequential: Vec<bool> = calls
            .iter()
            .map(|call| waits_on_user(call, self.host, self.id, agent, &self.offered, self.request))
            .collect();
        let shared = self
            .budget
            .for_workers(&self.conversation.usage, self.window);
        let runner = Runner {
            images: &self.images,
            note_source: self.note_source.as_deref(),
            auto_notes: Default::default(),
            worker_usage: Default::default(),
            shared: Arc::new(shared),
            host: self.host,
            began: self.pages.began,
            run: self.run,
            config_dir: &self.config_dir,
            offered: &self.offered,
            model: &self.model,
            request: self.request,
            id: self.id,
            agent,
            workdir: self.conversation.workdir.clone(),
            scope: &self.scope,
            gate: &self.gate,
            // A temporary chat leaves no trace, in the page-read log either.
            reads: (!self.conversation.temporary).then(|| crate::chat::page_reads::Session {
                conversation: Some(self.id.to_string()),
                agent: agent.map(|a| a.id.clone()),
                run: Some(self.run.to_string()),
            }),
        };
        let outcomes = runner.run_batch(calls, &sequential, &mut self.cancel).await;
        runner.record_auto_notes(&mut self.conversation);
        self.budget.check_batch(&runner.shared);
        runner.account_workers(&mut self.conversation.usage, self.window);
        outcomes
    }
}

/// Tells the page each call of the step has started, before any of them runs.
pub(super) fn emit_starts(host: &dyn Host, id: &str, calls: &[ToolCall]) {
    for call in calls {
        host.emit(ChatEvent::ToolStart {
            conversation_id: id.into(),
            call_id: call.id.to_string(),
            name: call.function.name.to_string(),
            arguments: Value::Object(call.function.arguments.clone()),
        });
    }
}

#[async_trait::async_trait]
impl Steps for TurnSteps<'_> {
    async fn call_model(&mut self, step: usize, last: bool) -> Result<Reply, String> {
        self.note_device();
        if self.spend_checked(last)? {
            return Ok(Reply::Answered);
        }
        let call = self.prepare_request(last).await?;
        let retries = self.retries();
        let TurnSteps {
            host,
            cancel,
            conversation,
            model,
            model_ref,
            fallback,
            redactions,
            config_dir,
            id,
            window,
            filter,
            run,
            gate,
            ..
        } = self;
        let (host, id, run, window, filter) = (*host, *id, *run, *window, *filter);
        let config_dir = config_dir.as_path();
        // Transient failures (dropped connections, rate limits, overloaded servers) are retried
        // with backoff: `FailedCalls` says how often.
        let mut failed = FailedCalls::default();
        let strict = host.chat_state().part::<super::roles::Strict>();
        let mut notice = RetryNotice::new(host, id);
        let call_started = std::time::Instant::now();
        // When the model started and stopped thinking, for "Thought for 4s".
        let mut thought_ms: Option<u32>;
        let mut estimate: f64;
        let response = loop {
            sent_out(config_dir, id, run, model_ref, &call, gate);
            let ordered = strict.ordered(call.clone(), model_ref);
            let mut stream = model
                .stream(prompt_cache(ordered, model_ref))
                .map_err(ChatError::internal)?;
            let read = read_stream(&mut stream, cancel, filter, redactions, &mut notice).await;
            if read.cancelled {
                keep_streamed(config_dir, id, conversation, read.text)?;
                return Ok(Reply::Cancelled);
            }
            thought_ms = thought_millis(read.thinking);
            let mut finished = stream.finish().await;
            record_end(host, model_ref, finished.as_ref().err());
            let took = call_started.elapsed().as_millis() as u64;
            estimate = price_and_trace(config_dir, run, step, model_ref, took, &mut finished);
            let e = match finished {
                Ok(response) => break response,
                Err(e) => e,
            };
            if !read.begun && strict.learned(model_ref, &e) {
                // Sent again at once, in the order this model takes.
                continue;
            }
            let next = failed.next(&e, &read, &retries, fallback.is_some());
            if read.begun {
                notice.broke_off();
                let sent = (&call, read.arrived);
                count_broken(host, config_dir, model_ref, conversation, window, sent)?;
                let spent = conversation.usage.charged();
                if next != Next::End && self.budget.out_of_money(spent) {
                    // Starting again would be paid again.
                    notice.end();
                    self.limit = stopped_unpaid(&self.budget, config_dir, conversation)?;
                    return Ok(Reply::Answered);
                }
            }
            let stopped = match next {
                Next::Again { attempt, attempts } => {
                    notice.wait(&e, attempt, attempts, cancel).await
                }
                Next::Backup => {
                    // Fail over to the agent's backup model, once, and say so.
                    let backup = fallback.take().unwrap_or_default();
                    let e = gave_up(host, id, model_ref, &failed, &e);
                    warn!("model call failed ({e}); switching to {backup}");
                    match host.connect_model(&backup).await {
                        Ok(next) => {
                            gate.switch_reader(&backup);
                            scheduled::watch_gate(host, gate);
                            *model = next;
                            model_ref.clone_from(&backup);
                            failed.unanswered = 0;
                            notice.end();
                            note_fallback(host, id, conversation, &e, &backup);
                        }
                        // Once more with the model there is, and then the long wait.
                        Err(_) if retries.work_done => notice.withdraw(),
                        Err(_) => {
                            keep_streamed(config_dir, id, conversation, read.text)?;
                            return Err(e);
                        }
                    }
                    false
                }
                Next::Wait | Next::End => {
                    // Finished steps are worth a long wait for a service that went away.
                    let (budget, attempt) = (&mut self.budget, failed.unanswered);
                    let wait = (next == Next::Wait)
                        .then(|| notice.long_wait(&e, attempt, &retries, budget, config_dir))
                        .flatten();
                    let Some(wait) = wait else {
                        keep_streamed(config_dir, id, conversation, read.text)?;
                        return Err(gave_up(host, id, model_ref, &failed, &e));
                    };
                    notice.wait_long(&e, attempt, wait, budget, cancel).await
                }
            };
            if stopped {
                // What the failed call had said was taken back.
                keep_streamed(config_dir, id, conversation, String::new())?;
                return Ok(Reply::Cancelled);
            }
        };
        conversation.usage.add(&response.usage);
        conversation.usage.estimated_cost += estimate;
        if !last {
            let after = Some(step + 1);
            note_warnings(&mut self.budget, host, id, conversation, config_dir, after);
        }
        tell_usage(host, conversation, window);
        let (message, calls) = reply_of(&response, filter, redactions);
        super::widget_gate::prepare_calls(conversation, &calls);
        let replied = keep_reply(conversation, message, thought_ms);

        let cut = response.finish_reason() == Some(FinishReason::Length);
        let calls = self.or_keep_page(calls, !last && replied, cut).await;
        if calls.is_empty() {
            let answered = self.conversation.messages.len() - 1;
            self.conversation.times.push((answered, Utc::now()));
            let reply = self.answer(last, cut, replied);
            if matches!(reply, Reply::Answered) && !self.go_on && !self.halted() {
                self.judge_and_review(last, replied).await;
            }
            store::save_conversation(&self.config_dir, &self.conversation)?;
            crate::chat::partials::clear(&self.config_dir, self.id);
            return Ok(self.checked(reply, step, last).await);
        }
        store::save_conversation(&self.config_dir, &self.conversation)?;
        crate::chat::partials::clear(&self.config_dir, self.id);
        info!("chat step {step}: {} tool call(s)", calls.len());
        self.calls = calls;
        Ok(Reply::CalledTools)
    }

    async fn run_calls(&mut self, _step: usize) -> Result<bool, String> {
        self.checkpoint_before_writes().await;
        let mut calls = std::mem::take(&mut self.calls);
        tools::keep_offered_in(&self.offered, &mut calls);
        self.used_tools = true;
        emit_starts(self.host.as_ref(), self.id, &calls);
        let outcomes = self.run_batch(&calls).await;
        let TurnSteps {
            host,
            cancel,
            conversation,
            offered,
            config_dir,
            id,
            gate,
            stuck,
            tests,
            ..
        } = self;
        let (host, id) = (*host, *id);
        let config_dir = config_dir.as_path();
        let (mut stop, mut nudge) = (None, None);
        let mut canvas_stop = None;
        let writes = |call: &ToolCall| edits_files(call, offered);
        let mut changed = calls
            .iter()
            .any(writes)
            .then(|| self.evidence.tree_changed())
            .flatten();
        let mut results = Vec::with_capacity(calls.len());
        let mut confirmations = Vec::new();
        for (call, outcome) in calls.iter().zip(outcomes) {
            let (outcome, widget) = super::widget_gate::shown_widget(
                conversation,
                call,
                outcome.unwrap_or_else(cancelled_outcome),
                *cancel.borrow(),
            );
            self.evidence.observe(call, &outcome.text);
            let name = call.function.name.as_str();
            self.pages.observe(call, &outcome);
            if name == builtins::CANVAS {
                canvas_stop = self.canvas_failures.observe(&outcome);
            }
            if outcome.is_error && outcome.text.starts_with("The user declined") {
                self.base = None;
            }
            if stop.is_none() {
                let change = changed
                    .as_mut()
                    .filter(|_| writes(call))
                    .map(std::mem::take);
                stop = guard_call(
                    stuck,
                    config_dir,
                    conversation,
                    call,
                    &outcome,
                    change,
                    &mut nudge,
                );
            }
            let confirmed = widget.is_some();
            let end = super::widget_gate::tool_end(id, call, &outcome, widget);
            if confirmed {
                confirmations.push(end);
            } else {
                host.emit(end);
            }
            track_loaded_tools(conversation, call, &outcome);
            let command = call.function.arguments.get("command");
            let command = command.and_then(Value::as_str);
            super::finish::watch_call(tests, name, command, offered, outcome.is_error);
            let content = result_content(host, config_dir, id, conversation, call, outcome.text);
            let mut result = call.result(content);
            result.is_error = outcome.is_error;
            results.push(result);
        }
        if self.images.unavailable() {
            offered.retain(|tool| tool.name != media::GENERATE_IMAGE);
        }
        conversation.messages.push(Message::tool_results(results));
        if let Some(reason) = canvas_stop {
            self.limit = Some(reason.limit());
            reason.explain(config_dir, conversation);
        } else if let Some(signal) = stop {
            self.limit = Some(store::TurnLimit::Loop);
            stopped_stuck(config_dir, conversation, signal);
        }
        // A tool may have read confidential content for a model here: the chat keeps it from now.
        if gate.read_confidential() {
            conversation.confidential = true;
        }
        conversation.updated_at = Utc::now();
        store::save_conversation(config_dir, conversation)?;
        for end in confirmations {
            host.emit(end);
        }
        self.finish.worked();
        if let Some(nudge) = nudge {
            self.tell(nudge);
        }
        self.remind_of_tests();
        self.remind();
        self.end_check();

        Ok(*self.cancel.borrow())
    }

    fn has_new_guidance(&self) -> bool {
        self.go_on || self.host.chat_state().has_steering(self.id)
    }

    fn halted(&self) -> bool {
        matches!(
            self.limit,
            Some(store::TurnLimit::Loop | store::TurnLimit::Storage)
        )
    }

    fn over_budget(&self) -> bool {
        let spent = self.budget.spent(self.conversation.usage.charged());
        spent || self.check_over().is_some()
    }
}

/// Says, in the conversation and to the window, that the turn moved to the backup model.
fn note_fallback(
    host: &Arc<dyn Host>,
    id: &str,
    conversation: &mut store::Conversation,
    error: &str,
    backup: &str,
) {
    let label = backup.rsplit('/').next().unwrap_or(backup);
    let text = format!(
        "{}. The reply is continuing with {label}.",
        crate::chat::context::brief_error(error)
    );
    note(host, id, conversation, text);
}

/// The tool calls in an assistant message; `None` for any other message.
fn calls_in(message: &Message) -> Option<Vec<ToolCall>> {
    let Message::Assistant(a) = message else {
        return None;
    };
    Some(
        a.content
            .iter()
            .filter_map(|c| match c {
                rig_core::completion::message::AssistantContent::ToolCall(call) => {
                    Some(call.clone())
                }
                _ => None,
            })
            .collect(),
    )
}

/// Calls that wait on the user run one at a time, after the rest have run at once: questions,
/// tools the agent asks about first, and connector calls that need approval.
/// Whether a call may change the files of the chat's folder: a file tool that writes, a shell
/// command, or a background command started in the Terminal.
fn edits_files(call: &ToolCall, offered: &[ChatTool]) -> bool {
    let name = call.function.name.as_str();
    name == crate::chat::terminal::START
        || offered.iter().find(|t| t.name == name).is_some_and(|tool| {
            match tool.connector_id.as_deref() {
                Some("filesystem") => !tool.read_only,
                Some("bash") => true,
                _ => false,
            }
        })
}

/// The turn's number in the conversation: its user messages that are not only tool results.
fn turn_number(conversation: &Conversation) -> u32 {
    use rig_core::completion::message::UserContent;
    conversation
        .messages
        .iter()
        .filter(|m| {
            matches!(m, Message::User { content }
                if content.iter().any(|c| !matches!(c, UserContent::ToolResult(_))))
        })
        .count() as u32
}

/// A restore point of the code task's worktree before this turn's first edit (report 08 §5.2).
/// A missing point must not stop the agent, so the turn goes on, and a failure is what the chat
/// says about it: the person would otherwise count on going back.
async fn restore_point(
    config_dir: &std::path::Path,
    conversation: &Conversation,
) -> Result<(), String> {
    let (config, id, turn) = (
        config_dir.to_path_buf(),
        conversation.id.clone(),
        turn_number(conversation),
    );
    let made = tokio::task::spawn_blocking(move || {
        crate::chat::code::make_point(&config, &id, Some(turn.max(1)))
    })
    .await;
    let failed = match made {
        Ok(Ok(_)) => return Ok(()),
        Ok(Err(e)) => String::from(e),
        Err(e) => e.to_string(),
    };
    warn!("no restore point before this turn: {failed}");
    let ui_text = crate::chat::ui_language::shown_text(config_dir);
    Err(match cortex_machines::task_shell::missing_filter(&failed) {
        Some(name) => ui_text("This turn has no restore point, so its changes cannot be undone from here: Cortex does not run the project’s filter “{0}”. If you trust it, add it to your own Git settings with “git config --global”.").replace("{0}", name),
        None => ui_text("This turn has no restore point, so its changes cannot be undone from here. To be able to go back, commit what you have before you send another message."),
    })
}

fn waits_on_user(
    call: &ToolCall,
    host: &Arc<dyn Host>,
    id: &str,
    agent: Option<&agents::Agent>,
    offered: &[ChatTool],
    request: &TurnRequest,
) -> bool {
    let name = call.function.name.as_str();
    name == ASK_USER
        || (agent.is_some_and(|a| agents::asks_first(a, name))
            && !host
                .config_dir()
                .is_ok_and(|dir| crate::chat::grants::allowed(&dir, id, name)))
        || offered.iter().find(|t| t.name == name).is_some_and(|tool| {
            tool.connector_id.is_some()
                && tools::needs_approval(
                    tool,
                    &Value::Object(call.function.arguments.clone()),
                    agents::mode_for(agent, name, request.approval),
                )
        })
}

/// What `find_tools` found joins the conversation's loaded tools; what `unload_tools` names
/// leaves them.
fn track_loaded_tools(
    conversation: &mut store::Conversation,
    call: &ToolCall,
    outcome: &tools::Outcome,
) {
    if call.function.name.as_str() == deferred::FIND_TOOLS && !outcome.is_error {
        // What it found is loaded for the next step and the rest of the conversation.
        if let Ok(found) = serde_json::from_str::<Value>(&outcome.text) {
            for name in found["matches"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|m| m["name"].as_str())
            {
                if !conversation.loaded_tools.iter().any(|t| t == name) {
                    conversation.loaded_tools.push(name.to_string());
                }
            }
        }
    }
    if call.function.name.as_str() == handlers::UNLOAD_TOOLS && !outcome.is_error {
        // Unloaded tools leave the next request; find_tools brings them back.
        if let Ok(gone) = serde_json::from_str::<Value>(&outcome.text) {
            let gone: Vec<&str> = gone["unloaded"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            conversation
                .loaded_tools
                .retain(|t| !gone.contains(&t.as_str()));
        }
    }
}

/// Restores placeholders in streamed text. A placeholder can arrive split across chunks, so an
/// unclosed `[` is held back until its `]` arrives (or it is clearly not a placeholder).
pub(super) fn restore_streamed(
    redactions: &privacy::Redactions,
    held: &mut String,
    chunk: &str,
) -> String {
    held.push_str(chunk);
    let cut = match held.rfind('[') {
        Some(open) if !held[open..].contains(']') && held.len() - open < 24 => open,
        _ => held.len(),
    };
    let ready: String = held.drain(..cut).collect();
    redactions.restore(&ready)
}
