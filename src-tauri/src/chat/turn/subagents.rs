//! Sub-agents: independent workers the main assistant hands parts of a task to.
//!
//! The orchestrator-worker pattern, for context isolation and parallelism. Each worker starts
//! from a clean context holding only its task, uses a subset of its parent's tools,
//! and returns a condensed report, so the main conversation receives a few hundred words per
//! task instead of every page a worker read. Workers run concurrently, can't ask the user
//! anything and can't delegate further.

use crate::chat::error::ChatError;
use crate::chat::events::RunStatus;
use std::path::Path;
use std::sync::{Arc, Mutex};

use futures::future::join_all;
use futures::FutureExt;
use rig_core::completion::Message;
use rig_core::operation::Completion;
use rig_core::DynModel;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::chat::artifact_gate::{Gate, Handed};
use crate::chat::engine::{ChatEvent, TurnRequest};
use crate::chat::host::Host;
use crate::chat::tools::{ApprovalMode, ChatTool};
use crate::chat::turn::shared_budget::SharedBudget;
use crate::chat::{builtins, context, store};
use crate::tools::session_scope::SessionScope;

mod failure;
mod offered;
mod transcript;
use failure::{row_reason, said_plainly};
pub(in crate::chat::turn) use offered::{task_tools, worker_tools};
use transcript::{save_transcript, STEP_OUTPUT_CHARS};
pub(crate) use transcript::{transcript, Step};

/// Tool calls a worker may make before it must report.
pub const MAX_WORKER_STEPS: usize = 8;
/// Workers per `delegate` call.
pub const MAX_TASKS: usize = 5;
/// Characters of a worker's report passed back to the main conversation.
pub const MAX_REPORT_CHARS: usize = 6_000;

#[derive(Debug, Clone, Deserialize)]
pub struct Task {
    pub title: String,
    pub instructions: String,
    /// The agent to hand the task to, by name; a generic worker when absent.
    #[serde(default)]
    pub agent: Option<String>,
    /// The tools this task needs, by name, from those workers may use; all of them when empty.
    #[serde(default)]
    pub tools: Vec<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Report {
    pub title: String,
    /// `Done` or `Failed`.
    pub status: RunStatus,
    pub report: String,
    pub steps: usize,
}

/// How a `delegate` call's tasks run (LobeHub's agent group modes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// All at once, each on its own.
    Parallel,
    /// One after another, each seeing what the earlier ones reported.
    Sequential,
    /// All at once, then a second round where each answers the others' reports.
    Debate,
}

impl Mode {
    pub fn parse(args: &Value) -> Mode {
        match args.get("mode").and_then(Value::as_str).unwrap_or_default() {
            "sequential" => Mode::Sequential,
            "debate" => Mode::Debate,
            _ => Mode::Parallel,
        }
    }
}

/// The task as the next member sees it, with what the earlier ones reported.
pub(in crate::chat::turn) fn after(task: &Task, earlier: &[Report]) -> Task {
    if earlier.is_empty() {
        return task.clone();
    }
    let notes: Vec<String> = earlier
        .iter()
        .map(|r| format!("### {}\n{}", r.title, r.report.trim()))
        .collect();
    Task {
        instructions: format!(
            "{}\n\nWhat the members before you reported (build on it; do not repeat it):\n\n{}",
            task.instructions,
            notes.join("\n\n")
        ),
        ..task.clone()
    }
}

/// A member's second-round task in a debate: the others' first answers, to answer.
pub(in crate::chat::turn) fn rebuttal(task: &Task, own: usize, first: &[Report]) -> Task {
    let others: Vec<String> = first
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != own)
        .map(|(_, r)| format!("### {}\n{}", r.title, r.report.trim()))
        .collect();
    Task {
        title: format!("Round 2 · {}", task.title),
        instructions: format!(
            "{}\n\nYou answered this already. Here are the other members' answers:\n\n{}\n\nReply with where you agree, where you disagree and why, and your revised answer. Keep what you still hold; change what they convinced you of.",
            task.instructions,
            others.join("\n\n")
        ),
        agent: task.agent.clone(),
        tools: task.tools.clone(),
    }
}

pub(in crate::chat::turn) fn parse_tasks(args: &Value) -> Result<Vec<Task>, ChatError> {
    let tasks: Vec<Task> =
        serde_json::from_value(args.get("tasks").cloned().unwrap_or(Value::Null))
            .map_err(|_| "`tasks` must be a list of {title, instructions}.".to_string())
            .map_err(ChatError::Invalid)?;
    if tasks.is_empty() {
        return Err(ChatError::Invalid("Give at least one task.".into()));
    }
    if tasks.len() > MAX_TASKS {
        return Err(ChatError::Invalid(format!(
            "At most {MAX_TASKS} tasks at once."
        )));
    }
    Ok(tasks)
}

