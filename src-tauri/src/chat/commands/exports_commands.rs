//! Exports and imports: conversations, canvases, agents, the activity log, diagnostics, everything, and archives and other apps' exports brought in.

use super::*;
use crate::chat::error::ChatError;

/// Saves the activity log (the last `days`, or all) where the user chooses: as JSON Lines
/// (`jsonl`: the chain's head first, then each entry as stored, so the hashes can be checked) or
/// CSV for a spreadsheet.
#[tauri::command]
pub async fn chat_export_audit(
    app: AppHandle,
    format: String,
    days: Option<i64>,
) -> Result<bool, String> {
    use tauri_plugin_dialog::DialogExt;
    let since = days
        .filter(|d| *d > 0)
        .map(|d| chrono::Utc::now() - chrono::Duration::days(d));
    let dir = config_dir(&app)?;
    let (text, ext) = if format == "csv" {
        let entries = crate::chat::audit::entries(&dir, since);
        (crate::chat::audit::to_csv(&entries), "csv")
    } else {
        (crate::chat::audit::to_jsonl(&dir, since), "jsonl")
    };
    let Some(target) = crate::support::dialogs::save_file(
        &app,
        app.dialog().file().set_file_name(format!(
            "cortex-activity-{}.{ext}",
            chrono::Local::now().format("%Y-%m-%d")
        )),
    )
    .await?
    else {
        return Ok(false);
    };
    std::fs::write(target.into_path().map_err(|e| e.to_string())?, text)
        .map_err(|e| e.to_string())?;
    Ok(true)
}

/// Imports a ChatGPT or Claude data export (the zip, or its conversations.json).
#[tauri::command]
pub async fn chat_import_conversations(
    app: AppHandle,
) -> Result<Option<crate::chat::import::ImportReport>, String> {
    use tauri_plugin_dialog::DialogExt;
    let Some(path) = crate::support::dialogs::pick_file(
        app.dialog()
            .file()
            .set_title("Import a ChatGPT or Claude export")
            .add_filter("Export", &["zip", "json"]),
    )
    .await?
    else {
        return Ok(None);
    };
    let path = path.into_path().map_err(|e| e.to_string())?;
    let dir = config_dir(&app)?;
    tokio::task::spawn_blocking(move || crate::chat::import::import(&dir, &path))
        .await
        .map_err(|e| e.to_string())?
        .map(Some)
        .map_err(String::from)
}

/// Writes a conversation as Markdown to a file the user picks.
#[tauri::command]
pub async fn chat_export_conversation(app: AppHandle, id: String) -> Result<bool, String> {
    use tauri_plugin_dialog::DialogExt;
    let conversation = store::load_conversation(&config_dir(&app)?, &id)?;
    crate::chat::traces::signal(&config_dir(&app)?, &id, None, "exported");
    let ui_text = crate::chat::ui_language::shown_text(&config_dir(&app)?);
    let text = conversation_markdown(&conversation, &ui_text);
    let Some(path) = crate::support::dialogs::save_file(
        &app,
        app.dialog()
            .file()
            .set_file_name(format!("{}.md", sanitize_file_name(&conversation.title)))
            .add_filter("Markdown", &["md"]),
    )
    .await?
    else {
        return Ok(false);
    };
    let path = path.into_path().map_err(|e| e.to_string())?;
    crate::chat::at_rest::write(path, text).map_err(|e| e.to_string())?;
    Ok(true)
}

