//! A scheduled task's run: its chat, model and tools, and what is recorded and notified. A run
//! under an agent also leaves its report in the artifact store (R6.8, `run_results`).

use super::*;
use crate::chat::scheduled_runs::{Ended, ScheduledRun, ScheduledRuns};
use std::sync::OnceLock;

// The engine releases the chat before running answer hooks. Capture this particular turn
// while it still owns the chat, including reads that might never make it to disk on error.
tokio::task_local! {
    static WEBHOOK: Arc<WebhookTurn>;
}

struct WebhookTurn {
    before: Conversation,
    started: OnceLock<chrono::DateTime<Utc>>,
    ended: OnceLock<Conversation>,
}

impl WebhookTurn {
    fn new(before: Conversation) -> Self {
        Self {
            before,
            started: OnceLock::new(),
            ended: OnceLock::new(),
        }
    }

    fn appended(&self, chat: &Conversation) -> bool {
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
            && store::last_prompt(chat) == Some(before.messages.len())
    }

    fn matches(&self, saved: &Conversation) -> bool {
        let (Some(sent), Some(ended)) = (self.started.get(), self.ended.get()) else {
            return false;
        };
        self.appended(ended)
            && ended.times.get(self.before.times.len())
                == Some(&(self.before.messages.len(), *sent))
            && tasks::same_webhook_chat(ended, saved)
    }
}

pub(super) fn capture_webhook_start(chat: &Conversation, agent: Option<&agents::Agent>) {
    let _ = WEBHOOK.try_with(|turn| {
        let Some(&(at, sent)) = chat.times.last() else {
            return;
        };
        if turn.appended(chat)
            && at == turn.before.messages.len()
            && chat.messages.len() == at + 1
            && agent.map(|a| &a.id) == chat.agent_id.as_ref()
            && !agent
                .and_then(|a| a.results_classification)
                .is_some_and(|c| c.stays_here())
        {
            let _ = turn.started.set(sent);
        }
    });
}

pub(super) fn capture_webhook_end(chat: &Conversation, gate: &Gate) {
    let _ = WEBHOOK.try_with(|turn| {
        if chat.id == turn.before.id && !gate.read_confidential() && gate.withheld().is_empty() {
            let _ = turn.ended.set(chat.clone());
        }
    });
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
    run_registered(&app, task, trigger, &runs).await;
    // Already ended when the run got that far; this covers the early returns.
    runs.end(&id);
    // The window reads the task's end again, also after a run that never reached its turn.
    let _ = tauri::Emitter::emit(&app, crate::chat::scheduled_runs::CHANGED, ());
}

/// A tool permission alone does not mean every task needs that connection.
fn missing_connection(
    prompt: &str,
    machine: bool,
    ready: impl Fn(agents::Connection) -> bool,
) -> Option<tasks::RunProblem> {
    use agents::Connection;
    agents::detect(prompt, &[])
        .sure
        .into_iter()
        .filter(|c| !(matches!(c, Connection::Web) || machine && *c == Connection::Files))
        .find(|c| !ready(*c))
        .map(|connection| tasks::RunProblem::MissingConnection { connection })
}

