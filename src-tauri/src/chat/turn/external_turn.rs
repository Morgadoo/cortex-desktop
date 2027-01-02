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
use crate::chat::agent_process::{self, profile, Resume, RunOutcome, RunSpec};
use crate::chat::code::{self, CodeTask, TaskState};
use crate::chat::engine::{ChatEvent, TurnRequest};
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

    /// Only interactive turns using a known program can receive a provider grant.
    fn launch(&self, interactive: bool) -> Result<(PathBuf, &[String], bool), ChatError> {
        Ok(match self {
            Self::Acp(a) => (acp::program(a)?, &a.args, interactive && a.detected),
            Self::Cli(cli) => (agent_cli::program(cli)?, &[], interactive),
        })
    }
}

/// Only login sessions may survive a turn. A provider grant cannot load a login
/// session or leave one behind for a later login or grant.
#[derive(Clone, Copy)]
enum Sessions {
    Login,
    Provider,
}

impl Sessions {
    fn begin(
        provider: bool,
        task: Option<&CodeTask>,
        config_dir: &Path,
        chat: &str,
        agent: &str,
    ) -> Result<Self, ChatError> {
        if !provider {
            return Ok(Self::Login);
        }
        // An error or forced cancellation can bypass keep() after the child
        // receives history. Fail before launch if the old login cannot be cleared.
        if let Some(task) = task {
            task.invalidate_agent_login(config_dir, chat, agent)?;
        }
        Ok(Self::Provider)
    }

    fn stored<'a>(self, task: Option<&'a CodeTask>, chat: &str, agent: &str) -> Option<&'a str> {
        match self {
            Self::Provider => None,
            Self::Login => code::agent_session(task?, chat, agent)
                .map(|s| s.session_id.as_str())
                .filter(|s| !s.is_empty()),
        }
    }

    fn finish(self, outcome: &mut RunOutcome) {
        if matches!(self, Self::Provider) {
            outcome.session = None;
            outcome.resume = Resume::New;
        }
    }
}

/// The agent turned a resumed session down without saying it is gone. The chat is not sent again
/// on its own; the user's next message opens a new session with it.
const RESUME_REFUSED: &str =
    "The agent could not pick up where it left off. Send your message again and it starts over with this chat.";