fn worker_preamble(task: &Task, agent: Option<&crate::chat::agents::Agent>) -> String {
    let persona = agent.map_or(String::new(), |a| {
        format!(
            "You are {}, an agent with this role: {}\n\n{}{}\n\n",
            a.label(),
            a.description.trim(),
            a.role_prompt(),
            a.instructions.trim()
        )
    });
    persona
        + &format!(
        "You are a research worker helping another assistant. Complete exactly this task, then \
         stop:\n\n## {}\n{}\n\nUse the tools to find what the task needs; prefer primary and \
         official sources and open the most promising results. You cannot ask questions, so \
         make reasonable assumptions and say which. Finish with a report of at most 300 words: \
         the findings first, then key facts and figures, then the URLs you relied on. Today is {}.",
        task.title,
        task.instructions,
        chrono::Utc::now().format("%B %-d, %Y")
    )
}

/// Whether a worker's last message is a report, not nothing or a tool call written as text.
fn is_report(text: &str) -> bool {
    let text = text.trim();
    text.split_whitespace().count() >= 8
        && crate::chat::engine::classify(text, &[], crate::chat::engine::Edit::None, None)
            == crate::chat::engine::Finish::Verified
}

fn short(text: &str, max: usize) -> String {
    let text: String = crate::support::text::clip(text, max);
    text.trim().to_string()
}

/// One line saying what a worker is doing, from a tool call's name and arguments.
fn activity_of(name: &str, args: &Value, ui_text: &dyn Fn(&str) -> String) -> String {
    let detail = ["query", "url", "path"]
        .iter()
        .find_map(|k| args.get(*k).and_then(Value::as_str))
        .unwrap_or_default();
    let what = match name {
        builtins::WEB_SEARCH => ui_text("Searching"),
        "browser__navigate" | "browser__fetch" => ui_text("Reading"),
        "filesystem__fs_search" => ui_text("Searching files"),
        "filesystem__fs_read" => ui_text("Reading file"),
        builtins::USE_SKILL => ui_text("Loading skill"),
        // The tool's own name would say nothing to the person.
        _ => return ui_text("Working"),
    };
    format!("{what} {}", short(detail, 80)).trim().to_string()
}

/// A worker's turn, as the engine runs it: progress goes to the parent chat's sub-agent row, the
/// tool steps to the transcript, and everything else (data, models, approvals) is the parent's.
struct WorkerHost {
    ui_text: Box<dyn Fn(&str) -> String + Send + Sync>,
    parent: Arc<dyn Host>,
    scope: SessionScope,
    state: crate::chat::ChatState,
    conversation_id: String,
    call_id: String,
    index: usize,
    title: String,
    steps: Mutex<Vec<Step>>,
    /// What the row says it is doing, to go back to once a retry ends.
    doing: Mutex<String>,
    /// What the parent turn has left, shared with the batch's other workers.
    shared: Arc<SharedBudget>,
    /// The agent it runs as, named on its cards; the parent's when it is a generic worker.
    agent: Mutex<Option<String>>,
}

impl WorkerHost {
    fn progress(&self, status: RunStatus, activity: String) {
        self.parent.emit(ChatEvent::Subagent {
            conversation_id: self.conversation_id.clone(),
            call_id: self.call_id.clone(),
            index: self.index,
            title: self.title.clone(),
            status,
            activity,
        });
    }

    /// Shows what the worker does now, and keeps it.
    fn doing(&self, activity: String) {
        self.doing
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone_from(&activity);
        self.progress(RunStatus::Running, activity);
    }

    fn steps(&self) -> std::sync::MutexGuard<'_, Vec<Step>> {
        self.steps.lock().unwrap_or_else(|p| p.into_inner())
    }
}

#[async_trait::async_trait]
impl Host for WorkerHost {
    fn config_dir(&self) -> Result<std::path::PathBuf, ChatError> {
        self.parent.config_dir()
    }

