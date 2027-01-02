//! A scheduled task's run: its chat, model and tools, and what is recorded and notified. A run
//! under an agent also leaves its report in the artifact store (R6.8, `run_results`).

use super::*;
use crate::chat::calendar;
use crate::chat::scheduled_runs::{ScheduledRun, ScheduledRuns};
use crate::tools::registry::ToolRegistry;
use std::sync::{Mutex, OnceLock, PoisonError};

/// What a routine's webhook may be told about the turn that just ran.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Share {
    /// It read private content, or the chat is not the one it started in.
    Nothing,
    /// That it ended, and how.
    State,
    /// Its answer too: the saved chat holds this turn and nothing after it.
    Answer,
}

/// Follows one turn of a routine for its webhook, carried by the turn's host. The engine releases
/// the chat before running answer hooks, and a read may never make it to disk on an error, so the
/// saved chat alone cannot tell what the turn did.
pub(crate) struct WebhookTurn {
    before: Conversation,
    started: OnceLock<chrono::DateTime<Utc>>,
    ended: Mutex<Option<Conversation>>,
    /// Every reader of the turn, its workers' and its backup model's included.
    gates: Mutex<Vec<Arc<Gate>>>,
}

impl WebhookTurn {
    fn new(before: Conversation) -> Self {
        Self {
            before,
            started: OnceLock::new(),
            ended: Mutex::default(),
            gates: Mutex::default(),
        }
    }

    /// Whether `chat` is still the open chat the turn started in, with its history intact.
    fn continues(&self, chat: &Conversation) -> bool {
        let before = &self.before;
        !before.confidential
            && !before.temporary
            && !chat.confidential
            && !chat.temporary
            && chat.id == before.id
            && chat.created_at == before.created_at
            && chat.agent_id == before.agent_id
            && chat.task_id == before.task_id
            && chat.branches == before.branches
            && chat.project_id == before.project_id
            && chat.code_task_id == before.code_task_id
            && chat.messages.starts_with(&before.messages)
            && chat.times.starts_with(&before.times)
    }

    /// Whether `chat` is exactly what this turn left.
    pub(super) fn is_end(&self, chat: &Conversation) -> bool {
        self.ended
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
            .is_some_and(|ended| tasks::same_webhook_chat(ended, chat))
    }

    /// Counts what `gate` lets through. Call it for every new gate.
    pub(super) fn watch(&self, gate: &Arc<Gate>) {
        self.gates
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(gate.clone());
    }

    pub(super) fn capture_start(&self, chat: &Conversation, agent: Option<&agents::Agent>) {
        let Some(&(at, sent)) = chat.times.last() else {
            return;
        };
        if self.continues(chat)
            && at == self.before.messages.len()
            && chat.messages.len() == at + 1
            && agent.map(|a| &a.id) == chat.agent_id.as_ref()
        {
            let _ = self.started.set(sent);
        }
    }

    /// Keeps the chat as this turn left it. A failed or stopped turn never gets here, so its
    /// answer cannot leave.
    pub(super) fn capture_end(&self, chat: &Conversation) {
        if chat.id == self.before.id {
            *self.ended.lock().unwrap_or_else(PoisonError::into_inner) = Some(chat.clone());
        }
    }

    /// Posts the finished run, with as much as this turn may share.
    async fn tell(&self, config_dir: &std::path::Path, run: tasks::WebhookRun<'_>) {
        match self.share(config_dir, run.chat) {
            Share::Nothing => info!("a routine's webhook was not told: its run is private"),
            share => {
                let exact = share == Share::Answer;
                tasks::notify_webhook(config_dir, tasks::WebhookRun { exact, ..run }).await;
            }
        }
    }

    fn share(&self, config_dir: &std::path::Path, saved: &Conversation) -> Share {
        let gates = self.gates.lock().unwrap_or_else(PoisonError::into_inner);
        let stays = |g: &Arc<Gate>| g.read_confidential() || !g.given().may_leave(config_dir);
        if !self.continues(saved) || gates.iter().any(stays) {
            return Share::Nothing;
        }
        // Guidance sent meanwhile adds a prompt of its own. A gate names what it withheld, and
        // the answer may repeat the name.
        let prompt = self.before.messages.len();
        let exact =
            self.started.get().is_some_and(|sent| {
                saved.times.get(self.before.times.len()) == Some(&(prompt, *sent))
            }) && store::last_prompt(saved) == Some(prompt)
                && self.is_end(saved)
                && gates.iter().all(|g| g.withheld().is_empty());
        if exact {
            Share::Answer
        } else {
            Share::State
        }
    }
}

/// The model the task runs on, with Privado on the one here nearest to Equilibrado (R5.8);
/// `None` when it cannot be used, with the task recorded as failed and the person told why.
async fn run_model(
    app: &AppHandle,
    config_dir: &std::path::Path,
    task: &tasks::Task,
    model: String,
) -> Option<String> {
    match crate::chat::connect::for_run(config_dir, &model).await {
        Ok(model) => Some(model),
        Err(e) => {
            warn!("scheduled task {} not run: {e}", task.title);
            tasks::record_end(config_dir, &task.id, "", Some(tasks::RunProblem::NoModel));
            if crate::chat::connect::skipped(&e) {
                notify(app, &task.title, &e.to_string());
            }
            None
        }
    }
}