/// The notice for a session that could not go on (design D3). The page lists these sentences
/// (`chat/task-agent.ts`), so they are translated.
fn fallback_notice(name: &str, resume: Resume) -> Option<String> {
    match resume {
        Resume::Unsupported => Some(format!(
            "{name} cannot pick up where it left off, so it started again with a summary of this chat."
        )),
        Resume::Failed => Some(format!(
            "{name} could not pick up where it left off, so it started again with a summary of this chat."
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

/// Runs the turn with `agent` (named by `request.model`); returns whether it was cancelled. The
/// user's message is already in the conversation.
pub(in crate::chat) async fn run(
    host: &Arc<dyn Host>,
    config_dir: &Path,
    mut conversation: Conversation,
    (request, run): (&TurnRequest, &str),
    agent: External,
    mut cancel: watch::Receiver<bool>,
) -> Result<bool, ChatError> {
    if *cancel.borrow() {
        return Ok(true);
    }
    let reference = request.model.as_str();
    // Routines share the desktop ChatState. An interactive grant cannot authorize them.
    let interactive = !request.approval.unattended() && request.unwatched.is_none();
    let (id, name) = (conversation.id.clone(), agent.name().to_string());
    let prompt = agent_cli::prompt(&conversation);
    if prompt.full.trim().is_empty() {
        return Err(ChatError::Invalid("There is nothing to send.".into()));
    }
    let task = code::task_of(config_dir, &conversation).filter(|t| t.state == TaskState::Active);
    let cwd = working_folder(config_dir, &conversation, task.as_ref())?;
    let (program, args, eligible) = agent.launch(interactive)?;
    let lookup = profile::resolve(host.chat_state(), config_dir, reference, &program, eligible);
    let Some(access) = agent_process::unless_cancelled(&mut cancel, lookup).await else {
        return Ok(true);
    };
    if *cancel.borrow() {
        return Ok(true);
    }
    let access = access?;
    let sessions = Sessions::begin(access.is_some(), task.as_ref(), config_dir, &id, reference)?;
    let spec = RunSpec {
        access: access.as_ref(),
        pass: &crate::chat::connect::program_pass(config_dir),
        program: &program,
        args,
        cwd: &cwd,
        prompt: &prompt,
        resume: sessions.stored(task.as_ref(), &id, reference),
    };
    info!("running {name} in {}", cwd.display());
    crate::chat::engine::saving::all(host, request, &conversation, &cancel).await;
    if *cancel.borrow() {
        return Ok(true);
    }

    let mut text = String::new();
    let ran = match &agent {
        External::Acp(a) => {
            let auth_cancel = cancel.clone();
            let mut plan = None;
            let drive = acp::drive(
                spec,
                |event| {
                    if *auth_cancel.borrow() {
                        return;
                    }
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
                |asked| {
                    permit_until_cancelled(host, config_dir, request, a, asked, auth_cancel.clone())
                },
                |methods| sign_in(host, request, &a.name, methods, auth_cancel.clone()),
                cancel.clone(),
            );
            drive_acp(drive, &mut cancel).await
        }
        External::Cli(cli) => {
            let mut outcome = agent_cli::drive(
                cli,
                spec,
                |t| {
                    if *cancel.borrow() {
                        return;
                    }
                    text.push_str(&t);
                    host.emit(ChatEvent::Text {
                        conversation_id: id.clone(),
                        text: t,
                    });
                },
                cancel.clone(),
            )
            .await;
            // A program with no sessions starts over on every turn after the first.
            if let Ok(outcome) = &mut outcome {
                if !agent_cli::can_resume(cli) && prompt.full != prompt.latest {
                    outcome.resume = Resume::Unsupported;
                }
            }
            outcome.map(Some)
        }
    };
    let mut outcome = match ran {
        Ok(Some(outcome)) => outcome,
        Ok(None) => {
            keep_text(config_dir, &mut conversation, &text)?;
            return Ok(true);
        }
        Err(e) => {
            // What it had said by then is on screen, and stays in the chat.
            keep_text(config_dir, &mut conversation, &text)?;
            let resumed = task
                .as_ref()
                .filter(|_| spec.resume.is_some() && text.trim().is_empty());
            let error = agent_process::signed_out_of(&name, &e).unwrap_or(e);
            return Err(resume_error(error, resumed, config_dir, &id, reference));
        }
    };
    sessions.finish(&mut outcome);
    drop(access);
    let cost = match &task {
        Some(task) => keep(host, config_dir, task, &id, reference, &name, &outcome),
        None => code::run_cost(&outcome.reported, None),
    };
    // Another currency cannot join the sum.
    let dollars = cost.filter(|c| c.currency == "USD").map(|c| c.amount);
    crate::chat::traces::reported(config_dir, run, outcome.reported.tokens, dollars);
    finish_reply(config_dir, &mut conversation, &text, &name, &outcome.stop)
}

fn finish_reply(
    config_dir: &Path,
    conversation: &mut Conversation,
    text: &str,
    name: &str,
    stop: &str,
) -> Result<bool, ChatError> {
    let cancelled = stop == "cancelled";
    if !cancelled && text.trim().is_empty() {
        // ACP stop reasons are arbitrary child output, including on login-only turns.
        warn!("{name} gave no answer.");
        return Err(ChatError::Invalid(format!("{name} gave no answer.")));
    }
    keep_text(config_dir, conversation, text)?;
    Ok(cancelled)
}

/// Saves what the agent said in the chat, if it said anything.
fn keep_text(
    config_dir: &Path,
    conversation: &mut Conversation,
    text: &str,
) -> Result<(), ChatError> {
    if text.trim().is_empty() {
        return Ok(());
    }
    conversation
        .messages
        .push(Message::assistant(text.trim_end().to_string()));
    conversation
        .times
        .push((conversation.messages.len() - 1, Utc::now()));
    conversation.updated_at = Utc::now();
    store::save_conversation(config_dir, conversation)?;
    Ok(())
}

/// Drops the session of a task whose resumed turn the agent turned down before answering:
/// otherwise every later turn would resume the same lost session.
fn resume_error(
    error: ChatError,
    resumed: Option<&CodeTask>,
    config_dir: &Path,
    chat: &str,
    agent: &str,
) -> ChatError {
    let Some(task) = resumed.filter(|_| agent_process::turned_down(&error)) else {
        return error;
    };
    warn!("{agent} could not go on with its session.");
    match task.invalidate_agent_login(config_dir, chat, agent) {
        Ok(()) => ChatError::Invalid(RESUME_REFUSED.into()),
        Err(e) => e,
    }
}

/// Bound the entire ACP exchange, including blocked stdin writes and child exit.
/// Give the driver time to send session/cancel and clean up its sign-in question;
/// dropping the future then kills a child that is still stuck.
async fn drive_acp(
    drive: impl std::future::Future<Output = Result<RunOutcome, ChatError>>,
    cancel: &mut watch::Receiver<bool>,
) -> Result<Option<RunOutcome>, ChatError> {
    use std::time::Duration;
    if *cancel.borrow() {
        return Ok(None);
    }
    tokio::pin!(drive);
    let result = tokio::select! {
        biased;
        () = agent_process::wait_cancel(cancel) => {
            match tokio::time::timeout(Duration::from_secs(1), &mut drive).await {
                Ok(result) => result,
                Err(_) => return Ok(None),
            }
        }
        () = tokio::time::sleep(Duration::from_secs(30 * 60)) => {
            Err(ChatError::Invalid("The agent ran for 30 minutes and was stopped.".into()))
        }
        result = &mut drive => result,
    };
    if *cancel.borrow() {
        // Keep usage and the login session when the driver acknowledged cancellation.
        Ok(result.ok().filter(|outcome| outcome.stop == "cancelled"))
    } else {
        result.map(Some)
    }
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

// The outer deadline can drop a pending sign-in before its own timeout fires.
struct SignInQuestion<'a> {
    host: &'a dyn Host,
    conversation: &'a str,
    call_id: String,
}

impl Drop for SignInQuestion<'_> {
    fn drop(&mut self) {
        self.host.chat_state().forget_question(&self.call_id);
        self.host.emit(ChatEvent::ToolEnd {
            conversation_id: self.conversation.into(),
            call_id: std::mem::take(&mut self.call_id),
            output: String::new(),
            is_error: false,
            widget: None,
        });
    }
}

/// Whether nobody can answer the program's questions in this turn.
fn nobody(host: &Arc<dyn Host>, request: &TurnRequest) -> bool {
    let waits = || host.waits_for_approval(&request.conversation_id);
    !host.can_answer() || (request.approval.unattended() && !waits())
}

async fn sign_in(
    host: &Arc<dyn Host>,
    request: &TurnRequest,
    name: &str,
    options: Vec<String>,
    mut cancel: watch::Receiver<bool>,
) -> Option<usize> {
    let id = request.conversation_id.as_str();
    if nobody(host, request) || *cancel.borrow() {
        return None;
    }
    let question = SignInQuestion {
        host: host.as_ref(),
        conversation: id,
        call_id: format!("acp-auth:{}", uuid::Uuid::new_v4()),
    };
    let answer = host.chat_state().ask(&question.call_id);
    host.emit(ChatEvent::Question {
        conversation_id: id.into(),
        call_id: question.call_id.clone(),
        question: name.into(),
        options,
    });
    tokio::select! {
        biased;
        () = crate::chat::agent_process::wait_cancel(&mut cancel) => None,
        result = answer => result.ok().and_then(|s| s.parse().ok()),
        () = tokio::time::sleep(crate::chat::approval::APPROVAL_WAIT) => None,
    }
}

/// Do not start a new approval or save a late Always decision during shutdown.
async fn permit_until_cancelled(
    host: &Arc<dyn Host>,
    dir: &Path,
    request: &TurnRequest,
    agent: &AcpAgent,
    params: Value,
    mut cancel: watch::Receiver<bool>,
) -> ApprovalDecision {
    if *cancel.borrow() {
        return ApprovalDecision::Deny;
    }
    let chat = &request.conversation_id;
    let decision = permit(host, dir, chat, agent, params, nobody(host, request));
    agent_process::unless_cancelled(&mut cancel, decision)
        .await
        .unwrap_or(ApprovalDecision::Deny)
}

/// Asks the user about an ACP permission request, through the host's gate; refused at once where
/// `nobody` can answer.
async fn permit(
    host: &Arc<dyn Host>,
    dir: &Path,
    chat: &str,
    agent: &AcpAgent,
    params: Value,
    nobody: bool,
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
    use cortex_kernel::approval::{risk, sends_or_pays, Outbound, SAYS_NOTHING};
    let unsaid = input["title"].as_str().is_none_or(|s| s.trim().is_empty());
    let reasons: Vec<&'static str> = [
        unsaid.then_some(SAYS_NOTHING),
        risk(&gate, input),
        sends_or_pays(&gate.name).map(Outbound::why),
    ]
    .into_iter()
    .flatten()
    .collect();
    let once_only = !reasons.is_empty();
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
    if nobody {
        host.leaves_out(chat, crate::chat::scheduled_runs::StepLeftOut::Protected);
        return ApprovalDecision::Deny;
    }
    let why = crate::chat::approval::Why {
        agent: Some(agent_name.to_string()),
        reasons,
        lasting: once_only,
        once_only,
        ..Default::default()
    };
    // The host normally clears the waiting badge when the answer arrives.
    // Balance it here if cancellation or the driver deadline drops that wait.
    struct Waiting<'a>(Option<&'a dyn Host>);
    impl Drop for Waiting<'_> {
        fn drop(&mut self) {
            if let Some(host) = self.0 {
                host.waiting(None);
            }
        }
    }
    let mut waiting = Waiting(Some(host.as_ref()));
    let decision = cortex_tools::progress::waits(host.approve(&gate, input, &why)).await;
    waiting.0 = None;
    if decision == ApprovalDecision::Always {
        if once_only {
            return ApprovalDecision::Once;
        }
        grants::grant(dir, chat, &key, Some(agent_name));
    }
    decision
}

/// Keeps the run's session and usage in the task, and says when the session started over. What the
/// run cost, when that is known.
fn keep(
    host: &Arc<dyn Host>,
    config_dir: &Path,
    task: &CodeTask,
    conversation: &str,
    reference: &str,
    name: &str,
    outcome: &RunOutcome,
) -> Option<agent_process::Cost> {
    let run = code::AgentRun {
        conversation,
        agent: reference,
        name,
        session: outcome.session.as_deref(),
        resume: outcome.resume,
        reported: &outcome.reported,
    };
    let cost = code::record_agent_run(config_dir, &task.id, &run)
        .inspect_err(|e| warn!("could not keep the agent's session in the task: {e}"));
    if let Some(text) = fallback_notice(name, outcome.resume) {
        host.emit(ChatEvent::Notice {
            conversation_id: conversation.to_string(),
            text,
        });
    }
    cost.ok().flatten()
}

#[cfg(test)]
mod tests;
