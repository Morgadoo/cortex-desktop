//! The app's background loop: due tasks, mirrored libraries and the daily maintenance jobs.

use super::*;
use crate::chat::{error::ChatError, ChatState};
use cortex_artifacts::RunTrigger;
use tauri::Manager;

/// Starts the scheduler loop.
pub fn start(app: AppHandle) {
    // Before any run can start: the runs the last session left marked running are over.
    if let Ok(config_dir) = crate::settings::get_config_dir(&app) {
        let closed = close_interrupted(&config_dir);
        if closed > 0 {
            info!("closed {closed} scheduled runs the app closed under");
        }
    }
    tauri::async_runtime::spawn(async move {
        // Let the window and providers settle before the first check.
        tokio::time::sleep(Duration::from_secs(5)).await;
        super::sent_before::ask(&app).await;
        let mut ticks: u64 = 0;
        loop {
            // Reminders first (R4.9): one that is due must not wait for a library to sync.
            if let Ok(config_dir) = crate::settings::get_config_dir(&app) {
                show_reminders(&app, &config_dir);
                // Every 2 minutes: it asks about every chat that something was saved from.
                if ticks.is_multiple_of(4) {
                    let settle = move || crate::chat::kept_here::settle_or_log(&config_dir);
                    let _ = tokio::task::spawn_blocking(settle).await;
                }
            }
            // Mirrored library folders: at start, then every 10 minutes.
            if ticks.is_multiple_of(20) {
                if let Ok(config_dir) = crate::settings::get_config_dir(&app) {
                    let (dir, on) = (config_dir.clone(), app.clone());
                    let folders = move || crate::chat::libraries::sync_all(&dir, &on.state());
                    let _ = tokio::task::spawn_blocking(folders).await;
                    // Connector documents: the connectors answer slower, so after the folders.
                    let connectors = crate::chat::tools::registry_connectors(&app);
                    for library in crate::chat::libraries::list(&config_dir)
                        .into_iter()
                        .filter(|l| !l.connectors.is_empty())
                    {
                        let _alone = app.state::<ChatState>().syncing(&library.id).await;
                        match crate::chat::libraries::sync_connectors(
                            &config_dir,
                            &library.id,
                            &connectors,
                        )
                        .await
                        {
                            Ok(r) if r.added + r.updated + r.removed > 0 => log::info!(
                                "synced connectors of library {}: +{} ~{} -{}",
                                library.name,
                                r.added,
                                r.updated,
                                r.removed
                            ),
                            Ok(_) => {}
                            Err(e) => log::warn!(
                                "could not sync connectors of library {}: {e}",
                                library.name
                            ),
                        }
                    }
                }
            }
            ticks += 1;
            if let Ok(config_dir) = crate::settings::get_config_dir(&app) {
                for task in take_due(&config_dir, Utc::now()) {
                    info!("running scheduled task {}", task.title);
                    let app = app.clone();
                    tauri::async_runtime::spawn(async move {
                        crate::chat::engine::run_task(app, task, RunTrigger::Schedule).await
                    });
                }
                #[cfg(feature = "self-improvement")]
                {
                    // The kernel's maintenance jobs: lifecycle and regression checks daily, evals
                    // nightly when on, the review weekly when on (`maintenance`, tested on its own).
                    let due = maintenance(&config_dir, Utc::now()).await;
                    let (evals_app, review_app) = (app.clone(), app.clone());
                    dispatch(
                        due,
                        move |model| {
                            let host: std::sync::Arc<dyn crate::chat::host::Host> =
                                std::sync::Arc::new(crate::chat::host::TauriHost::new(evals_app));
                            tauri::async_runtime::spawn(async move {
                                crate::chat::evals::nightly_and_notify(&host, &model).await
                            });
                        },
                        move |task| {
                            tauri::async_runtime::spawn(async move {
                                crate::chat::engine::run_task(
                                    review_app,
                                    task,
                                    RunTrigger::Schedule,
                                )
                                .await
                            });
                        },
                    );
                }
                for task in take_new_files(&config_dir, std::time::SystemTime::now()) {
                    info!("new files started task {}", task.title);
                    let app = app.clone();
                    tauri::async_runtime::spawn(async move {
                        crate::chat::engine::run_task(app, task, RunTrigger::Folder).await
                    });
                }
                // Feeds: every 10 minutes (the first tick is right after start).
                if ticks % 20 == 1 {
                    for task in take_new_feed_items(&config_dir).await {
                        info!("new feed items started task {}", task.title);
                        let app = app.clone();
                        tauri::async_runtime::spawn(async move {
                            crate::chat::engine::run_task(app, task, RunTrigger::Feed).await
                        });
                    }
                }
            }
            tokio::time::sleep(Duration::from_secs(30)).await;
        }
    });
}

