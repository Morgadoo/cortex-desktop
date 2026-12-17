//! A scheduled task's run: its chat, model and tools, and what is recorded and notified. A run
//! under an agent also leaves its report in the artifact store (R6.8, `run_results`).

use super::*;

/// The model the task runs on, with Privado on the one here nearest to Equilibrado (R5.8);
/// `None` when there is none, with the task recorded as failed and the person told why.
async fn run_model(
    app: &AppHandle,
    config_dir: &std::path::Path,
    task: &tasks::Task,
    model: Option<String>,
) -> Option<String> {
    let found = match model {
        Some(model) => crate::chat::connect::for_run(config_dir, &model).await,
        None => Err(ChatError::Invalid("no model to run on".into())),
    };
    match found {
        Ok(model) => Some(model),
        Err(e) => {
            warn!("scheduled task {} not run: {e}", task.title);
            tasks::record(config_dir, &task.id, "", tasks::TaskStatus::Failed);
            if crate::chat::connect::skipped(&e) {
                notify(app, &task.title, &e.to_string());
            }
            None
        }
    }
}

/// Runs a scheduled task: a new unread conversation with the task's prompt, under its agent;
/// `trigger` says what started it. Its start and end are recorded in the activity log (R6.11),
/// the end with the id of the run its report carries (R6.8).
pub(in crate::chat) async fn run_task(
    app: AppHandle,
    task: tasks::Task,
    trigger: cortex_artifacts::RunTrigger,
) {
    let Ok(config_dir) = config_dir(&app) else {
        return;
    };
    let started = Utc::now();
    let agent = task
        .agent_id
        .as_deref()
        .and_then(|a| agents::find(&config_dir, a));
    let logged = log_run(&config_dir, &task, agent.as_ref(), trigger);
    let providers_file = providers::load(&config_dir);
    let model = task
        .model
        .clone()
        .or_else(|| agent.as_ref().and_then(|a| a.model.clone()))
        .or(providers_file.default_model.clone());
    let Some(model) = run_model(&app, &config_dir, &task, model).await else {
        logged("", crate::chat::audit::Outcome::Failed, None);
        return;
    };
    // A follow-up continues the chat it was asked in, while that chat still exists.
    let follow_up = task
        .reply_in
        .as_ref()
        .and_then(|id| store::load_conversation(&config_dir, id).ok())
        .filter(|c| !c.archived);
    let id = match follow_up {
        Some(mut conversation) => {
            conversation.unread = true;
            if let Err(e) = store::save_conversation(&config_dir, &conversation) {
                warn!("could not continue a chat for {}: {e}", task.title);
                return;
            }
            conversation.id
        }
        None => {
            let id = uuid::Uuid::new_v4().to_string();
            let mut conversation = Conversation::new(id.clone(), None, Some(model.clone()));
            conversation.title = task.title.clone();
            conversation.agent_id = task.agent_id.clone();
            conversation.task_id = Some(task.id.clone());
            conversation.unread = true;
            if let Err(e) = store::save_conversation(&config_dir, &conversation) {
                warn!("could not start scheduled task {}: {e}", task.title);
                return;
            }
            id
        }
    };
    // Where the run's own messages start, for its report.
    let before = store::load_conversation(&config_dir, &id).map_or(0, |c| c.messages.len());
    let prompt = tasks::run_prompt(&task);
    let text = if task.reply_in.as_deref() == Some(id.as_str()) {
        format!("(Scheduled follow-up: {}) {}", task.title, prompt)
    } else {
        prompt
    };
    let Some(cancel) = app.state::<ChatState>().begin(&id) else {
        return;
    };
    logged(&id, crate::chat::audit::Outcome::Started, None);
    let request = TurnRequest {
        conversation_id: id.clone(),
        text,
        model,
        speed: if agent.as_ref().is_some_and(|a| a.think) {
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
        workdir: None,
        folders: Vec::new(),
        connectors: None,
        route_notes: Vec::new(),
        route: None,
        tools_off: Vec::new(),
        max_steps: None,
        only_tools: None,
        system: None,
        skills_off: Vec::new(),
        facts_off: Vec::new(),
        pages_off: Vec::new(),
        instructions_off: false,
        ui_language: None,
    };
    run_turn(app.clone(), request, cancel).await;
    let finished = store::load_conversation(&config_dir, &id).ok();
    let answered = finished
        .as_ref()
        .and_then(|c| c.messages.last())
        .is_some_and(|m| matches!(m, Message::Assistant(_)));
    let status = if answered {
        tasks::TaskStatus::Ok
    } else {
        tasks::TaskStatus::Failed
    };
    tasks::record(&config_dir, &task.id, &id, status);
    let report = match (agent.as_ref(), finished.as_ref()) {
        (Some(agent), Some(chat)) => crate::chat::run_results::record(
            &config_dir,
            &crate::chat::run_results::Run {
                agent,
                task: &task,
                trigger,
                chat_id: &id,
                started,
                ended: Utc::now(),
                messages: chat.messages.get(before..).unwrap_or_default(),
                finished: answered,
                confidential: chat.confidential,
            },
        ),
        _ => None,
    };
    logged(&id, crate::chat::audit::Outcome::ended(answered), report);
    let answer = finished
        .as_ref()
        .and_then(|c| c.messages.last())
        .map(crate::chat::context::message_text)
        .unwrap_or_default();
    tasks::notify_webhook(&task, &id, status, &answer).await;
    notify(
        &app,
        &task.title,
        if answered {
            "Your scheduled task finished."
        } else {
            "Your scheduled task could not finish."
        },
    );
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
