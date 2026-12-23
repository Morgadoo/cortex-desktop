//! The engine's own tools, each a handler found by its name: adding one means writing its
//! handler here and adding it to [`table`]. Calls to anything else go to the connectors.

use crate::chat::error::ChatError;
use std::collections::HashMap;
use std::sync::OnceLock;

use futures::future::BoxFuture;

use super::*;

/// Runs one call: the runner, the call, its arguments, and whether the user already approved it
/// under the agent's "ask first" policy.
pub(in crate::chat::turn::engine) type Handler =
    for<'a> fn(&'a Runner<'a>, &'a ToolCall, Value, bool) -> BoxFuture<'a, tools::Outcome>;

fn table() -> HashMap<&'static str, Handler> {
    let mut t: HashMap<&'static str, Handler> = HashMap::new();
    t.insert(builtins::DELEGATE, on_delegate);
    t.insert(agents::MESSAGE_AGENT, on_message_agent);
    t.insert(crate::chat::org::MANAGE_AGENTS, on_manage_agents);
    t.insert(deferred::FIND_TOOLS, on_find_tools);
    t.insert(agents::NOTEBOOK_TOOL, on_notebook);
    t.insert(builtins::CANVAS, on_canvas);
    t.insert(sandbox::RUN_CODE, on_run_code);
    t.insert(terminal::START, on_terminal);
    t.insert(terminal::READ, on_terminal);
    t.insert(terminal::STOP, on_terminal);
    t.insert(crate::chat::webpage::BROWSER_ACT, on_browser_act);
    t.insert(crate::chat::webpage::BROWSER_VIEW, on_browser_view);
    t.insert(media::GENERATE_IMAGE, on_generate_image);
    #[cfg(feature = "media-extra")]
    t.insert(crate::chat::animation::MAKE_ANIMATION, on_make_animation);
    #[cfg(feature = "media-extra")]
    t.insert(crate::chat::videogen::GENERATE_VIDEO, on_generate_video);
    t.insert(builtins::NOTIFY, on_notify);
    t.insert(READ_TOOL_OUTPUT, on_read_tool_output);
    for name in builtins::NAMES {
        t.insert(name, on_builtin);
    }
    t.insert(builtins::VIDEO_EVIDENCE, on_video);
    t.insert(crate::chat::script_tools::CREATE_TOOL, on_create_tool);
    t.insert(crate::chat::script_tools::RUN_SCRIPT, on_run_script);
    t.insert(crate::chat::script_tools::PROMOTE_TOOL, on_promote_tool);
    #[cfg(feature = "self-improvement")]
    t.insert(crate::chat::proposals::PROPOSE_CHANGE, on_propose_change);
    t.insert(CONTEXT_STATUS, on_context_status);
    t.insert(super::fold::FOLD_CONTEXT, super::fold::on_fold_context);
    t.insert(crate::chat::script_tools::RETIRE_TOOL, on_retire_tool);
    t.insert(
        crate::chat::script_tools::REQUEST_CAPABILITY,
        on_request_capability,
    );
    t.insert(UNLOAD_TOOLS, on_unload_tools);
    t
}

/// The handler for `name`, if the engine runs that tool itself.
pub(in crate::chat::turn::engine) fn find(name: &str) -> Option<Handler> {
    static TABLE: OnceLock<HashMap<&'static str, Handler>> = OnceLock::new();
    TABLE.get_or_init(table).get(name).copied()
}

fn running_routine(r: &Runner<'_>) -> bool {
    r.host
        .chat_state()
        .part::<crate::chat::scheduled_runs::ScheduledRuns>()
        .attached(r.id)
}

#[allow(unused_variables, unused_mut)]
fn on_notify<'a>(
    r: &'a Runner<'a>,
    call: &'a ToolCall,
    arguments: Value,
    asked: bool,
) -> BoxFuture<'a, tools::Outcome> {
    Box::pin(async move {
        let name = call.function.name.as_str();
        let text = |k: &str| {
            arguments
                .get(k)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .chars()
                .take(240)
                .collect::<String>()
        };
        let title = text("title");
        if title.trim().is_empty() {
            return tools::Outcome::err("Give the notification a title.");
        }
        r.host.notify(&title, &text("body"));
        tools::Outcome::ok("Notification shown.")
    })
}

