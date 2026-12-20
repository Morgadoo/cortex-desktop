//! A project's tasks and the person's own list (R4.9): the Tasks tab's list, adding, ticking, editing, removing and restoring tasks, reviewing proposals, the next step, the project's state, and today's overview.

use chrono::{DateTime, NaiveDate, Utc};

use super::*;
use crate::chat::artifacts::ArtifactStore;
use crate::chat::host::{Host, TauriHost};
use crate::chat::project_tasks::stored::{self, Author, Owner};
use crate::chat::project_tasks::{
    self, AddedBy, Details, List, ProjectState, Task, TaskEdit, TasksOverview,
};

/// Applies `apply` to the list of `project_id` (empty for the person's own) as one version by
/// the person, tells the window and returns the list after it.
fn change(
    app: &AppHandle,
    project_id: &str,
    message: &str,
    apply: impl FnOnce(&mut List) -> Result<(), crate::chat::error::ChatError>,
) -> Result<List, String> {
    let dir = config_dir(app)?;
    let projects = store::load_projects(&dir);
    let owner = Owner::named(&projects, project_id)?;
    let (_, list) = stored::update(
        &ArtifactStore::local(&dir),
        owner,
        Author::Person,
        message,
        apply,
    )?;
    TauriHost::new(app.clone()).emit(crate::chat::engine::ChatEvent::Tasks {
        conversation_id: String::new(),
        project_id: project_id.to_string(),
    });
    Ok(list)
}

/// The tasks of a project, or the person's own for an empty id.
#[tauri::command]
pub(crate) fn chat_tasks(app: AppHandle, project_id: String) -> Result<List, String> {
    let dir = config_dir(&app)?;
    Owner::named(&store::load_projects(&dir), &project_id)?;
    Ok(stored::load(&ArtifactStore::local(&dir), &project_id)?)
}

/// The person adds a task.
#[tauri::command]
pub(crate) fn chat_add_task(
    app: AppHandle,
    project_id: String,
    title: String,
    decision_id: Option<String>,
    due: Option<NaiveDate>,
    remind_at: Option<DateTime<Utc>>,
) -> Result<List, String> {
    let now = Utc::now();
    let details = Details {
        due,
        remind_at,
        ..Details::default()
    };
    change(&app, &project_id, "Added", |list| {
        let id = list.add(&title, details, AddedBy::Person, now)?;
        if let Some(key) = decision_id {
            use crate::chat::decision_log;
            let log = decision_log::stored::load(
                &ArtifactStore::local(
                    &config_dir(&app).map_err(crate::chat::error::ChatError::Invalid)?,
                ),
                &project_id,
            )?;
            if !log
                .decisions
                .iter()
                .any(|d| d.id == key && d.status == decision_log::Status::Active && d.text == title)
            {
                return Err(crate::chat::error::ChatError::Invalid(
                    "This project source is no longer available.".into(),
                ));
            }
            if let Some(task) = list.tasks.iter_mut().find(|t| t.id == id) {
                task.decision_id = Some(key);
            }
        }
        Ok(())
    })
}

/// The person changes a task's title, note, due day or reminder.
#[tauri::command]
pub(crate) fn chat_edit_task(
    app: AppHandle,
    project_id: String,
    id: String,
    edit: TaskEdit,
) -> Result<List, String> {
    let now = Utc::now();
    change(&app, &project_id, "Changed", |list| {
        list.edit(&id, edit, now)
    })
}

/// The person ticks a task or opens it again.
#[tauri::command]
pub(crate) fn chat_set_task_done(
    app: AppHandle,
    project_id: String,
    id: String,
    done: bool,
) -> Result<List, String> {
    let now = Utc::now();
    let message = if done { "Completed" } else { "Reopened" };
    change(&app, &project_id, message, |list| {
        list.set_done(&id, done, now)
    })
}

/// The person deletes a task. The window keeps it for the Undo toast (`chat_restore_task`).
#[tauri::command]
pub(crate) fn chat_remove_task(
    app: AppHandle,
    project_id: String,
    id: String,
) -> Result<List, String> {
    change(&app, &project_id, "Deleted", |list| {
        list.remove(&id).map(|_| ())
    })
}

/// Undo of a deletion: the task goes back as it was.
#[tauri::command]
pub(crate) fn chat_restore_task(
    app: AppHandle,
    project_id: String,
    task: Task,
) -> Result<List, String> {
    change(&app, &project_id, "Restored", |list| list.restore(task))
}

/// The person accepts some proposals and declines others, in one version.
#[tauri::command]
pub(crate) fn chat_review_tasks(
    app: AppHandle,
    project_id: String,
    accept: Vec<String>,
    decline: Vec<String>,
) -> Result<List, String> {
    let now = Utc::now();
    change(&app, &project_id, "Reviewed", |list| {
        for id in &accept {
            list.accept(id, None, now)?;
        }
        for id in &decline {
            list.decline(id, now)?;
        }
        Ok(())
    })
}

/// The person chooses the next step, or with no id clears it; a waiting suggestion is answered.
#[tauri::command]
pub(crate) fn chat_set_next_task(
    app: AppHandle,
    project_id: String,
    id: Option<String>,
) -> Result<List, String> {
    change(&app, &project_id, "Next step", |list| {
        list.set_next(id.as_deref())
    })
}

/// The person says whether the project is active, paused or finished.
#[tauri::command]
pub(crate) fn chat_set_project_state(
    app: AppHandle,
    project_id: String,
    state: ProjectState,
) -> Result<List, String> {
    change(&app, &project_id, "State", |list| {
        list.state = state;
        Ok(())
    })
}

/// Today across every list: what is due, today's reminders, and each list's state and next step.
#[tauri::command]
pub(crate) fn chat_tasks_overview(app: AppHandle) -> Result<TasksOverview, String> {
    let dir = config_dir(&app)?;
    let lists = stored::load_all(&ArtifactStore::local(&dir));
    let local_day = |at: DateTime<Utc>| at.with_timezone(&chrono::Local).date_naive();
    Ok(project_tasks::overview(
        &lists,
        local_day(Utc::now()),
        local_day,
    ))
}