/// Runs a task now, outside its schedule ("Run now"); refused while a run of it is going.
pub(in crate::chat) fn run_now(app: &AppHandle, id: &str) -> Result<(), ChatError> {
    let config_dir = crate::settings::get_config_dir(app).map_err(ChatError::Invalid)?;
    let runs = tauri::Manager::state::<crate::chat::ChatState>(app)
        .part::<crate::chat::scheduled_runs::ScheduledRuns>();
    let task = start_now(&config_dir, id, |task| runs.is_running(task))?;
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        crate::chat::engine::run_task(app, task, RunTrigger::Manual).await
    });
    Ok(())
}

#[cfg(feature = "self-improvement")]
/// What one tick of the scheduler's maintenance found due, and did where it needs no running app.
#[derive(Debug, Default)]
pub struct Maintenance {
    /// The daily lifecycle pass, when it ran.
    pub lifecycle: Option<crate::chat::lifecycle::Report>,
    /// The daily regression checks, run with the lifecycle pass.
    pub checked: Option<crate::chat::script_tools::Checked>,
    /// The model to run the user's eval suites on, when the nightly run is due.
    pub evals_on: Option<String>,
    /// The weekly review to run, when due.
    pub review: Option<Task>,
}

#[cfg(feature = "self-improvement")]
/// Starts what [`maintenance`] found due that needs the app: the eval suites on their model, and
/// the review as a task. What already ran is logged.
pub(in crate::chat::automation) fn dispatch(
    due: Maintenance,
    start_evals: impl FnOnce(String),
    start_review: impl FnOnce(Task),
) {
    if due.lifecycle.as_ref().is_some_and(|r| !r.is_empty()) {
        info!("lifecycle: {:?}", due.lifecycle);
    }
    if due
        .checked
        .as_ref()
        .is_some_and(|c| c != &Default::default())
    {
        info!("regression checks: {:?}", due.checked);
    }
    if let Some(model) = due.evals_on {
        start_evals(model);
    }
    if let Some(task) = due.review {
        info!("running the weekly knowledge review");
        start_review(task);
    }
}

#[cfg(feature = "self-improvement")]
/// The kernel's scheduled maintenance, as of `now`: the lifecycle pass and every written tool's
/// regression checks once a day; the eval suites nightly and the knowledge review (with the
/// week's failures) weekly, when turned on. The loop runs what this returns that needs the app.
pub(in crate::chat::automation) async fn maintenance(
    config_dir: &Path,
    now: DateTime<Utc>,
) -> Maintenance {
    let mut due = Maintenance::default();
    if let Some(report) = crate::chat::lifecycle::daily(config_dir, now).await {
        due.lifecycle = Some(report);
        due.checked = Some(crate::chat::script_tools::check_all(config_dir).await);
    }
    if crate::chat::learning::take_evals(config_dir, now) {
        // With Privado on the weekly evals run on a model here, or are skipped (R5.8).
        if let Some(model) = crate::chat::providers::load(config_dir).default_model {
            due.evals_on = crate::chat::connect::errand(config_dir, &model).await.ok();
        }
    }
    if crate::chat::learning::take_review(config_dir, now) {
        due.review = Some(crate::chat::learning::review_task(config_dir));
    }
    due
}

/// Shows a desktop notification for every reminder that is due and tells the window its lists
/// changed. Nothing else happens: no model runs and nothing leaves the computer.
fn show_reminders(app: &AppHandle, config_dir: &Path) {
    use crate::chat::host::Host;
    let fired = crate::chat::project_tasks::stored::fire_reminders(config_dir, Utc::now());
    if fired.is_empty() {
        return;
    }
    let ui_text = crate::chat::ui_language::shown_text(config_dir);
    let host = crate::chat::host::TauriHost::new(app.clone());
    for f in fired {
        // One missed while the app was closed says when it was for.
        let title = if f.reminder.late {
            let at = f.reminder.at.with_timezone(&chrono::Local);
            ui_text("Reminder for {0}").replace("{0}", &at.format("%d/%m %H:%M").to_string())
        } else {
            ui_text("Reminder")
        };
        let body = if f.project.is_empty() {
            f.reminder.title.clone()
        } else {
            format!("{}\n{}", f.reminder.title, f.project)
        };
        info!("reminder shown");
        crate::chat::engine::notify(app, &title, &body);
        host.emit(crate::chat::engine::ChatEvent::Tasks {
            conversation_id: String::new(),
            project_id: f.project_id,
        });
    }
}