/// Writes a canvas as Markdown to a file the user picks.
#[tauri::command]
pub async fn chat_export_canvas(app: AppHandle, id: String) -> Result<bool, String> {
    use tauri_plugin_dialog::DialogExt;
    let dir = config_dir(&app)?;
    let canvas = crate::chat::canvas::load(&dir, &id)?;
    // Diagrams, code files and images are saved as their own file, as stored.
    if matches!(canvas.kind.as_str(), "diagram" | "code" | "image") {
        // The same file "Copy to repository" writes.
        let (extension, bytes) =
            crate::chat::canvas::repo_file(&dir, &id)?.ok_or("This canvas has no file.")?;
        let dialog = app
            .dialog()
            .file()
            .set_file_name(format!("{}.{extension}", sanitize_file_name(&canvas.title)))
            .add_filter(extension.to_uppercase(), &[extension.as_str()]);
        let Some(path) = crate::support::dialogs::save_file(&app, dialog).await? else {
            return Ok(false);
        };
        let path = path.into_path().map_err(|e| e.to_string())?;
        crate::chat::at_rest::write(path, bytes).map_err(|e| e.to_string())?;
        return Ok(true);
    }
    let sheet = canvas.kind == "sheet";
    let web_app = canvas.kind == "app";
    let dialog = app.dialog().file();
    let multi_file = web_app && crate::chat::canvas::app_files(canvas.content()).is_some();
    let dialog = if multi_file {
        // Its files, as a ZIP to unpack and open index.html.
        dialog
            .set_file_name(format!("{}.zip", sanitize_file_name(&canvas.title)))
            .add_filter("ZIP archive", &["zip"])
    } else if web_app {
        // A single HTML file that runs in any browser.
        dialog
            .set_file_name(format!("{}.html", sanitize_file_name(&canvas.title)))
            .add_filter("Web page", &["html"])
    } else if sheet {
        dialog
            .set_file_name(format!("{}.xlsx", sanitize_file_name(&canvas.title)))
            .add_filter("Excel workbook", &["xlsx"])
            .add_filter("CSV", &["csv"])
    } else {
        dialog
            .set_file_name(format!("{}.md", sanitize_file_name(&canvas.title)))
            .add_filter("Markdown", &["md"])
    };
    let Some(path) = crate::support::dialogs::save_file(&app, dialog).await? else {
        return Ok(false);
    };
    let path = path.into_path().map_err(|e| e.to_string())?;
    if sheet {
        // Its formulas are calculated first, which may take seconds.
        tokio::task::spawn_blocking(move || {
            crate::chat::sheets::export(canvas.content(), &canvas.title, &path)
        })
        .await
        .map_err(|e| e.to_string())??;
        return Ok(true);
    }
    if multi_file {
        crate::chat::at_rest::write(path, crate::chat::canvas::app_zip(canvas.content())?)
            .map_err(|e| e.to_string())?;
        return Ok(true);
    }
    if web_app {
        crate::chat::at_rest::write(path, crate::chat::canvas::app_html(canvas.content()))
            .map_err(|e| e.to_string())?;
        return Ok(true);
    }
    crate::chat::at_rest::write(path, canvas.content()).map_err(|e| e.to_string())?;
    Ok(true)
}

/// Exports a document to Word or PDF, to a file the user picks, and records the export in its
/// envelope. `None` when the user cancels.
#[tauri::command]
pub async fn chat_export_document(
    app: AppHandle,
    id: String,
    format: crate::chat::document_export::DocumentFormat,
) -> Result<Option<crate::chat::document_export::DocumentExport>, String> {
    use tauri_plugin_dialog::DialogExt;
    let dir = config_dir(&app)?;
    let title = crate::chat::document_export::title(&dir, &id)?;
    let ext = format.extension();
    let Some(path) = crate::support::dialogs::save_file(
        &app,
        app.dialog()
            .file()
            .set_file_name(format!("{}.{ext}", sanitize_file_name(&title)))
            .add_filter(format.filter(), &[ext]),
    )
    .await?
    else {
        return Ok(None);
    };
    let path = path.into_path().map_err(|e| e.to_string())?;
    tokio::task::spawn_blocking(move || {
        crate::chat::document_export::export_to(&dir, &id, format, &path)
    })
    .await
    .map_err(|e| e.to_string())?
    .map(Some)
    .map_err(String::from)
}

