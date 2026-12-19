//! One turn answered by an external coding agent (an ACP agent or an agent program) in place of a
//! model (R3.10). In a code task's chat the agent works in the task's worktree, resumes the session
//! the task kept for this chat and agent (else starts a new one with a summary of the chat, and
//! says so), and what it reported it spent is added to the task. Everything goes through the
//! [`Host`]: its events, and its permission requests through the same approval gate as the
//! engine's tools, which also marks the task "Precisa de ti" while the card waits. The drivers
//! (`models/acp.rs`, `models/agent_cli.rs`) know nothing of the chat or the task.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use chrono::Utc;
use log::{info, warn};
use rig_core::completion::Message;
use serde_json::Value;
use tokio::sync::watch;

use crate::chat::acp::{self, AcpAgent};
use crate::chat::agent_cli::{self, Cli};
use crate::chat::agent_process::{Resume, RunOutcome, RunSpec};
use crate::chat::code::{self, CodeTask, TaskState};
use crate::chat::engine::ChatEvent;
use crate::chat::error::ChatError;
use crate::chat::host::Host;
use crate::chat::store::{self, Conversation};
use crate::tools::registry::ApprovalDecision;

/// An agent that answers in place of a model.
pub(in crate::chat) enum External {
    Acp(AcpAgent),
    Cli(&'static Cli),
}

impl External {
    /// The external agent a model reference names, if it is one.
    pub(in crate::chat) fn find(config_dir: &Path, reference: &str) -> Option<Self> {
        acp::find(config_dir, reference)
            .map(Self::Acp)
            .or_else(|| agent_cli::find(reference).map(Self::Cli))
    }

