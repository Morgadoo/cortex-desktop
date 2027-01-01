//! The base of the system prompt: tone, time, the user, project, skills, tools and the agent.

use super::*;

pub(super) const TONES: &[(&str, &str)] = &[
    ("formal", "Write in a polite, professional register."),
    ("casual", "Write casually, like a friendly colleague."),
    (
        "empathetic",
        "Be warm and empathetic; acknowledge feelings before advising.",
    ),
    (
        "objective",
        "Be objective and neutral; stick to facts and trade-offs.",
    ),
    ("concise", "Be brief: lead with the answer and skip filler."),
    ("witty", "Keep a light, good-humoured tone where it fits."),
    ("motivational", "Be encouraging and energising."),
    (
        "reflective",
        "Be thoughtful; surface assumptions and second-order effects.",
    ),
];

/// The user's date and time zone, so "today" and deadlines mean what they mean to the user
/// rather than in UTC. No clock time: the preamble then stays the same all day, which keeps
/// provider prompt caches warm.
pub(in crate::chat::turn) fn local_time_line<Tz: chrono::TimeZone>(
    now: chrono::DateTime<Tz>,
) -> String
where
    Tz::Offset: std::fmt::Display,
{
    let zone = iana_time_zone::get_timezone()
        .ok()
        .filter(|z| !z.is_empty());
    let offset = now.format("%:z").to_string();
    let offset = if offset == "+00:00" {
        "UTC".to_string()
    } else {
        format!("UTC{offset}")
    };
    format!(
        "Today is {} in the user's time zone ({}).",
        now.format("%A, %B %-d, %Y"),
        zone.map_or(offset.clone(), |z| format!("{z}, {offset}"))
    )
}

/// The system prompt: who the assistant is, today's date, and the user's standing instructions.
/// What the system prompt is built from, beside the tools on offer.
#[derive(Default)]
pub struct Context<'a> {
    pub instructions: Option<&'a Instructions>,
    pub project: Option<&'a Project>,
    pub workdir: Option<&'a str>,
    pub code_task: bool,
    pub memories: Option<&'a memory::Memories>,
    /// The facts chosen for this message, when the caller has chosen them already.
    pub memories_shown: Option<&'a [memory::Memory]>,
    pub skills: &'a [skills::Skill],
    pub canvases: &'a [canvas::Canvas],
    pub agent: Option<&'a agents::Agent>,
    pub libraries: &'a [libraries::Library],
    /// The project's active decisions, notebook and the cards of its other chats, as their prompt sections
    /// ([`crate::chat::project_notebook::project_context`]).
    pub project_context: Option<crate::chat::project_notebook::ProjectContext>,
    /// The user's latest message, to pick what fits it when there is too much to list.
    pub query: &'a str,
    /// A headless code run, which nobody watches ([`Unwatched`]).
    pub unwatched: Option<Unwatched>,
}

/// A brief may replace the whole prompt and a small window may omit just the matches.
pub(super) fn included_facts<'a>(
    shown: &'a [memory::Memory],
    parts: &[crate::chat::prompt::Part],
) -> &'a [memory::Memory] {
    if !parts.iter().any(|part| part.name == "memories") {
        &[]
    } else if parts.iter().any(|part| part.name == "related facts") {
        shown
    } else {
        &shown[..shown.len().min(memory::CORE)]
    }
}

pub(in crate::chat) fn preamble(context: &Context<'_>, tools: &[ChatTool]) -> String {
    preamble_prompt(context, tools).render()
}

