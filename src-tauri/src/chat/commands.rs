//! IPC for the chat page. Every command is allowlisted in `permissions/commands.toml`, one permission per file below.

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};

use crate::chat::engine::{self, TurnRequest};
use crate::chat::providers::{self, ModelView, ProviderView};
use crate::chat::store::Shown;
use crate::chat::store::{self, ConversationSummary, ConversationView, Instructions, Project};
use crate::chat::ChatState;

// The commands, by area; each is re-exported here, where the app's handler list names them.
mod agents_commands;
pub use agents_commands::*;
mod app_commands;
pub use app_commands::*;
mod canvases_commands;
pub use canvases_commands::*;
mod code_commands;
pub use code_commands::*;
mod code_task_commands;
pub(crate) use code_task_commands::*;
mod conversations_commands;
pub use conversations_commands::*;
mod exports_commands;
pub use exports_commands::*;
mod folder_points_commands;
pub(crate) use folder_points_commands::*;
mod highlight_commands;
pub use highlight_commands::*;
mod knowledge_commands;
mod project_ownership;
pub(crate) use knowledge_commands::*;
mod libraries_commands;
pub use libraries_commands::*;
mod mcp_apps_commands;
pub(crate) use mcp_apps_commands::*;
mod decision_commands;
pub(crate) use decision_commands::*;
mod packages_commands;
pub(crate) use packages_commands::*;
mod notebook_commands;
pub(crate) use notebook_commands::*;
mod project_task_commands;
pub(crate) use project_task_commands::*;
mod project_folder_commands;
pub(crate) use project_folder_commands::*;
mod providers_commands;
pub use providers_commands::*;
mod recording_commands;
pub use recording_commands::*;
mod search_commands;
pub use search_commands::*;
mod settings_commands;
pub use settings_commands::*;
mod sharing_commands;
pub use sharing_commands::*;
mod tasks_commands;
pub use tasks_commands::*;
mod tools_commands;
pub use tools_commands::*;
mod voice_commands;
pub use voice_commands::*;
mod vault_commands;
pub(crate) use vault_commands::*;
mod writing_commands;
pub use writing_commands::*;

fn config_dir<R: tauri::Runtime>(app: &AppHandle<R>) -> Result<std::path::PathBuf, String> {
    crate::settings::get_config_dir(app)
}

fn secrets() -> Result<crate::tools::auth::Secrets, String> {
    crate::chat::secrets::local().map_err(String::from)
}

/// Only for provider key operations: never forward the platform diagnostic to the window.
fn provider_key_error(error: String) -> &'static str {
    if error == crate::chat::egress::key::NO_ENCRYPTION {
        return "key-needs-https";
    }
    keychain_code(crate::chat::at_rest::keychain_reason(&error))
}

