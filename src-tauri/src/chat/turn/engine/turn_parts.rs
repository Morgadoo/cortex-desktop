//! The parts of a turn: putting the request into the conversation, the back ends that answer in a model's place, the tools offered, the prompt's per-turn sections, one step's request, and reading its streamed reply.

use super::checkpoint::Checkpoint;
use super::written::Written;
use super::*;
use crate::chat::error::ChatError;
use cortex_kernel::provider_error::{here_error, Here};

/// `message` with how often the connection broke off, where that is why the call was not made
/// again. A service's own words follow its sentence in parentheses, which the card shows under
/// Details; so does this.
pub(super) fn with_breaks(
    message: String,
    breaks: Option<u32>,
    ui_text: impl Fn(&str) -> String,
) -> String {
    let Some(breaks) = breaks else {
        return message;
    };
    // One line: `scripts/ui-strings.mjs` reads the literal for the translation catalog.
    #[rustfmt::skip]
    let said = ui_text("The connection broke off {0} times, so the reply was not started again.");
    let said = said.replace("{0}", &breaks.to_string());
    let service = cortex_kernel::provider_error::SENTENCES
        .iter()
        .any(|sentence| message.starts_with(sentence));
    match message.strip_suffix(')').filter(|_| service) {
        Some(words) => format!("{}. {said})", words.trim_end_matches('.')),
        None => format!("{}. {said}", message.trim_end_matches('.')),
    }
}

/// What runs `model`, when that is on this computer, for the words of an error; what may be sent
/// there is `profiles::runs_here`'s to say.
pub(super) fn runs_here(config_dir: &std::path::Path, model: &str) -> Option<Here> {
    use crate::chat::models::own_server::OwnServer;
    if crate::chat::local_models::is_built_in(model) {
        return Some(Here::BuiltIn);
    }
    let own = OwnServer::of(&providers::load(config_dir), model)?;
    own.is_here().then_some(Here::OwnServer)
}

/// A missed routine can resume at startup and surface its failure outside the chat.
pub(super) fn turn_error(
    raw: &str,
    model: &str,
    here: Option<Here>,
    ui_text: impl Fn(&str) -> String,
) -> String {
    if raw.contains("ProviderResponseError") && raw.contains("status 404") {
        let vendor = model.split('/').next().unwrap_or_default();
        let label = providers::info(vendor).map_or(vendor, |p| p.label);
        return ui_text("{0} could not find the model or endpoint. Check the model and its address in Settings → Model.").replace("{0}", label);
    }
    if let Some(said) = here.and_then(|here| here_error(raw, here)) {
        return said;
    }
    cleaned(&raw)
}

/// Scheduled work has its own identity, even when it continues a personal chat.
fn scheduled_turn(host: &dyn Host, conversation: &Conversation) -> bool {
    host.chat_state()
        .part::<crate::chat::scheduled_runs::ScheduledRuns>()
        .attached(&conversation.id)
}

pub(super) fn record_submission(
    host: &dyn Host,
    request: &TurnRequest,
    dir: &std::path::Path,
    conversation: &Conversation,
    run: &str,
) {
    if !scheduled_turn(host, conversation)
        && !request.resume
        && request.edit_index.is_none()
        && request.has_prompt()
        && request.system.is_none()
    {
        crate::chat::automation::activity_days::submitted(dir, conversation, run);
    }
}

pub(super) fn record_agent_start(
    host: &dyn Host,
    dir: &std::path::Path,
    conversation: &Conversation,
    run: &str,
    agent: &agents::Agent,
) {
    if !scheduled_turn(host, conversation) {
        crate::chat::automation::activity_days::started(dir, conversation, run, Some(agent), None);
    }
}

/// What this turn's tools may use: [`scope::scope_for`] with the chat's scheduled task, the
/// approved Code folders and where its code runs.
pub(super) fn turn_scope(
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
    let mut scope = crate::chat::scope::scope_for(
        conversation,
        agent,
        task.as_ref(),
        &state.code_folders(|| host.code_folders()),
        crate::chat::scope::runtime(state.workbench_enabled()),
        hidden.unwrap_or_default(),
    );
    // Nothing else of the turn needs the grants, and most chats have no such folder.
    // A routine does not use them ([`scope::current`](crate::chat::scope::current)).
    let runs = host
        .chat_state()
        .part::<crate::chat::scheduled_runs::ScheduledRuns>();
    if scope.roots.iter().any(deferred::may_ask_to_change) && !runs.unattended(&conversation.id) {
        let grants = granted(state.dir(), &conversation.id);
        crate::chat::scope::allow_changes(&mut scope, &grants);
    }
    crate::chat::scope::keep_here(&mut scope, state.dir());
    scope
}

