//! One conversation turn: stream the model's reply, run the tools it calls, and repeat until it
//! answers, with every step saved and mirrored to the page as [`ChatEvent`]s.

use crate::chat::artifact_gate::{Gate, Handed};
use crate::chat::error::ChatError;
use chrono::Utc;
use futures::StreamExt;
use log::{debug, info, warn};
use rig_core::completion::message::{Message, ToolCall, ToolResultContent};
use rig_core::completion::options::Effort;
use rig_core::completion::{CompletionRequest, FinishReason};
use rig_core::operation::Completion;
use rig_core::streaming::{Item, PartKind, StreamEvent};
use rig_core::DynModel;
use serde::Deserialize;
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::watch;

use std::sync::Arc;

use cortex_kernel::agent_loop::{Reply, Steps};
use cortex_kernel::provider_error::cleaned;

use crate::chat::host::Host;
use crate::chat::store::{self, Conversation, Instructions, Project};
use crate::chat::tools::{self, ApprovalMode, ChatTool, ASK_USER};
use crate::chat::turn::state_cache::{TurnState, TurnStateCache};
use crate::chat::ChatState;
use crate::chat::{
    agents, builtins, canvas, context, deferred, knowledge, libraries, media, memory, privacy,
    providers, sandbox, skills, subagents, tasks, terminal,
};

/// Attempts per model call when the failure is transient.
const MAX_ATTEMPTS: u32 = 3;
/// The same in a run nobody watches (change `harness-uplift-1`): nobody is there to press
/// Continue, so it waits out a provider's bad minutes (2, 4, 8, 16, 32 seconds, then a minute each).
const UNWATCHED_ATTEMPTS: u32 = 12;

pub use crate::chat::connect::{ask_text, connect_model};
pub(in crate::chat) use crate::chat::events::emit;
pub use crate::chat::events::ChatEvent;

fn config_dir(app: &AppHandle) -> Result<std::path::PathBuf, ChatError> {
    crate::settings::get_config_dir(app).map_err(ChatError::Invalid)
}

/// Drops everything after the last message the user typed, so the reply is written again.
fn rewind_to_last_prompt(conversation: &mut Conversation) -> bool {
    match store::last_prompt(conversation) {
        Some(index) => {
            // The answer being replaced stays available as an earlier version.
            store::keep_branch(conversation, index, "answer");
            conversation.messages.truncate(index + 1);
            conversation.cleared_upto = conversation.cleared_upto.min(index + 1);
            conversation.times.retain(|(i, _)| *i <= index);
            conversation.ratings.retain(|(i, _)| *i <= index);
            conversation.cut_thoughts.retain(|(i, _)| *i <= index);
            conversation.drafts.retain(|(i, _)| *i <= index);
            conversation.own_words.retain(|(i, _)| *i <= index);
            true
        }
        None => false,
    }
}

/// Runs a turn to its end, recorded in the live-run registry. Always emits `Done` or `Error` last.
pub(in crate::chat) async fn run_turn(
    app: AppHandle,
    request: TurnRequest,
    cancel: watch::Receiver<bool>,
) -> (Finish, Option<String>) {
    crate::chat::live_runs::run_app_turn(app, request, cancel).await
}

/// Turns what the person chose (a profile, Automático, a model) into the model that answers, and
/// keeps the choice where the two differ.
async fn choose_model(host: &dyn Host, request: TurnRequest) -> Result<TurnRequest, ChatError> {
    let chosen = request.model.clone();
    let request = auto_route(host, request).await?;
    let request = profile_route(host, request).await?;
    let mut request = classification_route(host, request).await?;
    request.chosen_model = (request.model != chosen).then_some(chosen);
    Ok(request)
}

/// [`run_turn`] on any [`Host`]. What the turn sends on the side is logged as its chat's.
pub(crate) async fn run_turn_on(
    host: Arc<dyn Host>,
    request: TurnRequest,
    cancel: watch::Receiver<bool>,
) -> Finish {
    let id = request.conversation_id.clone();
    if request.temporary {
        if let Ok(dir) = host.config_dir() {
            crate::chat::audit::mark_temporary(&dir, &id);
        }
    }
    let turn = Box::pin(one_turn(host, request, cancel));
    crate::chat::audit::from("turn", &id, None, turn).await
}