/// The model a task runs on: its own, else its agent's, else the person's default, else
/// Equilibrado, the default the composer shows when none is saved (U2-03).
pub(super) fn task_model(task: Option<&str>, agent: Option<&str>, saved: Option<&str>) -> String {
    task.or(agent).or(saved).map_or_else(
        || crate::chat::profiles::Profile::Balanced.reference(),
        str::to_string,
    )
}

/// Runs a scheduled task: a new unread conversation with the task's prompt, under its agent;
/// `trigger` says what started it. Its start and end are recorded in the activity log (R6.11),
/// the end with the id of the run its report carries (R6.8). One run of a task at a time: while
/// one is going (perhaps paused for approval, R6.19), another start of it is dropped.
pub(in crate::chat) async fn run_task(
    app: AppHandle,
    task: tasks::Task,
    trigger: cortex_artifacts::RunTrigger,
) {
    let runs = app.state::<ChatState>().part::<ScheduledRuns>();
    // Pauses for approval unless the task says refuse. With changes allowed little asks, but an
    // agent's "ask first" tools and unsandboxed code still do, and they wait too (U2-01).
    let pauses = task.policy.on_approval == tasks::OnApproval::Pause;
    let started = runs.begin(ScheduledRun {
        task_id: task.id.clone(),
        title: task.title.clone(),
        wait: pauses.then(|| task.policy.wait()),
        keep_awake: task.policy.keep_awake,
    });
    if !started {
        info!(
            "task {} is still running; this start is dropped",
            task.title
        );
        return;
    }
    let id = task.id.clone();
    if crate::settings::get_config_dir(&app).is_ok_and(|dir| task.needs_choice(&dir)) {
        runs.hold(&id, task.policy.wait());
    }
    run_registered(&app, task, trigger, &runs).await;
    // Already ended when the run got that far; this covers the early returns.
    runs.end(&id);
    // The window reads the task's end again, also after a run that never reached its turn.
    let _ = tauri::Emitter::emit(&app, crate::chat::scheduled_runs::CHANGED, ());
}

/// Only what was chosen as a need of the routine stops it. Neither a word in its text nor a tool
/// its agent may use says that a run cannot do without that connection.
fn missing_connection(
    needs: &[agents::Connection],
    machine: bool,
    ready: impl Fn(agents::Connection) -> bool,
) -> Option<tasks::RunProblem> {
    use agents::Connection;
    needs
        .iter()
        .copied()
        .filter(|c| !(matches!(c, Connection::Web) || machine && *c == Connection::Files))
        .find(|c| !ready(*c))
        .map(|connection| tasks::RunProblem::MissingConnection { connection })
}

/// Leaves in `schedule_task` only the connections there are now, so that no new routine waits for
/// one the person does not have. Saved routines are not read here.
pub(super) fn offer_connected(
    offered: &mut [ChatTool],
    registry: &ToolRegistry,
    calendars: &calendar::Settings,
) {
    let schedule = offered
        .iter_mut()
        .find(|t| t.name == builtins::SCHEDULE_TASK);
    let listed = schedule.and_then(|t| {
        t.parameters
            .pointer_mut("/properties/connections/items/enum")?
            .as_array_mut()
    });
    if let Some(listed) = listed {
        listed.retain(|c| {
            serde_json::from_value(c.clone()).is_ok_and(|c| connected(registry, calendars, c))
        });
    }
}

fn connected(
    registry: &ToolRegistry,
    calendars: &calendar::Settings,
    connection: agents::Connection,
) -> bool {
    use agents::Connection;
    let id = match connection {
        Connection::Calendar => return !calendars.calendars.is_empty(),
        Connection::Email => "email",
        Connection::Files => "filesystem",
        Connection::Web => return true,
    };
    registry
        .get_manifest(id)
        .is_some_and(|m| m.enabled && matches!(m.readiness, crate::tools::auth::Readiness::Ready))
}

fn connected_now(app: &AppHandle, dir: &std::path::Path, connection: agents::Connection) -> bool {
    let calendars = calendar::load(dir);
    connected(&app.state::<ToolRegistry>(), &calendars, connection)
}

/// The parts of a turn that a routine's webhook follows; nothing for any other turn.
pub(super) fn watch_gate(host: &Arc<dyn Host>, gate: &Arc<Gate>) {
    if let Some(turn) = host.webhook_turn() {
        turn.watch(gate);
    }
}

pub(super) fn capture_start(
    host: &Arc<dyn Host>,
    chat: &Conversation,
    agent: Option<&agents::Agent>,
) {
    if let Some(turn) = host.webhook_turn() {
        turn.capture_start(chat, agent);
    }
}

pub(super) fn capture_end(host: &Arc<dyn Host>, chat: &Conversation) {
    if let Some(turn) = host.webhook_turn() {
        turn.capture_end(chat);
    }
}