/// What the person allowed in the chat `id`.
pub(super) fn granted(dir: &std::path::Path, id: &str) -> Vec<crate::chat::grants::Grant> {
    let owner = store::owner_chat(id);
    let grants = crate::chat::grants::list(dir).into_iter();
    grants.filter(|g| g.conversation == owner).collect()
}

pub(super) fn turn_budget(
    host: &Arc<dyn Host>,
    request: &TurnRequest,
    conversation: &Conversation,
    agent: Option<&agents::Agent>,
    config_dir: &std::path::Path,
) -> (usize, limits::TurnBudget) {
    let (max_steps, budget) = limits::for_turn(
        conversation,
        || limits::settings_for(config_dir, request.approval),
        request.max_steps,
        agent.and_then(|a| agents::left_this_month(config_dir, a)),
        host.shared_budget(),
    );
    let budget = budget.with_run_time(request.time_limit);

    (max_steps, budget)
}

/// Guidance the user sent while this turn was running joins the conversation here. It is saved
/// before the window is told, which until then keeps it.
pub(super) fn take_steering(
    host: &Arc<dyn Host>,
    id: &str,
    conversation: &mut Conversation,
    config_dir: &std::path::Path,
) -> Result<(), ChatError> {
    let guidance = host.chat_state().take_steering(id);
    if guidance.is_empty() {
        return Ok(());
    }
    for (text, own) in &guidance {
        conversation
            .messages
            .push(Message::user(format!("{}{text}", earlier::GUIDANCE)));
        conversation
            .times
            .push((conversation.messages.len() - 1, Utc::now()));
        if *own {
            earlier::mark_own(config_dir, conversation);
        }
    }
    conversation.updated_at = Utc::now();
    store::save_conversation(config_dir, conversation)?;
    for (text, _) in guidance {
        host.emit(ChatEvent::Steered {
            conversation_id: id.into(),
            text,
        });
    }
    Ok(())
}

/// The addresses that the person typed in the chat, or saved in its routine's instructions, open as
/// those the chat has seen. What started a run can add to its text, so the saved instructions count.
pub(super) fn note_typed(host: &Arc<dyn Host>, chat: &Conversation, config_dir: &std::path::Path) {
    if store::owner_chat(&chat.id) != chat.id {
        return;
    }
    let said = chat
        .own_words
        .iter()
        .filter_map(|(i, _)| chat.messages.get(*i));
    let mut texts: Vec<_> = said
        .map(|m| earlier::typed(&context::message_text(m)))
        .collect();
    let given =
        crate::chat::turn::scope::current::instructions(host.as_ref(), config_dir, &chat.id);
    texts.extend(
        given
            .into_iter()
            .filter(|(_, own)| *own)
            .map(|(text, _)| text),
    );
    host.registry().record_typed(&chat.id, &texts);
}

/// A follow-up gets its own snapshot even though the chat retains its first one.
pub(super) fn dispatch_start(
    conversation: &Conversation,
    request: &TurnRequest,
    agent: &agents::Agent,
) -> store::RunStart {
    store::RunStart {
        attribution: request
            .project_agent
            .as_ref()
            .map(|(origin, _)| origin.clone()),
        model: request.model.clone(),
        effort: request.speed,
        place: if conversation.code_task_id.is_some() {
            store::RunPlace::Worktree
        } else if agent.machine.is_some() {
            store::RunPlace::Machine
        } else {
            store::RunPlace::Computer
        },
    }
}

/// Scheduled tasks can already have an empty chat. Never backfill an older chat on reply.
pub(super) fn record_run_start(
    conversation: &mut Conversation,
    request: &TurnRequest,
    agent: Option<&agents::Agent>,
) {
    if conversation.messages.is_empty() && conversation.run_start.is_none() {
        conversation.run_start = agent.map(|a| dispatch_start(conversation, request, a));
    }
}