    fn name(&self) -> &str {
        match self {
            Self::Acp(a) => &a.name,
            Self::Cli(c) => c.name,
        }
    }
}

/// The notice for a session that could not go on (design D3). The page lists these sentences
/// (`chat/code-tasks.ts`), so they are translated.
fn fallback_notice(name: &str, resume: Resume) -> Option<String> {
    match resume {
        Resume::Unsupported => Some(format!(
            "{name} cannot resume sessions, so it started a new one with a summary of this chat."
        )),
        Resume::Failed => Some(format!(
            "{name} could not resume its earlier session, so it started a new one with a summary of this chat."
        )),
        Resume::New | Resume::Resumed => None,
    }
}

/// Where the agent works: the task's worktree, which must be there; else the chat's folder, else
/// a folder of its own for this conversation.
fn working_folder(
    config_dir: &Path,
    conversation: &Conversation,
    task: Option<&CodeTask>,
) -> Result<PathBuf, ChatError> {
    if let Some(task) = task {
        let dir = PathBuf::from(&task.worktree);
        return if dir.is_dir() {
            Ok(dir)
        } else {
            Err(ChatError::Invalid(
                "The task's folder is missing; restore the task.".into(),
            ))
        };
    }
    if let Some(dir) = conversation
        .workdir
        .as_deref()
        .filter(|d| Path::new(d).is_dir())
    {
        return Ok(PathBuf::from(dir));
    }
    let dir = store::chat_dir(config_dir)
        .join("agent-runs")
        .join(&conversation.id);
    std::fs::create_dir_all(&dir).map_err(ChatError::internal)?;
    Ok(dir)
}

/// Runs the turn with `agent` (named by `reference`); returns whether it was cancelled. The
/// user's message is already in the conversation.
pub(in crate::chat) async fn run(
    host: &Arc<dyn Host>,
    config_dir: &Path,
    mut conversation: Conversation,
    reference: &str,
    agent: External,
    cancel: watch::Receiver<bool>,
) -> Result<bool, ChatError> {
    let id = conversation.id.clone();
    let name = agent.name().to_string();
    let prompt = agent_cli::prompt(&conversation);
    if prompt.full.trim().is_empty() {
        return Err(ChatError::Invalid("There is nothing to send.".into()));
    }
    let task = code::task_of(config_dir, &conversation).filter(|t| t.state == TaskState::Active);
    let cwd = working_folder(config_dir, &conversation, task.as_ref())?;
    let stored = task
        .as_ref()
        .and_then(|t| code::agent_session(t, &id, reference))
        .map(|s| s.session_id.clone())
        .filter(|s| !s.is_empty());
    info!("running {name} in {}", cwd.display());

    let mut text = String::new();
    let outcome = match &agent {
        External::Acp(a) => {
            let program = acp::program(a)?;
            let spec = RunSpec {
                program: &program,
                args: &a.args,
                cwd: &cwd,
                prompt: &prompt,
                resume: stored.as_deref(),
            };
            let auth_cancel = cancel.clone();
            let mut plan = None;
            acp::drive(
                spec,
                |event| {
                    let mut append = |t: String| {
                        text.push_str(&t);
                        ChatEvent::Text {
                            conversation_id: id.clone(),
                            text: t,
                        }
                    };
                    let event = match event {
                        acp::Event::Text(t) => append(t),
                        acp::Event::Plan(steps) => {
                            let title = plan.get_or_insert_with(|| {
                                crate::chat::ui_language::shown_text(config_dir)("Plan")
                            });
                            append(format!("\n\n**{title}**{steps}"))
                        }
                        acp::Event::Thought(t) => ChatEvent::Reasoning {
                            conversation_id: id.clone(),
                            text: t,
                        },
                        acp::Event::Tool(title, input) => {
                            record_tool(config_dir, &id, &name, &title, &input);
                            ChatEvent::Notice {
                                conversation_id: id.clone(),
                                text: format!("{name}: {title}"),
                            }
                        }
                    };
                    host.emit(event);
                },
                |params| permit(host, config_dir, &id, a, params),
                |methods| sign_in(host, &id, &a.name, methods, auth_cancel.clone()),
                cancel,
            )
            .await?
        }
        External::Cli(cli) => {
            let program = agent_cli::program(cli)?;
            let spec = RunSpec {
                program: &program,
                args: &[],
                cwd: &cwd,
                prompt: &prompt,
                resume: stored.as_deref(),
            };
            let mut outcome = agent_cli::drive(
                cli,
                spec,
                |t| {
                    text.push_str(&t);
                    host.emit(ChatEvent::Text {
                        conversation_id: id.clone(),
                        text: t,
                    });
                },
                cancel,
            )
            .await?;
            // A program with no sessions starts over on every turn after the first.
            if !agent_cli::can_resume(cli) && prompt.full != prompt.latest {
                outcome.resume = Resume::Unsupported;
            }
            outcome
        }
    };
    if let Some(task) = &task {
        keep(host, config_dir, task, &id, reference, &name, &outcome);
    }
    let cancelled = outcome.stop == "cancelled";
    if !cancelled && text.trim().is_empty() {
        warn!("{name} gave no answer (stop: {})", outcome.stop);
        return Err(ChatError::Invalid(format!(
            "{name} gave no answer ({}).",
            outcome.stop
        )));
    }
    if !text.trim().is_empty() {
        conversation
            .messages
            .push(Message::assistant(text.trim_end().to_string()));
        conversation
            .times
            .push((conversation.messages.len() - 1, Utc::now()));
        conversation.updated_at = Utc::now();
        store::save_conversation(config_dir, &conversation)?;
    }
    Ok(cancelled)
}

/// An external agent's tool call in the activity log (R6.11): the agent, the call's title and
/// its input, masked like every entry. Its result stays with the agent.
fn record_tool(config_dir: &Path, conversation: &str, agent: &str, title: &str, input: &Value) {
    use crate::chat::audit::{Entry, Kind, Outcome};
    crate::chat::audit::record(
        config_dir,
        Entry {
            agent: Some(agent.to_string()),
            arguments: if input.is_null() {
                String::new()
            } else {
                input.to_string()
            },
            ..Entry::new(Kind::ExternalTool, Outcome::Started, conversation, title)
        },
    );
}

async fn sign_in(
    host: &Arc<dyn Host>,
    id: &str,
    name: &str,
    options: Vec<String>,
    mut cancel: watch::Receiver<bool>,
) -> Option<usize> {
    let call_id = format!("acp-auth:{}", uuid::Uuid::new_v4());
    let state = host.chat_state();
    let answer = state.ask(&call_id);
    host.emit(ChatEvent::Question {
        conversation_id: id.into(),
        call_id: call_id.clone(),
        question: name.into(),
        options,
    });
    let choice = tokio::select! {
        result = answer => result.ok().and_then(|s| s.parse().ok()),
        () = crate::chat::agent_process::wait_cancel(&mut cancel) => None,
        () = tokio::time::sleep(crate::chat::approval::APPROVAL_WAIT) => None,
    };
    state.forget_question(&call_id);
    // Close the question in every view and clear the task's waiting badge.
    host.emit(ChatEvent::ToolEnd {
        conversation_id: id.into(),
        call_id,
        output: String::new(),
        is_error: false,
        widget: None,
    });
    choice
}

/// Asks the user about an ACP permission request, through the host's gate.
async fn permit(
    host: &Arc<dyn Host>,
    dir: &Path,
    chat: &str,
    agent: &AcpAgent,
    params: Value,
) -> ApprovalDecision {
    use crate::chat::grants;
    use sha2::{Digest, Sha256};
    let agent_name = &agent.name;
    let title = params["toolCall"]["title"]
        .as_str()
        .unwrap_or("an action")
        .to_string();
    let gate = cortex_kernel::tool::ChatTool {
        name: title.clone(),
        description: String::new(),
        parameters: Value::Null,
        connector_id: Some(agent_name.to_string()),
        tool_name: title,
        read_only: false,
    };
    let input = &params["toolCall"];
    let once_only = input["title"].as_str().is_none_or(|s| s.trim().is_empty())
        || cortex_kernel::approval::risk(&gate, input).is_some()
        || cortex_kernel::approval::sends_or_pays(&gate.name).is_some();
    // Keep launch arguments and raw input out of grant names. A replacement command,
    // changed input or different target must ask again, even under the same title.
    let mut action = input.clone();
    if let Some(obj) = action.as_object_mut() {
        obj.remove("toolCallId");
    }
    let digest = Sha256::digest(serde_json::json!([agent, action]).to_string());
    let key = format!("acp/{}: {} {digest:x}", agent.id, gate.name);
    if !once_only && grants::allowed(dir, chat, &key) {
        return ApprovalDecision::Always;
    }
    let why = crate::chat::approval::Why {
        agent: Some(agent_name.to_string()),
        once_only,
        ..Default::default()
    };
    let decision = host.approve_why(&gate, input, &why).await;
    if decision == ApprovalDecision::Always {
        if once_only {
            return ApprovalDecision::Once;
        }
        grants::grant(dir, chat, &key, Some(agent_name));
    }
    decision
}

/// Keeps the run's session and usage in the task, and says when the session started over.
fn keep(
    host: &Arc<dyn Host>,
    config_dir: &Path,
    task: &CodeTask,
    conversation: &str,
    reference: &str,
    name: &str,
    outcome: &RunOutcome,
) {
    let run = code::AgentRun {
        conversation,
        agent: reference,
        name,
        session: outcome.session.as_deref(),
        resume: outcome.resume,
        reported: &outcome.reported,
    };
    if let Err(e) = code::record_agent_run(config_dir, &task.id, &run) {
        warn!("could not keep the agent's session in the task: {e}");
    }
    if let Some(text) = fallback_notice(name, outcome.resume) {
        host.emit(ChatEvent::Notice {
            conversation_id: conversation.to_string(),
            text,
        });
    }
}

#[cfg(test)]
mod tests;