/// Notes the run's start among the activity days, and what its report and its webhook need to
/// know about the chat as it was before the turn.
fn note_start(
    config_dir: &std::path::Path,
    task: &tasks::Task,
    agent: Option<&agents::Agent>,
    run_id: &str,
    request: &TurnRequest,
    chat: Conversation,
) -> (Option<store::RunStart>, Option<Arc<WebhookTurn>>) {
    crate::chat::automation::activity_days::started(
        config_dir,
        &chat,
        run_id,
        agent,
        Some(&task.id),
    );
    let webhook = task.webhook.is_some()
        && chat.id == request.conversation_id
        && tasks::webhook_allowed(config_dir, task, &chat, agent);
    (
        agent.map(|a| dispatch_start(&chat, request, a)),
        webhook.then(|| Arc::new(WebhookTurn::new(chat))),
    )
}

/// Counts what starts `task`'s run and others may have written as read from outside: it is in the
/// run's first message. The new items of a feed, titles and links, are the web content that
/// `feeds_read` would have returned. What a program sends through the local API can come from
/// anyone too. A file in a watched folder can be a download or an attachment, and there are many
/// ways to read one, so every run of a routine that watches a folder counts from its start.
pub(super) fn note_outside(
    registry: &ToolRegistry,
    task: &tasks::Task,
    trigger: cortex_artifacts::RunTrigger,
    chat: &str,
) {
    use cortex_artifacts::RunTrigger;
    use tasks::feeds::{CONNECTOR, FEEDS_READ};
    match trigger {
        RunTrigger::Feed => {
            let scope = cortex_tools::exposure::Scope::of(None, Some(chat));
            let items = tasks::new_items(task).map(Value::from);
            registry.record_exposure(CONNECTOR, FEEDS_READ, scope, items.as_ref());
        }
        _ if matches!(task.frequency, tasks::Frequency::NewFiles { .. }) => {}
        RunTrigger::Api if task.has_input() => {}
        _ => return,
    }
    registry.record_outside(chat, None);
}

/// [`run_task`] once the run is registered in [`ScheduledRuns`].
async fn run_registered(
    app: &AppHandle,
    task: tasks::Task,
    trigger: cortex_artifacts::RunTrigger,
    runs: &ScheduledRuns,
) {
    let app = app.clone();
    let Ok(config_dir) = config_dir(&app) else {
        // Nothing can be recorded without the app's folder; the next start closes the run.
        warn!("scheduled task {} not run: no config folder", task.title);
        return;
    };
    let agent = task
        .agent_id
        .as_deref()
        .and_then(|a| agents::find(&config_dir, a));
    let logged = log_run(&config_dir, &task, agent.as_ref(), trigger);
    let prompt = tasks::run_prompt(&task);
    let machine = agent.as_ref().is_some_and(|a| a.machine.is_some());
    let has = |c| connected_now(&app, &config_dir, c);
    if let Some(problem) = missing_connection(&task.connections, machine, has) {
        not_connected(&app, &config_dir, &task, problem, &logged);
        return;
    }
    let providers_file = providers::load(&config_dir);
    let model = task_model(
        task.model.as_deref(),
        agent.as_ref().and_then(|a| a.model.as_deref()),
        providers_file.default_model.as_deref(),
    );
    let Some(model) = run_model(&app, &config_dir, &task, model).await else {
        logged("", crate::chat::audit::Outcome::Failed, None);
        return;
    };
    let Some(id) = run_chat(&config_dir, &task, &model) else {
        not_started(&app, &config_dir, &task, &logged);
        return;
    };
    let text = if task.reply_in.as_deref() == Some(id.as_str()) {
        format!("(Scheduled follow-up: {}) {}", task.title, prompt)
    } else {
        prompt
    };
    let Some(cancel) = app.state::<ChatState>().begin(&id) else {
        // The chat it continues is answering something else.
        not_started(&app, &config_dir, &task, &logged);
        return;
    };
    runs.attach(&task.id, &id);
    note_outside(&app.state::<ToolRegistry>(), &task, trigger, &id);
    let started = Utc::now();
    let run_id = uuid::Uuid::new_v4().to_string();
    let request = run_request(&task, agent.as_ref(), id.clone(), text, model);
    // Never attribute the whole earlier conversation on a failed read.
    let (before, start, webhook) = match store::load_conversation(&config_dir, &id) {
        Ok(chat) => {
            let before = chat.messages.len();
            let (start, webhook) =
                note_start(&config_dir, &task, agent.as_ref(), &run_id, &request, chat);
            (Some(before), start, webhook)
        }
        Err(_) => (None, None, None),
    };
    // The run's chat on its task, so a start that finds it still running knows which (R6.23).
    tasks::record(&config_dir, &task.id, &id, tasks::TaskStatus::Running);
    logged(&id, crate::chat::audit::Outcome::Started, None);
    let host =
        crate::chat::host::TauriHost::turn(app.clone(), &request).for_webhook(webhook.clone());
    let origin = crate::chat::live_runs::Origin::Routine;
    let (finish, _) = crate::chat::live_runs::run_window_turn(host, request, cancel, origin).await;
    let finished = store::load_conversation(&config_dir, &id).ok();
    // A run a limit stopped still answered on its last step.
    let messages = finished
        .as_ref()
        .and_then(|c| c.messages.get(before?..))
        .unwrap_or_default();
    let answered = messages
        .last()
        .is_some_and(|m| matches!(m, Message::Assistant(_)));
    // What it did not do because nobody could approve it: said in its result, not by the model.
    let left_out = runs.left_out(&task.id);
    let timed_out = runs.timed_out(&task.id);
    // Failed, with why, when it did not answer or a step it needed never ran (U2-09).
    let problem = tasks::problem_of(messages, answered, timed_out).or(unverified(finish));
    let problem = tasks::with_left_out(problem, &left_out, messages);
    // The sites its machine skipped because nobody could approve them (change
    // `agent-computer-ux`): listed in the report, and asked about once, below.
    let skipped = app
        .state::<ChatState>()
        .part::<crate::chat::machines::Machines>()
        .net
        .take_skipped(&id);
    let results = match (agent.as_ref(), finished.as_ref(), start) {
        (Some(agent), Some(chat), Some(start)) => Some(crate::chat::run_results::Run {
            id: run_id.clone(),
            start,
            agent,
            task: &task,
            trigger,
            chat_id: &id,
            started,
            ended: Utc::now(),
            messages,
            finished: answered,
            problem: problem.as_ref(),
            confidential: chat.confidential,
            skipped_sites: &skipped,
            left_out: &left_out,
        }),
        (Some(_), None, _) => {
            crate::chat::automation::activity_days::forget_pending(&config_dir, &run_id);
            None
        }
        _ => None,
    };
    let (status, report) = crate::chat::run_results::publish_and_end(
        &config_dir,
        &task.id,
        &id,
        &run_id,
        problem.as_ref(),
        results.as_ref(),
    );
    // Over only now, so another start of this task waits for its end to be written.
    runs.end(&task.id);
    let outcome = if timed_out {
        crate::chat::audit::Outcome::TimedOut
    } else {
        crate::chat::audit::Outcome::ended(status == tasks::TaskStatus::Ok)
    };
    logged(&id, outcome, report.as_ref().map(|p| p.run_id().to_owned()));
    if let (Some(turn), Some(chat)) = (webhook, finished.as_ref()) {
        let run = tasks::WebhookRun {
            task: &task,
            agent: agent.as_ref(),
            id: &run_id,
            report: report.as_ref(),
            chat,
            before: turn.before.messages.len(),
            status,
            finish,
            exact: false,
        };
        turn.tell(&config_dir, run).await;
    }
    // In the interface's language: nobody may have the window open.
    let ui_text = crate::chat::ui_language::shown_text(&config_dir);
    let ended = end_message(timed_out, problem.as_ref(), &ui_text);
    notify(&app, &task.title, &with_skipped(ended, &skipped, &ui_text));
}