/// Saves a text the reply set apart, alone, as Word, PDF or (with no `format`) Markdown, to a
/// file the user picks. `None` when the user cancels.
#[tauri::command]
pub(crate) async fn chat_export_text(
    app: AppHandle,
    text: String,
    format: Option<crate::chat::document_export::DocumentFormat>,
) -> Result<Option<crate::chat::document_export::DocumentExport>, String> {
    use tauri_plugin_dialog::DialogExt;
    let title = crate::chat::document_export::text_title(&text);
    let (ext, filter) = format.map_or(("md", "Markdown"), |f| (f.extension(), f.filter()));
    let Some(path) = crate::support::dialogs::save_file(
        &app,
        app.dialog()
            .file()
            .set_file_name(format!("{}.{ext}", sanitize_file_name(&title)))
            .add_filter(filter, &[ext]),
    )
    .await?
    else {
        return Ok(None);
    };
    let path = path.into_path().map_err(|e| e.to_string())?;
    tokio::task::spawn_blocking(move || crate::chat::document_export::text_to(&text, format, &path))
        .await
        .map_err(|e| e.to_string())?
        .map(Some)
        .map_err(String::from)
}

/// Exports a presentation to PDF (one page per slide) or to its Marp Markdown, to a file the user
/// picks, and records the export in its envelope. `None` when the user cancels.
#[tauri::command]
pub async fn chat_export_presentation(
    app: AppHandle,
    id: String,
    format: crate::chat::presentation::PresentationFormat,
) -> Result<Option<crate::chat::presentation::PresentationExport>, String> {
    use tauri_plugin_dialog::DialogExt;
    let dir = config_dir(&app)?;
    let title = crate::chat::presentation::title(&dir, &id)?;
    let ext = format.extension();
    let Some(path) = crate::support::dialogs::save_file(
        &app,
        app.dialog()
            .file()
            .set_file_name(format!("{}.{ext}", sanitize_file_name(&title)))
            .add_filter(format.filter(), &[ext]),
    )
    .await?
    else {
        return Ok(None);
    };
    let path = path.into_path().map_err(|e| e.to_string())?;
    tokio::task::spawn_blocking(move || {
        crate::chat::presentation::export_to(&dir, &id, format, &path)
    })
    .await
    .map_err(|e| e.to_string())?
    .map(Some)
    .map_err(String::from)
}