    fn emit(&self, event: ChatEvent) {
        match event {
            ChatEvent::ToolStart {
                name, arguments, ..
            } => {
                self.doing(activity_of(&name, &arguments, &self.ui_text));
                self.steps().push(Step {
                    kind: "call".into(),
                    tool: name,
                    input: arguments.to_string(),
                    output: String::new(),
                    is_error: false,
                });
            }
            // The person waits for the worker too: its row says why nothing moves.
            ChatEvent::Retrying {
                reason,
                attempt,
                attempts,
                until,
                since,
                ..
            } => self.progress(
                RunStatus::Running,
                reason.words(&self.ui_text, attempt, attempts, since, until),
            ),
            ChatEvent::RetryEnded { .. } => {
                let doing = self.doing.lock().unwrap_or_else(|p| p.into_inner()).clone();
                self.progress(RunStatus::Running, doing);
            }
            // Each call's cost joins the parent's total as it completes, and the window shows it.
            ChatEvent::Usage {
                conversation_id,
                usage,
                ..
            } => self.parent.emit(ChatEvent::Usage {
                usage: self.shared.record(&conversation_id, &usage),
                conversation_id: self.conversation_id.clone(),
                context_window: self.shared.window,
            }),
            ChatEvent::ToolEnd {
                output, is_error, ..
            } => {
                if let Some(step) = self
                    .steps()
                    .iter_mut()
                    .rev()
                    .find(|s| s.kind == "call" && s.output.is_empty())
                {
                    step.output = short(&output, STEP_OUTPUT_CHARS);
                    step.is_error = is_error;
                }
            }
            _ => {}
        }
    }

    fn chat_state(&self) -> &crate::chat::ChatState {
        &self.state
    }

    fn parent_scope(&self) -> Option<&SessionScope> {
        Some(&self.scope)
    }

    /// What a worker reads counts for its parent's webhook.
    fn webhook_turn(&self) -> Option<&Arc<crate::chat::engine::WebhookTurn>> {
        self.parent.webhook_turn()
    }

    fn registry(&self) -> &crate::tools::registry::ToolRegistry {
        self.parent.registry()
    }

    async fn connect_model(&self, reference: &str) -> Result<DynModel<Completion>, ChatError> {
        self.parent.connect_model(reference).await
    }

    async fn approve(
        &self,
        tool: &ChatTool,
        input: &Value,
        why: &crate::chat::approval::Why,
    ) -> crate::tools::registry::ApprovalDecision {
        let agent = self.agent.lock().unwrap_or_else(|p| p.into_inner()).clone();
        let why = why.asked_by(agent);
        self.parent.approve(tool, input, &why).await
    }

    fn act_as(&self, agent: Option<&str>) {
        *self.agent.lock().unwrap_or_else(|p| p.into_inner()) = agent.map(str::to_string);
    }

    fn run_chat(&self, _chat: &str) -> String {
        self.parent.run_chat(&self.conversation_id)
    }

    fn can_answer(&self) -> bool {
        self.parent.can_answer()
    }

    fn waits_for_approval(&self, _chat: &str) -> bool {
        self.parent.waits_for_approval(&self.conversation_id)
    }

    fn leaves_out(&self, _chat: &str, step: crate::chat::scheduled_runs::StepLeftOut) {
        self.parent.leaves_out(&self.conversation_id, step);
    }

    fn notify(&self, title: &str, body: &str) {
        self.parent.notify(title, body);
    }

    fn app(&self) -> Option<&tauri::AppHandle> {
        self.parent.app()
    }

    /// The parent's, so that a worker loses a folder when its parent does.
    fn code_folders(&self) -> Vec<crate::tools::allowed_folder::AllowedFolder> {
        self.parent.code_folders()
    }

    fn shared_budget(&self) -> Option<Arc<SharedBudget>> {
        Some(self.shared.clone())
    }

    fn waits(&self, _worker: &str) -> (Arc<crate::chat::engine::Waits>, String) {
        self.parent.waits(&self.conversation_id)
    }

    /// The parent's: what a worker starts is the task's, seen and stopped like the parent's own.
    fn terminals(&self) -> Arc<crate::chat::terminal::Terminals> {
        self.parent.terminals()
    }
}

/// Stops what worker `id` left running when it is dropped, also half-way through (its parent's
/// turn was cancelled), so a `delegate` call never leaves a process behind.
struct StopLeftovers {
    terminals: Arc<crate::chat::terminal::Terminals>,
    id: String,
}

impl StopLeftovers {
    /// Stops them and waits until they are gone, as a task's review does.
    async fn stop(&self) {
        if let Err(e) = self
            .terminals
            .stop_for_review(std::slice::from_ref(&self.id))
            .await
        {
            log::warn!("a worker's background command: {e}");
        }
    }
}