/// Why a turn that answered still did not do its work: a step it needed never ran (U2-09).
fn unverified(finish: Finish) -> Option<tasks::RunProblem> {
    match finish {
        Finish::Unverified(reason) => Some(tasks::RunProblem::Unverified { reason }),
        _ => None,
    }
}

fn end_message(
    timed_out: bool,
    problem: Option<&tasks::RunProblem>,
    ui_text: &impl Fn(&str) -> String,
) -> String {
    if timed_out {
        ui_text("Your routine stopped: nobody approved its step in time.")
    } else if let Some(tasks::RunProblem::LeftOut { step, failed }) = problem {
        let ended = if *failed {
            ui_text("Your routine could not finish.")
        } else {
            ui_text("Your routine finished.")
        };
        format!("{ended} {}", step.text(ui_text))
    } else if problem.is_none() {
        ui_text("Your routine finished.")
    } else if matches!(problem, Some(tasks::RunProblem::Unverified { .. })) {
        tasks::report_status(problem, ui_text)
    } else {
        ui_text("Your routine could not finish.")
    }
}

/// The end's notification, with the one question about the sites the run skipped.
fn with_skipped(ended: String, skipped: &[String], ui_text: &impl Fn(&str) -> String) -> String {
    match skipped.len() {
        0 => ended,
        1 => format!(
            "{ended} {}",
            ui_text("It skipped a site it may not open: {0}. Allow it on the agent's page.")
                .replace("{0}", &skipped[0])
        ),
        n => format!(
            "{ended} {}",
            ui_text("It skipped {0} sites it may not open: {1}. Allow them on the agent's page.")
                .replace("{0}", &n.to_string())
                .replace("{1}", &skipped.join(", "))
        ),
    }
}

/// The turn a run sends: the task's prompt in chat `id`, on `model`, unattended unless the task
/// allows changes, thinking when its agent does.
fn run_request(
    task: &tasks::Task,
    agent: Option<&agents::Agent>,
    id: String,
    text: String,
    model: String,
) -> TurnRequest {
    TurnRequest {
        conversation_id: id,
        text,
        model,
        speed: if agent.is_some_and(|a| a.think) {
            Speed::Think
        } else {
            Speed::Fast
        },
        approval: if task.allow_changes {
            ApprovalMode::Autonomous
        } else {
            ApprovalMode::Unattended
        },
        project_id: None,
        agent_id: task.agent_id.clone(),
        images: Vec::new(),
        edit_index: None,
        temporary: false,
        resume: false,
        stop_key: None,
        workdir: None,
        folders: Vec::new(),
        carried: Vec::new(),
        own: false,
        connectors: None,
        project_review: None,
        project_task_id: None,
        project_agent: None,
        chosen_model: None,
        route_notes: Vec::new(),
        route: None,
        tools_off: vec![builtins::SCHEDULE_TASK.into()],
        max_steps: None,
        only_tools: None,
        system: None,
        skills_off: Vec::new(),
        facts_off: Vec::new(),
        pages_off: Vec::new(),
        instructions_off: false,
        ui_language: None,
        unwatched: None,
        without: Vec::new(),
        time_limit: None,
        fold_at: None,
        review: false,
    }
}