/// A diagnostics file for a bug report: versions, platform, settings and counts, never what was
/// said, typed or stored. Saved where the user picks.
#[tauri::command]
pub async fn chat_export_diagnostics(app: AppHandle) -> Result<bool, String> {
    use tauri_plugin_dialog::DialogExt;
    let dir = config_dir(&app)?;
    let providers = crate::chat::providers::load(&dir);
    let enabled: Vec<&String> = providers
        .providers
        .iter()
        .filter(|(_, p)| p.enabled)
        .map(|(k, _)| k)
        .collect();
    let report = serde_json::json!({
        "app": { "name": "Cortex", "version": env!("CARGO_PKG_VERSION") },
        "platform": { "os": std::env::consts::OS, "arch": std::env::consts::ARCH, "family": std::env::consts::FAMILY },
        "providersEnabled": enabled,
        "defaultModel": providers.default_model,
        "counts": {
            "conversations": store::list_conversations(&dir).len(),
            "libraries": crate::chat::libraries::list(&dir).len(),
            "agents": crate::chat::agents::load(&dir).len(),
            "tasks": crate::chat::tasks::load(&dir).len(),
            "scriptTools": crate::chat::script_tools::list(&dir).len(),
        },
        "features": {
            "semanticSearch": crate::chat::embeddings::ready(&crate::chat::embeddings::load(&dir)),
            "localApi": crate::chat::api_server::load(&dir).enabled,
            "computerUse": crate::chat::computer::load(&dir).enabled,
            "sandboxLanguages": crate::chat::sandbox::languages(),
        },
        "localApiRecent": crate::chat::api_server::recent(&app.state::<crate::chat::api_server::ApiServer>()).into_iter().take(20).map(|e| serde_json::json!({ "endpoint": e.endpoint, "status": e.status, "ms": e.ms })).collect::<Vec<_>>(),
        "createdAt": chrono::Utc::now(),
    });
    let Some(path) = crate::support::dialogs::save_file(
        &app,
        app.dialog()
            .file()
            .set_file_name("cortex-diagnostics.json")
            .add_filter("JSON", &["json"]),
    )
    .await?
    else {
        return Ok(false);
    };
    let path = path.into_path().map_err(|e| e.to_string())?;
    crate::chat::at_rest::write(
        path,
        serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    Ok(true)
}

/// Adds every page and document of a ZIP the user picks (a Notion export, a folder of notes)
/// to a library.
#[tauri::command]
pub async fn chat_import_archive(
    app: AppHandle,
    library_id: String,
) -> Result<Option<crate::chat::libraries::ArchiveReport>, String> {
    use tauri_plugin_dialog::DialogExt;
    let Some(path) = crate::support::dialogs::pick_file(
        app.dialog()
            .file()
            .set_title("Import an export (Notion, Confluence, notes)")
            .add_filter("ZIP archive", &["zip"]),
    )
    .await?
    else {
        return Ok(None);
    };
    let path = path.into_path().map_err(|e| e.to_string())?;
    let dir = config_dir(&app)?;
    tokio::task::spawn_blocking(move || {
        let bytes = crate::chat::at_rest::read(&path)
            .map_err(|e| e.to_string())
            .map_err(ChatError::Invalid)?;
        crate::chat::libraries::import_archive(&dir, &library_id, &bytes)
    })
    .await
    .map_err(|e| e.to_string())?
    .map(Some)
    .map_err(String::from)
}

/// Saves an agent, its notebook and the skills it uses as one file, to back up or share.
#[tauri::command]
pub async fn chat_export_agent(app: AppHandle, id: String) -> Result<bool, String> {
    use tauri_plugin_dialog::DialogExt;
    let dir = config_dir(&app)?;
    let mut bundle = crate::chat::agents::bundle(&dir, &id)?;
    // The tool servers it uses travel with it, without their secrets.
    let account = crate::account::AccountId::parse(crate::chat::LOCAL_ACCOUNT)?;
    let servers = crate::tools::connectors::load_mcp_servers(&app, &account).unwrap_or_else(|e| {
        log::warn!("the agent's tool servers could not be read: {e}");
        Vec::new()
    });
    let servers: Vec<serde_json::Value> = servers
        .into_iter()
        .filter_map(|s| serde_json::to_value(s).ok())
        .collect();
    bundle.mcp_servers = crate::chat::agents::shareable_mcp_servers(&bundle.agent, servers);
    let Some(path) = crate::support::dialogs::save_file(
        &app,
        app.dialog()
            .file()
            .set_file_name(format!(
                "{}.cortex-agent.json",
                sanitize_file_name(&bundle.agent.name)
            ))
            .add_filter("Agent", &["json"]),
    )
    .await?
    else {
        return Ok(false);
    };
    let path = path.into_path().map_err(|e| e.to_string())?;
    crate::chat::at_rest::write(
        path,
        serde_json::to_string_pretty(&bundle).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    Ok(true)
}

/// Writes a conversation as JSON, every message and tool step included, to a file the user picks.
#[tauri::command]
pub async fn chat_export_conversation_json(app: AppHandle, id: String) -> Result<bool, String> {
    use tauri_plugin_dialog::DialogExt;
    let conversation = store::load_conversation(&config_dir(&app)?, &id)?;
    let view = store::view(&conversation);
    let Some(path) = crate::support::dialogs::save_file(
        &app,
        app.dialog()
            .file()
            .set_file_name(format!("{}.json", sanitize_file_name(&conversation.title)))
            .add_filter("JSON", &["json"]),
    )
    .await?
    else {
        return Ok(false);
    };
    let path = path.into_path().map_err(|e| e.to_string())?;
    let out = serde_json::json!({
        "title": view.title,
        "createdAt": conversation.created_at,
        "updatedAt": conversation.updated_at,
        "model": conversation.model,
        "tags": conversation.tags,
        "usage": conversation.usage,
        "turns": view.turns,
    });
    crate::chat::at_rest::write(
        path,
        serde_json::to_string_pretty(&out).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    Ok(true)
}

/// Exports everything to a folder the user picks: each conversation as Markdown, and a copy of
/// the app's data (conversations, projects, agents, tasks, knowledge, skills, libraries).
#[tauri::command]
pub async fn chat_export_all(app: AppHandle) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let Some(target) =
        crate::support::dialogs::pick_folder(app.dialog().file().set_title("Export to folder"))
            .await?
    else {
        return Ok(None);
    };
    let target = target.into_path().map_err(|e| e.to_string())?;
    let dir = config_dir(&app)?;
    let out = target.join(format!(
        "cortex-export-{}",
        chrono::Local::now().format("%Y-%m-%d-%H%M")
    ));
    let markdown = out.join("conversations");
    std::fs::create_dir_all(&markdown).map_err(|e| e.to_string())?;
    let mut count = 0;
    for summary in store::list_conversations(&dir) {
        let Ok(conversation) = store::load_conversation(&dir, &summary.id) else {
            continue;
        };
        let name = format!(
            "{} {}",
            summary.updated_at.format("%Y-%m-%d"),
            sanitize_file_name(&summary.title)
        );
        let text =
            conversation_markdown(&conversation, &crate::chat::ui_language::shown_text(&dir));
        crate::chat::at_rest::write(free_name(&markdown, &name, &summary.id), text)
            .map_err(|e| e.to_string())?;
        count += 1;
    }
    export_data(&dir, &out.join("data"))?;
    Ok(Some(format!(
        "Exported {count} conversations to {}",
        out.display()
    )))
}

/// Two chats can have the same day and title: the second file has its chat's id in the name too.
fn free_name(folder: &std::path::Path, name: &str, id: &str) -> std::path::PathBuf {
    let path = folder.join(format!("{name}.md"));
    if path.exists() {
        return folder.join(format!("{name} {id}.md"));
    }
    path
}

/// Saves a conversation the page rendered as one self-contained web page, to share.
#[tauri::command]
pub async fn chat_save_shared_page(
    app: AppHandle,
    title: String,
    html: String,
) -> Result<bool, String> {
    use tauri_plugin_dialog::DialogExt;
    if html.len() > 64 * 1024 * 1024 {
        return Err("The conversation is too large to save as one page.".into());
    }
    let Some(path) = crate::support::dialogs::save_file(
        &app,
        app.dialog()
            .file()
            .set_file_name(format!("{}.html", sanitize_file_name(&title)))
            .add_filter("Web page", &["html"]),
    )
    .await?
    else {
        return Ok(false);
    };
    let path = path.into_path().map_err(|e| e.to_string())?;
    crate::chat::at_rest::write(path.with_extension("html"), html).map_err(|e| e.to_string())?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::free_name;

    #[test]
    fn two_chats_of_one_day_and_title_are_two_files() {
        let dir = tempfile::tempdir().unwrap();
        for id in ["a", "b", "c"] {
            std::fs::write(free_name(dir.path(), "2027-01-02 Trip", id), id).unwrap();
        }
        for (file, id) in [("", "a"), (" b", "b"), (" c", "c")] {
            let path = dir.path().join(format!("2027-01-02 Trip{file}.md"));
            assert_eq!(std::fs::read_to_string(path).unwrap(), id);
        }
    }
}
