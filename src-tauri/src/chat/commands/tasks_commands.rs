//! Scheduled tasks and the calendar of their runs.

use super::*;

#[tauri::command]
pub fn chat_activity_month(
    app: AppHandle,
    day: Option<chrono::NaiveDate>,
    project: Option<String>,
    offset: usize,
) -> Result<crate::chat::automation::activity_days::ActivityMonth, String> {
    crate::chat::automation::activity_days::month(&config_dir(&app)?, day, project, offset)
        .map_err(Into::into)
}

#[tauri::command]
pub fn chat_list_tasks(app: AppHandle) -> Result<Vec<TaskView>, String> {
    let dir = config_dir(&app)?;
    Ok(task_views(&app, &dir, crate::chat::tasks::load(&dir)))
}

#[tauri::command]
pub fn chat_save_task(
    app: AppHandle,
    state: State<'_, ChatState>,
    mut task: crate::chat::tasks::Task,
    own: Option<bool>,
) -> Result<Vec<TaskView>, String> {
    let dir = config_dir(&app)?;
    crate::chat::tasks::check_watched_folder(
        &dir,
        &mut task,
        &state.part::<crate::chat::code::PickedFolders>(),
    )?;
    let save = match own {
        Some(true) => crate::chat::tasks::save_from_editor,
        _ => crate::chat::tasks::save,
    };
    save(&dir, task)
        .map(|tasks| task_views(&app, &dir, tasks))
        .map_err(String::from)
}

#[tauri::command]
pub fn chat_delete_task(app: AppHandle, id: String) -> Result<Vec<TaskView>, String> {
    let dir = config_dir(&app)?;
    crate::chat::tasks::delete(&dir, &id)
        .map(|tasks| task_views(&app, &dir, tasks))
        .map_err(String::from)
}

#[tauri::command]
pub fn chat_run_task(app: AppHandle, id: String) -> Result<(), String> {
    crate::chat::tasks::run_now(&app, &id).map_err(String::from)
}

/// Planned task runs between two times, for the Scheduled page's calendar.
#[tauri::command]
pub fn chat_task_calendar(
    app: AppHandle,
    from: chrono::DateTime<chrono::Utc>,
    to: chrono::DateTime<chrono::Utc>,
) -> Result<Vec<crate::chat::tasks::Occurrence>, String> {
    if to < from || to - from > chrono::Duration::days(62) {
        return Err("Ask for at most two months.".into());
    }
    Ok(crate::chat::tasks::occurrences(
        &crate::chat::tasks::load(&config_dir(&app)?),
        from,
        to,
    ))
}

/// Picks a calendar (.ics) or contacts (.vcf) file; returns its path.
#[tauri::command]
pub async fn chat_pick_calendar_file(
    app: AppHandle,
    contacts: bool,
) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let (tx, rx) = tokio::sync::oneshot::channel();
    let dialog = app.dialog().file();
    let dialog = if contacts {
        dialog
            .set_title("Choose a contacts file")
            .add_filter("Contacts", &["vcf", "vcard"])
    } else {
        dialog
            .set_title("Choose a calendar file")
            .add_filter("Calendar", &["ics", "ical"])
    };
    dialog.pick_file(move |path| {
        let _ = tx.send(path);
    });
    Ok(rx
        .await
        .map_err(|e| e.to_string())?
        .and_then(|p| p.into_path().ok())
        .map(|p| p.to_string_lossy().into_owned()))
}

/// The calendars and contact files the assistant can read.
#[tauri::command]
pub fn chat_calendar_sources(app: AppHandle) -> Result<crate::chat::calendar::Settings, String> {
    Ok(crate::chat::calendar::load(&config_dir(&app)?))
}

/// Saves the calendars and contact files, after checking each one reads.
#[tauri::command]
pub async fn chat_set_calendar_sources(
    app: AppHandle,
    settings: crate::chat::calendar::Settings,
) -> Result<Vec<String>, String> {
    let dir = config_dir(&app)?;
    let mut report = Vec::new();
    for cal in &settings.calendars {
        let text = crate::chat::calendar::copies::read_and_keep(&dir, &cal.location)
            .await
            .map_err(|e| format!("{}: {e}", cal.name))?;
        let events = crate::chat::calendar::parse_ics(&text);
        if events.is_empty() && !text.contains("BEGIN:VCALENDAR") {
            return Err(format!(
                "{} is not a calendar (no ICS data there).",
                cal.name
            ));
        }
        report.push(format!("{}: {} events", cal.name, events.len()));
    }
    for book in &settings.contacts {
        let text = crate::chat::calendar::fetch(&book.location)
            .await
            .map_err(|e| format!("{}: {e}", book.name))?;
        let contacts = crate::chat::calendar::parse_vcards(&text);
        if contacts.is_empty() {
            return Err(format!(
                "{} has no contacts (a .vcf file is needed).",
                book.name
            ));
        }
        report.push(format!("{}: {} contacts", book.name, contacts.len()));
    }
    crate::chat::calendar::save(&dir, &settings)?;
    crate::chat::calendar::copies::keep_only(&dir, &settings);
    Ok(report)
}