/// A run that lacks a connection its prompt needs: failed with why, and the person told.
fn not_connected(
    app: &AppHandle,
    config_dir: &std::path::Path,
    task: &tasks::Task,
    problem: tasks::RunProblem,
    logged: &impl Fn(&str, crate::chat::audit::Outcome, Option<String>),
) {
    let text = tasks::report_status(
        Some(&problem),
        &crate::chat::ui_language::shown_text(config_dir),
    );
    tasks::record_end(config_dir, &task.id, "", Some(problem));
    logged("", crate::chat::audit::Outcome::Failed, None);
    notify(app, &task.title, &text);
}

/// A run that stopped before its turn (R6.23): failed as not started, with no chat, in its task
/// and the activity log, and the person told.
fn not_started(
    app: &AppHandle,
    config_dir: &std::path::Path,
    task: &tasks::Task,
    logged: &impl Fn(&str, crate::chat::audit::Outcome, Option<String>),
) {
    let text = record_not_started(config_dir, task, logged);
    notify(app, &task.title, &text);
}

/// [`not_started`]'s records; returns what the notification says, in the interface's language.
fn record_not_started(
    config_dir: &std::path::Path,
    task: &tasks::Task,
    logged: &impl Fn(&str, crate::chat::audit::Outcome, Option<String>),
) -> String {
    let problem = tasks::RunProblem::NotStarted;
    tasks::record_end(config_dir, &task.id, "", Some(problem.clone()));
    logged("", crate::chat::audit::Outcome::Failed, None);
    let ui_text = crate::chat::ui_language::shown_text(config_dir);
    tasks::report_status(Some(&problem), &ui_text)
}

/// The chat a run works in: the one a follow-up was asked in, while it still exists, or a new
/// one under the task's agent; marked unread. `None` when it cannot be saved.
fn run_chat(config_dir: &std::path::Path, task: &tasks::Task, model: &str) -> Option<String> {
    // A follow-up continues the chat it was asked in, while that chat still exists.
    let asked_in = (task.reply_in.as_ref()).map(|id| store::find_conversation(config_dir, id));
    let follow_up = match asked_in.transpose() {
        Ok(chat) => chat.flatten().filter(|c| !c.archived),
        Err(e) => {
            warn!("could not read the chat {} continues: {e}", task.title);
            return None;
        }
    };
    match follow_up {
        Some(mut conversation) => {
            conversation.unread = true;
            if let Err(e) = store::save_conversation(config_dir, &conversation) {
                warn!("could not continue a chat for {}: {e}", task.title);
                return None;
            }
            Some(conversation.id)
        }
        None => {
            let id = uuid::Uuid::new_v4().to_string();
            let mut conversation = Conversation::new(id.clone(), None, Some(model.to_string()));
            conversation.title = task.title.clone();
            conversation.agent_id = task.agent_id.clone();
            conversation.task_id = Some(task.id.clone());
            conversation.unread = true;
            if let Err(e) = store::save_conversation(config_dir, &conversation) {
                warn!("could not start scheduled task {}: {e}", task.title);
                return None;
            }
            Some(id)
        }
    }
}

/// Records a run's start or end in the activity log (R6.11): the task, its agent by name, the
/// chat, what started it and, at the end, the run its report carries.
fn log_run<'a>(
    config_dir: &'a std::path::Path,
    task: &'a tasks::Task,
    agent: Option<&'a agents::Agent>,
    trigger: cortex_artifacts::RunTrigger,
) -> impl Fn(&str, crate::chat::audit::Outcome, Option<String>) + 'a {
    move |conversation, outcome, report| {
        crate::chat::audit::agent_run(
            config_dir,
            &task.id,
            &task.title,
            agent.map(|a| a.name.as_str()).or(task.agent_id.as_deref()),
            conversation,
            trigger,
            outcome,
            report,
        )
    }
}

#[cfg(test)]
mod tests {
    /// Runs one real turn of a routine's chat under a webhook capture.
    async fn watched_turn(
        host: &Arc<crate::chat::host::testing::TestHost>,
        prompt: &str,
        turns: Vec<Vec<rig_core::test_utils::MockStreamEvent>>,
    ) -> (Arc<WebhookTurn>, Finish) {
        use super::super::{classification_tests::HERE, turn_tests::request};
        let dir = host.dir.path();
        let mut chat = Conversation::new("chat-1".into(), None, None);
        chat.title = "Brief".into();
        chat.messages = vec![Message::user("OLD-USER"), Message::assistant("OLD-ANSWER")];
        store::save_conversation(dir, &chat).unwrap();
        let mut request = request(prompt, ApprovalMode::Unattended);
        request.model = HERE.into();
        host.model(
            HERE,
            rig_core::test_utils::MockCompletionModel::from_stream_turns(turns).erase(),
        );
        let cancel = host.state.begin(&chat.id).unwrap();
        let captured = Arc::new(WebhookTurn::new(chat));
        assert!(host.webhook.set(captured.clone()).is_ok());
        // Wrapped as the app wraps a routine's host.
        let wrapped = crate::chat::live_runs::RecordingHost::new(host.clone(), None);
        let finish = run_turn_on(Arc::new(wrapped), request, cancel).await;
        (captured, finish)
    }