async fn one_turn(
    host: Arc<dyn Host>,
    request: TurnRequest,
    cancel: watch::Receiver<bool>,
) -> Finish {
    let id = request.conversation_id.clone();
    host.emit(ChatEvent::Started {
        conversation_id: id.clone(),
    });
    let request = match choose_model(host.as_ref(), request).await {
        Ok(r) => r,
        Err(message) => {
            host.chat_state().finish(&id);
            host.emit(ChatEvent::Error {
                conversation_id: id,
                message: message.to_string(),
                failed: Vec::new(),
            });
            return Finish::Stopped;
        }
    };
    let request = route_to_agent(host.as_ref(), request).await;
    let resumed_at = request.resume.then(|| resume::length(host.as_ref(), &id));
    let result = assessed_turn(&host, &request, cancel).await;
    let finish = result.as_ref().copied().unwrap_or(Finish::Stopped);
    let outcome = result.map(|end| end == Finish::Cancelled);
    // Taken after every turn, and before another can start, so nothing is left for the next.
    let failed = host.chat_state().part::<FailedModels>().take(&id);
    // A provider's raw error (status, JSON) becomes what it means, also in the log.
    let outcome = outcome.map_err(|raw| {
        match raw.to_string().starts_with(NOT_SENT) {
            true => warn!("chat turn failed: a before_send hook refused the message"),
            false => warn!("chat turn failed: {}", cleaned(&raw)),
        }
        let ui_text = |text: &str| {
            host.config_dir().map_or_else(
                |_| text.to_owned(),
                |dir| crate::chat::ui_language::shown_text(&dir)(text),
            )
        };
        // The backup model, when the turn had moved to it.
        let model = failed.models.last().unwrap_or(&request.model);
        let here = host.config_dir().ok();
        let here = here.and_then(|dir| runs_here(&dir, model));
        let message = turn_error(&raw.to_string(), model, here, ui_text);
        with_breaks(message, failed.breaks, ui_text)
    });
    let failed = if failed.models.is_empty() {
        vec![request.model.clone()]
    } else {
        failed.models
    };
    match &outcome {
        Ok(false) => {}
        Ok(true) => keep_end(host.as_ref(), &id, store::Unanswered::Stopped),
        Err(message) => {
            let message = message.clone();
            let models = failed.clone();
            keep_end(
                host.as_ref(),
                &id,
                store::Unanswered::Failed { message, models },
            );
        }
    }
    host.chat_state().finish(&id);
    if matches!(outcome, Ok(false)) {
        resume::ended(host.as_ref(), &id, resumed_at);
        #[cfg(feature = "self-improvement")]
        {
            let (learner, learned) = (host.clone(), id.clone());
            tauri::async_runtime::spawn(async move {
                let work = learn_from_turn(learner.as_ref(), &learned);
                crate::chat::audit::from("reflection", &learned, None, work).await
            });
        }
        // The chat's card, for the project's other chats, and then the project's notebook after
        // a quiet period; neither holds up the next message.
        let (carder, carded) = (host.clone(), id.clone());
        tauri::async_runtime::spawn(async move {
            let card = cards::refresh_card(carder.as_ref(), &carded);
            if let Some(project) = crate::chat::audit::from("summary", &carded, None, card).await {
                notebook::schedule(carder, project, carded);
            }
        });
    }
    // The user's answer hooks see the finished answer, and can rewrite it before it is kept for
    // good (and before the turn_end hooks read it).
    if matches!(outcome, Ok(false)) {
        if let Ok(dir) = host.config_dir() {
            if crate::chat::hooks::any_for(&dir, "after_answer") {
                shape_answer(&dir, &id, host.webhook_turn()).await;
            }
        }
    }
    if let Ok(cancelled) = outcome {
        run_turn_end_hooks(host.as_ref(), &id, cancelled);
    }
    match outcome {
        Ok(cancelled) => host.emit(ChatEvent::Done {
            conversation_id: id,
            cancelled,
        }),
        Err(message) => {
            name_unanswered(host.as_ref(), &id);
            host.emit(ChatEvent::Error {
                conversation_id: id,
                message,
                failed,
            });
        }
    }
    finish
}