/// The system prompt's base, as named sections (see [`crate::chat::prompt`]).
pub(in crate::chat::turn) fn preamble_prompt(
    context: &Context<'_>,
    tools: &[ChatTool],
) -> crate::chat::prompt::Prompt {
    use crate::chat::prompt::{Prompt, ESSENTIAL, OPTIONAL, USEFUL};
    let default_instructions = Instructions::default();
    let instructions = context.instructions.unwrap_or(&default_instructions);
    let project = context.project;
    let workdir = context.workdir;
    let mut p = Prompt::new();
    p.push("identity", ESSENTIAL, identity(context, instructions));
    if !instructions.custom.trim().is_empty() {
        p.push(
            "your instructions",
            ESSENTIAL,
            format!(
                "\n\nThe user's instructions:\n{}",
                instructions.custom.trim()
            ),
        );
    }
    if let Some(project) = project {
        p.push(
            "project",
            ESSENTIAL,
            project_text(project, context.libraries),
        );
        let shared = context.project_context.as_ref();
        if let Some(decisions) = shared.and_then(|c| c.decisions.clone()) {
            p.push("project decisions", USEFUL, decisions);
        }
        if let Some(terms) = shared.and_then(|c| c.glossary.clone()) {
            p.push_of_message("project glossary", USEFUL, terms);
        }
        if let Some(notebook) = shared.and_then(|c| c.notebook.clone()) {
            p.push("project notebook", USEFUL, notebook);
        }
        if let Some(cards) = shared.and_then(|c| c.cards.clone()) {
            p.push("project's other chats", OPTIONAL, cards);
        }
        if let Some(n) = shared.map(|c| c.apart).filter(|n| *n > 0) {
            p.push("project decisions", ESSENTIAL, format!("\n\n({n} more decisions or notebook sections of this project are confidential and not shown. Only when the user's question needs them, find them with `search_project`: the chat then stays on this computer.)"));
        }
    }
    if let Some(dir) = workdir {
        p.push(
            "code session",
            ESSENTIAL,
            crate::chat::code::session_prompt(dir, context.code_task),
        );
        let has_run = tools.iter().any(|t| t.name == "bash__run");
        let mut rules = crate::chat::code::work_rules(has_run);
        if context.unwatched.is_none() {
            rules.push_str(crate::chat::code::QUESTION_OR_CHANGE);
        }
        p.push("code work", ESSENTIAL, rules);
        if let Some(place) = context.unwatched {
            p.push("unwatched run", ESSENTIAL, unwatched_rules(place));
        }
    }
    p.push("how to use tools", USEFUL, tool_guidance(tools));
    if let Some((core, matches)) = context.memories.and_then(|m| {
        let (project, agent) = (
            project.map(|p| p.id.as_str()),
            context.agent.map(|a| a.id.as_str()),
        );
        let selected;
        let shown = match context.memories_shown {
            Some(shown) => shown,
            None => {
                selected = memory::shown(m, context.query, project, agent);
                &selected
            }
        };
        memory::prompt_shown(m, shown, project, agent)
    }) {
        p.push("memories", ESSENTIAL, core);
        p.push_of_message("related facts", USEFUL, matches);
    }
    if let Some(skills) = skills::prompt_for(context.skills, context.query) {
        // Past that many, the ones that fit the message are listed.
        match context.skills.iter().filter(|s| s.enabled).count() > skills::LIST_ALL {
            true => p.push_of_message("skills", USEFUL, skills),
            false => p.push("skills", USEFUL, skills),
        }
    }
    if let Some(canvases) = canvas::prompt(context.canvases) {
        p.push("canvases", OPTIONAL, canvases);
    }
    if tools.iter().any(|t| t.name == builtins::SEARCH_LIBRARY) {
        if let Some(libraries) = libraries::prompt(context.libraries) {
            p.push("libraries", USEFUL, libraries);
        }
    }
    p
}

pub(super) fn app_context(code: &str) -> String {
    let os = match std::env::consts::OS {
        "linux" => {
            let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
            if desktop.split(':').any(|d| d.eq_ignore_ascii_case("gnome")) {
                "Linux/GNOME"
            } else {
                "Linux"
            }
        }
        "macos" => "macOS",
        "windows" => "Windows",
        other => other,
    };
    let language = super::titles::title_language(code).unwrap_or("English");
    format!(
        "\n\nYou run inside Cortex Desktop on {os} (interface: {language}). \
         Dictation, voice and connections are Cortex features. Explain them in Cortex terms \
         unless the user asks about another app or the OS.{}",
        form_of_address(code)
    )
}