/// Titles a new conversation in the background, once its first answer is in.
pub(super) fn name_unless(
    named: bool,
    host: &Arc<dyn Host>,
    request: &TurnRequest,
    conversation: Conversation,
) {
    if !named {
        let host = host.clone();
        let reference = request.model.clone();
        let language = request.ui_language.clone();
        tauri::async_runtime::spawn(async move {
            let id = conversation.id.clone();
            let work = name_conversation(host, reference, language, conversation);
            crate::chat::audit::from("title", &id, None, work).await
        });
    }
}

/// The prompt's sections that depend on this turn rather than on who the user is: secrets the
/// run may use, this chat's own instructions, tools to load, the agent's notebook and team,
/// knowledge pages for this message, and plan mode.
#[allow(clippy::too_many_arguments)]
pub(super) fn add_turn_sections(
    prompt: &mut crate::chat::prompt::Prompt,
    state: &TurnState,
    request: &TurnRequest,
    conversation: &Conversation,
    agent: Option<&agents::Agent>,
    offered: &[ChatTool],
    defer: deferred::Deferral,
    memories: &memory::Memories,
    pages: &[knowledge::Page],
    recalled: &[&knowledge::Page],
) {
    use crate::chat::prompt::{ESSENTIAL, OPTIONAL, USEFUL};
    if request
        .tools_off
        .iter()
        .any(|tool| tool == builtins::SCHEDULE_TASK)
        && conversation.task_id.is_some()
    {
        prompt.push("routine", ESSENTIAL, "This routine already exists. Perform the work for this occurrence now. Do not create or schedule another routine.".to_string());
    }
    if let Some(secrets) = crate::chat::vault::prompt(&crate::chat::vault::granted(
        &state.vault(),
        agent.map(|a| a.secrets.as_slice()),
    )) {
        prompt.push("vault", ESSENTIAL, secrets);
    }
    if !conversation.params.instructions.is_empty() {
        prompt.push(
            "chat instructions",
            ESSENTIAL,
            format!(
                "\n\n## Instructions for this conversation\n{}",
                conversation.params.instructions
            ),
        );
    }
    if defer.defers() {
        prompt.push(
            "tools to load",
            ESSENTIAL,
            deferred::prompt(offered, &conversation.loaded_tools, defer),
        );
    }
    if let Some(agent) = agent {
        prompt.push(
            "notebook",
            ESSENTIAL,
            agents::notebook_prompt(&state.notebook(&agent.id)),
        );
        if agent.can_manage_agents {
            prompt.push(
                "organization",
                USEFUL,
                crate::chat::org::prompt(&state.agents(), agent),
            );
        }
    }
    if offered.iter().any(|t| t.name == builtins::DELEGATE) {
        let all = agents::standalone(&state.agents(), &state.projects());
        match agent.and_then(|a| agents::group_prompt(&all, a)) {
            Some(group) => prompt.push("group", USEFUL, group),
            None => {
                if let Some(team) = agents::team_prompt(&all, agent.map(|a| a.id.as_str())) {
                    prompt.push("team", OPTIONAL, team);
                }
            }
        }
    }
    // Knowledge pages that matter for this message come in full; the rest by title.
    if memories.enabled {
        if let Some(section) = knowledge::prompt_recalled(pages, recalled) {
            // Without pages there is only the invitation to write one, the same for every message.
            match pages.is_empty() {
                true => prompt.push("knowledge pages", OPTIONAL, section),
                false => prompt.push_of_message("knowledge pages", OPTIONAL, section),
            }
        }
    }
    if request.approval == ApprovalMode::Plan {
        prompt.push(
            "plan mode",
            ESSENTIAL,
            "\n\nPlan mode is on. Investigate with read-only tools, then present a numbered plan \
             of the changes you would make (files, commands, risks) and stop. Do not try to change \
             anything; the user approves the plan and then switches to an editing mode.",
        );
    }
}