#[allow(unused_variables, unused_mut)]
fn on_read_tool_output<'a>(
    r: &'a Runner<'a>,
    call: &'a ToolCall,
    arguments: Value,
    asked: bool,
) -> BoxFuture<'a, tools::Outcome> {
    Box::pin(async move {
        let name = call.function.name.as_str();
        let call_id = arguments
            .get("call_id")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let offset = arguments.get("offset").and_then(Value::as_u64).unwrap_or(0) as usize;
        match read_tool_output(r.config_dir, r.id, call_id, offset) {
            Ok(text) => tools::Outcome {
                text,
                is_error: false,
            },
            Err(e) => tools::Outcome {
                text: e.to_string(),
                is_error: true,
            },
        }
    })
}

/// The arguments a built-in gets from the chat, never from the model: the chat to reply in, the
/// chat a saved fact or skill came from, and the chat's project and agent for scoped memory and
/// search.
fn set_hidden_arguments(r: &Runner<'_>, name: &str, arguments: &mut Value) {
    // A follow-up in this chat: the task needs to know which one.
    if name == builtins::SCHEDULE_TASK {
        if let Some(map) = arguments.as_object_mut() {
            map.insert("reply_in".into(), Value::String(r.id.to_string()));
        }
    }
    // A saved fact or skill keeps a link to the chat it came from.
    if name == builtins::REMEMBER || name == builtins::SAVE_SKILL {
        if let Some(map) = arguments.as_object_mut() {
            map.insert("conversation".into(), Value::String(r.id.to_string()));
        }
    }
    // Scoped memory and search: the chat's project and agent, which the model never chooses.
    if matches!(
        name,
        builtins::REMEMBER
            | builtins::FORGET
            | builtins::MEMORY_SEARCH
            | builtins::RECALL
            | builtins::SEARCH_CHATS
            | builtins::SEARCH_PROJECT
            | builtins::RULES_CHECK
            | builtins::PROPOSE_DECISION
            | builtins::LIST_TODOS
    ) || builtins::TODO_WRITES.contains(&name)
    {
        let project = store::load_conversation(r.config_dir, r.id)
            .ok()
            .and_then(|c| c.project_id);
        if let Some(map) = arguments.as_object_mut() {
            map.remove("_project");
            map.remove("_agent");
            if matches!(
                name,
                builtins::REMEMBER | builtins::FORGET | builtins::MEMORY_SEARCH | builtins::RECALL
            ) {
                map.insert("_facts_off".into(), serde_json::json!(r.request.facts_off));
            }
            if let Some(project) = project {
                map.insert("_project".into(), Value::String(project));
            }
            if let Some(agent) = r.agent {
                map.insert("_agent".into(), Value::String(agent.id.clone()));
            }
            // Project search leaves the asking chat out: it is already in the context.
            map.insert("_conversation".into(), Value::String(r.id.to_string()));
            // A proposed decision cites the user's message it answers.
            map.remove("_message");
            if name == builtins::PROPOSE_DECISION || builtins::TODO_WRITES.contains(&name) {
                if let Some(index) = store::load_conversation(r.config_dir, r.id)
                    .ok()
                    .and_then(|c| store::last_prompt(&c))
                {
                    map.insert("_message".into(), Value::from(index));
                }
            }
        }
    }
}

/// Tells the window a task list changed: the one the hidden `_project` names, the person's own
/// when it is empty.
fn tasks_changed(r: &Runner<'_>, arguments: &Value) {
    r.host.emit(ChatEvent::Tasks {
        conversation_id: r.id.to_string(),
        project_id: arguments
            .get("_project")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
    });
}