/// The user's turn_end hooks, without holding up the next message.
fn run_turn_end_hooks(host: &dyn Host, id: &str, cancelled: bool) {
    let Ok(dir) = host.config_dir() else { return };
    if !crate::chat::hooks::load(&dir)
        .iter()
        .any(|h| h.enabled && h.event == "turn_end")
    {
        return;
    }
    let id = id.to_string();
    tauri::async_runtime::spawn(async move {
        let Ok(c) = store::load_conversation(&dir, &id) else {
            return;
        };
        if c.confidential {
            return;
        }
        let answer = store::turns(&c)
            .iter()
            .rev()
            .find(|t| t.role == "assistant")
            .map(|t| {
                t.parts
                    .iter()
                    .filter_map(|p| {
                        if let store::Part::Text { text } = p {
                            Some(text.as_str())
                        } else {
                            None
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
            })
            .unwrap_or_default();
        let folder = c.workdir.as_deref().map(std::path::Path::new);
        crate::chat::hooks::turn_end(&dir, &id, &answer, cancelled, folder).await;
    });
}

/// The workbench's state, in the app's state.
fn bench(host: &Arc<dyn Host>) -> Arc<crate::chat::workbench::Bench> {
    host.chat_state().part::<crate::chat::workbench::Bench>()
}

/// Runs a turn from inside another one (an agent messaging an agent), on a task of its own.
fn queue_turn(
    host: &Arc<dyn Host>,
    request: TurnRequest,
    cancel: watch::Receiver<bool>,
) -> tokio::sync::oneshot::Receiver<()> {
    let (done, wait) = tokio::sync::oneshot::channel();
    let host = host.clone();
    // Its work and its cards are part of the call that waits for it, which another task cannot see.
    let call = cortex_tools::progress::Progress::current().unwrap_or_default();
    let run = crate::chat::audit::run().unwrap_or_default();
    tauri::async_runtime::spawn(async move {
        let turn = crate::chat::audit::in_run(run, run_turn_on(host, request, cancel));
        call.of(turn).await;
        let _ = done.send(());
    });
    wait
}

/// Waits for the turn to be cancelled; never resolves otherwise.
async fn cancelled(cancel: &mut watch::Receiver<bool>) {
    loop {
        if *cancel.borrow() {
            return;
        }
        if cancel.changed().await.is_err() {
            std::future::pending::<()>().await;
        }
    }
}

/// Runs the `after_answer` hooks over the last answer; a changed answer replaces it.
async fn shape_answer(
    config_dir: &std::path::Path,
    id: &str,
    webhook: Option<&Arc<scheduled::WebhookTurn>>,
) {
    use rig_core::completion::message::AssistantContent;
    let Ok(c) = store::load_conversation(config_dir, id) else {
        return;
    };
    if c.confidential {
        return;
    }
    let Some(Message::Assistant(last)) = c.messages.last() else {
        return;
    };
    if last
        .content
        .iter()
        .any(|p| matches!(p, AssistantContent::ToolCall(_)))
    {
        return;
    }
    let text = last
        .content
        .iter()
        .filter_map(|p| {
            if let AssistantContent::Text(t) = p {
                Some(t.text.as_str())
            } else {
                None
            }
        })
        .collect::<Vec<_>>()
        .join("");
    if text.trim().is_empty() {
        return;
    }
    // The person may have asked again while the hooks ran: only this answer changes.
    let shape = |text: String| {
        store::update_conversation(config_dir, id, |latest| {
            let at = c.messages.len() - 1;
            let same = latest.messages.get(at) == c.messages.last();
            if same {
                latest.messages[at] = Message::assistant(text);
            }
            same
        })
    };
    let model = c.model.clone().unwrap_or_default();
    let workdir = c.workdir.clone();
    let workdir = workdir.as_deref().map(std::path::Path::new);
    match crate::chat::hooks::shape_text(config_dir, id, "after_answer", &model, &text, workdir)
        .await
    {
        Ok(changed) if changed != text => {
            let webhook = webhook.filter(|turn| turn.is_end(&c));
            match shape(changed) {
                Ok(saved) => {
                    if let (Some(turn), Some(saved)) = (webhook, saved) {
                        turn.capture_end(&saved);
                    }
                }
                Err(e) => log::warn!("could not save the filtered answer: {e}"),
            }
        }
        Ok(_) => {}
        Err(reason) => {
            if let Err(e) = shape(format!("_The answer was withheld. {reason}_")) {
                log::warn!("could not save the filtered answer: {e}");
            }
        }
    }
}

/// The backup model, tried once if the main model fails before streaming.
fn turn_fallback(
    config_dir: &std::path::Path,
    request: &TurnRequest,
    agent: Option<&agents::Agent>,
) -> Option<String> {
    agent
        .and_then(|a| a.fallback_model.clone())
        .or_else(|| providers::load(config_dir).backup_model)
        .filter(|_| request.project_agent.is_none())
        .filter(|f| f != &request.model && crate::chat::connect::may_take_over(config_dir, f))
}

/// A run nobody watches checks its own work before it ends, unless the task turned that off.
fn finish_guard(request: &TurnRequest) -> cortex_kernel::finish::FinishGuard {
    match request.unwatched {
        Some(_) if !request.is_without(WITHOUT_DONE_CHECK) => {
            cortex_kernel::finish::FinishGuard::verifying()
        }
        _ => Default::default(),
    }
}

/// The client of the request's model, and whether the personal-data filter applies to the turn.
async fn connect_filtered(
    host: &Arc<dyn Host>,
    config_dir: &std::path::Path,
    request: &TurnRequest,
    fallback: Option<&str>,
) -> Result<(DynModel<Completion>, bool), ChatError> {
    let filter = || privacy::applies(config_dir, &request.model, fallback);
    // Asked on both sides of making the client, which may read other settings than either.
    let before = filter();
    let model = host.connect_model(&request.model).await?;
    Ok((model, before || filter()))
}

/// The gate of a turn, which also holds what the text it starts from was made from.
fn turn_gate(
    host: &Arc<dyn Host>,
    config_dir: &std::path::Path,
    request: &TurnRequest,
    conversation: &Conversation,
) -> Result<Arc<Gate>, ChatError> {
    let handed = host.chat_state().part::<Handed>();
    let given = handed.of(&request.conversation_id);
    let gate = Gate::for_turn(config_dir, &request.model, conversation)?;
    Ok(Arc::new(gate.adding_to(given)))
}

async fn traced_turn(
    host: &Arc<dyn Host>,
    request: &TurnRequest,
    cancel: watch::Receiver<bool>,
    run: &str,
) -> Result<Finish, ChatError> {
    let config_dir = host.config_dir()?;
    let id = request.conversation_id.as_str();
    let (mut conversation, named, agent) = prepare_conversation(host, request, &config_dir).await?;
    host.emit(ChatEvent::Submitted {
        conversation_id: id.to_owned(),
        from: conversation.messages.len(),
    });
    record_submission(host.as_ref(), request, &config_dir, &conversation, run);
    let gate = turn_gate(host, &config_dir, request, &conversation)?;
    request.note_sources(host.registry());
    scheduled::watch_gate(host, &gate);
    scheduled::capture_start(host, &conversation, agent.as_ref());
    routing::refuse_or_record(host.as_ref(), &config_dir, request, run, &conversation).await?;
    let evidence = verification::Evidence::start(&config_dir, &conversation);

    // Some "models" are not models: an ACP agent, or a coding agent program (Claude Code, Codex, Gemini CLI) answers in their place, with its own tools.
    if let Some(external) = crate::chat::external_turn::External::find(&config_dir, &request.model)
    {
        verification::start_trace(&config_dir, run, request, agent.as_ref());
        // Keep the process and consent state off every native turn's stack, including
        // nested turns that evaluate a new tool before promoting it.
        let given = gate.given();
        given.also(routing::messages_stay(&config_dir, id));
        let answering = Box::pin(crate::chat::external_turn::run(
            host,
            &config_dir,
            conversation.clone(),
            (request, run),
            external,
            cancel,
        ));
        let cancelled = crate::chat::egress::only_while(given.open(&config_dir), answering).await?;
        name_unless(named, host, request, conversation);
        if cancelled {
            return Ok(Finish::Cancelled);
        }
        let saved = store::load_conversation(&config_dir, id)?;
        scheduled::capture_end(host, &saved);
        return Ok(evidence.answer_only().finish(&saved));
    }

    let fallback = turn_fallback(&config_dir, request, agent.as_ref());
    let (model, filter) = connect_filtered(host, &config_dir, request, fallback.as_deref()).await?;
    if let Some(agent) = &agent {
        agents::check_budget(&config_dir, agent)?;
        record_agent_start(host.as_ref(), &config_dir, &conversation, run, agent);
    }
    verification::start_trace(&config_dir, run, request, agent.as_ref());
    // Measure synchronous preparation separately from model latency (docs/performance.md).
    let started = std::time::Instant::now();
    let cache = host.chat_state().part::<TurnStateCache>();
    let state = cache.for_turn(&config_dir, &request.model).await;
    let ((scope, offered, defer, system, window, source), reads) =
        cortex_store::io_stats::count(|| {
            routing::settle_question(host.as_ref(), &config_dir, &conversation, &gate);
            let scope = saving::scope(host, &state, request, &conversation, &agent, &cancel);
            let (mut offered, defer, note_source) = tools_for_turn(
                host.registry(),
                host,
                &state,
                request,
                &conversation,
                agent.as_ref(),
                &scope,
            );
            let (system, window) = system_prompt(
                &state,
                Some(run),
                request,
                &mut conversation,
                &agent,
                &mut offered,
                defer,
                &gate,
            );
            (scope, offered, defer, system, window, note_source)
        });
    debug!(
        "turn prepared in {:.2} ms ({reads} reads, {} prompt chars, {} tools)",
        started.elapsed().as_secs_f64() * 1000.0,
        system.chars().count(),
        offered.len()
    );
    let (max_steps, budget) =
        turn_budget(host, request, &conversation, agent.as_ref(), &config_dir);
    let usage_at_start = conversation.usage.clone();
    let base = review::base(request, &conversation, &scope);
    let mut steps = TurnSteps {
        images: Default::default(),
        note_source: source,
        evidence,
        limit: None,
        host,
        request,
        cancel,
        conversation,
        gpu: crate::chat::local_models::turn_hold(model.id()),
        model,
        model_ref: request.model.clone(),
        fallback,
        redactions: privacy::Redactions::default(),
        // Checked before every step: tool results can fill the window within one turn. A
        // failed summary is not retried in the same turn, so it costs one call at most.
        summaries: Default::default(),
        system,
        offered,
        defer,
        agent,
        id,
        window,
        filter,
        reasoning: providers::supports_reasoning(&request.model),
        config_dir,
        run,
        calls: Vec::new(),
        scope,
        restore_point: None,
        gate,
        stuck: Default::default(),
        canvas_failures: Default::default(),
        budget,
        finish: finish_guard(request),
        used_tools: false,
        go_on: false,
        tests: Default::default(),
        pages: Default::default(),
        clock: Default::default(),
        base,
        note: request.continuation(),
        ran: None,
    };
    if steps.run_to_end(max_steps).await? {
        return Ok(Finish::Cancelled);
    }
    let (conversation, finish) = verification::finish(steps, max_steps, &usage_at_start)?;
    scheduled::capture_end(host, &conversation);
    name_unless(named, host, request, conversation);
    Ok(finish)
}

/// The conversation with the user's message in it, saved before the answer starts: what the
/// user's message hooks made of the message, the partial answer a restart left,
/// and, for a new chat, its first message standing in as the title. Also whether it already had a
/// title of its own and the agent whose settings apply to this turn.
async fn prepare_conversation(
    host: &Arc<dyn Host>,
    request: &TurnRequest,
    config_dir: &std::path::Path,
) -> Result<(Conversation, bool, Option<agents::Agent>), ChatError> {
    let config_dir = config_dir.to_path_buf();
    let id = request.conversation_id.as_str();
    let mut conversation = open_conversation(&config_dir, request)?;
    // Before anything is read or run there, the person's own hooks included.
    if let Some(dir) = conversation.workdir.as_deref() {
        let cache = host.chat_state().part::<TurnStateCache>();
        let folders = cache.at(&config_dir).code_folders(|| host.code_folders());
        crate::chat::code::usable(&folders, dir)?;
    }
    limits::validate_resume(&config_dir, request, &conversation)?;
    conversation.model = Some(request.model.clone());
    conversation.chosen_model = request.chosen_model.clone();
    // The user's message hooks see the message first: they can rewrite it or refuse it.
    let mut text = request.text.trim().to_string();
    if !text.is_empty()
        && !conversation.confidential
        && crate::chat::hooks::any_for(&config_dir, "before_send")
    {
        let cache = host.chat_state().part::<TurnStateCache>();
        let state = cache.at(&config_dir);
        if !routing::needs(&state, Some(&conversation), id, None, &text).stay_here() {
            let workdir = conversation.workdir.clone();
            text = crate::chat::hooks::shape_text(
                &config_dir,
                id,
                "before_send",
                &request.model,
                &text,
                workdir.as_deref().map(std::path::Path::new),
            )
            .await
            .map_err(|reason| ChatError::Invalid(format!("{NOT_SENT}{reason}")))?;
        }
    }

    // An answer the app closed in the middle of: what it had said stays in the chat, unless the
    // request writes that answer, or the message before it, again.
    if let Some(partial) = crate::chat::partials::take(&config_dir, id) {
        if request.resume || (request.has_prompt() && request.edit_index.is_none()) {
            conversation.messages.push(Message::assistant(partial));
            conversation
                .times
                .push((conversation.messages.len() - 1, Utc::now()));
        }
    }
    let agent = turn_agent(&config_dir, &mut conversation, request);
    record_run_start(&mut conversation, request, agent.as_ref());
    let own = earlier::is_own(&conversation, request, &text);
    apply_request(&mut conversation, request, &text)?;
    if own {
        earlier::mark_own(&config_dir, &mut conversation);
    }
    // A new chat is told apart in the sidebar while its first answer runs: its first message
    // stands in as the title until the model's title replaces it when the answer ends.
    let named = !titles::prepare_title(&mut conversation);
    conversation.updated_at = Utc::now();
    record_signal(&config_dir, request);
    for note in &request.route_notes {
        conversation
            .notices
            .push((conversation.messages.len(), note.clone()));
        host.emit(ChatEvent::Notice {
            conversation_id: id.into(),
            text: note.clone(),
        });
    }
    store::save_conversation(&config_dir, &conversation)?;
    Ok((conversation, named, agent))
}

/// The conversation the request continues, or, when there is none, a new one set up as the request
/// describes. One that cannot be read is neither continued nor written over.
fn open_conversation(
    config_dir: &std::path::Path,
    request: &TurnRequest,
) -> Result<Conversation, ChatError> {
    let id = request.conversation_id.as_str();
    Ok(match store::find_conversation(config_dir, id)? {
        Some(c) => {
            if c.temporary {
                crate::chat::audit::mark_temporary(config_dir, id);
            }
            c
        }
        None => {
            let mut c = Conversation::new(id.to_string(), request.project_id.clone(), None);
            crate::chat::code::set_workdir(config_dir, &mut c, request.workdir.as_deref());
            c.folders = request.folders.clone();
            c.agent_id = request.agent_id.clone();
            c.temporary = request.temporary;
            c
        }
    })
}

/// What the user did says something about the last answer, rated or not: an edit, a resume or
/// a regeneration is recorded as a signal for learning.
fn record_signal(config_dir: &std::path::Path, request: &TurnRequest) {
    let signal = if request.edit_index.is_some() {
        Some("edited")
    } else if request.resume {
        Some("resumed")
    } else if !request.has_prompt() {
        Some("regenerated")
    } else {
        None
    };
    if let Some(kind) = signal {
        crate::chat::traces::signal(
            config_dir,
            request.conversation_id.as_str(),
            request.edit_index,
            kind,
        );
    }
}

/// Attribution: what this run had in front of it: the skills listed, the tools offered, the
/// facts listed and the knowledge pages recalled in full. A tool called, a page read and a skill
/// opened are marked used as they happen, so a good or bad run can be traced to what it had and
/// used. Recorded in one write: the turn waits for it before it asks the model.
fn attribute_loaded(
    config_dir: &std::path::Path,
    run: Option<&str>,
    skills: &[String],
    offered: &[tools::ChatTool],
    facts: &[memory::Memory],
    recalled: &[&knowledge::Page],
) {
    let Some(run) = run else {
        return;
    };
    // Skills, facts and pages count as loaded; tools are only attributed to the run.
    let items: Vec<(&str, &str, bool)> = skills
        .iter()
        .map(|s| ("skill", s.as_str(), true))
        .chain(offered.iter().map(|t| ("tool", t.name.as_str(), false)))
        .chain(facts.iter().map(|m| ("memory", m.id.as_str(), true)))
        .chain(recalled.iter().map(|p| ("page", p.id.as_str(), true)))
        .collect();
    crate::chat::traces::in_front(config_dir, run, &items);
}

pub(crate) fn notify(app: &AppHandle, title: &str, body: &str) {
    use tauri_plugin_notification::NotificationExt;
    if let Err(e) = app.notification().builder().title(title).body(body).show() {
        warn!("could not show a notification: {e}");
    }
}

/// Before a hook's reason; the page looks for it too (`live-turn.ts`).
const NOT_SENT: &str = "Not sent. ";

mod attached;
mod attempt_check;
mod cards;
mod compaction;
mod cut_call;
pub(in crate::chat) mod earlier;
mod finish;
mod fold;
mod handlers;
#[cfg(test)]
mod handover_tests;
mod limits;
mod read_ahead;
pub(in crate::chat) use limits::{begin_send, resume_limits, stop_key};
mod canvas_guard;
mod checkpoint;
pub(in crate::chat) mod mentions;
pub(crate) mod notebook;
mod outage;
mod prompt;
#[cfg(feature = "self-improvement")]
mod reflection;
mod request;
mod restore_point;
mod results;
mod resume;
mod retry;
mod review;
mod roles;
mod routing;
mod runner;
pub(in crate::chat::turn) mod saving;
pub(in crate::chat) use saving::go_without;
mod scheduled;
mod set_to_work;
mod steps;
pub(in crate::chat) mod stopped;
mod time;
mod titles;
mod tool_output;
mod turn_parts;
mod verification;
mod widen;
mod widget_gate;
mod written;
pub(in crate::chat) use compaction::summarizes_past;
use compaction::*;
use finish::{keep_end, name_unanswered};
pub use outage::Waits;
pub use prompt::*;
pub(in crate::chat) use read_ahead::read_ahead;
#[cfg(feature = "self-improvement")]
use reflection::*;
pub use request::*;
use results::*;
use retry::{gave_up, units, FailedCalls, FailedModels, Next, RetryNotice};
use routing::*;
pub(crate) use routing::{answer_stays, speech_stays, text_stays, Place};
use runner::*;
pub(in crate::chat) use scheduled::*;
use steps::*;
pub(in crate::chat) use titles::*;
pub use tool_output::*;
use turn_parts::*;
pub(crate) use verification::{assessed_turn, turn, Finish};
pub(super) use verification::{classify, Edit};

#[cfg(all(test, feature = "media-extra", unix))]
mod animation_tests;
#[cfg(test)]
mod attempt_tests;
#[cfg(test)]
mod audit_tests;
#[cfg(test)]
mod background_tests;
#[cfg(test)]
mod between_tries_tests;
#[cfg(test)]
mod budget_tests;
#[cfg(test)]
mod cache_tests;
#[cfg(test)]
mod change_folder_tests;
#[cfg(test)]
pub(in crate::chat) mod classification_tests;
#[cfg(test)]
mod clock_tests;
#[cfg(test)]
mod cut_thought_tests;
#[cfg(test)]
mod decision_tests;
#[cfg(test)]
mod earlier_tests;
#[cfg(test)]
mod entry_tests;
#[cfg(test)]
mod filter_tests;
#[cfg(test)]
mod finish_tests;
#[cfg(test)]
mod folder_chat_tests;
#[cfg(test)]
mod language_tests;
#[cfg(test)]
mod lean_tools_tests;
#[cfg(test)]
mod local_model_tests;
#[cfg(test)]
mod log_tests;
#[cfg(test)]
mod look_tests;
#[cfg(test)]
mod machine_boundary_tests;
#[cfg(test)]
mod opinion_tests;
#[cfg(test)]
mod outage_tests;
#[cfg(test)]
mod passed_on_tests;
#[cfg(test)]
mod perf_tests;
#[cfg(test)]
mod pinned_tests;
#[cfg(test)]
mod places_tests;
#[cfg(test)]
mod policy_steps_tests;
#[cfg(test)]
mod policy_tests;
#[cfg(test)]
mod presence_tests;
#[cfg(test)]
mod privado_tests;
#[cfg(test)]
mod project_entry_tests;
#[cfg(test)]
mod proof_tests;
#[cfg(test)]
mod read_ahead_tests;
#[cfg(test)]
mod restore_point_tests;
#[cfg(test)]
mod saving_tests;
#[cfg(test)]
mod second_reading_tests;
#[cfg(test)]
mod sending_after_reading_tests;
#[cfg(test)]
mod sending_tests;
#[cfg(test)]
mod sheet_tests;
#[cfg(test)]
mod stopped_tests;
#[cfg(test)]
mod stuck_tests;
#[cfg(test)]
mod todo_tests;
#[cfg(test)]
mod turn_state_tests;
#[cfg(test)]
mod turn_tests;
#[cfg(test)]
mod unattended_tests;
#[cfg(test)]
mod website_tests;
#[cfg(test)]
mod written_call_tests;

#[cfg(test)]
mod tests;