/// Today's calendar events for Hoje, between `from` and `to` (the local day), from this
/// computer only: calendar files and the copies of linked calendars. Never fetches.
#[tauri::command]
pub fn chat_calendar_today(
    app: AppHandle,
    from: chrono::DateTime<chrono::Utc>,
    to: chrono::DateTime<chrono::Utc>,
    day: chrono::NaiveDate,
) -> Result<crate::chat::calendar::TodayCalendar, String> {
    if to < from || to - from > chrono::Duration::days(2) {
        return Err("Ask for one day.".into());
    }
    Ok(crate::chat::calendar::copies::today(
        &config_dir(&app)?,
        from,
        to,
        day,
    ))
}

/// Reads the linked calendars again when the person asks ("Refresh" on Hoje); returns the
/// ones that could not be read.
#[tauri::command]
pub async fn chat_calendar_refresh(app: AppHandle) -> Result<Vec<String>, String> {
    Ok(crate::chat::calendar::copies::refresh(&config_dir(&app)?).await)
}

/// Adds a comment to a scheduled task, or removes one (`remove`, its index).
#[tauri::command]
pub fn chat_task_comment(
    app: AppHandle,
    id: String,
    text: Option<String>,
    remove: Option<usize>,
) -> Result<Vec<crate::chat::tasks::Task>, String> {
    crate::chat::tasks::comment(&config_dir(&app)?, &id, text.as_deref(), remove)
        .map_err(String::from)
}

/// The feed subscriptions, for Ligações → Web search.
#[tauri::command]
pub(crate) fn chat_feeds(
    app: AppHandle,
) -> Result<crate::chat::tasks::feeds::FeedSettings, String> {
    Ok(crate::chat::tasks::feeds::feed_settings(&config_dir(&app)?))
}

/// Subscribes to a feed: its address is fetched once, now, to check it and read its title.
#[tauri::command]
pub(crate) async fn chat_add_feed(
    app: AppHandle,
    url: String,
) -> Result<crate::chat::tasks::feeds::FeedSettings, String> {
    crate::chat::tasks::feeds::add_feed(&config_dir(&app)?, &url)
        .await
        .map_err(String::from)
}

#[tauri::command]
pub(crate) fn chat_remove_feed(
    app: AppHandle,
    url: String,
) -> Result<crate::chat::tasks::feeds::FeedSettings, String> {
    crate::chat::tasks::feeds::remove_feed(&config_dir(&app)?, &url).map_err(String::from)
}

/// Whether reading an item marks it read (an advanced option; off by default).
#[tauri::command]
pub(crate) fn chat_set_feed_options(
    app: AppHandle,
    mark_on_read: bool,
) -> Result<crate::chat::tasks::feeds::FeedSettings, String> {
    crate::chat::tasks::feeds::set_mark_on_read(&config_dir(&app)?, mark_on_read)
        .map_err(String::from)
}

/// What an OPML import added, and the subscriptions after it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OpmlImport {
    added: usize,
    settings: crate::chat::tasks::feeds::FeedSettings,
}

/// Adds the feeds of an OPML file's text; nothing is fetched.
#[tauri::command]
pub(crate) fn chat_import_opml(app: AppHandle, text: String) -> Result<OpmlImport, String> {
    let (settings, added) =
        crate::chat::tasks::feeds::import_opml(&config_dir(&app)?, &text).map_err(String::from)?;
    Ok(OpmlImport { added, settings })
}

/// The subscriptions as an OPML document, for the window to save.
#[tauri::command]
pub(crate) fn chat_export_opml(app: AppHandle) -> Result<String, String> {
    Ok(crate::chat::tasks::feeds::export_opml(&config_dir(&app)?))
}