/// How the reply addresses the person: as the app's own translation does, unless they write
/// or ask otherwise. Only where a model was seen to mix the two forms: without it, half of ten
/// replies in Portuguese said "você" in an app that says "tu". In Spanish they already say "tú",
/// and in French the line made a reply say "vous" to a person who had written "tu".
fn form_of_address(code: &str) -> &'static str {
    match code.split(['-', '_']).next().unwrap_or_default() {
        "pt" => {
            " In European Portuguese, address the user as \"tu\", or as \"você\" when they or their \
             instructions use \"você\" or are formal."
        }
        "de" => {
            " In German, address the user as \"du\", or as \"Sie\" when they or their instructions \
             use \"Sie\" or are formal."
        }
        _ => "",
    }
}

/// What an agent with a machine is told about the interface's language (change
/// `agent-computer-ux`): between screen actions it read English tool results and screenshots, and
/// narrated in English to a person whose interface is in Portuguese. "The user's language" was
/// not enough there; naming the language is. `None` for a code Cortex has no name for.
pub(in crate::chat::turn) fn interface_language(code: &str) -> Option<String> {
    let language = super::titles::title_language(code)?;
    Some(format!(
        "\n\nThe app's interface is in {language}. Write everything the user reads in {language}, \
         the short notes between your actions included, unless the user writes to you in another \
         language. Tool inputs such as `intent` stay in English."
    ))
}

/// What a run nobody watches is told (change `harness-uplift-1`). The benchmark runs that
/// failed with everything "verified" had a field named differently from the request, a part
/// of it left out as optional, or a server that stopped with the run.
pub(super) fn unwatched_rules(place: Unwatched) -> String {
    let mut rules = String::from(
        "\n\nNobody is watching this run: no one will answer a question or read your messages \
         until it ends, so decide for yourself and work until the task is completely done. What \
         counts is what you leave on disk and running, held against the task's exact wording: \
         use its names, paths, formats and values as written, and do every part it lists. If no \
         edits are necessary, say 'No change needed:' and explain why.",
    );
    if place == Unwatched::Container {
        rules.push_str(
            " A server or other process the task wants left running must be started with \
             `terminal_start`: it keeps running after this run ends.",
        );
    }
    rules
}

/// Who the assistant is: the agent's persona and material when one answers, the base persona,
/// the time, the user's name and the tone.
fn identity(context: &Context<'_>, instructions: &Instructions) -> String {
    let project = context.project;
    let mut identity = String::new();
    if let Some(agent) = context.agent {
        identity.push_str(&agent_identity(agent, context.libraries));
    }
    identity.push_str(
        "You are a helpful, accurate assistant running in a desktop app. Answer in the user's \
         language. Use Markdown: short paragraphs, lists and tables where they help, fenced code \
         blocks with a language tag. When you write a text for the user to send or publish (an \
         email, a message, a post, a letter), put that text alone between a `:::writing` line and a \
         `:::` line, so they can copy it. Write a list to tick off with `- [ ]` items: the user can \
         tick them in the chat. When you are unsure, say so instead of guessing.",
    );
    identity.push_str(&format!("\n\n{}", local_time_line(chrono::Local::now())));
    if !instructions.name.trim().is_empty() {
        identity.push_str(&format!(
            " The user's name is {}.",
            instructions.name.trim()
        ));
    }
    let tone_id = project
        .map(|p| p.tone.as_str())
        .filter(|t| !t.is_empty())
        .unwrap_or(&instructions.tone);
    if let Some((_, tone)) = TONES.iter().find(|(id, _)| *id == tone_id) {
        identity.push_str("\n\n");
        identity.push_str(tone);
    }
    identity
}

/// An agent's persona, role and instructions, and the libraries it searches.
fn agent_identity(agent: &agents::Agent, libraries: &[libraries::Library]) -> String {
    let mut identity = String::new();
    identity.push_str(&format!("You are {}", agent.label()));
    if !agent.description.trim().is_empty() {
        identity.push_str(&format!(": {}", agent.description.trim()));
    }
    identity.push_str("\n\n");
    identity.push_str(&agent.role_prompt());
    if !agent.instructions.trim().is_empty() {
        identity.push_str(agent.instructions.trim());
        identity.push_str("\n\n");
    }
    let own: Vec<&libraries::Library> = agent
        .libraries
        .iter()
        .filter_map(|id| libraries.iter().find(|l| &l.id == id))
        .filter(|l| !l.documents.is_empty())
        .collect();
    if !own.is_empty() {
        let names: Vec<String> = own
            .iter()
            .map(|l| format!("\"{}\" ({} documents)", l.name, l.documents.len()))
            .collect();
        identity.push_str(&format!(
            "Your reference material is in the {} {}; search it with `search_library` before answering questions it may cover, and cite what you use.\n\n",
            if own.len() == 1 { "library" } else { "libraries" },
            names.join(", ")
        ));
    }

    identity
}