impl Drop for StopLeftovers {
    fn drop(&mut self) {
        for left in self.terminals.running_in(std::slice::from_ref(&self.id)) {
            let _ = self.terminals.stop(&left);
        }
    }
}

/// What worker `id` wrote last, when its last message is its own.
fn last_text(config_dir: &Path, id: &str) -> String {
    store::load_conversation(config_dir, id)
        .ok()
        .and_then(|c| {
            c.messages
                .last()
                .filter(|m| matches!(m, Message::Assistant(_)))
                .map(context::message_text)
        })
        .unwrap_or_default()
}

/// Whether worker `id`'s turn ended because the money was gone, with no paid answer.
fn unpaid_stop(config_dir: &Path, id: &str) -> bool {
    store::load_conversation(config_dir, id)
        .ok()
        .and_then(|c| c.limit_stop)
        .is_some_and(|s| matches!(s.limit, store::TurnLimit::Cost | store::TurnLimit::Monthly))
}

fn collect_worker(config_dir: &Path, id: &str, usage: &Mutex<context::UsageTotals>) {
    if let Ok(child) = store::load_conversation(config_dir, id) {
        usage
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .add_worker(&child.usage);
    }
    // The worker's conversation and its saved long outputs are not kept.
    let _ = store::delete_conversation(config_dir, id);
    let _ = std::fs::remove_dir_all(store::chat_dir(config_dir).join("tool-outputs").join(id));
}

/// A named worker can restrict its parent's network, never open it.
fn worker_scope(parent: &SessionScope, agent: Option<&crate::chat::agents::Agent>) -> SessionScope {
    let mut scope = parent.clone();
    if agent.is_some_and(|a| !a.code_network) {
        scope.network = crate::tools::session_scope::Network::Off;
    }
    scope
}

/// One worker: a turn of the app's own agent loop, in a temporary conversation of its own, with
/// the worker's brief as its whole system prompt and only the tools it may use. The same
/// hooks, vault, activity log, privacy filter and backup model apply as in a chat.
/// The conversation is named after its chat, which owns what it makes ([`store::worker_id`]).
/// The background commands it started are stopped before its report is returned.
#[allow(clippy::too_many_arguments)]
async fn run_one(
    usage: &Mutex<context::UsageTotals>,
    shared: &Arc<SharedBudget>,
    host: &Arc<dyn Host>,
    config_dir: &Path,
    reference: &str,
    only: Vec<String>,
    approval: ApprovalMode,
    scope: &SessionScope,
    conversation_id: &str,
    call_id: &str,
    index: usize,
    task: Task,
    agent: Option<&crate::chat::agents::Agent>,
    gate: &Gate,
) -> Report {
    let worker = Arc::new(WorkerHost {
        ui_text: Box::new(crate::chat::ui_language::shown_text(config_dir)),
        parent: host.clone(),
        scope: worker_scope(scope, agent),
        state: crate::chat::ChatState::default(),
        conversation_id: conversation_id.into(),
        call_id: call_id.into(),
        index,
        title: task.title.clone(),
        steps: Mutex::new(Vec::new()),
        doing: Mutex::default(),
        shared: shared.clone(),
        agent: Mutex::default(),
    });
    let ui_text = &worker.ui_text;
    worker.doing(ui_text("Starting"));
    let id = store::worker_id(conversation_id);
    // Even a worker refused its first call has drawn on the shared budget. Its parent
    // must observe the hard stop when the batch starts with no money left.
    shared.record(&id, &context::UsageTotals::default());
    let leftovers = StopLeftovers {
        terminals: host.terminals(),
        id: id.clone(),
    };
    let given = worker.state.part::<Handed>().to(&id, &gate.given());
    let stay_here = gate.stays(config_dir);
    let mut report = work(
        &worker, &id, config_dir, reference, only, approval, task, agent, stay_here,
    )
    .await;
    // A worker can independently read a confidential mention. Its report would
    // also go to later workers in sequential and debate mode.
    let open = store::load_conversation(config_dir, &id).is_ok_and(|c| !c.confidential);
    if !gate.stays(config_dir) && !(open && given.may_leave(config_dir)) {
        report.status = RunStatus::Failed;
        report.report = crate::chat::artifact_gate::KEPT_IN.into();
    } else {
        gate.took(&given);
    }
    leftovers.stop().await;
    let mut steps = worker.steps().clone();
    steps.push(Step {
        kind: "text".into(),
        tool: String::new(),
        input: String::new(),
        output: report.report.clone(),
        is_error: report.status != RunStatus::Done,
    });
    save_transcript(config_dir, call_id, index, &steps);
    collect_worker(config_dir, &id, usage);
    worker.progress(
        report.status,
        if report.status == RunStatus::Done {
            ui_text("Done")
        } else {
            format!(
                "{}: {}",
                ui_text("Failed"),
                row_reason(&report.report, ui_text)
            )
        },
    );
    report
}

