//! A project's decision log (R4.4): the Decisions tab's view, recording, accepting, declining, replacing and withdrawing decisions.

use std::sync::Arc;

use super::*;
use crate::chat::artifacts::ArtifactStore;
use crate::chat::decision_log::{self, stored, Decision, Source};
use crate::chat::host::{Host, TauriHost};

/// A line of a chat's card the person may mark as a decision.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct DecisionCandidate {
    pub chat: String,
    pub title: String,
    pub message: Option<usize>,
    pub text: String,
}

/// The Decisions tab: the log, oldest first, and the card lines not yet decisions.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct DecisionsView {
    pub decisions: Vec<Decision>,
    pub candidates: Vec<DecisionCandidate>,
}

/// Where a decision the person records was said: a chat and the message.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct DecisionAt {
    pub chat: String,
    pub message: Option<usize>,
}

fn project_named(dir: &std::path::Path, id: &str) -> Result<Project, String> {
    store::load_projects(dir)
        .into_iter()
        .find(|p| p.id == id)
        .ok_or_else(|| "There is no such project.".to_string())
}

/// The found lines of the project's shared chats' cards that are not in the log, without what was
/// retracted.
fn candidates(
    dir: &std::path::Path,
    project: &Project,
    log: &decision_log::Log,
) -> Vec<DecisionCandidate> {
    let retracted = engine::notebook::retracted(dir, &project.id, "", Some(log));
    let rows = retracted.cards(cortex_store::index::project_cards(dir, &project.id, ""));
    let mut out = Vec::new();
    for (summary, card) in rows {
        for item in &card.found {
            let message = item.messages.first().copied();
            let known = log.decisions.iter().any(|d| {
                decision_log::same_text(&d.text, &item.text)
                    || d.source.as_ref().is_some_and(|s| {
                        s.chat == summary.id && message.is_some() && s.message == message
                    })
            });
            if !known {
                out.push(DecisionCandidate {
                    chat: summary.id.clone(),
                    title: summary.title.clone(),
                    message,
                    text: item.text.clone(),
                });
            }
        }
    }
    out
}

fn view(dir: &std::path::Path, project: &Project, log: decision_log::Log) -> DecisionsView {
    DecisionsView {
        candidates: candidates(dir, project, &log),
        decisions: log.decisions,
    }
}

/// Applies `change` to the project's log as one version by the person, tells the window and
/// returns the new view.
fn change(
    app: &AppHandle,
    project_id: &str,
    message: &str,
    apply: impl FnOnce(&mut decision_log::Log) -> Result<(), crate::chat::error::ChatError>,
) -> Result<DecisionsView, String> {
    let dir = config_dir(app)?;
    let project = project_named(&dir, project_id)?;
    let (_, log) = stored::update(
        &ArtifactStore::local(&dir),
        &project,
        stored::Author::Person,
        message,
        apply,
    )?;
    TauriHost::new(app.clone()).emit(crate::chat::engine::ChatEvent::Decisions {
        conversation_id: String::new(),
        project_id: project.id.clone(),
    });
    Ok(view(&dir, &project, log))
}

/// The project's decisions as the Decisions tab shows them.
#[tauri::command]
pub(crate) fn chat_project_decisions(
    app: AppHandle,
    project_id: String,
) -> Result<DecisionsView, String> {
    let dir = config_dir(&app)?;
    let project = project_named(&dir, &project_id)?;
    let log = stored::load(&ArtifactStore::local(&dir), &project_id)?;
    Ok(view(&dir, &project, log))
}

/// The person records a decision: typed on the tab, or marked on an answer or a card line
/// (`at` says where it was said).
#[tauri::command]
pub(crate) fn chat_add_decision(
    app: AppHandle,
    project_id: String,
    text: String,
    at: Option<DecisionAt>,
) -> Result<DecisionsView, String> {
    let dir = config_dir(&app)?;
    let source = at.map(|at| Source {
        title: store::list_conversations(&dir)
            .into_iter()
            .find(|c| c.id == at.chat)
            .map(|c| c.title)
            .unwrap_or_default(),
        chat: at.chat,
        message: at.message,
    });
    let now = chrono::Utc::now();
    change(&app, &project_id, "Added", |log| {
        log.add(&text, source, now).map(|_| ())
    })
}

/// The person accepts a proposal, with their edit of its text when they made one.
#[tauri::command]
pub(crate) fn chat_accept_decision(
    app: AppHandle,
    project_id: String,
    id: String,
    text: Option<String>,
) -> Result<DecisionsView, String> {
    let now = chrono::Utc::now();
    change(&app, &project_id, "Accepted", |log| {
        log.accept(&id, text.as_deref(), now)
    })
}

/// The person turns a proposal down; it is not proposed again.
#[tauri::command]
pub(crate) fn chat_decline_decision(
    app: AppHandle,
    project_id: String,
    id: String,
) -> Result<DecisionsView, String> {
    let now = chrono::Utc::now();
    change(&app, &project_id, "Declined", |log| log.decline(&id, now))
}

/// The person replaces a decision in force with a new one.
#[tauri::command]
pub(crate) fn chat_replace_decision(
    app: AppHandle,
    project_id: String,
    id: String,
    text: String,
) -> Result<DecisionsView, String> {
    let now = chrono::Utc::now();
    change(&app, &project_id, "Replaced", |log| {
        log.replace(&id, &text, now).map(|_| ())
    })
}

/// The person withdraws a decision in force; what came from it is retracted from the notebook
/// at once (R4.4, design D4).
#[tauri::command]
pub(crate) fn chat_withdraw_decision(
    app: AppHandle,
    project_id: String,
    id: String,
) -> Result<DecisionsView, String> {
    let now = chrono::Utc::now();
    let view = change(&app, &project_id, "Withdrawn", |log| log.withdraw(&id, now))?;
    engine::notebook::retract_soon(Arc::new(TauriHost::new(app)), project_id);
    Ok(view)
}

use crate::chat::grounding::project_rules;

#[tauri::command]
pub(crate) async fn chat_rule_folder(
    app: AppHandle,
    project_id: String,
    detach: bool,
) -> Result<bool, String> {
    use tauri_plugin_dialog::DialogExt;
    let dir = config_dir(&app)?;
    let folder = if detach {
        None
    } else {
        let Some(path) = crate::support::dialogs::pick_folder(app.dialog().file()).await? else {
            return Ok(false);
        };
        Some(path.into_path().map_err(|e| e.to_string())?)
    };
    let state = app.state::<ChatState>();
    let lock = state.part::<project_ownership::Ownership>();
    let _guard = lock.lock().map_err(|e| e.to_string())?;
    project_rules::attach(&dir, &project_id, folder.as_deref())?;
    Ok(true)
}

#[tauri::command]
pub(crate) async fn chat_rules_check(
    app: AppHandle,
    project_id: String,
) -> Result<Vec<cortex_vault::rules::Finding>, String> {
    project_rules::check(
        config_dir(&app)?,
        project_id,
        crate::settings::code_folders(&app),
    )
    .await
    .map_err(String::from)
}

#[tauri::command]
pub(crate) async fn chat_decision_note(
    app: AppHandle,
    project_id: String,
    id: String,
    rule: Option<String>,
) -> Result<String, String> {
    let dir = config_dir(&app)?;
    tokio::task::spawn_blocking(move || {
        project_rules::convert(&dir, &project_id, &id, rule.as_deref())
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(String::from)
}