fn keychain_code(reason: crate::chat::at_rest::LockReason) -> &'static str {
    match reason {
        crate::chat::at_rest::LockReason::DefaultMissing => "default-keychain-missing",
        crate::chat::at_rest::LockReason::Unavailable => "keychain-unavailable",
        crate::chat::at_rest::LockReason::KeyMissing => "data-key-missing",
        crate::chat::at_rest::LockReason::WrongKey => "data-key-wrong",
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveProvider {
    #[serde(default)]
    pub refresh_models: bool,
    #[serde(default)]
    pub use_checked_models: bool,
    pub vendor: String,
    pub enabled: bool,
    #[serde(default)]
    pub base_url: Option<String>,
    #[serde(default)]
    pub custom_models: Vec<String>,
    /// A new key; absent keeps the saved one.
    #[serde(default)]
    pub api_key: Option<String>,
    #[serde(default)]
    pub clear_key: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelList {
    pub models: Vec<ModelView>,
    pub default_model: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(
    feature = "typescript",
    derive(ts_rs::TS),
    ts(export, rename = "Conversation")
)]
pub struct OpenConversation {
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub older: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub history_revision: Option<String>,
    #[serde(flatten)]
    pub view: ConversationView,
    pub running: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub stop_key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub resume_limits: Option<String>,
    /// What an answer had streamed when the app closed in the middle of it; continuing keeps it.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub interrupted: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateConversation {
    pub id: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub pinned: Option<bool>,
    /// `Some(None)` moves it out of its project.
    #[serde(default, deserialize_with = "serde_with_none::deserialize")]
    pub project_id: Option<Option<String>>,
    #[serde(default)]
    pub unread: Option<bool>,
    #[serde(default)]
    pub archived: Option<bool>,
    #[serde(default)]
    pub tags: Option<Vec<String>>,
    /// `(turn, -1 | 0 | 1)`.
    #[serde(default)]
    pub rating: Option<(Shown, i8)>,
    /// Whether the project's other chats may see this one.
    #[serde(default)]
    pub share_with_project: Option<bool>,
    /// The model chosen in this chat's composer: the chat keeps it, and no other chat's choice
    /// answers here (change `parallel-work-clarity`).
    #[serde(default)]
    pub model: Option<String>,
}

/// `Option<Option<T>>` that tells a missing field from an explicit `null`.
mod serde_with_none {
    use serde::{Deserialize, Deserializer};
    pub fn deserialize<'de, D, T>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
    where
        D: Deserializer<'de>,
        T: Deserialize<'de>,
    {
        Ok(Some(Option::deserialize(deserializer)?))
    }
}

/// An artifact with its lifecycle score (`cortex_kernel::lifecycle::score`).
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScoredArtifact {
    #[serde(flatten)]
    artifact: crate::chat::traces::Artifact,
    score: f64,
}

#[derive(serde::Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum SpeechOut {
    Audio {
        data: String,
        mime: String,
    },
    Browser {
        text: String,
        rate: f32,
        voice: String,
        /// Only by a voice that works on this computer.
        here: bool,
    },
    /// Only a service the person has not chosen for voice could read it: the page uses the
    /// computer's voice, or asks before anything is sent.
    Ask {
        to: String,
        declined: bool,
        text: String,
        rate: f32,
        voice: String,
    },
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioView {
    pub mistral_transcription: Vec<String>,
    pub mistral_speech: Vec<String>,
    pub attachment_destination: Option<String>,
    /// The speech stays here, and the service chosen is elsewhere: the model here hears it.
    pub stays: bool,
    pub settings: crate::chat::audio::AudioSettings,
    /// What the `provider` engines resolve to now.
    pub provider_speech_model: Option<String>,
    pub provider_voice_model: Option<String>,
}

/// `interface` is the language the window is shown in, when it is not English: "the user's
/// language" alone gave a person in European Portuguese suggestions in the Brazilian variety.
fn follow_up_prompt(question: &str, answer: &str, interface: Option<&str>) -> String {
    let cut = |t: &str, n: usize| crate::support::text::clip(t, n);
    let variety = interface.map_or_else(String::new, |language| {
        format!(" The app is shown in {language}: when the user writes in that language, use that variety of it.")
    });
    format!(
        "Suggest three short follow-up messages the user might send next in this conversation, \
         written as the user, in the user's language.{variety} Each under 12 words, each a different \
         direction (go deeper, apply it, an alternative). Name no programming language or \
         technology that the conversation does not name. One per line, no numbering, no quotes.\n\n\
         User: {}\n\nAssistant: {}",
        cut(question, 2_000),
        cut(answer, 4_000)
    )
}

/// Lines of the reply, without list marks or quotes, at most three.
fn parse_follow_ups(text: &str) -> Vec<String> {
    text.lines()
        .map(|l| {
            l.trim()
                .trim_start_matches(|c: char| {
                    c.is_ascii_digit() || matches!(c, '-' | '*' | '•' | '.' | ')')
                })
                .trim()
        })
        .map(|l| {
            l.trim_matches(|c| matches!(c, '"' | '“' | '”'))
                .trim()
                .to_string()
        })
        .filter(|l| !l.is_empty() && l.chars().count() <= 120 && !l.ends_with(':'))
        .take(3)
        .collect()
}

fn sanitize_file_name(title: &str) -> String {
    let name: String = title
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == ' ' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let name = name.trim();
    if name.is_empty() {
        "conversation".into()
    } else {
        crate::support::text::clip(name, 80)
    }
}

/// Sync between devices, as this device has it.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncView {
    #[serde(flatten)]
    settings: crate::chat::sync::Settings,
    has_passphrase: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export, rename = "Task"))]