/// Puts the request into the conversation: an edited prompt (the old one kept as a branch), a
/// nudge to continue, a rewind to regenerate, or the new message.
pub(super) fn apply_request(
    conversation: &mut Conversation,
    request: &TurnRequest,
    text: &str,
) -> Result<(), ChatError> {
    if let Some(index) = request.edit_index {
        let is_prompt = conversation.messages.get(index).is_some_and(|m| {
            matches!(m, Message::User { content } if content.iter().any(|c| matches!(c, rig_core::completion::message::UserContent::Text(_))))
        });
        if !is_prompt || text.is_empty() {
            return Err(ChatError::Invalid("That message cannot be edited.".into()));
        }
        // The old message and everything after it stay available as a branch.
        store::keep_branch(conversation, index, "prompt");
        conversation.messages.truncate(index);
        conversation.times.retain(|(i, _)| *i < index);
        conversation.ratings.retain(|(i, _)| *i < index);
        conversation.cut_thoughts.retain(|(i, _)| *i <= index);
        conversation.drafts.retain(|(i, _)| *i < index);
        conversation.own_words.retain(|(i, _)| *i < index);
        if conversation
            .summary
            .as_ref()
            .is_some_and(|s| s.upto > index)
        {
            conversation.summary = None;
        }
        conversation.cleared_upto = conversation.cleared_upto.min(index);
        conversation.messages.push(Message::user(text));
        conversation
            .times
            .push((conversation.messages.len() - 1, Utc::now()));
    } else if request.resume {
        if conversation.messages.is_empty() {
            return Err(ChatError::Invalid("There is nothing to continue.".into()));
        }
        // A reply that ended mid-way may end on an assistant message; nudge it to go on.
        if request.stop_key.is_none()
            && matches!(conversation.messages.last(), Some(Message::Assistant(_)))
        {
            conversation.messages.push(Message::user(store::NUDGE));
        }
    } else if !request.has_prompt() {
        if !rewind_to_last_prompt(conversation) {
            return Err(ChatError::Invalid(
                "There is nothing to regenerate yet.".into(),
            ));
        }
    } else {
        conversation
            .messages
            .push(user_message(text, &request.images)?);
        conversation
            .times
            .push((conversation.messages.len() - 1, Utc::now()));
    }
    conversation.limit_stop = None;
    conversation.turn_starts();
    // Why Automático chose the model, kept by the reply about to start (R5.8).
    if let Some(route) = &request.route {
        let at = conversation.messages.len();
        conversation.routes.retain(|(i, _)| *i < at);
        conversation.routes.push((at, route.clone()));
    }
    Ok(())
}

/// The request for one step: the conversation so far, the step's system prompt, the tools on
/// offer (none on the last step; deferred ones once loaded), and the chat's model settings.
#[allow(clippy::too_many_arguments)]
pub(super) fn completion_request(
    prompt: Message,
    history: &[Message],
    step_system: String,
    last_step: bool,
    offered: &[ChatTool],
    defer: deferred::Deferral,
    conversation: &Conversation,
    config_dir: &std::path::Path,
    request: &TurnRequest,
    reasoning: bool,
) -> CompletionRequest {
    let mut call = CompletionRequest::new(prompt)
        .messages(history.iter().cloned())
        .preamble(step_system);
    if !last_step {
        call = call.tools(sent_tools(offered, defer, &conversation.loaded_tools));
    }
    // This conversation's own model settings, then the app-wide defaults.
    let params = conversation
        .params
        .or_defaults(&store::chat_defaults(config_dir));
    if let Some(t) = params.temperature {
        call = call.temperature(t);
    }
    if let Some(n) = params.max_tokens {
        call = call.max_tokens(n);
    }
    if let Some(p) = params.top_p {
        call = call.top_p(p);
    }
    let wanted = effort(request.speed).filter(|_| reasoning);
    if let Some(effort) = wanted.and_then(|wanted| providers::effort_for(&request.model, wanted)) {
        call = call.reasoning(effort);
    }
    call
}

/// The tools a request carries: those sent every time in their order, then the deferred ones
/// `find_tools` loaded, in the order they were loaded (change `dogfood-fixes-1`). Loading a tool
/// adds it at the end, so the tools already sent stay a stable prefix the provider can cache.
pub(super) fn sent_tools(
    offered: &[ChatTool],
    defer: deferred::Deferral,
    loaded: &[String],
) -> Vec<rig_core::completion::ToolDefinition> {
    let always = offered.iter().filter(|t| !deferred::deferrable(t, defer));
    let found = loaded.iter().filter_map(|name| {
        offered
            .iter()
            .find(|t| &t.name == name && deferred::deferrable(t, defer))
    });
    always
        .chain(found)
        .filter_map(ChatTool::definition)
        .collect()
}

