//! One conversation turn: stream the model's reply, run the tools it calls, and repeat until it
//! answers, with every step saved and mirrored to the page as [`ChatEvent`]s.

use crate::chat::{artifact_gate::Gate, error::ChatError};
use chrono::Utc;
use futures::StreamExt;
use log::{debug, info, warn};
use rig_core::completion::message::{Message, ToolCall, ToolResultContent};
use rig_core::completion::options::Effort;
use rig_core::completion::CompletionRequest;
use rig_core::operation::Completion;
use rig_core::streaming::{Item, PartKind, StreamEvent};
use rig_core::DynModel;
use serde::Deserialize;
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::watch;

use std::sync::Arc;

use cortex_kernel::agent_loop::{Reply, Steps};

use crate::chat::host::Host;
use crate::chat::store::{self, Conversation, Instructions, Project};
use crate::chat::tools::{self, ApprovalMode, ChatTool, ASK_USER};
use crate::chat::turn::state_cache::{TurnState, TurnStateCache};
use crate::chat::ChatState;
use crate::chat::{
    agents, builtins, canvas, context, deferred, knowledge, libraries, media, memory, privacy,
    providers, sandbox, skills, subagents, tasks, terminal,
};
use crate::tools::registry::ApprovalDecision;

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
) -> Finish {
    crate::chat::live_runs::run_app_turn(app, request, cancel).await
}