pub struct TaskView {
    #[serde(flatten)]
    pub task: crate::chat::tasks::Task,
    pub schedule: String,
    /// Its run paused for the person's approval, when it is (R6.19): "Needs you".
    pub needs_you: Option<crate::chat::scheduled_runs::PausedRun>,
    /// It sent messages or acted on websites by itself, and its person has not said yet whether it
    /// still may.
    pub needs_choice: bool,
    /// Why the folder it watches is not looked at, when it is not.
    pub folder_refused: Option<String>,
}

/// The tasks as the page shows them; `app` tells which runs wait for the person.
fn task_views(
    app: &AppHandle,
    dir: &std::path::Path,
    tasks: Vec<crate::chat::tasks::Task>,
) -> Vec<TaskView> {
    let paused = app
        .state::<ChatState>()
        .part::<crate::chat::scheduled_runs::ScheduledRuns>()
        .paused();
    tasks
        .into_iter()
        .map(|task| TaskView {
            schedule: crate::chat::tasks::describe(&task.frequency),
            needs_you: paused.iter().find(|p| p.task_id == task.id).cloned(),
            needs_choice: task.needs_choice(dir),
            folder_refused: crate::chat::tasks::folder_refused(&task),
            task,
        })
        .collect()
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AddResult {
    pub library: crate::chat::libraries::Library,
    pub errors: Vec<String>,
}

/// Mirrors a folder the user picks into a library.
#[tauri::command]
pub async fn chat_add_library_folder(
    app: AppHandle,
    id: String,
) -> Result<Option<crate::chat::libraries::SyncReport>, String> {
    use tauri_plugin_dialog::DialogExt;
    let Some(path) =
        crate::support::dialogs::pick_folder(app.dialog().file().set_title("Mirror a folder"))
            .await?
    else {
        return Ok(None);
    };
    let folder = path.into_path().map_err(|e| e.to_string())?;
    let dir = config_dir(&app)?;
    let _alone = app.state::<ChatState>().syncing(&id).await;
    tokio::task::spawn_blocking(move || crate::chat::libraries::add_folder(&dir, &id, &folder))
        .await
        .map_err(|e| e.to_string())?
        .map(Some)
        .map_err(String::from)
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryConnector {
    id: String,
    name: String,
    mirrored: bool,
}

/// A workspace file's real path, checked to be inside that chat's workspace.
fn workspace_file(
    app: &AppHandle,
    conversation_id: &str,
    path: &str,
) -> Result<std::path::PathBuf, String> {
    let ws = crate::chat::sandbox::workspace(&config_dir(app)?, conversation_id)?;
    let (Ok(root), Ok(real)) = (ws.canonicalize(), ws.join(path).canonicalize()) else {
        return Err("No such file.".into());
    };
    if !real.starts_with(&root) {
        return Err("No such file.".into());
    }
    Ok(real)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiServerView {
    settings: crate::chat::api_server::ApiServerSettings,
    status: crate::chat::api_server::Status,
    /// Shown so the user can paste it into other tools; only once the server was turned on.
    token: Option<String>,
}

async fn api_server_view(app: &AppHandle) -> Result<ApiServerView, String> {
    let settings = crate::chat::api_server::load(&config_dir(app)?);
    let status = app.state::<crate::chat::api_server::ApiServer>().status();
    let token = if settings.enabled {
        Some(crate::chat::api_server::token(false).await?)
    } else {
        None
    };
    Ok(ApiServerView {
        settings,
        status,
        token,
    })
}

/// The app's data for an export, in `out`. The copies that restore points keep of the person's own
/// files stay: those files are theirs already, and an export is not sealed. So do the shared pages
/// with their links and the sign-ins of the agents' browsers, which work for whoever has them, and
/// the messages typed before, which the chats have.
fn export_data(dir: &std::path::Path, out: &std::path::Path) -> Result<(), String> {
    let stays = [
        dir.join(super::folder_points::ROOT),
        crate::chat::share::dir(dir),
        store::chat_dir(dir).join("browser-profiles"),
        store::chat_dir(dir).join("message-box"),
    ];
    let skills = crate::chat::skills::skills_dir(dir);
    copy_dir(&store::chat_dir(dir), &out.join("chat"), &stays)?;
    copy_dir(&skills, &out.join("skills"), &stays)
}

/// Copies the folder `from`, but for what `stays`.
fn copy_dir(
    from: &std::path::Path,
    to: &std::path::Path,
    stays: &[std::path::PathBuf],
) -> Result<(), String> {
    if !from.exists() {
        return Ok(());
    }
    for entry in walkdir::WalkDir::new(from)
        .into_iter()
        .filter_entry(|entry| !stays.iter().any(|one| one == entry.path()))
        .filter_map(Result::ok)
    {
        let rel = entry.path().strip_prefix(from).map_err(|e| e.to_string())?;
        let dest = to.join(rel);
        if entry.file_type().is_dir() {
            std::fs::create_dir_all(&dest).map_err(|e| e.to_string())?;
        } else if entry.file_type().is_file() {
            // Exports leave the app's folder in the clear, even when it is encrypted.
            // One that waits for the person is theirs too: it goes along as it is.
            let data = match crate::chat::at_rest::waits(entry.path()) {
                Ok(true) => std::fs::read(entry.path()),
                _ => crate::chat::at_rest::read(entry.path()),
            }
            .map_err(|e| e.to_string())?;
            std::fs::write(&dest, data).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// The speakers are named in the window's language (`ui_text`), and the marks that only tell the
/// chat how to draw a text are left out.
fn conversation_markdown(
    conversation: &store::Conversation,
    ui_text: &dyn Fn(&str) -> String,
) -> String {
    let title = if conversation.title.is_empty() {
        engine::fallback_title(conversation)
    } else {
        conversation.title.clone()
    };
    let mut text = format!("# {title}\n\n");
    for turn in store::turns(conversation) {
        let thought = |part: &store::Part| matches!(part, store::Part::Reasoning { .. });
        if turn.parts.iter().all(thought) {
            continue;
        }
        // One line each: `scripts/ui-strings.mjs` reads the literal for the translation catalog.
        let speaker = if turn.role == "user" {
            ui_text("You")
        } else {
            ui_text("Assistant")
        };
        text.push_str(&format!("## {speaker}\n\n"));
        for part in turn.parts {
            match part {
                store::Part::Text { text: t } => {
                    text.push_str(&format!("{}\n\n", store::without_writing_marks(&t)))
                }
                // An answer widget reads as the facts it shows (change `answer-widgets-core`).
                store::Part::Tool {
                    name,
                    arguments,
                    is_error: false,
                    ..
                } if name == crate::chat::tool_names::SHOW => {
                    if let Some(shown) = crate::chat::widgets::export_text(&arguments) {
                        text.push_str(&format!("{shown}\n\n"));
                    }
                }
                store::Part::Tool { name, .. } => text.push_str(&format!("_Used {name}_\n\n")),
                store::Part::Image { .. } => text.push_str("_[image]_\n\n"),
                store::Part::Reasoning { .. } => {}
                store::Part::Notice { text: t } => text.push_str(&format!("> {t}\n\n")),
                // The answer that follows it says it whole.
                store::Part::Draft { .. } => {}
            }
        }
    }
    text
}

/// One canvas in a list: enough to pick it, without its versions.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CanvasEntry {
    id: String,
    title: String,
    kind: String,
    conversation_id: String,
}

/// The tool names an agent can be given, matching the editor's choices.
const TOOL_CHOICES: &[&str] = &[
    "web_search",
    "browser",
    "filesystem",
    "email",
    "bash",
    "delegate",
    "update_plan",
    "canvas",
    "schedule_task",
    "use_skill",
    "video_evidence",
    "remember",
    "run_code",
    "calendar_events",
    "find_contact",
    "search_chats",
    "knowledge_search",
    "notify",
    "generate_image",
    #[cfg(feature = "media-extra")]
    "generate_video",
    #[cfg(feature = "media-extra")]
    "make_animation",
    "browser_view",
    "browser_act",
    "message_agent",
    "feeds_read",
];

/// Tokens and cost across all conversations this calendar month, for the usage gauge.
#[tauri::command]
pub fn chat_usage_month(app: AppHandle) -> Result<crate::chat::agents::Spend, String> {
    use chrono::Datelike;
    let now = chrono::Utc::now();
    let mut total = crate::chat::agents::Spend::default();
    for c in store::list_conversations(&config_dir(&app)?) {
        if c.updated_at.year() == now.year() && c.updated_at.month() == now.month() {
            total.runs += 1;
            total.tokens += c.tokens;
            total.cost += c.cost;
        }
    }
    Ok(total)
}

/// This month's usage by model and by agent (LobeHub's stats), largest first.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageLine {
    name: String,
    chats: u64,
    tokens: u64,
    cost: f64,
}

/// Manages chat state at startup.
pub(crate) fn setup(app: &tauri::App) {
    let speech_app = app.handle().clone();
    crate::chat::local_models::observe_speech(move |state| {
        let _ = tauri::Emitter::emit(&speech_app, "speech-model-state", state);
    });
    app.manage(ChatState::default());
    if let Ok(dir) = config_dir(app.handle()) {
        // A run still going in another process (a `-p`) keeps its conversation.
        crate::chat::live_runs::purge_temporary(&dir);
        crate::chat::live_runs::clean(&dir, chrono::Utc::now());
        // Off the startup path: copying state files and pruning old backups can touch many files.
        std::thread::spawn(move || {
            crate::chat::kept_here::daily(&dir);
            crate::chat::audit::unmark_ordinary(&dir);
            let gone = |chat: &str| store::is_gone(&dir, chat);
            crate::chat::folder_points::sweep(&dir, &gone);
        });
    }
    crate::chat::tasks::start(app.handle().clone());
    crate::chat::live_runs::watch::start(app.handle().clone());
    app.manage(crate::chat::api_server::ApiServer::default());
    let handle = app.handle().clone();
    tauri::async_runtime::spawn(async move {
        crate::chat::api_server::apply(&handle).await;
    });
}

#[cfg(test)]
mod errand_tests;
#[cfg(test)]
pub(crate) mod testing;
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_key_errors_distinguish_a_missing_default_without_exposing_details() {
        let missing = "secure storage is unavailable (it may be locked or not running); could not \
                       store secret: Couldn't access platform secure storage: Secret Service: no result found";
        assert_eq!(
            provider_key_error(missing.into()),
            "default-keychain-missing"
        );
        // What a start without a default collection reports: the lookup fails before any write.
        assert_eq!(
            provider_key_error(missing.replace("store secret", "load secret")),
            "default-keychain-missing"
        );
        for error in [
            "secure storage is unavailable",
            "could not store secret: Secret Service: locked (private detail)",
            "could not open secure storage: Secret Service: no result found",
            "could not store secret: no result found",
        ] {
            assert_eq!(provider_key_error(error.into()), "keychain-unavailable");
        }
    }

    #[test]
    fn an_export_names_the_speakers_in_the_interface_language_without_writing_marks() {
        let mut chat = store::Conversation::new("c".into(), None, None);
        chat.title = "Festa".into();
        chat.messages = vec![
            rig_core::completion::message::Message::user("Uma mensagem"),
            rig_core::completion::message::Message::assistant(
                "Aqui vai:\n:::writing\nOlá a todos.\n:::\nAté já.",
            ),
        ];
        let text = conversation_markdown(&chat, &|english| match english {
            "You" => "Tu".into(),
            _ => "Assistente".into(),
        });
        assert_eq!(
            text,
            "# Festa\n\n## Tu\n\nUma mensagem\n\n## Assistente\n\nAqui vai:\nOlá a todos.\nAté já.\n\n"
        );
    }

    #[test]
    fn follow_ups_are_clean_lines() {
        let got = parse_follow_ups("1. How do I start?\n- \"Show an example\"\n\nHere are some:\nWhat about costs?\nA fourth one");
        assert_eq!(
            got,
            vec!["How do I start?", "Show an example", "What about costs?"]
        );
        let english = follow_up_prompt("q", "a", None);
        assert!(english.contains("three short follow-up") && !english.contains("variety"));
        assert!(follow_up_prompt("q", "a", Some("European Portuguese"))
            .contains("shown in European Portuguese"));
    }

    #[test]
    fn update_distinguishes_null_from_missing_project() {
        let missing: UpdateConversation = serde_json::from_str(r#"{"id":"a"}"#).unwrap();
        assert_eq!(missing.project_id, None);
        let cleared: UpdateConversation =
            serde_json::from_str(r#"{"id":"a","projectId":null}"#).unwrap();
        assert_eq!(cleared.project_id, Some(None));
        let set: UpdateConversation =
            serde_json::from_str(r#"{"id":"a","projectId":"p"}"#).unwrap();
        assert_eq!(set.project_id, Some(Some("p".into())));
    }

    #[test]
    fn an_export_leaves_what_it_says_it_does_not_hold() {
        let dir = tempfile::tempdir().unwrap();
        let (data, out) = (dir.path().join("data"), dir.path().join("out"));
        for file in [
            "chat/settings.json",
            "chat/conversations/a.json",
            "chat/restore-points/f/copies/c",
            "chat/shares/shares.json",
            "chat/shares/0123456789abcdef0123456789abcdef.html",
            "chat/message-box/history.json",
            "chat/browser-profiles/a1/Default/Cookies",
            "chat/browser-profiles/assistant.privado/Default/Login Data",
            "skills/s/SKILL.md",
        ] {
            std::fs::create_dir_all(data.join(file).parent().unwrap()).unwrap();
            std::fs::write(data.join(file), "x").unwrap();
        }
        // The backups go along: they have none of these.
        crate::chat::backup::daily(&data);
        // Include the latest statistics even while SQLite still has them in its write-ahead log.
        let traces = crate::chat::traces::start_run(&data, "r", "a", None, "model");
        assert!(traces);
        crate::chat::traces::step_tools(&data, "r", 12, 34);
        crate::chat::traces::end_run(&data, "r", "done", Some(56));
        export_data(&data, &out).unwrap();
        let run = crate::chat::traces::run_detail(&out, "r").unwrap().run;
        assert_eq!(
            (run.tool_ms, run.wait_ms, run.millis),
            (Some(12), Some(34), Some(56))
        );
        for file in [
            "chat/settings.json",
            "chat/conversations/a.json",
            "skills/s/SKILL.md",
        ] {
            assert!(out.join(file).exists(), "{file}");
        }
        for left in [
            "chat/restore-points",
            "chat/shares",
            "chat/browser-profiles",
            "chat/message-box",
        ] {
            assert!(!out.join(left).exists(), "{left}");
        }
        let files = walkdir::WalkDir::new(&out).into_iter().flatten();
        let files: Vec<_> = files.map(|f| f.path().display().to_string()).collect();
        let has = |name: &str| files.iter().any(|f| f.contains(name));
        assert!(has("state/settings.json"), "{files:?}");
        for name in [
            "shares",
            "0123456789abcdef",
            "Cookies",
            "Login Data",
            "history.json",
        ] {
            assert!(!has(name), "{name}: {files:?}");
        }
    }

    #[test]
    fn export_names_are_safe() {
        assert_eq!(sanitize_file_name("a/b: c?"), "a_b_ c_");
        assert_eq!(sanitize_file_name("   "), "conversation");
    }
}