    #[tokio::test]
    async fn a_webhook_gets_the_answer_of_the_exact_turn_only() {
        use super::super::turn_tests::says;
        let host = Arc::new(crate::chat::host::testing::TestHost::new());
        let (turn, finish) = watched_turn(&host, "USER-MARKER", vec![says("NEW-ANSWER")]).await;
        assert_eq!(finish, Finish::Verified);
        let saved = store::load_conversation(host.dir.path(), "chat-1").unwrap();
        assert_eq!(turn.share("/nowhere".as_ref(), &saved), Share::Answer);

        // Another answer, or a later turn, in the same chat.
        let mut other = saved.clone();
        other.messages[3] = Message::assistant("REPLACEMENT-MARKER");
        assert_eq!(turn.share("/nowhere".as_ref(), &other), Share::State);
        let mut later = saved.clone();
        later
            .messages
            .extend([Message::user("next"), Message::assistant("OTHER-ANSWER")]);
        assert_eq!(turn.share("/nowhere".as_ref(), &later), Share::State);

        // Another chat, or a private one.
        let mut history = saved.clone();
        history.messages[0] = Message::user("edited");
        assert_eq!(turn.share("/nowhere".as_ref(), &history), Share::Nothing);
        for private in [true, false] {
            let mut chat = saved.clone();
            chat.confidential = private;
            chat.temporary = !private;
            assert_eq!(turn.share("/nowhere".as_ref(), &chat), Share::Nothing);
        }
    }

    #[tokio::test]
    async fn a_turn_with_tool_calls_reads_back_as_the_same_turn() {
        use super::super::turn_tests::{calls, says};
        let host = Arc::new(crate::chat::host::testing::TestHost::new());
        let steps = vec![
            calls("no_such_tool", serde_json::json!({"n": 1.5, "s": "ç"})),
            says("NEW-ANSWER"),
        ];
        let (turn, _) = watched_turn(&host, "USER-MARKER", steps).await;
        let saved = store::load_conversation(host.dir.path(), "chat-1").unwrap();
        assert_eq!(saved.messages.len(), 6);
        assert_eq!(turn.share("/nowhere".as_ref(), &saved), Share::Answer);
    }

    #[tokio::test]
    async fn what_a_worker_reads_counts_for_its_parents_webhook() {
        use super::super::turn_tests::{calls, says};
        let host = Arc::new(crate::chat::host::testing::TestHost::new());
        let steps = vec![
            calls(
                "delegate",
                serde_json::json!({"tasks": [{"title": "Look", "instructions": "Look it up."}]}),
            ),
            // Long enough to be a report: a shorter one is asked for again.
            says("The release is planned for March, according to the project's own roadmap page."),
            says("NEW-ANSWER"),
        ];
        let (turn, _) = watched_turn(&host, "USER-MARKER", steps).await;
        assert_eq!(turn.gates.lock().unwrap().len(), 2);
    }

    #[tokio::test]
    async fn a_webhook_hears_nothing_of_a_turn_that_read_restricted_content() {
        use super::super::{classification_tests::classify, turn_tests::says};
        let host = Arc::new(crate::chat::host::testing::TestHost::new());
        let dir = host.dir.path();
        let canvas =
            canvas::write(dir, "other", None, Some("Private"), "SECRET-MARKER", "user").unwrap();
        classify(
            &host,
            &canvas.id,
            cortex_artifacts::Classification::Restricted,
        );
        let prompt = format!("Read <artifact id=\"{}\" title=\"Private\"/>", canvas.id);
        let (turn, _) = watched_turn(&host, &prompt, vec![says("NEW-ANSWER")]).await;
        let mut saved = store::load_conversation(dir, "chat-1").unwrap();
        assert!(saved.confidential);
        assert_eq!(turn.share("/nowhere".as_ref(), &saved), Share::Nothing);
        // The gate remembers even when the chat's flag was lost.
        saved.confidential = false;
        assert_eq!(turn.share("/nowhere".as_ref(), &saved), Share::Nothing);
    }

    /// Read while it was open to any model, and confidential by the time the answer is posted.
    #[tokio::test]
    async fn a_webhook_hears_nothing_of_what_became_confidential_since() {
        use super::super::{classification_tests::classify, turn_tests::says};
        let host = Arc::new(crate::chat::host::testing::TestHost::new());
        let dir = host.dir.path();
        let canvas = canvas::write(dir, "other", None, Some("Plan"), "MARKER", "user").unwrap();
        let prompt = format!("Read <artifact id=\"{}\" title=\"Plan\"/>", canvas.id);
        let (turn, _) = watched_turn(&host, &prompt, vec![says("NEW-ANSWER")]).await;
        let saved = store::load_conversation(dir, "chat-1").unwrap();
        assert_ne!(turn.share(dir, &saved), Share::Nothing);
        let class = cortex_artifacts::Classification::Confidential;
        classify(&host, &canvas.id, class);
        assert_eq!(turn.share(dir, &saved), Share::Nothing);
    }