fn connected(app: &AppHandle, dir: &std::path::Path, connection: agents::Connection) -> bool {
    use agents::Connection;
    let id = match connection {
        Connection::Calendar => return !crate::chat::calendar::load(dir).calendars.is_empty(),
        Connection::Email => "email",
        Connection::Files => "filesystem",
        Connection::Web => return true,
    };
    app.state::<crate::tools::registry::ToolRegistry>()
        .get_manifest(id)
        .is_some_and(|m| m.enabled && matches!(m.readiness, crate::tools::auth::Readiness::Ready))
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
    if let Some(problem) = missing_connection(&prompt, machine, |c| connected(&app, &config_dir, c))
    {
        let text = tasks::report_status(
            Some(&problem),
            &crate::chat::ui_language::shown_text(&config_dir),
        );
        tasks::record_end(&config_dir, &task.id, "", Some(problem));
        logged("", crate::chat::audit::Outcome::Failed, None);
        notify(&app, &task.title, &text);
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
    let started = Utc::now();
    let run_id = uuid::Uuid::new_v4().to_string();
    let request = run_request(&task, agent.as_ref(), id.clone(), text, model);
    // Never attribute the whole earlier conversation on a failed read.
    let (before, start, webhook) = if let Ok(chat) = store::load_conversation(&config_dir, &id) {
        crate::chat::automation::activity_days::started(
            &config_dir,
            &chat,
            &run_id,
            agent.as_ref(),
            Some(&task.id),
        );
        let webhook = task.webhook.is_some()
            && chat.id == id
            && tasks::webhook_allowed(&config_dir, &task, &chat, agent.as_ref());
        (
            Some(chat.messages.len()),
            agent.as_ref().map(|a| dispatch_start(&chat, &request, a)),
            webhook.then(|| Arc::new(WebhookTurn::new(chat))),
        )
    } else {
        (None, None, None)
    };
    // The run's chat on its task, so a start that finds it still running knows which (R6.23).
    tasks::record(&config_dir, &task.id, &id, tasks::TaskStatus::Running);
    logged(&id, crate::chat::audit::Outcome::Started, None);
    let host = crate::chat::host::TauriHost::turn(app.clone(), &request);
    let origin = crate::chat::live_runs::Origin::Routine;
    let turn = crate::chat::live_runs::run_window_turn(host, request, cancel, origin);
    let (finish, _) = match &webhook {
        Some(capture) => WEBHOOK.scope(capture.clone(), turn).await,
        None => turn.await,
    };
    let finished = store::load_conversation(&config_dir, &id).ok();
    // A run a limit stopped still answered on its last step.
    let messages = finished
        .as_ref()
        .and_then(|c| c.messages.get(before?..))
        .unwrap_or_default();
    let answered = messages
        .last()
        .is_some_and(|m| matches!(m, Message::Assistant(_)));
    let timed_out = runs.end(&task.id) == Ended::TimedOut;
    // Failed, with why, when it did not answer or a step it needed never ran (U2-09).
    let problem = tasks::problem_of(messages, answered, timed_out).or(match finish {
        Finish::Unverified(reason) => Some(tasks::RunProblem::Unverified { reason }),
        _ => None,
    });
    let status =
        tasks::record_invocation_end(&config_dir, &task.id, &id, Some(&run_id), problem.clone());
    // The sites its machine skipped because nobody could approve them (change
    // `agent-computer-ux`): listed in the report, and asked about once, below.
    let skipped = app
        .state::<ChatState>()
        .part::<crate::chat::machines::Machines>()
        .net
        .take_skipped(&id);
    let report = match (agent.as_ref(), finished.as_ref(), start) {
        (Some(agent), Some(chat), Some(start)) => crate::chat::run_results::publish(
            &config_dir,
            &crate::chat::run_results::Run {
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
            },
        ),
        (Some(_), None, _) => {
            crate::chat::automation::activity_days::forget_pending(&config_dir, &run_id);
            None
        }
        _ => None,
    };
    let outcome = if timed_out {
        crate::chat::audit::Outcome::TimedOut
    } else {
        crate::chat::audit::Outcome::ended(status == tasks::TaskStatus::Ok)
    };
    logged(&id, outcome, report.as_ref().map(|p| p.run_id().to_owned()));
    let delivery = webhook
        .zip(finished.as_ref())
        .filter(|(turn, chat)| turn.matches(chat));
    if let Some((turn, chat)) = delivery {
        tasks::notify_webhook(
            &config_dir,
            tasks::WebhookRun {
                task: &task,
                agent: agent.as_ref(),
                id: &run_id,
                report: report.as_ref(),
                chat,
                before: turn.before.messages.len(),
                status,
                finish,
                complete: problem.is_none() && skipped.is_empty(),
            },
        )
        .await;
    }
    // In the interface's language: nobody may have the window open.
    let ui_text = crate::chat::ui_language::shown_text(&config_dir);
    let ended = end_message(timed_out, problem.as_ref(), &ui_text);
    notify(&app, &task.title, &with_skipped(ended, &skipped, &ui_text));
}

fn end_message(
    timed_out: bool,
    problem: Option<&tasks::RunProblem>,
    ui_text: &impl Fn(&str) -> String,
) -> String {
    if timed_out {
        ui_text("Your routine stopped: nobody approved its step in time.")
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
        connectors: None,
        project_review: None,
        project_task_id: None,
        project_agent: None,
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
    let follow_up = task
        .reply_in
        .as_ref()
        .and_then(|id| store::load_conversation(config_dir, id).ok())
        .filter(|c| !c.archived);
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
    #[tokio::test]
    async fn webhook_requires_the_exact_turn_and_checks_confidential_reads_before_release() {
        use super::super::{
            classification_tests::{classify, HERE},
            turn_tests::{request, says},
        };
        use crate::chat::host::testing::TestHost;
        use cortex_artifacts::Classification;
        use rig_core::test_utils::MockCompletionModel;

        for restricted in [false, true] {
            let host = Arc::new(TestHost::new());
            let dir = host.dir.path();
            let mut chat = Conversation::new("chat-1".into(), None, None);
            chat.title = "Brief".into();
            chat.messages = vec![Message::user("OLD-USER"), Message::assistant("OLD-ANSWER")];
            store::save_conversation(dir, &chat).unwrap();
            let prompt = if restricted {
                let canvas =
                    canvas::write(dir, "other", None, Some("Private"), "SECRET-MARKER", "user")
                        .unwrap();
                classify(&host, &canvas.id, Classification::Restricted);
                format!("Read <artifact id=\"{}\" title=\"Private\"/>", canvas.id)
            } else {
                "USER-MARKER".into()
            };
            let mut request = request(&prompt, ApprovalMode::Unattended);
            request.model = HERE.into();
            host.model(
                HERE,
                MockCompletionModel::from_stream_turns(vec![says("NEW-ANSWER")]).erase(),
            );
            let cancel = host.state.begin(&chat.id).unwrap();
            let captured = Arc::new(WebhookTurn::new(chat));
            let finish = WEBHOOK
                .scope(captured.clone(), run_turn_on(host.clone(), request, cancel))
                .await;
            assert_eq!(finish, Finish::Verified);
            let mut saved = store::load_conversation(dir, "chat-1").unwrap();
            assert_eq!(saved.confidential, restricted);
            assert_eq!(captured.matches(&saved), !restricted);
            saved.confidential = false;
            saved.messages[3] = Message::assistant("REPLACEMENT-MARKER");
            assert!(!captured.matches(&saved));
            saved
                .messages
                .extend([Message::user("next"), Message::assistant("OTHER-ANSWER")]);
            assert!(!captured.matches(&saved));
        }
    }

    #[tokio::test]
    async fn webhook_rejects_an_unsaved_confidential_read_even_on_failure() {
        use crate::chat::artifact_gate::Reader;
        let mut chat = Conversation::new("chat".into(), None, None);
        let captured = Arc::new(WebhookTurn::new(chat.clone()));
        let gate = Gate::new(Reader::Here);
        chat.messages.push(Message::user("USER-MARKER"));
        chat.times.push((0, Utc::now()));
        WEBHOOK
            .scope(captured.clone(), async {
                capture_webhook_start(&chat, None);
                assert!(gate.chat("SECRET-MARKER", true));
                capture_webhook_end(&chat, &gate);
            })
            .await;
        assert!(captured.started.get().is_some());
        assert!(captured.ended.get().is_none());
        assert!(!captured.matches(&chat));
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
        assert_eq!(
            missing_connection("Resume os meus emails", false, |_| false),
            Some(tasks::RunProblem::MissingConnection {
                connection: agents::Connection::Email
            })
        );
        assert_eq!(missing_connection("Read my inbox", false, |_| true), None);
        assert_eq!(missing_connection("Read my files", true, |_| false), None);
        assert_eq!(missing_connection("List my tasks", false, |_| false), None);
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