/// Asks Anthropic's own API to cache the request's prefix (change `dogfood-fixes-1`): a top-level
/// marker, so the cache point moves with the conversation and each step reads the one before
/// from the cache (a tenth of the price, and faster). Other providers cache on their own
/// (OpenAI, Gemini, DeepSeek and gateways in front of them) or not at all, and are left as
/// they are so no provider refuses the request.
pub(super) fn prompt_cache(call: CompletionRequest, model_ref: &str) -> CompletionRequest {
    match crate::chat::models::providers::split_reference(model_ref) {
        Some(("anthropic", _)) => call.cache(rig_core::completion::CacheRetention::Short),
        _ => call,
    }
}

/// What reading one streamed reply produced.
#[derive(Default)]
pub(super) struct StreamRead {
    /// The user stopped it.
    pub(super) cancelled: bool,
    /// The answer's text as the user saw it (personal data restored).
    pub(super) text: String,
    /// What the user saw the model think.
    pub(super) thought: String,
    /// Whether anything reached the user, after which a failure is not retried.
    pub(super) anything: bool,
    /// Whether the reply began, also with a part that is not shown.
    pub(super) begun: bool,
    /// When it did.
    pub(super) first: Option<tokio::time::Instant>,
    /// The bytes of text, reasoning and tool arguments that arrived.
    pub(super) arrived: u64,
    /// When the model started and stopped thinking.
    pub(super) thinking: Option<(std::time::Instant, Option<std::time::Instant>)>,
}

/// Only count the interval from the first thought to the first text or tool, or stream end.
pub(super) fn thought_millis(
    thinking: Option<(std::time::Instant, Option<std::time::Instant>)>,
) -> Option<u32> {
    thinking.map(|(start, end)| {
        end.unwrap_or_else(std::time::Instant::now)
            .duration_since(start)
            .as_millis()
            .min(u32::MAX as u128) as u32
    })
}

/// Reads a streamed reply to its end, or until the user stops it, showing its text, reasoning
/// and pending tool calls as they come.
pub(super) async fn read_stream(
    stream: &mut rig_core::streaming::Streamed<Completion>,
    cancel: &mut watch::Receiver<bool>,
    filter: bool,
    redactions: &privacy::Redactions,
    notice: &mut RetryNotice<'_>,
) -> StreamRead {
    let (host, id) = (notice.host, notice.id);
    let mut thinking: Option<(std::time::Instant, Option<std::time::Instant>)> = None;
    let mut streamed_text = String::new();
    let mut thought = String::new();
    let mut streamed_anything = false;
    let mut begun = false;
    let mut first = None;
    let mut arrived = 0;
    let mut held = String::new();
    let mut writing: Option<Written> = None;
    // What has streamed is kept, so closing Cortex does not lose it (see `checkpoint`).
    let mut checkpoint = Checkpoint::new(host.config_dir().ok(), id);
    let cancelled_by_user = loop {
        tokio::select! {
            _ = cancelled(cancel) => break true,
            // Also while the model is silent: the words on screen must not depend on the next one.
            _ = tokio::time::sleep_until(checkpoint.due(&streamed_text).unwrap_or_else(tokio::time::Instant::now)),
                if checkpoint.due(&streamed_text).is_some() => checkpoint.save(&streamed_text),
            item = stream.next() => match notice.answering(item) {
                None => break false,
                Some(Err(_)) => break false, // finish() reports it
                Some(Ok(Item::Unknown(_))) => {}
                Some(Ok(Item::Event(event))) => { begun = true; first.get_or_insert_with(tokio::time::Instant::now); match event {
                    StreamEvent::Text { text, .. } => {
                        streamed_anything = true;
                        arrived += text.len() as u64;
                        if let Some((_, end @ None)) = &mut thinking {
                            *end = Some(std::time::Instant::now());
                        }
                        let text = if filter { privacy::restore_streamed(redactions, &mut held, &text) } else { text };
                        streamed_text.push_str(&text);
                        notice.shown.text += units(&text);
                        if !text.is_empty() {
                            host.emit(ChatEvent::Text { conversation_id: id.into(), text });
                        }
                    }
                    StreamEvent::Reasoning { text, .. } => {
                        streamed_anything = true;
                        arrived += text.len() as u64;
                        thinking.get_or_insert((std::time::Instant::now(), None));
                        notice.shown.reasoning += units(&text);
                        thought.push_str(&text);
                        host.emit(ChatEvent::Reasoning { conversation_id: id.into(), text });
                    }
                    StreamEvent::Start { kind: PartKind::ToolCall, name: Some(name), .. } => {
                        streamed_anything = true;
                        if let Some((_, end @ None)) = &mut thinking {
                            *end = Some(std::time::Instant::now());
                        }
                        let name = name.to_string();
                        host.emit(ChatEvent::ToolPending { conversation_id: id.into(), name: name.clone(), lines: 1 });
                        writing = Some(Written::new(name));
                    }
                    StreamEvent::Arguments { json, .. } => {
                        arrived += json.len() as u64;
                        if let Some(call) = &mut writing {
                            if let Some(lines) = call.add(&json, std::time::Instant::now()) {
                                host.emit(ChatEvent::ToolPending { conversation_id: id.into(), name: call.name.clone(), lines });
                            }
                        }
                    }
                    _ => {}
                }},
            },
        }
    };
    StreamRead {
        cancelled: cancelled_by_user,
        text: streamed_text,
        thought,
        anything: streamed_anything,
        begun,
        first,
        arrived,
        thinking,
    }
}