async fn note_call(r: &Runner<'_>, name: &str, arguments: &Value) -> tools::Outcome {
    let source = r
        .note_source
        .filter(|_| r.offered.iter().any(|t| t.name == name));
    if let (Some(source), Ok(chat)) = (source, store::load_conversation(r.config_dir, r.id)) {
        if let Some(value) = crate::chat::grounding::notes::run(
            r.host.chat_state(),
            r.config_dir,
            chat.project_id.as_deref(),
            source,
            name,
            arguments,
        )
        .await
        {
            return tools::Outcome::ok(value.to_string());
        }
    }
    tools::Outcome::err("Note unavailable or changed. Read the current revision before editing.")
}

async fn run_project_builtin(r: &Runner<'_>, name: &str, arguments: &Value) -> tools::Outcome {
    if name == builtins::RULES_CHECK {
        let Some(id) = arguments.get("_project").and_then(Value::as_str) else {
            return tools::Outcome::err("This chat is not in a project.");
        };
        return builtins::rules_check(r.config_dir, id, r.host.code_folders(), r.gate).await;
    }
    builtins::run_gated(r.config_dir, name, arguments, r.gate).await
}

#[allow(unused_variables, unused_mut)]
fn on_builtin<'a>(
    r: &'a Runner<'a>,
    call: &'a ToolCall,
    arguments: Value,
    asked: bool,
) -> BoxFuture<'a, tools::Outcome> {
    Box::pin(async move {
        let name = call.function.name.as_str();
        if name == builtins::SCHEDULE_TASK && running_routine(r) {
            return tools::Outcome::err("This routine is already running. Perform its task now.");
        }
        // Keep confidential content out of shared stores and web searches (R5.10).
        if r.gate.read_confidential()
            && matches!(
                name,
                builtins::REMEMBER
                    | builtins::KNOWLEDGE_WRITE
                    | builtins::PROPOSE_DECISION
                    | builtins::SAVE_SKILL
                    | builtins::WEB_SEARCH
                    | builtins::ADD_TODO
                    | builtins::UPDATE_TODO
                    | builtins::PROPOSE_TODOS
            )
        {
            return tools::Outcome::err(crate::chat::artifact_gate::KEPT_IN.to_string());
        }
        // Saved skills affect future chats: review and measure them, and ask even in Auto.
        let mut skill_scores = None;
        if name == builtins::SAVE_SKILL {
            match r.request.approval {
                ApprovalMode::Plan => {
                    return tools::Outcome {
                        text: "Plan mode changes nothing: describe the skill you would save."
                            .into(),
                        is_error: true,
                    }
                }
                mode if mode.unattended() => return tools::Outcome {
                    text:
                        "Nobody is watching this run to approve a new skill; describe it instead."
                            .into(),
                    is_error: true,
                },
                _ => {}
            }
            let draft = &arguments;
            skill_scores = match trial(r, |dir| async move {
                let outcome = builtins::run(&dir, name, draft).await;
                if outcome.is_error {
                    Err(ChatError::Invalid(outcome.text))
                } else {
                    Ok(())
                }
            })
            .await
            {
                Ok(scores) => scores,
                Err(why) => return tools::Outcome::err(why),
            };
            if !asked {
                let verdict = independent_review(
                    r,
                    &format!(
                        "You review a skill an AI assistant wrote for itself: instructions it will \
                         follow in every later chat where they apply. You did not write it. Check \
                         that it is general, correct, safe, and not a near copy of a common default.\n\n{}\n\n\
                         Reply with one line: SUPPORT: and a reason, or DOUBT: and a reason, under 25 words.",
                        serde_json::to_string_pretty(&arguments).unwrap_or_default()
                    ),
                )
                .await;
                let mut card = arguments.clone();
                if let Some(map) = card.as_object_mut() {
                    map.insert("review".into(), Value::String(verdict.clone()));
                    // The app's own test scores, or none.
                    map.remove("evals");
                    if let Some(scores) = &skill_scores {
                        map.insert("evals".into(), scores.clone());
                    }
                }
                let gate = ChatTool {
                    name: name.into(),
                    description: String::new(),
                    parameters: Value::Null,
                    connector_id: None,
                    tool_name: name.into(),
                    read_only: false,
                };
                if r.host.approve(&gate, &card, Some(&verdict)).await == ApprovalDecision::Deny {
                    return tools::Outcome {
                        text: "The user declined this skill. Do not save it again unless they ask."
                            .into(),
                        is_error: true,
                    };
                }
            }
        } else if builtins::effect(name) == builtins::Effect::Standing {
            if let Err(refused) = r
                .confirm_change(
                    name,
                    None,
                    &arguments,
                    asked,
                    "Plan mode changes nothing: describe what you would schedule, save or delete, and the user can switch modes to go ahead.",
                    "Nobody is watching this scheduled run to approve scheduling tasks, saving skills or deleting tasks; describe what you would have done instead.",
                )
                .await
            {
                return refused;
            }
        }
        if builtins::NOTE_TOOLS.contains(&name) {
            return note_call(r, name, &arguments).await;
        }
        let mut arguments = arguments;
        set_hidden_arguments(r, name, &mut arguments);
        let mut outcome = run_project_builtin(r, name, &arguments).await;
        if builtins::TODO_WRITES.contains(&name) && !outcome.is_error {
            tasks_changed(r, &arguments);
        }
        if name == builtins::PROPOSE_DECISION && !outcome.is_error {
            if let Some(project) = arguments.get("_project").and_then(Value::as_str) {
                r.host.emit(ChatEvent::Decisions {
                    conversation_id: r.id.to_string(),
                    project_id: project.to_string(),
                });
            }
        }
        if !outcome.is_error {
            outcome.text.push_str(&scores_note(&skill_scores));
        }
        // Attribution: this run used the skill it opened.
        if name == builtins::USE_SKILL && !outcome.is_error {
            if let Some(skill) = arguments.get("name").and_then(Value::as_str) {
                crate::chat::traces::attribute(r.config_dir, r.run, "skill", skill, true);
            }
        }
        // And the knowledge page it read.
        if name == builtins::KNOWLEDGE_READ && !outcome.is_error {
            let key = arguments.get("page").and_then(Value::as_str).unwrap_or("");
            let pages = crate::chat::knowledge::load(r.config_dir);
            if let Some(page) = crate::chat::knowledge::find(&pages, key) {
                crate::chat::traces::used(r.config_dir, "page", &page.id);
                crate::chat::traces::attribute(r.config_dir, r.run, "page", &page.id, true);
            }
        }
        outcome
    })
}