/// Worker `id`'s turn and, when it wrote none, one plain request for its report.
#[allow(clippy::too_many_arguments)]
async fn work(
    worker: &Arc<WorkerHost>,
    id: &str,
    config_dir: &Path,
    reference: &str,
    mut only: Vec<String>,
    approval: ApprovalMode,
    task: Task,
    agent: Option<&crate::chat::agents::Agent>,
    stay_here: bool,
) -> Report {
    let failed = |report: String, steps: usize| Report {
        title: task.title.clone(),
        status: RunStatus::Failed,
        report,
        steps,
    };
    let mut c = store::Conversation::new(id.to_string(), None, Some(reference.to_string()));
    c.confidential = match crate::chat::artifact_gate::carries(config_dir, reference, stay_here) {
        Ok(flag) => flag,
        Err(e) => return failed(e.to_string(), 0),
    };
    c.temporary = true;
    c.title = task.title.clone();
    c.agent_id = agent.map(|a| a.id.clone());
    // Keep the task metadata for the prompt and ports. WorkerHost supplies the actual scope.
    if let Ok(parent) = store::load_conversation(config_dir, &worker.conversation_id) {
        (c.workdir, c.folders, c.code_task_id) =
            (parent.workdir, parent.folders, parent.code_task_id);
    }
    if let Err(e) = store::save_conversation(config_dir, &c) {
        return failed(e.to_string(), 0);
    }
    only.push(crate::chat::engine::READ_TOOL_OUTPUT.into());
    let system = worker_preamble(&task, agent);
    let request = |text: String, only_tools: Vec<String>, max_steps: usize| TurnRequest {
        conversation_id: id.to_string(),
        text,
        model: reference.to_string(),
        approval,
        temporary: true,
        max_steps: Some(max_steps),
        only_tools: Some(only_tools),
        system: Some(system.clone()),
        ..TurnRequest::default()
    };
    let dyn_worker: Arc<dyn Host> = worker.clone();
    let run = |request: TurnRequest| {
        let dyn_worker = dyn_worker.clone();
        let worker = worker.clone();
        let id = id.to_string();
        async move {
            let cancel = worker
                .state
                .begin(&id)
                .ok_or_else(|| ChatError::Invalid("the worker is busy".into()))?;
            let outcome = crate::chat::engine::turn(&dyn_worker, &request, cancel).await;
            worker.state.finish(&id);
            outcome
        }
        .boxed()
    };
    let last_text = || last_text(config_dir, id);
    if let Err(e) = run(request(
        format!("Begin: {}", task.title),
        only,
        MAX_WORKER_STEPS + 1,
    ))
    .await
    {
        // A service's raw answer may carry keys or addresses, and the report is shown and kept.
        return failed(said_plainly(&e.to_string()), worker.steps().len());
    }
    // With the shared budget gone, no call for a report either.
    let mut unpaid = unpaid_stop(config_dir, id);
    let mut text = last_text();
    if !unpaid && !is_report(&text) && !worker.shared.money_gone() {
        // Out of tool calls, some models write one out as text instead of reporting. Ask once
        // more, plainly, for the report, with no tools to reach for.
        if run(request(
            "Stop researching. Write your report now from what you have already found, as plain text. Do not call or mention tools.".into(),
            Vec::new(),
            1,
        ))
        .await
        .is_ok()
        {
            // The money may have run out while the retry waited: its fixed stop is no report.
            unpaid = unpaid_stop(config_dir, id);
            text = last_text();
        }
    }
    let steps = worker.steps().len();
    let ui_text = &worker.ui_text;
    if unpaid {
        return failed(
            ui_text("Stopped before reporting: the turn's budget ran out."),
            steps,
        );
    }
    if !is_report(&text) {
        return failed(ui_text("The worker did not write a report."), steps);
    }
    Report {
        title: task.title,
        status: RunStatus::Done,
        report: short(&text, MAX_REPORT_CHARS),
        steps,
    }
}

