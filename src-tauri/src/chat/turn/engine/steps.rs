//! The state of a running turn and its steps for the kernel's loop: one model call, then the tools it called.

use super::limits::{note, note_warnings, stopped_unpaid};
use super::*;
use crate::chat::error::ChatError;
mod aside;
mod call;
use call::{
    count_broken, keep_reply, keep_streamed, record_end, reply_of, sent_out, tell_usage,
    window_after,
};
mod loops;
mod pages;
mod proof;
mod request;
mod written_call;
pub(super) use call::Attempt;
use loops::{guard_call, stopped_stuck};
pub(super) use request::{carried, remind, with_summary};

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
    /// Whether this turn's restore point was saved ([`super::restore_point`]); `None` until a
    /// step may change a file.
    pub(super) restore_point: Option<bool>,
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
    /// The whole turn; whether the person stopped it. No request elsewhere starts once something it
    /// was given, or refers to, is confidential.
    pub(super) async fn run_to_end(&mut self, max_steps: usize) -> Result<bool, ChatError> {
        let given = self.gate.given();
        given.also(super::routing::messages_stay(&self.config_dir, self.id));
        let open = given.open(&self.config_dir);
        let running = cortex_kernel::agent_loop::run(self, max_steps);
        let ended = crate::chat::egress::only_while(open, running).await;
        ended.map_err(ChatError::Invalid)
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

    /// Keeps the chat as the step leaves it.
    fn save(&self) -> Result<(), String> {
        store::save_conversation(&self.config_dir, &self.conversation)?;
        crate::chat::partials::clear(&self.config_dir, self.id);
        Ok(())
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
    async fn prepare_request(
        &mut self,
        step: usize,
        last: bool,
    ) -> Result<CompletionRequest, ChatError> {
        let ran = self.ran.take();
        let check_over = self.check_over().filter(|_| last);
        let notes = self.notes_now();
        self.go_on = false;
        self.filter |=
            privacy::applies(&self.config_dir, &self.model_ref, self.fallback.as_deref());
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
            scope,
            run,
            ..
        } = self;
        let (host, request, id) = (*host, *request, *id);
        let (defer, window, filter, reasoning) = (*defer, *window, *filter, *reasoning);
        let config_dir = config_dir.as_path();
        take_steering(host, id, conversation, config_dir)?;
        note_typed(host, conversation, config_dir);
        let sent = sent_tools(offered, defer, &conversation.loaded_tools);
        if !summaries.failed && leaves_room(window, system, sent) {
            match compact_if_needed(
                host.as_ref(),
                (model, model_ref, (*run, step)),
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
        let programs = attached::reach_programs(offered, request, scope, config_dir);
        let mut carried = carried(
            conversation,
            request,
            window,
            config_dir,
            gate,
            &notes,
            programs,
        );
        stopped::close(&mut carried, host.registry());
        // All that other chats gave this one, in the instructions, a result or a message, is in
        // this request for the first time.
        host.registry().record_passed_on(id, gate.take_from_chats());
        // What the app itself adds belongs only to the request, never to the user's transcript.
        if let Some((call, output)) = ran {
            cortex_kernel::finish::append_call(&mut carried, call, &output);
        }
        if gate.read_confidential() {
            conversation.confidential = true;
        }
        // What the gate left out of this request, said once before the reply.
        for left_out in gate.news() {
            note(host, id, conversation, left_out);
        }
        // After confidential content went to a model here, only a model here takes over.
        if fallback
            .as_deref()
            .is_some_and(|f| !gate.fallback_allowed(config_dir, f))
        {
            *fallback = None;
        }
        if filter {
            carried = privacy::redact_messages(&carried, redactions);
            if attached::any(&conversation.messages) {
                // A program can print what the message carries only through the filter.
                let programs = [sandbox::RUN_CODE, READ_TOOL_OUTPUT];
                privacy::redact_results(&mut carried, &programs, redactions);
            }
        }
        let Some((prompt, history)) = carried.split_last() else {
            return Err(ChatError::Invalid("empty conversation".into()));
        };
        let last_step = last;
        let mut step_system = with_summary(system, conversation);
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
        let mut prompt = prompt.clone();
        remind(&mut prompt, agent.as_ref());
        if filter {
            prompt = privacy::redact_messages(&[prompt], redactions).remove(0);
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
    /// `quiet`: the app makes them itself, so nobody is asked about them.
    pub(super) async fn run_batch(
        &mut self,
        calls: &[ToolCall],
        quiet: bool,
    ) -> Vec<tools::Outcome> {
        // What the request itself was given is not in the chat's history; what the tools read is.
        self.gate.newly_given(&mut Default::default());
        let agent = self.agent.as_ref();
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
            model_ref: &self.model_ref,
            request: self.request,
            id: self.id,
            agent,
            window: self.window,
            workdir: self.conversation.workdir.clone(),
            scope: &self.scope,
            quiet,
            restore_point: self.restore_point == Some(true),
            gate: &self.gate,
            // A temporary chat leaves no trace, in the page-read log either.
            reads: (!self.conversation.temporary).then(|| crate::chat::page_reads::Session {
                conversation: Some(self.id.to_string()),
                agent: agent.map(|a| a.id.clone()),
                run: Some(self.run.to_string()),
            }),
        };
        // Decided once: an approval given during the step ("Always allow") must not move a call
        // out of the sequential queue after it was kept out of the concurrent batch.
        let step = cortex_tools::progress::Progress::default();
        let cancel = &mut self.cancel;
        let made = async {
            cortex_tools::progress::begins();
            let mut waits = Vec::with_capacity(calls.len());
            for call in calls {
                waits.push(runner.waits_on_user(call).await);
            }
            let sequential = super::runner::after_the_rest(calls, &waits);
            runner.run_batch(calls, &sequential, cancel).await
        };
        let outcomes = step.of(Box::pin(made)).await;
        let took = step.took();
        let (ran, waited) = (took.ran.unwrap_or_default(), took.waited);
        let ms = |time: std::time::Duration| time.as_millis() as u64;
        crate::chat::traces::step_tools(&self.config_dir, self.run, ms(ran), ms(waited));
        runner.record_auto_notes(&mut self.conversation);
        self.budget.check_batch(&runner.shared);
        runner.account_workers(&mut self.conversation.usage, self.window);
        self.gate.newly_given(&mut self.conversation.tools_read);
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

/// An error, with what a failed call had said taken back, once Privado keeps the model out.
fn still_open(
    config_dir: &std::path::Path,
    conversation: &mut Conversation,
    model_ref: &str,
    notice: &mut RetryNotice<'_>,
) -> Result<(), String> {
    if crate::chat::connect::may_take_over(config_dir, model_ref) {
        return Ok(());
    }
    notice.end();
    let id = conversation.id.clone();
    keep_streamed(config_dir, &id, conversation, StreamRead::default())?;
    Err(crate::chat::connect::PRIVATE_CHAT.into())
}

/// Puts `call` through the personal-data filter when it was turned on after the call was made.
fn filter_from_now(
    config_dir: &std::path::Path,
    model_ref: &str,
    call: &mut CompletionRequest,
    redactions: &mut privacy::Redactions,
    filter: &mut bool,
) {
    if !*filter && privacy::applies(config_dir, model_ref, None) {
        *redactions = privacy::filter(config_dir, model_ref, call, true);
        *filter = true;
    }
}

impl TurnSteps<'_> {
    /// Adds what a call used to the chat's count and tells the window; the budget's warnings go to
    /// the step that follows, when one does.
    async fn count_usage(
        &mut self,
        usage: &rig_core::completion::Usage,
        estimate: f64,
        next_step: Option<usize>,
    ) {
        let (host, dir) = (self.host, self.config_dir.as_path());
        let conversation = &mut self.conversation;
        conversation.usage.add(usage);
        conversation.usage.estimated_cost += estimate;
        self.window = window_after(host, dir, &self.model_ref, conversation, self.window).await;
        if next_step.is_some() {
            note_warnings(
                &mut self.budget,
                host,
                self.id,
                conversation,
                dir,
                next_step,
            );
        }
        tell_usage(host, conversation, self.window);
    }

    /// Ends the step with an answer: checked, saved, and nothing partial left of it.
    async fn answered(
        &mut self,
        step: usize,
        last: bool,
        cut: bool,
        replied: bool,
    ) -> Result<Reply, String> {
        let answered = self.conversation.messages.len() - 1;
        self.conversation.times.push((answered, Utc::now()));
        let reply = self.answer(last, cut, replied);
        if matches!(reply, Reply::Answered) && !self.go_on && !self.halted() {
            self.judge_and_review(last, replied).await;
        }
        self.save()?;
        Ok(self.checked(reply, step, last).await)
    }
}

#[async_trait::async_trait]
impl Steps for TurnSteps<'_> {
    async fn call_model(&mut self, step: usize, last: bool) -> Result<Reply, String> {
        self.note_device();
        if self.spend_checked(last)? {
            return Ok(Reply::Answered);
        }
        // Privado may have been turned on since the last step.
        if !crate::chat::connect::may_take_over(&self.config_dir, &self.model_ref) {
            return Err(crate::chat::connect::PRIVATE_CHAT.into());
        }
        let mut call = self.prepare_request(step, last).await?;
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
            window: known_window,
            filter,
            run,
            gate,
            ..
        } = self;
        let (host, id, run, window) = (*host, *id, *run, *known_window);
        let config_dir = config_dir.as_path();
        // Transient failures (dropped connections, rate limits, overloaded servers) are retried
        // with backoff: `FailedCalls` says how often.
        let mut failed = FailedCalls::default();
        let strict = host.chat_state().part::<super::roles::Strict>();
        let mut notice = RetryNotice::new(host, id, model_ref);
        // When the attempt before ended: what comes after it is waiting, not the model.
        let mut ended = None;
        // When the model started and stopped thinking, for "Thought for 4s".
        let mut thought_ms: Option<u32>;
        let mut estimate: f64;
        let response = loop {
            // Or during the wait before another try; what the failed one had said is taken back.
            still_open(config_dir, conversation, model_ref, &mut notice)?;
            filter_from_now(config_dir, model_ref, &mut call, redactions, filter);
            sent_out(config_dir, id, run, model_ref, &call, gate);
            let ordered = strict.ordered(call.clone(), model_ref);
            let mut stream = model
                .stream(prompt_cache(ordered, model_ref))
                .map_err(ChatError::internal)?;
            let mut attempt = Attempt::begin(config_dir, (run, step), model_ref, ended);
            let read = read_stream(&mut stream, cancel, *filter, redactions, &mut notice).await;
            if let Some(at) = read.first {
                attempt.piece(at);
            }
            if read.cancelled {
                keep_streamed(config_dir, id, conversation, read)?;
                return Ok(Reply::Cancelled);
            }
            thought_ms = thought_millis(read.thinking);
            let mut finished = stream.finish().await;
            if let Some(why) = (finished.as_ref().err()).and_then(crate::chat::egress::refusal) {
                attempt.not_sent();
                notice.end();
                keep_streamed(config_dir, id, conversation, read)?;
                return Err(why);
            }
            record_end(host, model_ref, finished.as_ref().err());
            ended = Some(tokio::time::Instant::now());
            estimate = match &finished {
                // Traced with what it cost, below.
                Err(_) if read.begun => 0.0,
                _ => attempt.end(&mut finished),
            };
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
                count_broken(host, &mut attempt, conversation, window, sent)?;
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
                    warn!("model call failed: {}; switching to {backup}", cleaned(&e));
                    // The filter was settled for where the backup model was then.
                    let filtered = *filter || !privacy::applies(config_dir, &backup, None);
                    match host.connect_model(&backup).await {
                        Ok(next) if filtered => {
                            gate.switch_reader(config_dir, &backup);
                            scheduled::watch_gate(host, gate);
                            *model = next;
                            failed.unanswered = 0;
                            notice.moved_to(&backup);
                            note_fallback(host, id, conversation, (model_ref, &e), &backup);
                            model_ref.clone_from(&backup);
                        }
                        // Once more with the model there is, and then the long wait.
                        _ if retries.work_done => notice.withdraw(),
                        _ => {
                            keep_streamed(config_dir, id, conversation, read)?;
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
                        keep_streamed(config_dir, id, conversation, read)?;
                        return Err(gave_up(host, id, model_ref, &failed, &e));
                    };
                    notice.wait_long(&e, attempt, wait, budget, cancel).await
                }
            };
            if stopped {
                let waited = ended.map_or(0, |at| at.elapsed().as_millis() as u64);
                crate::chat::traces::waited(config_dir, run, waited);
                // What the failed call had said was taken back.
                keep_streamed(config_dir, id, conversation, StreamRead::default())?;
                return Ok(Reply::Cancelled);
            }
        };
        let (message, calls) = reply_of(&response, *filter, redactions);
        self.count_usage(&response.usage, estimate, (!last).then_some(step + 1))
            .await;
        super::widget_gate::prepare_calls(&mut self.conversation, &calls);
        let replied = keep_reply(&mut self.conversation, message, thought_ms);

        let cut = response.finish_reason() == Some(FinishReason::Length);
        if calls.is_empty() && replied && self.takes_back_call(last, cut, &call).await {
            return self.save().map(|()| Reply::Answered);
        }
        let calls = self.or_keep_page(calls, !last && replied, cut).await;
        if calls.is_empty() {
            return self.answered(step, last, cut, replied).await;
        }
        info!("chat step {step}: {} tool call(s)", calls.len());
        self.calls = calls;
        self.save().map(|()| Reply::CalledTools)
    }

    async fn run_calls(&mut self, _step: usize) -> Result<bool, String> {
        self.checkpoint_before_writes().await;
        let mut calls = std::mem::take(&mut self.calls);
        tools::keep_offered_in(&self.offered, &mut calls);
        self.used_tools = true;
        emit_starts(self.host.as_ref(), self.id, &calls);
        let outcomes = self.run_batch(&calls, false).await;
        let asked = crate::chat::script_tools::REQUEST_CAPABILITY;
        if calls.iter().any(|call| call.function.name == asked) {
            self.take_in_grants();
        }
        let approved = crate::chat::script_tools::PROMOTE_TOOL;
        if calls.iter().any(|call| call.function.name == approved) {
            self.take_in_tools();
        }
        let TurnSteps {
            host,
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
        let writes = |call: &ToolCall| super::restore_point::edits_files(call, offered);
        let mut changed = calls
            .iter()
            .any(writes)
            .then(|| self.evidence.tree_changed())
            .flatten();
        let mut results = Vec::with_capacity(calls.len());
        let mut confirmations = Vec::new();
        for (call, outcome) in calls.iter().zip(outcomes) {
            let (outcome, widget) = super::widget_gate::shown_widget(conversation, call, outcome);
            self.evidence.observe(call, &outcome.text);
            let name = call.function.name.as_str();
            self.pages.observe(call, &outcome);
            if name == builtins::CANVAS {
                canvas_stop = self.canvas_failures.observe(&outcome);
            }
            let elsewhere = !outcome.is_error
                && self.request.unwatched.is_none()
                && super::finish::makes_elsewhere(name, offered);
            if elsewhere || outcome.is_error && outcome.text.starts_with("The user declined") {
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
        self.evidence.asked_again = false;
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

/// Says, in the conversation and to the window, that the turn moved to the backup model, and why
/// the one before it `failed` (its name and its error).
fn note_fallback(
    host: &Arc<dyn Host>,
    id: &str,
    conversation: &mut store::Conversation,
    (failed, error): (&str, &str),
    backup: &str,
) {
    use cortex_kernel::provider_error::{brief_error, brief_here};
    let label = backup.rsplit('/').next().unwrap_or(backup);
    let here = host.config_dir().ok();
    let why = match here.and_then(|dir| super::runs_here(&dir, failed)) {
        Some(here) => brief_here(error, here),
        None => brief_error(error),
    };
    let text = format!("{why}. The reply is continuing with {label}.");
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
    // The refusal of a file names the canvas, which a lean request leaves to be looked for.
    let canvas = builtins::CANVAS.to_string();
    if outcome.is_error
        && outcome.text.ends_with(super::runner::IN_A_DOCUMENT)
        && !conversation.loaded_tools.contains(&canvas)
    {
        conversation.loaded_tools.push(canvas);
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