/// The project's name and instructions, and its library when it has one.
fn project_text(project: &Project, libraries: &[libraries::Library]) -> String {
    let mut text = format!(
        "\n\nThis conversation belongs to the project \"{}\".",
        project.name
    );
    if !project.instructions.trim().is_empty() {
        text.push_str(" Project instructions:\n");
        text.push_str(project.instructions.trim());
    }
    if let Some(library) = project
        .library_id
        .as_ref()
        .and_then(|id| libraries.iter().find(|l| &l.id == id))
    {
        if !library.documents.is_empty() {
            text.push_str(&format!(
                "\nThe project's files are in the library \"{}\" ({} documents); search it with `search_library` before answering questions they may cover.",
                library.name,
                library.documents.len()
            ));
        }
    }
    text
}

/// How to use the tools the turn has.
fn tool_guidance(tools: &[ChatTool]) -> String {
    let mut guidance = String::new();
    if tools.iter().any(|t| t.name == builtins::WEB_SEARCH) {
        guidance.push_str(
            "\n\nWhen an answer depends on current or specific facts, search the web first. Cite \
             what you use inline as Markdown links whose text is the site's name, like \
             ([rust-lang.org](https://www.rust-lang.org/)), right after the claim they support.",
        );
    }
    if tools.iter().any(|t| t.connector_id.is_some()) {
        guidance.push_str(
            "\n\nYou can use tools on the user's computer and services. Use them when they help, \
             explain briefly what you are doing, and never claim a tool ran when it did not. \
             The user may decline a call; respect that.",
        );
    }
    if tools.iter().any(|t| t.name == builtins::SEARCH_PROJECT) {
        guidance.push_str(
            "\n\nFor anything decided, found or discussed in this project's other chats or files \
             that is not in front of you, search with `search_project`. Cite each result you use \
             with its cite tag, as given (like [chat:1a2b3c4d#4]), right after the claim: the \
             user can click it to open that message. When the user takes a decision in this \
             chat (\"we'll take the train\"), propose it with `propose_decision` so they can \
             accept it on the project's Decisions tab; do not propose suggestions or questions.",
        );
    }
    if tools.iter().any(|t| t.name == builtins::ADD_TODO) {
        guidance.push_str(
            "\n\nThe user keeps a task list (this project's in a project chat, otherwise their \
             own). When they ask to add a task, add it with `add_todo`. When they ask to be \
             reminded of something (\"remind me…\", \"lembra-me…\"), that is `add_todo` with \
             `remind_at` or `remind_in_minutes`: it only notifies them. Use `schedule_task` only \
             when they want you to do work at that time. When they ask to turn a conversation or \
             a plan into tasks, call `propose_todos` once with all of them, and do not repeat \
             them in your answer: the chat shows them to accept. Never add tasks nobody asked for.",
        );
    }
    if tools.iter().any(|t| t.name == builtins::DELEGATE) {
        guidance.push_str(
            "\n\nFor work with several steps, show a plan with `update_plan` first and keep it \
             current. When a task splits into independent parts (several topics, sources or \
             files), hand them to `delegate` so sub-agents research them in parallel, then \
             combine their reports. Call independent tools in the same step; they run at once.",
        );
    }
    guidance
}

fn turn_project_context(
    state: &TurnState,
    p: &Project,
    request: &TurnRequest,
    gate: &Gate,
    query: &str,
) -> crate::chat::project_notebook::ProjectContext {
    let id = &request.conversation_id;
    let mut shared = notebook::project_context(state, p, id, &request.model, gate);
    if let Some(terms) = gate.pass(
        "Glossário.md",
        cortex_artifacts::Classification::Internal,
        state.glossary(&p.id, query),
    ) {
        shared.add_terms(terms)
    }
    shared
}