    #[tokio::test]
    async fn a_webhook_hears_only_that_a_failed_turn_ended() {
        let host = Arc::new(crate::chat::host::testing::TestHost::new());
        let failure = rig_core::test_utils::MockStreamEvent::error("ERROR-MARKER");
        let (turn, finish) = watched_turn(&host, "USER-MARKER", vec![vec![failure]]).await;
        assert_eq!(finish, Finish::Stopped);
        let saved = store::load_conversation(host.dir.path(), "chat-1").unwrap();
        assert_eq!(turn.share("/nowhere".as_ref(), &saved), Share::State);
    }

    #[tokio::test]
    async fn a_webhook_follows_an_answer_hook_but_not_a_withheld_answer() {
        use super::super::turn_tests::says;
        for (command, share) in [
            (r#"echo '{"text": "SHAPED"}'"#, Share::Answer),
            ("echo REASON-MARKER >&2; exit 2", Share::State),
        ] {
            let host = Arc::new(crate::chat::host::testing::TestHost::new());
            crate::chat::hooks::save(
                host.dir.path(),
                &[crate::chat::hooks::Hook {
                    event: "after_answer".into(),
                    matcher: String::new(),
                    command: command.into(),
                    enabled: true,
                    source: None,
                    stop_on_failure: false,
                }],
            )
            .unwrap();
            let (turn, _) = watched_turn(&host, "USER-MARKER", vec![says("NEW-ANSWER")]).await;
            let saved = store::load_conversation(host.dir.path(), "chat-1").unwrap();
            assert_ne!(saved.messages[3], Message::assistant("NEW-ANSWER"));
            assert_eq!(turn.share("/nowhere".as_ref(), &saved), share);
        }
    }

    #[test]
    fn every_gate_of_a_turn_counts_for_its_webhook() {
        use crate::chat::artifact_gate::Reader;
        let mut chat = Conversation::new("chat".into(), None, None);
        let captured = Arc::new(WebhookTurn::new(chat.clone()));
        chat.messages = vec![Message::user("USER-MARKER"), Message::assistant("Answer")];
        chat.times.push((0, Utc::now()));
        let mut asked = chat.clone();
        asked.messages.pop();
        // The first model may not read the title; its backup, here, may.
        let mut gate = Arc::new(Gate::new(Reader::Cloud));
        captured.watch(&gate);
        captured.capture_start(&asked, None);
        captured.capture_end(&chat);
        assert_eq!(captured.share("/nowhere".as_ref(), &chat), Share::Answer);
        assert!(!gate.chat("TITLE-MARKER", true));
        gate.switch_reader(
            tempfile::tempdir().unwrap().path(),
            super::super::classification_tests::HERE,
        );
        captured.watch(&gate);
        assert!(gate.withheld().is_empty());
        assert_eq!(captured.share("/nowhere".as_ref(), &chat), Share::State);
        assert!(gate.chat("TITLE-MARKER", true));
        assert_eq!(captured.share("/nowhere".as_ref(), &chat), Share::Nothing);
    }

    #[test]
    fn a_follow_up_records_its_own_dispatch_but_never_overwrites_the_first_turn() {
        let task: tasks::Task = serde_json::from_value(serde_json::json!({
            "id":"t1", "title":"Brief", "prompt":"Brief me", "frequency":{"kind":"daily","time":"08:00"},
            "createdAt":"2026-12-17T08:00:00Z"
        })).unwrap();
        let mut agent = agents::Agent::default();
        let mut chat = Conversation::new("chat".into(), None, None);
        let first = run_request(
            &task,
            Some(&agent),
            chat.id.clone(),
            "one".into(),
            "local/one".into(),
        );
        record_run_start(&mut chat, &first, Some(&agent));
        let original = chat.run_start.clone().unwrap();
        assert_eq!(original.place, store::RunPlace::Computer);
        agent.think = true;
        agent.machine = Some(Default::default());
        agent.name = "New name".into();
        let mut next = run_request(
            &task,
            Some(&agent),
            chat.id.clone(),
            "two".into(),
            "local/two".into(),
        );
        let snapshot = dispatch_start(&chat, &next, &agent);
        next.model = "local/fallback".into();
        record_run_start(&mut chat, &next, Some(&agent));
        assert_eq!(chat.run_start, Some(original));
        assert_eq!(snapshot.model, "local/two");
        assert_eq!(snapshot.effort, Speed::Think);
        assert_eq!(snapshot.place, store::RunPlace::Machine);
        chat.code_task_id = Some("work".into());
        assert_eq!(
            dispatch_start(&chat, &next, &agent).place,
            store::RunPlace::Worktree
        );
    }

    #[test]
    fn routine_requires_its_connection_before_a_turn() {
        use agents::Connection::{Email, Files, Web};
        assert_eq!(
            missing_connection(&[Email], false, |_| false),
            Some(tasks::RunProblem::MissingConnection { connection: Email })
        );
        assert_eq!(missing_connection(&[Email], false, |_| true), None);
        // The web needs no setting up, and an agent with its own computer has its own files.
        assert_eq!(missing_connection(&[Web], false, |_| false), None);
        assert_eq!(missing_connection(&[Files], true, |_| false), None);
    }

    /// A new routine is offered what is connected now; what a saved one names stays as it was.
    #[test]
    fn only_what_is_connected_is_offered_to_a_new_routine() {
        use crate::tools::registry::testing::FakeConnector;
        let dir = tempfile::tempdir().unwrap();
        let none = calendar::load(dir.path());
        let listed = |registry: &ToolRegistry| {
            let mut offered = builtins::definitions(&Default::default(), dir.path());
            offer_connected(&mut offered, registry, &none);
            let schedule = offered.iter().find(|t| t.name == builtins::SCHEDULE_TASK);
            schedule.unwrap().parameters["properties"]["connections"]["items"]["enum"].clone()
        };
        let registry = ToolRegistry::default();
        assert_eq!(listed(&registry), serde_json::json!(["web"]));
        registry.register(FakeConnector::new("email").blocked("sign in"));
        registry.register(FakeConnector::new("filesystem"));
        assert_eq!(listed(&registry), serde_json::json!(["files", "web"]));
        registry.register(FakeConnector::new("email"));
        assert_eq!(
            listed(&registry),
            serde_json::json!(["email", "files", "web"])
        );
        // The saved routine still reads, and still says what it waits for.
        let saved: Vec<agents::Connection> =
            serde_json::from_value(serde_json::json!(["calendar"])).unwrap();
        let problem = missing_connection(&saved, false, |c| connected(&registry, &none, c));
        let connection = agents::Connection::Calendar;
        assert_eq!(
            problem,
            Some(tasks::RunProblem::MissingConnection { connection })
        );
    }

    #[test]
    fn a_word_in_a_routine_never_stops_it() {
        // A routine saved before needs were chosen, or one that only names a service.
        let task: tasks::Task = serde_json::from_value(serde_json::json!({
            "id": "t1", "title": "Day", "prompt": "Summarise the day. Do not send emails.",
            "frequency": { "kind": "daily", "time": "08:00" }, "createdAt": "2026-12-17T08:00:00Z"
        }))
        .unwrap();
        assert_eq!(
            missing_connection(&task.connections, false, |_| false),
            None
        );
    }

    #[test]
    fn routine_runs_the_task_without_offering_scheduling_even_with_changes_allowed() {
        let mut task: tasks::Task = serde_json::from_value(serde_json::json!({
            "id": "t1", "title": "Create a daily routine", "prompt": "Create a routine to Read my inbox",
            "frequency": { "kind": "daily", "time": "08:00" }, "createdAt": "2026-12-17T08:00:00Z"
        }))
        .unwrap();
        for changes in [false, true] {
            task.allow_changes = changes;
            let request = run_request(
                &task,
                None,
                "chat".into(),
                tasks::run_prompt(&task),
                "model".into(),
            );
            assert_eq!(request.text, "Read my inbox");
            assert!(request
                .tools_off
                .iter()
                .any(|t| t == builtins::SCHEDULE_TASK));
        }
    }

    /// Change `agent-computer-ux`: the end's notification asks once about the skipped sites.
    #[test]
    fn the_end_asks_once_about_skipped_sites() {
        let ui_text = |t: &str| t.to_string();
        let done = || "Your routine finished.".to_string();
        assert_eq!(super::with_skipped(done(), &[], &ui_text), done());
        let one = super::with_skipped(done(), &["a.example".into()], &ui_text);
        assert!(
            one.ends_with(
                "It skipped a site it may not open: a.example. Allow it on the agent's page."
            ),
            "{one}"
        );
        let two = super::with_skipped(done(), &["a.example".into(), "b.example".into()], &ui_text);
        assert!(
            two.contains("It skipped 2 sites it may not open: a.example, b.example."),
            "{two}"
        );
    }

    use super::*;
    use crate::chat::audit::{Kind, Outcome};

    /// R6.23: the audit's run, whose chat could not be saved on a full disk, ends failed as not
    /// started, in its task and in the activity log, instead of staying "running".
    #[test]
    fn a_run_whose_chat_cannot_be_saved_ends_failed() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let task: tasks::Task = serde_json::from_value(serde_json::json!({
            "id": "t1", "title": "Sol Diário", "prompt": "Brief me",
            "frequency": { "kind": "daily", "time": "08:00" },
            "createdAt": "2026-12-17T08:00:00Z"
        }))
        .unwrap();
        tasks::save(d, task.clone()).unwrap();
        tasks::record(d, "t1", "", tasks::TaskStatus::Running);
        // Where the chats go is a file: no chat can be saved, as on a full disk.
        let chats = store::chat_dir(d).join("conversations");
        std::fs::create_dir_all(store::chat_dir(d)).unwrap();
        std::fs::write(&chats, "").unwrap();
        assert_eq!(run_chat(d, &task, "anthropic/claude-haiku-5-5"), None);

        let logged = log_run(d, &task, None, cortex_artifacts::RunTrigger::Schedule);
        let said = record_not_started(d, &task, &logged);
        assert_eq!(said, "Failed: it could not start. Try running it again.");
        let saved = tasks::load(d).remove(0);
        assert_eq!(saved.last_status, Some(tasks::TaskStatus::Failed));
        let run = saved.runs.last().unwrap();
        assert_eq!(run.problem, Some(tasks::RunProblem::NotStarted));
        assert_eq!(run.conversation_id, "");
        let end = crate::chat::audit::entries(d, None).pop().unwrap();
        assert_eq!((end.kind, end.outcome), (Kind::AgentRun, Outcome::Failed));
    }
}