/// Runs every task at once; reports come back in task order. A task for a named agent runs
/// with that agent's instructions, its model, and only the tools it is allowed.
#[allow(clippy::too_many_arguments)]
pub(in crate::chat::turn) async fn run_all(
    usage: &Mutex<context::UsageTotals>,
    shared: &Arc<SharedBudget>,
    host: &Arc<dyn Host>,
    config_dir: &Path,
    model_reference: &str,
    offered: &[ChatTool],
    approval: ApprovalMode,
    scope: &SessionScope,
    parent_agent: Option<&crate::chat::agents::Agent>,
    conversation_id: &str,
    call_id: &str,
    tasks: Vec<Task>,
    mode: Mode,
    gate: &Gate,
) -> Vec<Report> {
    let mut tools = worker_tools(offered);
    // Terminal tools used to bypass only_tools. Keep them available only in a code
    // task, subject to both agents' policies and the delegate call's tool list.
    if crate::chat::tools::in_task(scope) {
        use crate::chat::terminal::{READ, START, STOP};
        tools.extend(
            offered
                .iter()
                .filter(|t| matches!(t.name.as_str(), START | READ | STOP))
                .cloned(),
        );
    }
    tools.retain(|t| !parent_agent.is_some_and(|a| crate::chat::agents::asks_first(a, &t.name)));
    let team = crate::chat::agents::load(config_dir);
    let projects = store::load_projects(config_dir);
    // Never fall back to an anonymous worker for a role requiring explicit submission.
    if tasks.iter().any(|task| {
        task.agent
            .as_deref()
            .and_then(|n| crate::chat::agents::by_name(&team, n))
            .is_some_and(|a| projects.iter().any(|p| p.agent_ids.contains(&a.id)))
    }) {
        return tasks
            .into_iter()
            .map(|task| Report {
                title: task.title,
                status: RunStatus::Failed,
                report: "Project roles require explicit delegation from their project.".into(),
                steps: 0,
            })
            .collect();
    }
    let stay_here = gate.stays(config_dir);
    let mut prepared = Vec::new();
    for mut task in tasks {
        let agent = task
            .agent
            .as_deref()
            .and_then(|n| crate::chat::agents::by_name(&team, n))
            .cloned();
        // The agent's own model when it can be reached, otherwise the chat's. After the chat read
        // confidential content on a model here, a worker elsewhere could be handed it (R5.10).
        let reference = match agent.as_ref().and_then(|a| a.model.clone()) {
            Some(own)
                if (!stay_here
                    || crate::chat::artifact_gate::reader_of(config_dir, &own)
                        == crate::chat::artifact_gate::Reader::Here)
                    && host.connect_model(&own).await.is_ok() =>
            {
                own
            }
            _ => model_reference.to_string(),
        };
        let allowed = task_tools(&tools, agent.as_ref(), &task.tools);
        if let Some(a) = &agent {
            task.title = format!("{}: {}", a.name, task.title);
        }
        prepared.push((task, agent, reference, allowed));
    }
    let run = |i: usize, task: Task, slot: usize| {
        let (_, agent, reference, allowed) = &prepared[slot];
        run_one(
            usage,
            shared,
            host,
            config_dir,
            reference,
            allowed.iter().map(|t| t.name.clone()).collect(),
            approval,
            scope,
            conversation_id,
            call_id,
            i,
            task,
            agent.as_ref(),
            gate,
        )
    };
    match mode {
        Mode::Parallel => {
            join_all(
                prepared
                    .iter()
                    .enumerate()
                    .map(|(i, (task, ..))| run(i, task.clone(), i)),
            )
            .await
        }
        Mode::Sequential => {
            let mut reports: Vec<Report> = Vec::new();
            for (i, (task, ..)) in prepared.iter().enumerate() {
                let report = run(i, after(task, &reports), i).await;
                reports.push(report);
            }
            reports
        }
        Mode::Debate => {
            let n = prepared.len();
            let first = join_all(
                prepared
                    .iter()
                    .enumerate()
                    .map(|(i, (task, ..))| run(i, task.clone(), i)),
            )
            .await;
            if n < 2 {
                return first;
            }
            let second = join_all(
                prepared
                    .iter()
                    .enumerate()
                    .map(|(i, (task, ..))| run(n + i, rebuttal(task, i, &first), i)),
            )
            .await;
            first.into_iter().chain(second).collect()
        }
    }
}