/// Tells a model here how many entries were set apart, with none of their words.
fn note_apart(
    prompt: &mut crate::chat::prompt::Prompt,
    gate: &Gate,
    on: bool,
    facts: impl Iterator,
    pages: usize,
) {
    use crate::chat::prompt::ESSENTIAL;
    let apart = facts.count() + pages;
    if on && apart > 0 && gate.admits(cortex_artifacts::Classification::Confidential) {
        prompt.push("memories", ESSENTIAL, format!("\n\n({apart} more saved facts or pages are confidential and not shown. Only when the user's question needs them, find them with `recall` or `knowledge_search`: the chat then stays on this computer.)"));
    }
}

/// The turn's system prompt: the persona, the user's instructions, project, memories, knowledge
/// pages, skills, canvases and tool guidance, cut to fit the model's window. Records what was
/// loaded for attribution, and which sections made it (`prompt_parts`, for the context view).
/// A built-in local model on candle (`local-models`) gets a short brief and no tools instead.
/// Returns the prompt and the window it was fitted to. Without a `run`, nothing is recorded.
#[allow(clippy::too_many_arguments)] // the turn's parts the prompt is built from
#[cfg_attr(not(feature = "local-models"), allow(clippy::ptr_arg))] // only candle clears tools
pub(super) fn system_prompt(
    state: &TurnState,
    run: Option<&str>,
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
    let mut memories = all_memories.clone();
    let facts = &mut Arc::make_mut(&mut memories).items;
    facts.retain(|m| !request.facts_off.contains(&m.id));
    let facts_apart = crate::chat::kept_here::set_apart(config_dir, gate, facts);
    let all_pages = state.pages();
    let mut pages = (*all_pages).clone();
    pages.retain(|p| !request.pages_off.contains(&p.id));
    let pages_apart = crate::chat::kept_here::set_apart(config_dir, gate, &mut pages);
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
            .filter(|_| request.facts_off.is_empty() && facts_apart.is_empty())
            .unwrap_or_else(|| Arc::new(memory::index(&memories, project_id, agent_id)))
    });
    let recalled = if !memories.enabled {
        Vec::new()
    } else {
        match state
            .page_index()
            .for_value(&all_pages)
            .filter(|_| request.pages_off.is_empty() && pages_apart.is_empty())
        {
            Some(index) => knowledge::recalled_in(&pages, &index, &latest_prompt),
            None => knowledge::recalled(&pages, &latest_prompt),
        }
    };
    let library_list = state.libraries();
    let mut prompt = preamble_prompt(
        &Context {
            instructions: Some(&instructions),
            project: project.as_ref(),
            workdir: conversation.workdir.as_deref(),
            code_task: conversation.code_task_id.is_some(),
            memories: Some(&memories),
            memories_shown: Some(&shown),
            skills: &skill_list,
            canvases: &canvases,
            agent: agent.as_ref(),
            libraries: &library_list,
            project_context: project
                .as_ref()
                .map(|p| turn_project_context(state, p, request, gate, &latest_prompt)),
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
    let code = request
        .ui_language
        .clone()
        .unwrap_or_else(|| (*state.ui_language()).clone());
    use crate::chat::prompt::ESSENTIAL;
    let here = (facts_apart.iter()).filter(|m| memory::applies(m, project_id, agent_id));
    note_apart(&mut prompt, gate, memories.enabled, here, pages_apart.len());
    prompt.push("app context", ESSENTIAL, prompt::app_context(&code));
    // An agent on its machine narrates between actions: in the interface's language.
    if agent.as_ref().is_some_and(|a| a.machine.is_some()) {
        if let Some(section) = prompt::interface_language(&code) {
            prompt.push("interface language", ESSENTIAL, section);
        }
    }
    if let Some(brief) = &request.system {
        prompt.replace_all("brief", brief.clone());
    }
    let window = state.context_window(&request.model);
    // Within its budget, the least useful sections give way; the context view shows what stayed.
    let (system, parts, dropped) = prompt.fit(window);
    let loaded = prompt::included_facts(&shown, &parts);
    attribute_loaded(config_dir, run, &listed_skills, offered, loaded, &recalled);
    if !dropped.is_empty() {
        info!(
            "left out of the prompt to fit the window: {}",
            dropped.join(", ")
        );
    }
    conversation.prompt_parts = parts;
    (system, window)
}