fn on_video<'a>(
    r: &'a Runner<'a>,
    call: &'a ToolCall,
    arguments: Value,
    asked: bool,
) -> BoxFuture<'a, tools::Outcome> {
    Box::pin(async move {
        if r.gate.read_confidential() {
            return tools::Outcome::err(crate::chat::artifact_gate::KEPT_IN);
        }
        if r.request.approval == ApprovalMode::Plan
            || (r.request.approval.unattended() && !tools::pauses_for_approval(&**r.host, r.id))
        {
            return tools::Outcome::err("Video retrieval needs an interactive approval.");
        }
        let Some(tool) = r
            .offered
            .iter()
            .find(|t| t.name == builtins::VIDEO_EVIDENCE)
        else {
            return tools::Outcome::err("Video analysis is unavailable.");
        };
        if !asked && r.host.approve(tool, &arguments, None).await == ApprovalDecision::Deny {
            return tools::Outcome::err("The user declined this video download. Do not retry.");
        }
        let url = arguments["url"].as_str().unwrap_or_default();
        match crate::chat::multimedia::video_evidence::collect(
            r.config_dir,
            url,
            arguments["frames"] == true,
        )
        .await
        {
            Ok((text, frames)) => {
                if !frames.is_empty() {
                    if let Ok(mut pending) =
                        r.host.chat_state().part::<results::VideoFrames>().lock()
                    {
                        pending.insert((r.id.to_owned(), call.id.to_string()), frames);
                    }
                }
                tools::Outcome::ok(text)
            }
            Err(e) => tools::Outcome::err(e.to_string()),
        }
    })
}

mod context_tools;
mod making;
mod ranking;
mod review;
mod team;
mod written_tools;
pub(in crate::chat::turn::engine) use context_tools::*;
use making::*;
pub(in crate::chat::turn::engine) use ranking::*;
pub(in crate::chat::turn::engine) use review::*;
use team::*;
use written_tools::*;