/// What the main conversation receives.
pub(in crate::chat::turn) fn render(reports: &[Report]) -> String {
    serde_json::to_string_pretty(&serde_json::json!({ "reports": reports })).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn worker_activity_translates_only_the_label() {
        let config = tempfile::tempdir().unwrap();
        crate::chat::ui_language::remember_shown(config.path(), "pt");
        let ui_text = crate::chat::ui_language::shown_text(config.path());
        assert_eq!(ui_text("Starting"), "A iniciar");
        let label = activity_of(
            "filesystem__fs_read",
            &json!({"path": "Starting"}),
            &ui_text,
        );
        assert_eq!(label, "A ler o ficheiro Starting");
        // No tool's own name reaches the row.
        let other = activity_of("knowledge_search", &json!({"query": "rega"}), &ui_text);
        assert_eq!(other, "A trabalhar");
    }

    fn report(title: &str, text: &str) -> Report {
        Report {
            title: title.into(),
            status: RunStatus::Done,
            report: text.into(),
            steps: 1,
        }
    }

    #[test]
    fn modes_pass_reports_along() {
        assert_eq!(Mode::parse(&json!({})), Mode::Parallel);
        assert_eq!(
            Mode::parse(&json!({"mode": "sequential"})),
            Mode::Sequential
        );
        assert_eq!(Mode::parse(&json!({"mode": "debate"})), Mode::Debate);
        let task = Task {
            title: "Pricing".into(),
            instructions: "Propose a price.".into(),
            agent: Some("Analyst".into()),
            tools: Vec::new(),
        };
        assert_eq!(after(&task, &[]).instructions, "Propose a price.");
        let next = after(
            &task,
            &[report("Researcher: Market", "Rivals charge 9 EUR.")],
        );
        assert!(
            next.instructions
                .contains("What the members before you reported")
                && next.instructions.contains("Rivals charge 9 EUR.")
        );
        let first = [
            report("A", "Charge 9."),
            report("B", "Charge 12."),
            report("C", "Charge 10."),
        ];
        let r = rebuttal(&task, 1, &first);
        assert_eq!(r.title, "Round 2 · Pricing");
        assert!(
            r.instructions.contains("Charge 9.")
                && r.instructions.contains("Charge 10.")
                && !r.instructions.contains("Charge 12."),
            "a member answers the others, not itself"
        );
        assert_eq!(r.agent.as_deref(), Some("Analyst"));
    }

    #[test]
    fn tasks_are_validated() {
        assert!(parse_tasks(&json!({})).is_err());
        assert!(parse_tasks(&json!({"tasks": []})).is_err());
        let six: Vec<_> = (0..6)
            .map(|i| json!({"title": i.to_string(), "instructions": "x"}))
            .collect();
        assert!(parse_tasks(&json!({ "tasks": six })).is_err());
        let ok = parse_tasks(
            &json!({"tasks": [{"title": "Prices", "instructions": "Find 2026 tariffs"}]}),
        )
        .unwrap();
        assert_eq!(ok[0].title, "Prices");
    }

    #[test]
    fn a_task_gets_only_the_tools_it_names() {
        let tool = |name: &str| ChatTool {
            name: name.into(),
            description: String::new(),
            parameters: json!({}),
            connector_id: None,
            tool_name: name.into(),
            read_only: true,
        };
        let workers = vec![
            tool("web_search"),
            tool("browser__fetch"),
            tool("use_skill"),
        ];
        let names = |tools: Vec<ChatTool>| tools.into_iter().map(|t| t.name).collect::<Vec<_>>();
        assert_eq!(names(task_tools(&workers, None, &[])).len(), 3);
        assert_eq!(
            names(task_tools(
                &workers,
                None,
                &["web_search".into(), "bash__run".into()]
            )),
            ["web_search"],
            "a task cannot ask for more than workers may use"
        );
        let tasks = parse_tasks(
            &json!({ "tasks": [{ "title": "t", "instructions": "i", "tools": ["web_search"] }] }),
        )
        .unwrap();
        assert_eq!(tasks[0].tools, vec!["web_search".to_string()]);
    }

    #[test]
    fn a_named_worker_cannot_open_its_parents_network_or_restore_hidden_files() {
        use crate::tools::session_scope::Network;
        let parent = SessionScope {
            network: Network::Off,
            global_roots: false,
            hidden: vec!["private".into()],
            ..Default::default()
        };
        let online = crate::chat::agents::Agent {
            code_network: true,
            ..Default::default()
        };
        assert_eq!(worker_scope(&parent, Some(&online)), parent);
        assert_eq!(worker_scope(&parent, None), parent);
        let open = SessionScope {
            network: Network::Open,
            ..parent.clone()
        };
        assert_eq!(worker_scope(&open, Some(&Default::default())), parent);
    }

    #[test]
    fn workers_only_get_reading_tools() {
        let tool = |name: &str| ChatTool {
            name: name.into(),
            description: String::new(),
            parameters: json!({}),
            connector_id: None,
            tool_name: name.into(),
            read_only: false,
        };
        let offered = vec![
            tool("ask_user"),
            tool("web_search"),
            tool("bash__run"),
            tool("browser__navigate"),
            tool("delegate"),
            tool("remember"),
        ];
        let names: Vec<String> = worker_tools(&offered).into_iter().map(|t| t.name).collect();
        assert_eq!(names, ["web_search", "browser__navigate"]);
    }

    #[test]
    fn tool_calls_written_as_text_are_not_reports() {
        assert!(!is_report(""));
        assert!(!is_report(
            "[called tool browser__fetch with {\"url\":\"https://x\"}]"
        ));
        assert!(!is_report("Done."));
        assert!(is_report("The AI Act's obligations for high-risk systems apply from 2 August 2026, per Article 113."));
        assert!(!is_report(
            "I'll now inspect the remaining modules in the parser crate."
        ));
        assert!(is_report(
            "Let me know if you want me to dig deeper into any of these files."
        ));
    }

    #[test]
    fn transcripts_are_kept_by_call() {
        let dir = tempfile::tempdir().unwrap();
        let steps = vec![Step {
            kind: "call".into(),
            tool: "web_search".into(),
            input: "{}".into(),
            output: "3 results".into(),
            is_error: false,
        }];
        save_transcript(dir.path(), "call_abc-1", 0, &steps);
        assert_eq!(transcript(dir.path(), "call_abc-1", 0), steps);
        assert!(transcript(dir.path(), "call_abc-1", 1).is_empty());
        assert!(transcript::transcript_path(dir.path(), "../x", 0).is_none());
    }

    /// A `delegate` worker of a chat the window made (its id a uuid) gets to its model and
    /// reports back; it used to fail at once, with 0 steps, on its own conversation's id.
    #[tokio::test]
    async fn a_worker_of_a_uuid_chat_runs_and_reports() {
        use rig_core::completion::Usage;
        use rig_core::test_utils::{mock_final, MockCompletionModel, MockStreamEvent};
        let host = Arc::new(crate::chat::host::testing::TestHost::new());
        let said = "The page lists three prices and the cheapest plan costs nine euros a month.";
        let model = MockCompletionModel::from_stream_turns(vec![vec![
            MockStreamEvent::text(said),
            MockStreamEvent::FinalResponse(mock_final(Usage::default())),
        ]]);
        host.model("mock/main", model.erase());
        let dir = host.dir.path().to_path_buf();
        let parent = "1f71b68f-115a-4aa2-b11b-229a06748d08";
        let dyn_host: Arc<dyn Host> = host.clone();
        let task = Task {
            title: "Prices".into(),
            instructions: "Find the prices.".into(),
            agent: None,
            tools: Vec::new(),
        };
        let usage = Mutex::new(context::UsageTotals::default());
        let reports = run_all(
            &usage,
            &Arc::new(SharedBudget::unlimited()),
            &dyn_host,
            &dir,
            "mock/main",
            &[],
            ApprovalMode::Auto,
            &SessionScope::default(),
            None,
            parent,
            "call-1",
            vec![task],
            Mode::Parallel,
            &Gate::new(crate::chat::artifact_gate::Reader::Cloud),
        )
        .await;
        assert_eq!(reports.len(), 1);
        assert_eq!(reports[0].status, RunStatus::Done, "{}", reports[0].report);
        assert_eq!(reports[0].report, said);
        // The worker's temporary conversation is gone; its transcript is kept.
        let saved = std::fs::read_dir(store::chat_dir(&dir).join("conversations"))
            .map(|d| d.count())
            .unwrap_or_default();
        assert_eq!(saved, 0);
        assert_eq!(transcript(&dir, "call-1", 0).last().unwrap().output, said);
    }

    #[test]
    fn reports_render_as_json_in_order() {
        let reports = vec![
            Report {
                title: "A".into(),
                status: RunStatus::Done,
                report: "found".into(),
                steps: 2,
            },
            Report {
                title: "B".into(),
                status: RunStatus::Failed,
                report: "no".into(),
                steps: 8,
            },
        ];
        let value: Value = serde_json::from_str(&render(&reports)).unwrap();
        assert_eq!(value["reports"][1]["title"], "B");
        assert_eq!(value["reports"][0]["status"], "done");
    }
}