/// The tools a turn offers the model: the connectors', the built-ins and the user's own, less
/// what the agent, the chat or the run rules out; and which load only on demand (audit M4: the
/// occasional built-ins wait unless the person asked for every tool, or an agent or a worker
/// names its own tools).
pub(super) fn tools_for_turn(
    registry: &crate::tools::registry::ToolRegistry,
    host: &Arc<dyn Host>,
    state: &TurnState,
    request: &TurnRequest,
    conversation: &Conversation,
    agent: Option<&agents::Agent>,
    scope: &crate::tools::session_scope::SessionScope,
) -> (Vec<ChatTool>, deferred::Deferral, Option<String>) {
    let mut note_source = None;
    let mut offered = tools::available(registry, request.connectors.as_deref(), scope);
    offered.splice(1..1, builtins::definitions_from(&bench(host), state));
    scheduled::offer_connected(&mut offered, registry, &state.calendars());
    offered.push(read_tool_output_tool());
    offered.extend(state.openapi_tools().iter().cloned());
    offered.extend(state.feed_tools().iter().cloned());
    // Tools the assistant wrote and the user approved, and the way to write more.
    offered.extend(state.script_tools().iter().cloned());
    offered.extend(crate::chat::script_tools::builtin_definitions());
    // The task list of the chat's project, or the person's own (R4.9). A temporary chat leaves
    // nothing behind, so it gets none.
    if !conversation.temporary {
        #[cfg(feature = "self-improvement")]
        offered.push(crate::chat::proposals::definition());
        offered.extend(builtins::todo_tools());
        use crate::chat::grounding::notes;
        note_source = match &conversation.project_id {
            Some(project) => state.note_source(project),
            None => notes::session(host.chat_state(), state.dir(), None).map(|s| s.id.clone()),
        };
        if note_source.is_some() {
            offered.extend(builtins::note_tools());
        }
    }
    // An agent with a machine gets the machine's screen below; no one else gets the person's
    // screen unless computer use is on.
    let has_machine = agent.is_some_and(|a| a.machine.is_some());
    if state.computer().enabled && !has_machine {
        offered.push(crate::chat::computer::definition());
    }
    if conversation.project_id.is_some() {
        offered.push(builtins::project_tool());
        offered.push(builtins::rules_tool());
        offered.push(builtins::decision_tool());
    }
    // Terminal tools must pass the same agent, composer and worker filters as other tools.
    if crate::chat::scope::shell_folder(scope).is_some() {
        offered.extend(terminal::definitions(!tools::in_task(scope)));
    }
    if let Some(agent) = agent {
        offered.retain(|t| t.name == ASK_USER || agents::allows(agent, &t.name));
    }
    // Giving an agent a machine is giving it the machine's screen (R6.4): its tool list, written
    // before it had one, does not take it away. The composer's Tools menu still can.
    if has_machine {
        // Use the saved assignment even while the machine is stopped or unavailable.
        offered.retain(|t| !crate::chat::machines::host_only_tool(&t.name));
        offered.push(crate::chat::machines::screen::definition());
    }
    // The composer's Tools menu: what the user turned off for this chat.
    if !request.tools_off.is_empty() {
        offered.retain(|t| {
            !request
                .tools_off
                .iter()
                .any(|off| agents::covers(off, &t.name))
        });
    }
    if request.approval.unattended() {
        // Nobody can answer a question during a scheduled run.
        offered.retain(|t| t.name != ASK_USER);
    }
    if agent.is_some() {
        // An agent keeps a notebook across its conversations and runs.
        offered.push(agents::notebook_tool());
    }
    if agent.is_some_and(|a| a.can_manage_agents) {
        // A manager, as the user allowed, builds and runs its own organization of agents.
        offered.push(crate::chat::org::definition());
    }
    // A named worker's own agent tools cannot expand the delegated tool list.
    if let Some(only) = &request.only_tools {
        offered.retain(|t| only.contains(&t.name));
    }
    if conversation.temporary {
        // A temporary chat leaves no trace: it does not add to or change knowledge.
        // Nor the assistant's own tools and skills: an eval case or a worker runs in one.
        offered.retain(|t| {
            !matches!(
                t.name.as_str(),
                builtins::REMEMBER
                    | builtins::FORGET
                    | builtins::KNOWLEDGE_WRITE
                    | builtins::SAVE_SKILL
                    | crate::chat::script_tools::CREATE_TOOL
                    | crate::chat::script_tools::PROMOTE_TOOL
                    | crate::chat::script_tools::RETIRE_TOOL
                    | crate::chat::script_tools::REQUEST_CAPABILITY
            )
        });
    }
    terminal::say_if_only_shell(&mut offered);
    if attached::any(&conversation.messages)
        && attached::reach_programs(&offered, request, scope, state.dir())
    {
        attached::describe(&mut offered);
    }
    // Past a few dozen connector tools, the rest load on demand (Vibe's "Found tools"); so do the
    // occasional built-ins, unless the person asked for every tool or the tools are chosen.
    let all = state.send_all_tools() || agent.is_some() || request.only_tools.is_some();
    let defer = deferred::Deferral {
        asks_to_change: scope.roots.iter().any(deferred::may_ask_to_change),
        ..deferred::deferral(&offered, all)
    };
    if defer.defers() {
        offered.push(deferred::find_tools_tool());
        offered.push(handlers::unload_tools_tool());
    }
    offered.push(handlers::context_status_tool());
    if !request.is_without(WITHOUT_FOLD) {
        offered.push(super::fold::fold_context_tool());
    }
    (offered, defer, note_source)
}

/// Apply the role captured at submission, including to a newly created worktree chat.
pub(super) fn turn_agent(
    config_dir: &std::path::Path,
    conversation: &mut Conversation,
    request: &TurnRequest,
) -> Option<agents::Agent> {
    if let Some((origin, role)) = &request.project_agent {
        conversation.agent_id = Some(origin.agent_id.clone());
        // A delegated task is written in the message: the chat counts for the list it is from.
        if let Some(id) = &origin.project_task_id {
            use crate::chat::project_tasks::stored;
            let artifacts = crate::chat::artifacts::ArtifactStore::local(config_dir);
            let list = stored::find(&artifacts, &origin.project_id);
            let tasks = list.as_ref().and_then(|e| stored::head(&artifacts, e).ok());
            let task = tasks.iter().filter_map(|tasks| tasks.get(id));
            let chats = task.flat_map(|t| t.from()).map(store::owner_chat);
            (conversation.tools_read.chats).extend(chats.map(str::to_string));
            (conversation.tools_read.artifacts).extend(list.map(|e| e.id.to_string()));
        }
        Some(role.clone())
    } else {
        conversation
            .agent_id
            .as_deref()
            .and_then(|a| agents::find(config_dir, a))
    }
}