/// [`run_turn`] on any [`Host`].
pub(crate) async fn run_turn_on(
    host: Arc<dyn Host>,
    request: TurnRequest,
    cancel: watch::Receiver<bool>,
) -> Finish {
    let id = request.conversation_id.clone();
    host.emit(ChatEvent::Started {
        conversation_id: id.clone(),
    });
    let routed = async {
        let request = auto_route(host.as_ref(), request).await?;
        let request = profile_route(host.as_ref(), request).await?;
        classification_route(host.as_ref(), request).await
    };
    let request = match routed.await {
        Ok(r) => r,
        Err(message) => {
            host.chat_state().finish(&id);
            host.emit(ChatEvent::Error {
                conversation_id: id,
                message: message.to_string(),
            });
            return Finish::Stopped;
        }
    };
    let request = route_to_agent(host.as_ref(), request).await;
    let result = assessed_turn(&host, &request, cancel).await;
    let finish = result.as_ref().copied().unwrap_or(Finish::Stopped);
    let outcome = result.map(|end| end == Finish::Cancelled);
    host.chat_state().finish(&id);
    if matches!(outcome, Ok(false)) {
        let (learner, learned) = (host.clone(), id.clone());
        tauri::async_runtime::spawn(
            async move { learn_from_turn(learner.as_ref(), &learned).await },
        );
        // The chat's card, for the project's other chats, and then the project's notebook after
        // a quiet period; neither holds up the next message.
        let (carder, carded) = (host.clone(), id.clone());
        tauri::async_runtime::spawn(async move {
            if let Some(project) = cards::refresh_card(carder.as_ref(), &carded).await {
                notebook::schedule(carder, project, carded);
            }
        });
    }
    // The user's answer hooks see the finished answer, and can rewrite it before it is kept for
    // good (and before the turn_end hooks read it).
    if matches!(outcome, Ok(false)) {
        if let Ok(dir) = host.config_dir() {
            if crate::chat::hooks::any_for(&dir, "after_answer") {
                shape_answer(&dir, &id).await;
            }
        }
    }
    if let Ok(cancelled) = outcome {
        // The user's turn_end hooks, without holding up the next message.
        if let Ok(dir) = host.config_dir() {
            if crate::chat::hooks::load(&dir)
                .iter()
                .any(|h| h.enabled && h.event == "turn_end")
            {
                let id = id.clone();
                tauri::async_runtime::spawn(async move {
                    let Ok(c) = store::load_conversation(&dir, &id) else {
                        return;
                    };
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
                    crate::chat::hooks::turn_end(
                        &dir,
                        &id,
                        &answer,
                        cancelled,
                        c.workdir.as_deref().map(std::path::Path::new),
                    )
                    .await;
                });
            }
        }
    }
    match outcome {
        Ok(cancelled) => host.emit(ChatEvent::Done {
            conversation_id: id,
            cancelled,
        }),
        Err(message) => {
            warn!("chat turn failed: {message}");
            // A conversation whose first reply failed still gets a name in the sidebar.
            if let Ok(dir) = host.config_dir() {
                if let Ok(mut c) = store::load_conversation(&dir, &id) {
                    if c.title.is_empty() && !c.messages.is_empty() {
                        c.title = fallback_title(&c);
                        let title = c.title.clone();
                        if store::save_conversation(&dir, &c).is_ok() {
                            host.emit(ChatEvent::Title {
                                conversation_id: id.clone(),
                                title,
                            });
                        }
                    }
                }
            }
            // A provider's raw error (status, JSON) becomes what it means; the log keeps it all.
            let message = if message.to_string().contains("ProviderResponseError")
                || message.to_string().contains("status ")
            {
                crate::chat::context::short_error(&message.to_string())
            } else {
                message.to_string()
            };
            host.emit(ChatEvent::Error {
                conversation_id: id,
                message,
            });
        }
    }
    finish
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
    tauri::async_runtime::spawn(async move {
        run_turn_on(host, request, cancel).await;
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
async fn shape_answer(config_dir: &std::path::Path, id: &str) {
    use rig_core::completion::message::AssistantContent;
    let Ok(mut c) = store::load_conversation(config_dir, id) else {
        return;
    };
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
    let model = c.model.clone().unwrap_or_default();
    let workdir = c.workdir.clone();
    let workdir = workdir.as_deref().map(std::path::Path::new);
    match crate::chat::hooks::shape_text(config_dir, id, "after_answer", &model, &text, workdir)
        .await
    {
        Ok(changed) if changed != text => {
            if let Some(last) = c.messages.last_mut() {
                *last = Message::assistant(changed);
            }
            if let Err(e) = store::save_conversation(config_dir, &c) {
                log::warn!("could not save the filtered answer: {e}");
            }
        }
        Ok(_) => {}
        Err(reason) => {
            if let Some(last) = c.messages.last_mut() {
                *last = Message::assistant(format!("_The answer was withheld. {reason}_"));
            }
            if let Err(e) = store::save_conversation(config_dir, &c) {
                log::warn!("could not save the filtered answer: {e}");
            }
        }
    }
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
    record_submission(host.as_ref(), request, &config_dir, &conversation, run);
    let gate = Arc::new(Gate::for_turn(&request.model, &conversation)?);
    routing::refuse_or_record(host.as_ref(), &config_dir, request, run, &conversation).await?;
    let evidence = verification::Evidence::start(&config_dir, &conversation);

    // Some "models" are not models: an ACP agent, or a coding agent program (Claude Code, Codex, Gemini CLI) answers in their place, with its own tools.
    if let Some(agent) = crate::chat::external_turn::External::find(&config_dir, &request.model) {
        let cancelled = crate::chat::external_turn::run(
            host,
            &config_dir,
            conversation.clone(),
            &request.model,
            agent,
            cancel,
        )
        .await?;
        name_unless(named, host, request, conversation);
        return Ok(if cancelled {
            Finish::Cancelled
        } else {
            evidence
                .answer_only()
                .finish(&store::load_conversation(&config_dir, id)?)
        });
    }

    let model = host.connect_model(&request.model).await?;
    let registry = host.registry();
    if let Some(agent) = &agent {
        agents::check_budget(&config_dir, agent)?;
        record_agent_start(host.as_ref(), &config_dir, &conversation, run, agent);
    }
    crate::chat::traces::start_run(
        &config_dir,
        run,
        id,
        agent.as_ref().map(|a| a.id.as_str()),
        &request.model,
    );
    let model_ref = request.model.clone();
    // The backup model, tried once when the main one fails before anything streamed.
    let fallback = agent
        .as_ref()
        .and_then(|a| a.fallback_model.clone())
        .or_else(|| providers::load(&config_dir).backup_model)
        .filter(|f| f != &request.model && crate::chat::connect::may_take_over(&config_dir, f));
    // Preparing the turn is synchronous, so counting this thread's reads around it is exact. The
    // line is how a slow first token is told apart from a slow model (docs/performance.md).
    let started = std::time::Instant::now();
    let cache = host.chat_state().part::<TurnStateCache>();
    let state = cache.at(&config_dir);
    let ((scope, offered, defer, system, window), reads) = cortex_store::io_stats::count(|| {
        let scope = turn_scope(host, &state, &conversation, agent.as_ref());
        let (mut offered, defer) = tools_for_turn(
            registry,
            &bench(host),
            &state,
            request,
            &conversation,
            agent.as_ref(),
            &scope,
        );
        let (system, window) = system_prompt(
            &state,
            run,
            request,
            &mut conversation,
            &agent,
            &mut offered,
            defer,
            &gate,
        );
        (scope, offered, defer, system, window)
    });
    debug!(
        "turn prepared in {:.2} ms ({reads} reads, {} prompt chars, {} tools)",
        started.elapsed().as_secs_f64() * 1000.0,
        system.chars().count(),
        offered.len()
    );
    let reasoning = providers::supports_reasoning(&request.model);
    // Personal data in what the user typed is swapped for placeholders before a cloud request.
    let filter = privacy::load(&config_dir).enabled
        && providers::split_reference(&request.model)
            .is_some_and(|(vendor, _)| privacy::is_cloud(vendor));
    let (max_steps, budget) = limits::for_turn(
        &conversation,
        || limits::settings_for(&config_dir, request.approval),
        request.max_steps,
        agent
            .as_ref()
            .and_then(|a| agents::left_this_month(&config_dir, a)),
        host.shared_budget(),
    );
    let budget = budget.with_run_time(request.time_limit);

    let estimate_at_start = conversation.usage.estimated_cost;
    let base = review::base(request, &conversation);
    let mut steps = TurnSteps {
        evidence,
        limit: None,
        host,
        request,
        cancel,
        conversation,
        gpu: crate::chat::local_models::turn_hold(model.id()),
        model,
        model_ref,
        fallback,
        redactions: privacy::Redactions::default(),
        // Checked before every step: tool results can fill the window within one turn. A
        // failed summary is not retried in the same turn, so it costs one call at most.
        compaction_failed: false,
        system,
        offered,
        defer,
        agent,
        config_dir,
        id,
        window,
        filter,
        reasoning,
        run,
        calls: Vec::new(),
        scope,
        checkpointed: false,
        gate,
        stuck: Default::default(),
        continuation: None,
        budget,
        finish: match request.unwatched {
            Some(_) if !request.is_without(WITHOUT_DONE_CHECK) => {
                cortex_kernel::finish::FinishGuard::verifying()
            }
            _ => Default::default(),
        },
        used_tools: false,
        go_on: false,
        tests: Default::default(),
        clock: Default::default(),
        fold_offered: None,
        fold_failures: 0,
        base,
        note: None,
    };
    if cortex_kernel::agent_loop::run(&mut steps, max_steps)
        .await
        .map_err(ChatError::Invalid)?
    {
        return Ok(Finish::Cancelled);
    }
    let (conversation, finish) = verification::finish(steps, max_steps, estimate_at_start)?;
    name_unless(named, host, request, conversation);
    Ok(finish)
}

/// What this turn's tools may use: [`scope::scope_for`] with the chat's scheduled task, the
/// approved Code folders and where its code runs.
fn turn_scope(
    host: &Arc<dyn Host>,
    state: &TurnState,
    conversation: &Conversation,
    agent: Option<&agents::Agent>,
) -> crate::tools::session_scope::SessionScope {
    if let Some(parent) = host.parent_scope() {
        return parent.clone();
    }
    let task = conversation
        .task_id
        .as_deref()
        .and_then(|id| state.tasks().iter().find(|t| t.id == id).cloned());
    let hidden = host
        .config_dir()
        .map(|d| crate::chat::code::hidden_files(&d, conversation));
    crate::chat::scope::scope_for(
        conversation,
        agent,
        task.as_ref(),
        &state.code_folders(|| host.code_folders()),
        crate::chat::scope::runtime(state.workbench_enabled()),
        hidden.unwrap_or_default(),
    )
}

/// The conversation with the user's message in it, saved before the answer starts: what the
/// user's message hooks made of the message, the partial answer a restart left (kept when continuing),
/// and, for a new chat, its first message standing in as the title. Also whether it already had a
/// title of its own and the agent whose settings apply to this turn.
async fn prepare_conversation(
    host: &Arc<dyn Host>,
    request: &TurnRequest,
    config_dir: &std::path::Path,
) -> Result<(Conversation, bool, Option<agents::Agent>), ChatError> {
    let config_dir = config_dir.to_path_buf();
    let id = request.conversation_id.as_str();
    let mut conversation = open_conversation(&config_dir, request);
    conversation.model = Some(request.model.clone());
    // The user's message hooks see the message first: they can rewrite it or refuse it.
    let mut text = request.text.trim().to_string();
    if !text.is_empty() && crate::chat::hooks::any_for(&config_dir, "before_send") {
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
        .map_err(|reason| ChatError::Invalid(format!("Not sent. {reason}")))?;
    }

    // An answer the app closed in the middle of: continuing keeps what it had said; anything
    // else starts afresh.
    if let Some(partial) = crate::chat::partials::take(&config_dir, id) {
        if request.resume {
            conversation.messages.push(Message::assistant(partial));
            conversation
                .times
                .push((conversation.messages.len() - 1, Utc::now()));
        }
    }
    let agent = conversation
        .agent_id
        .as_deref()
        .and_then(|a| agents::find(&config_dir, a));
    record_run_start(&mut conversation, request, agent.as_ref());
    apply_request(&mut conversation, request, &text)?;
    // A new chat is told apart in the sidebar while its first answer runs: its first message
    // stands in as the title until the model's title replaces it when the answer ends.
    let named = !conversation.title.is_empty();
    if !named {
        conversation.title = titles::fallback_title(&conversation);
    }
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

/// The conversation the request continues, or a new one set up as the request describes.
fn open_conversation(config_dir: &std::path::Path, request: &TurnRequest) -> Conversation {
    let id = request.conversation_id.as_str();
    match store::load_conversation(config_dir, id) {
        Ok(c) => c,
        Err(_) => {
            let mut c = Conversation::new(id.to_string(), request.project_id.clone(), None);
            crate::chat::code::set_workdir(config_dir, &mut c, request.workdir.as_deref());
            c.folders = request.folders.clone();
            c.agent_id = request.agent_id.clone();
            c.temporary = request.temporary;
            c
        }
    }
}

/// What the user did says something about the last answer, rated or not: an edit, a resume or
/// a regeneration is recorded as a signal for learning.
fn record_signal(config_dir: &std::path::Path, request: &TurnRequest) {
    let signal = if request.edit_index.is_some() {
        Some("edited")
    } else if request.resume {
        Some("resumed")
    } else if request.text.trim().is_empty() {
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

/// The turn's system prompt: the persona, the user's instructions, project, memories, knowledge
/// pages, skills, canvases and tool guidance, cut to fit the model's window. Records what was
/// loaded for attribution, and which sections made it (`prompt_parts`, for the context view).
/// A built-in local model on candle (`local-models`) gets a short brief and no tools instead.
/// Returns the prompt and the window it was fitted to.
#[allow(clippy::too_many_arguments)] // the turn's parts the prompt is built from
#[cfg_attr(not(feature = "local-models"), allow(clippy::ptr_arg))] // only candle clears tools
fn system_prompt(
    state: &TurnState,
    run: &str,
    request: &TurnRequest,
    conversation: &mut Conversation,
    agent: &Option<agents::Agent>,
    offered: &mut Vec<ChatTool>,
    defer: deferred::Deferral,
    gate: &Gate,
) -> (String, u64) {
    let config_dir = state.dir();
    let id = request.conversation_id.as_str();
    let project = conversation
        .project_id
        .as_ref()
        .and_then(|pid| state.projects().iter().find(|p| &p.id == pid).cloned());
    let instructions = if request.instructions_off {
        store::Instructions::default()
    } else {
        (*state.instructions()).clone()
    };
    let all_memories = state.memories();
    let mut memories = (*all_memories).clone();
    memories
        .items
        .retain(|m| !request.facts_off.contains(&m.id));
    let all_pages = state.pages();
    let mut pages = (*all_pages).clone();
    pages.retain(|p| !request.pages_off.contains(&p.id));
    let mut skill_list = state.skills_readable_by(gate);
    if let Some(agent) = agent.as_ref().filter(|a| !a.skills.is_empty()) {
        skill_list.retain(|s| agent.skills.contains(&s.name));
    }
    skill_list.retain(|s| !request.skills_off.contains(&s.name));
    let listed_skills: Vec<String> = skill_list
        .iter()
        .filter(|s| s.enabled)
        .map(|s| s.name.clone())
        .collect();
    let canvases = canvas::readable(state.canvases_for(id), gate);
    let latest_prompt = store::last_prompt(conversation)
        .and_then(|i| conversation.messages.get(i))
        .map(crate::chat::context::message_text)
        .unwrap_or_default();
    // The facts and pages that fit this message, chosen once for the prompt and the record,
    // through the search indexes the cache keeps while nothing was turned off for this turn.
    let (project_id, agent_id) = (
        project.as_ref().map(|p| p.id.as_str()),
        agent.as_ref().map(|a| a.id.as_str()),
    );
    let shown = memory::shown_with(&memories, &latest_prompt, project_id, agent_id, || {
        state
            .memory_index(project_id, agent_id)
            .for_value(&all_memories)
            .filter(|_| request.facts_off.is_empty())
            .unwrap_or_else(|| Arc::new(memory::index(&memories, project_id, agent_id)))
    });
    let recalled = if !memories.enabled {
        Vec::new()
    } else {
        match state
            .page_index()
            .for_value(&all_pages)
            .filter(|_| request.pages_off.is_empty())
        {
            Some(index) => knowledge::recalled_in(&pages, &index, &latest_prompt),
            None => knowledge::recalled(&pages, &latest_prompt),
        }
    };
    attribute_loaded(config_dir, run, &listed_skills, offered, &shown, &recalled);
    let library_list = state.libraries();
    let mut prompt = preamble_prompt(
        &Context {
            instructions: Some(&instructions),
            project: project.as_ref(),
            workdir: conversation.workdir.as_deref(),
            memories: Some(&memories),
            memories_shown: Some(&shown),
            skills: &skill_list,
            canvases: &canvases,
            agent: agent.as_ref(),
            libraries: &library_list,
            project_context: project
                .as_ref()
                .map(|p| notebook::project_context(state, p, id, &request.model, gate)),
            query: &latest_prompt,
            unwatched: request.unwatched,
        },
        offered,
    );
    // A built-in model on candle (`local-models`) gets a short brief and no tools, to answer in
    // seconds; on llama-server it has a 32K window and tool calls, so it gets what others get.
    #[cfg(feature = "local-models")]
    if request.model.starts_with("local/") && !crate::chat::local_models::on_llama_server() {
        offered.clear();
        prompt.replace_all(
            "brief",
            crate::chat::local_models::brief(
                &instructions,
                project.as_ref().map(|p| p.instructions.as_str()),
                agent
                    .as_ref()
                    .map(|a| (a.name.as_str(), a.instructions.as_str())),
            ),
        );
    }
    add_turn_sections(
        &mut prompt,
        state,
        request,
        conversation,
        agent.as_ref(),
        offered,
        defer,
        &memories,
        &pages,
        &recalled,
    );
    // An agent on its machine narrates between actions: in the interface's language.
    if agent.as_ref().is_some_and(|a| a.machine.is_some()) {
        let code = request
            .ui_language
            .clone()
            .unwrap_or_else(|| crate::chat::ui_language::shown_code(config_dir));
        if let Some(section) = prompt::interface_language(&code) {
            prompt.push(
                "interface language",
                crate::chat::prompt::ESSENTIAL,
                section,
            );
        }
    }
    if let Some(brief) = &request.system {
        prompt.replace_all("brief", brief.clone());
    }
    let window = state.context_window(&request.model);
    // Within its budget, the least useful sections give way; the context view shows what stayed.
    let (system, parts, dropped) = prompt.fit(window);
    if !dropped.is_empty() {
        info!(
            "left out of the prompt to fit the window: {}",
            dropped.join(", ")
        );
    }
    conversation.prompt_parts = parts;
    (system, window)
}

fn cancelled_outcome() -> tools::Outcome {
    tools::Outcome::err("Cancelled by the user.")
}

use cortex_kernel::approval::{change_gate, ChangeGate};

/// Attribution: what this run had in front of it: the skills listed, the tools offered, the
/// facts listed and the knowledge pages recalled in full. A tool called, a page read and a skill
/// opened are marked used as they happen, so a good or bad run can be traced to what it had and
/// used. Recorded in one write: the turn waits for it before it asks the model.
fn attribute_loaded(
    config_dir: &std::path::Path,
    run: &str,
    skills: &[String],
    offered: &[tools::ChatTool],
    facts: &[memory::Memory],
    recalled: &[&knowledge::Page],
) {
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

mod cards;
mod compaction;
mod finish;
mod fold;
mod handlers;
mod limits;
pub(in crate::chat) mod mentions;
pub(crate) mod notebook;
mod prompt;
mod reflection;
mod request;
mod results;
mod review;
mod routing;
mod runner;
mod scheduled;
mod steps;
mod time;
mod titles;
mod tool_output;
mod turn_parts;
mod verification;
mod widget_gate;
use compaction::*;
pub use prompt::*;
use reflection::*;
pub use request::*;
use results::*;
use routing::*;
use runner::*;
pub(in crate::chat) use scheduled::*;
use steps::*;
pub(in crate::chat) use titles::*;
pub use tool_output::*;
use turn_parts::*;
pub(crate) use verification::{assessed_turn, turn, Finish};
pub(super) use verification::{classify, Edit};

#[cfg(test)]
mod audit_tests;
#[cfg(test)]
mod background_tests;
#[cfg(test)]
mod budget_tests;
#[cfg(test)]
mod cache_tests;
#[cfg(test)]
mod classification_tests;
#[cfg(test)]
mod decision_tests;
#[cfg(test)]
mod language_tests;
#[cfg(test)]
mod finish_tests;
#[cfg(test)]
mod lean_tools_tests;
#[cfg(test)]
mod machine_boundary_tests;
#[cfg(test)]
mod perf_tests;
#[cfg(test)]
mod privado_tests;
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
mod tests {
    use super::*;

    #[test]
    fn changes_outside_the_connectors_follow_the_approval_mode() {
        use ApprovalMode::*;
        assert_eq!(change_gate(Ask, false), ChangeGate::Ask);
        assert_eq!(change_gate(AcceptEdits, false), ChangeGate::Ask);
        // Approved just now under an agent's policy, or "Always allow" earlier in the chat.
        assert_eq!(change_gate(Ask, true), ChangeGate::Run);
        assert_eq!(change_gate(Auto, false), ChangeGate::Run);
        assert_eq!(change_gate(Autonomous, false), ChangeGate::Run);
        // An approval never lets a change through where changes are refused.
        assert_eq!(change_gate(Plan, true), ChangeGate::RefuseInPlan);
        assert_eq!(change_gate(Unattended, true), ChangeGate::RefuseUnattended);
    }

    #[test]
    fn the_prompt_uses_the_users_local_time() {
        use chrono::TimeZone as _;
        let lisbon_summer = chrono::FixedOffset::east_opt(3600)
            .unwrap()
            .with_ymd_and_hms(2026, 7, 1, 0, 30, 0)
            .unwrap();
        let line = local_time_line(lisbon_summer);
        // 00:30 at UTC+1 is July 1 for the user but still June 30 in UTC.
        assert!(
            line.starts_with("Today is Wednesday, July 1, 2026 in the user's time zone ("),
            "{line}"
        );
        assert!(line.contains("UTC+01:00"), "{line}");
    }

    #[test]
    fn preamble_carries_instructions_and_project() {
        let instructions = Instructions {
            tone: "concise".into(),
            custom: "Use metric units.".into(),
            name: "Ana".into(),
        };
        let project = Project {
            id: "p".into(),
            name: "Garden".into(),
            instructions: "Plants only.".into(),
            tone: String::new(),
            icon: String::new(),
            library_id: None,
            repo_id: None,
            share_mode: store::ShareMode::Off,
            sources: Vec::new(),
        };
        let text = preamble(
            &Context {
                instructions: Some(&instructions),
                project: Some(&project),
                workdir: Some("/src/app"),
                ..Default::default()
            },
            &[],
        );
        assert!(text.contains("Ana"));
        assert!(text.contains("Be brief"));
        assert!(text.contains("Use metric units."));
        assert!(text.contains("\"Garden\""));
        assert!(text.contains("Plants only."));
        assert!(text.contains("`/src/app`"));
        assert!(!text.contains("tools on the user's computer"));
    }

    #[test]
    fn regenerating_drops_the_last_reply() {
        let mut c = Conversation::new("c".into(), None, None);
        c.messages.push(Message::user("one"));
        c.messages.push(Message::assistant("first"));
        c.messages.push(Message::user("two"));
        c.messages.push(Message::assistant("second"));
        c.ratings.push((3, 1));
        assert!(rewind_to_last_prompt(&mut c));
        assert_eq!(c.messages.len(), 3);
        assert!(c.ratings.is_empty());
    }

    #[test]
    fn images_ride_with_the_message() {
        let png = ImageInput {
            media_type: "image/png".into(),
            data: "iVBORw0KGgo=".into(),
        };
        let m = user_message("look", std::slice::from_ref(&png)).unwrap();
        let Message::User { content } = m else {
            panic!()
        };
        assert_eq!(content.len(), 2);
        assert!(user_message(
            "x",
            &[ImageInput {
                media_type: "image/tiff".into(),
                data: "AA==".into()
            }]
        )
        .is_err());
        assert!(user_message("x", &vec![png; 7]).is_err());
        assert_eq!(user_message("plain", &[]).unwrap(), Message::user("plain"));
    }

    #[test]
    fn streamed_placeholders_are_restored_across_chunks() {
        let mut r = privacy::Redactions::default();
        r.redact("mail ana@x.pt");
        let mut held = String::new();
        let mut out = String::new();
        for chunk in ["Writing to [EM", "AIL_1", "] now, [see] notes"] {
            out.push_str(&restore_streamed(&r, &mut held, chunk));
        }
        out.push_str(&r.restore(&held));
        assert_eq!(out, "Writing to ana@x.pt now, [see] notes");
    }

    #[test]
    fn titles_ignore_composer_directives() {
        assert_eq!(
            strip_directives(
                "Use a canvas for this.\n\nUse the \"deep-research\" skill.\n\nAI in 2026?"
            ),
            "AI in 2026?"
        );
        assert_eq!(
            strip_directives("> quoted line\n> more\n\nWhat does it mean?"),
            "What does it mean?"
        );
        assert_eq!(strip_directives("Plain question"), "Plain question");
        assert_eq!(strip_directives("Create 2 images (variations) with generate_image (shape: square, count: 2). This is a mascot.\n\nmascot for ERSE"), "mascot for ERSE");
    }

    #[test]
    fn titles_fall_back_to_the_first_line() {
        let mut c = Conversation::new("c".into(), None, None);
        assert_eq!(fallback_title(&c), "New chat");
        c.messages
            .push(Message::user("Plan a trip to Lisbon\nwith kids"));
        assert_eq!(fallback_title(&c), "Plan a trip to Lisbon");
        c.messages[0] = Message::user("x".repeat(100));
        assert_eq!(fallback_title(&c).chars().count(), 48);
    }

    /// Report 04 Q11: titles in the interface language, the message's when it is unknown.
    #[test]
    fn titles_are_asked_in_the_interface_language() {
        assert_eq!(title_language("pt"), Some("European Portuguese"));
        assert_eq!(title_language("pt-PT"), Some("European Portuguese"));
        assert_eq!(title_language("EN"), Some("English"));
        assert_eq!(title_language("ar"), Some("Arabic"));
        assert_eq!(title_language("xx"), None);
        assert_eq!(title_language(""), None);
        // Every language the interface offers has a name.
        for (code, _) in crate::chat::ui_language::LANGUAGES {
            assert!(title_language(code).is_some(), "{code}");
        }
        let pt = title_prompt("How do I boil an egg?", "", Some("pt"));
        assert!(pt.contains("in European Portuguese."), "{pt}");
        assert!(!pt.contains("message's language"));
        for none in [None, Some("xx")] {
            let p = title_prompt("How do I boil an egg?", "", none);
            assert!(p.contains("in the message's language."), "{p}");
        }
    }

    #[test]
    fn events_serialize_for_the_page() {
        let event = ChatEvent::ToolEnd {
            widget: None,
            conversation_id: "c".into(),
            call_id: "1".into(),
            output: "ok".into(),
            is_error: false,
        };
        assert_eq!(
            serde_json::to_value(event).unwrap(),
            serde_json::json!({"type": "toolEnd", "conversationId": "c", "callId": "1", "output": "ok", "isError": false})
        );
    }
}
