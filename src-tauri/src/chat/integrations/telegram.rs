//! Reach an agent from your phone through Telegram (OpenBot's mobile and chat channels, Osaurus's
//! agent channels): you create a bot with @BotFather, give Cortex its token, and pair your Telegram
//! account with a one-time code. Messages you send the bot become a chat with the chosen agent
//! (or the assistant) in Cortex, and the answer comes back to Telegram.
//!
//! Cortex asks Telegram for new messages (long polling), so nothing has to reach this computer
//! from outside, and it works only while Cortex runs. Only paired accounts are answered; anyone
//! else gets "not paired". Runs are unattended: the assistant reads and searches, but anything
//! that would change something is refused, as in a scheduled task (unless allowed in settings).
//!
//! With "Ask for approval through the messenger" on, an approval card waiting in the app is also
//! sent to the paired accounts, with buttons to approve or refuse it ([`approvals`], R6.21).

mod approvals;

use crate::chat::platform;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::{AppHandle, Manager};

const SECRET: &str = "telegram-bot-token";
/// Telegram's own limit for one message.
const MAX_MESSAGE: usize = 4_000;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub enabled: bool,
    /// The agent that answers; the general assistant when unset.
    pub agent_id: Option<String>,
    /// Telegram user ids allowed to talk to it.
    pub paired: Vec<i64>,
    /// Their names, for the settings page.
    pub paired_names: Vec<String>,
    /// The code a new account sends to pair, while pairing is open.
    pub pairing_code: Option<String>,
    /// Telegram chat id → Cortex conversation id.
    pub chats: Vec<(i64, String)>,
    /// Let runs make changes (send email, write files) without asking.
    pub allow_changes: bool,
    /// "Send messages and act on websites", whatever `allow_changes` says.
    pub act_outside: bool,
    /// Send approval cards to the paired accounts, to answer from the phone (R6.21).
    pub approvals: bool,
    /// Let irreversible and always-asking calls be approved from the phone too.
    pub approve_irreversible: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bot_name: Option<String>,
    pub has_token: bool,
}

impl Settings {
    fn rules(&self) -> Rules {
        Rules {
            agent_id: self.agent_id.clone(),
            allow_changes: self.allow_changes,
            act_outside: self.act_outside,
        }
    }
}

fn path(config_dir: &Path) -> PathBuf {
    crate::chat::store::chat_dir(config_dir).join("telegram.json")
}

pub(crate) fn load(config_dir: &Path) -> Settings {
    crate::chat::store::read_json(&path(config_dir)).unwrap_or_default()
}

pub(crate) fn save(config_dir: &Path, s: &Settings) -> Result<(), String> {
    crate::chat::store::write_json(&path(config_dir), s).map_err(String::from)
}

/// Where Telegram's Bot API is; `CORTEX_TELEGRAM_API` points elsewhere for testing.
fn api_base() -> String {
    std::env::var("CORTEX_TELEGRAM_API").unwrap_or_else(|_| "https://api.telegram.org".into())
}

pub async fn token() -> Option<String> {
    crate::chat::providers::api_key(SECRET)
        .await
        .ok()
        .flatten()
        .filter(|t| !t.is_empty())
}

pub(in crate::chat) async fn set_token(token: &str) -> Result<(), String> {
    let secrets = crate::chat::secrets::local()?;
    if token.trim().is_empty() {
        secrets
            .delete(&crate::chat::providers::secret_name(SECRET))
            .await
    } else {
        secrets
            .store(&crate::chat::providers::secret_name(SECRET), token.trim())
            .await
    }
}

fn client() -> reqwest::Client {
    crate::support::http::client(Duration::from_secs(60)).unwrap_or_default()
}

async fn call(token: &str, method: &str, body: Value) -> Result<Value, String> {
    call_at(&api_base(), token, method, body).await
}

/// [`call`] on the Bot API at `base`. An error never carries the request's URL, which holds the
/// token.
async fn call_at(base: &str, token: &str, method: &str, body: Value) -> Result<Value, String> {
    crate::chat::egress::check(crate::chat::egress::Purpose::Messaging, base)?;
    let r = client()
        .post(format!("{base}/bot{token}/{method}"))
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("Telegram did not answer: {}", e.without_url()))?;
    let v: Value = r.json().await.map_err(|e| e.to_string())?;
    if v.get("ok").and_then(Value::as_bool) != Some(true) {
        return Err(format!(
            "Telegram: {}",
            v.get("description")
                .and_then(Value::as_str)
                .unwrap_or("refused")
        ));
    }
    Ok(v.get("result").cloned().unwrap_or(Value::Null))
}

/// Checks a token and returns the bot's @name.
pub async fn check(token: &str) -> Result<String, String> {
    let me = call(token, "getMe", json!({})).await?;
    Ok(me
        .get("username")
        .and_then(Value::as_str)
        .unwrap_or("bot")
        .to_string())
}

/// Splits an answer into Telegram-sized messages, at paragraph or line breaks where it can.
pub(in crate::chat::integrations) fn chunks(text: &str) -> Vec<String> {
    chunks_of(text, MAX_MESSAGE)
}

/// Splits text into pieces of at most `max` characters, at line breaks where it can.
pub(in crate::chat::integrations) fn chunks_of(text: &str, max: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    for line in text.split_inclusive('\n') {
        if current.chars().count() + line.chars().count() > max && !current.is_empty() {
            out.push(std::mem::take(&mut current));
        }
        if line.chars().count() > max {
            let chars: Vec<char> = line.chars().collect();
            for piece in chars.chunks(max) {
                out.push(piece.iter().collect());
            }
        } else {
            current.push_str(line);
        }
    }
    if !current.trim().is_empty() {
        out.push(current);
    }
    out
}

/// What to do with one incoming message.
#[derive(Debug, PartialEq)]
pub enum Action {
    /// Reply with this and do nothing else.
    Reply(String),
    /// Pair this user (id, name), then reply.
    Pair(i64, String),
    /// Run a turn with this text.
    Ask(String),
    /// Start a fresh conversation for this chat.
    Reset,
    Ignore,
}

/// Decides what an update means, given who is paired and the open pairing code.
pub(in crate::chat::integrations) fn decide(
    settings: &Settings,
    user_id: i64,
    user_name: &str,
    text: &str,
) -> Action {
    let text = text.trim();
    if text.is_empty() {
        return Action::Ignore;
    }
    match platform::gate(text, "/pair", settings.pairing_code.as_deref(), &settings.paired, &user_id) {
        platform::Gate::Pair => Action::Pair(user_id, user_name.to_string()),
        platform::Gate::WrongCode => Action::Reply("That code is not right, or pairing is closed. Open Cortex → Connections → Messengers → Telegram to get a code.".into()),
        platform::Gate::Stranger => Action::Reply("This bot answers only its owner. If that is you, send /pair followed by the code shown in Cortex (Connections → Messengers → Telegram).".into()),
        platform::Gate::Owner("/start" | "/help") => Action::Reply("Ask me anything; I answer from Cortex on your computer. /new starts a fresh conversation.".into()),
        platform::Gate::Owner("/new") => Action::Reset,
        platform::Gate::Owner(text) => Action::Ask(text.to_string()),
    }
}

/// Runs one turn for a Telegram chat and returns the answer.
async fn ask(
    app: &AppHandle,
    config_dir: &Path,
    settings: &mut Settings,
    chat_id: i64,
    text: &str,
) -> Result<String, String> {
    let existing = settings
        .chats
        .iter()
        .find(|(c, _)| *c == chat_id)
        .map(|(_, id)| id.clone());
    let (id, answer) = run_message(
        app,
        config_dir,
        settings.rules(),
        existing,
        "Telegram",
        text,
    )
    .await;
    if let Some(id) = id {
        if !settings
            .chats
            .iter()
            .any(|(c, i)| *c == chat_id && *i == id)
        {
            settings.chats.retain(|(c, _)| *c != chat_id);
            settings.chats.push((chat_id, id));
            save(config_dir, settings)?;
        }
    }
    answer
}

/// Who answers a messenger's messages, and what the person lets that do by itself.
pub(in crate::chat::integrations) struct Rules {
    pub agent_id: Option<String>,
    pub allow_changes: bool,
    pub act_outside: bool,
}

/// Runs a message from a channel (Telegram, Slack) as a turn in a Cortex chat: the chat
/// `existing` when it still exists, else a new one titled `title`. Returns the chat's id and the
/// answer. Nobody can approve from the channel, so what `rules` do not allow is left out.
pub(in crate::chat::integrations) async fn run_message(
    app: &AppHandle,
    config_dir: &Path,
    rules: Rules,
    existing: Option<String>,
    title: &str,
    text: &str,
) -> (Option<String>, Result<String, String>) {
    use crate::chat::engine::{run_turn, TurnRequest};
    use crate::chat::scheduled_runs::{Message, ScheduledRuns};
    let Rules {
        agent_id,
        allow_changes,
        act_outside,
    } = rules;
    let agent = agent_id
        .as_deref()
        .and_then(|a| crate::chat::agents::find(config_dir, a));
    let Some(model) = agent
        .as_ref()
        .and_then(|a| a.model.clone())
        .or(crate::chat::providers::load(config_dir).default_model)
    else {
        return (None, Err("Choose a default model in Cortex first.".into()));
    };
    // With Privado on the reply comes from a model here, or the message says why not (R5.8).
    let model = match crate::chat::connect::for_run(config_dir, &model).await {
        Ok(model) => model,
        Err(e) => return (None, Err(e.to_string())),
    };
    let id =
        match existing.filter(|id| crate::chat::store::load_conversation(config_dir, id).is_ok()) {
            Some(id) => id,
            None => {
                let id = uuid::Uuid::new_v4().to_string();
                let mut c =
                    crate::chat::store::Conversation::new(id.clone(), None, Some(model.clone()));
                c.agent_id = agent_id.clone();
                c.title = title.into();
                if let Err(e) = crate::chat::store::save_conversation(config_dir, &c) {
                    return (None, Err(e.to_string()));
                }
                id
            }
        };
    let Some(cancel) = app.state::<crate::chat::ChatState>().begin(&id) else {
        return (
            Some(id),
            Err("I am still answering your last message.".into()),
        );
    };
    let request = TurnRequest {
        conversation_id: id.clone(),
        text: text.to_string(),
        model,
        speed: if agent.as_ref().is_some_and(|a| a.think) {
            crate::chat::engine::Speed::Think
        } else {
            crate::chat::engine::Speed::Fast
        },
        approval: if allow_changes {
            crate::chat::tools::ApprovalMode::Autonomous
        } else {
            crate::chat::tools::ApprovalMode::Unattended
        },
        project_id: None,
        agent_id,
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
        chosen_model: None,
        route_notes: vec![format!("Sent from {title}")],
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
        unwatched: None,
        without: Vec::new(),
        time_limit: None,
        fold_at: None,
        review: false,
    };
    let runs = app
        .state::<crate::chat::ChatState>()
        .part::<ScheduledRuns>();
    runs.begin_message(&id, Message { act_outside });
    run_turn(app.clone(), request, cancel).await;
    runs.end_message(&id);
    let answer = match crate::chat::store::load_conversation(config_dir, &id) {
        Ok(c) => answer_in(&c),
        Err(e) => Err(e.to_string()),
    };
    (Some(id), answer)
}

/// The answer a turn left in its chat. What a reply that failed had said is there too, and is none.
fn answer_in(chat: &crate::chat::store::Conversation) -> Result<String, String> {
    match chat.messages.last() {
        Some(m @ rig_core::completion::Message::Assistant(_)) if chat.unanswered().is_none() => {
            Ok(crate::chat::context::message_text(m))
        }
        _ => Err("I could not answer that; see the chat in Cortex for what went wrong.".into()),
    }
}

static RUNNING: platform::OneAtATime = platform::OneAtATime::new();

/// Starts listening when Telegram is set up (at start, and after the settings change).
pub fn start(app: &AppHandle) {
    let Some(claim) = RUNNING.claim() else {
        return;
    };
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let _claim = claim;
        let mut offset: i64 = 0;
        let remote = crate::chat::approval::remote(&app);
        remote.set_courier(Some(std::sync::Arc::new(approvals::Courier::new(&app))));
        while let Ok(config_dir) = crate::settings::get_config_dir(&app) {
            let settings = load(&config_dir);
            let Some(token) = (if settings.enabled || settings.approvals {
                token().await
            } else {
                None
            }) else {
                break;
            };
            let updates = match call(
                &token,
                "getUpdates",
                json!({ "offset": offset, "timeout": 25, "allowed_updates": ["message", "callback_query"] }),
            )
            .await
            {
                Ok(u) => u,
                Err(e) => {
                    log::warn!("telegram: {e}");
                    tokio::time::sleep(Duration::from_secs(15)).await;
                    continue;
                }
            };
            for update in updates.as_array().cloned().unwrap_or_default() {
                offset =
                    offset.max(update.get("update_id").and_then(Value::as_i64).unwrap_or(0) + 1);
                if let Some(press) = update.get("callback_query") {
                    approvals::pressed(&app, &token, &settings, press).await;
                    continue;
                }
                // With only approvals on, messages are not answered.
                let Some(message) = update.get("message").filter(|_| settings.enabled) else {
                    continue;
                };
                let chat_id = message
                    .pointer("/chat/id")
                    .and_then(Value::as_i64)
                    .unwrap_or(0);
                let user_id = message
                    .pointer("/from/id")
                    .and_then(Value::as_i64)
                    .unwrap_or(0);
                let name = message
                    .pointer("/from/first_name")
                    .and_then(Value::as_str)
                    .unwrap_or("someone")
                    .to_string();
                let text = message
                    .get("text")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();
                let mut settings = load(&config_dir);
                let send = |t: String| {
                    let token = token.clone();
                    async move {
                        for piece in chunks(&t) {
                            if let Err(e) = call(
                                &token,
                                "sendMessage",
                                json!({ "chat_id": chat_id, "text": piece }),
                            )
                            .await
                            {
                                log::warn!("telegram: could not send: {e}");
                            }
                        }
                    }
                };
                match decide(&settings, user_id, &name, &text) {
                    Action::Ignore => {}
                    Action::Reply(t) => send(t).await,
                    Action::Pair(id, who) => {
                        if !settings.paired.contains(&id) {
                            settings.paired.push(id);
                            settings.paired_names.push(who.clone());
                        }
                        settings.pairing_code = None;
                        let _ = save(&config_dir, &settings);
                        send(format!("Paired, {who}. Ask me anything.")).await;
                    }
                    Action::Reset => {
                        settings.chats.retain(|(c, _)| *c != chat_id);
                        let _ = save(&config_dir, &settings);
                        send("Started a fresh conversation.".into()).await;
                    }
                    Action::Ask(t) => {
                        let _ = call(
                            &token,
                            "sendChatAction",
                            json!({ "chat_id": chat_id, "action": "typing" }),
                        )
                        .await;
                        let answer = ask(&app, &config_dir, &mut settings, chat_id, &t)
                            .await
                            .unwrap_or_else(|e| e);
                        send(answer).await;
                    }
                }
            }
        }
        // Stopped: nothing reads the buttons' presses any more.
        remote.set_courier(None);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn half_a_failed_reply_is_no_answer() {
        use crate::chat::store::{Conversation, Unanswered};
        use rig_core::completion::Message;
        let mut chat = Conversation::new("t".into(), None, None);
        chat.messages.push(Message::user("When?"));
        chat.turn_starts();
        chat.messages.push(Message::assistant("On Mon"));
        assert_eq!(answer_in(&chat), Ok("On Mon".into()));
        let failed = Unanswered::Failed {
            message: "no connection".into(),
            models: Vec::new(),
        };
        assert!(chat.turn_ended(failed));
        assert!(answer_in(&chat).is_err());
    }

    #[test]
    fn only_paired_people_are_answered() {
        let mut s = Settings {
            pairing_code: Some("482913".into()),
            ..Default::default()
        };
        assert!(
            matches!(decide(&s, 7, "Ana", "hello"), Action::Reply(t) if t.contains("only its owner") && t.contains("Connections → Messengers → Telegram"))
        );
        assert!(matches!(
            decide(&s, 7, "Ana", "/pair 111111"),
            Action::Reply(t) if t.contains("Connections → Messengers → Telegram")
        ));
        assert_eq!(
            decide(&s, 7, "Ana", "/pair 482913"),
            Action::Pair(7, "Ana".into())
        );
        s.paired.push(7);
        s.pairing_code = None;
        assert_eq!(
            decide(&s, 7, "Ana", "What's on today?"),
            Action::Ask("What's on today?".into())
        );
        assert_eq!(decide(&s, 7, "Ana", "/new"), Action::Reset);
        assert!(
            matches!(decide(&s, 8, "Eve", "/pair 482913"), Action::Reply(_)),
            "pairing closed after use"
        );
        assert_eq!(decide(&s, 7, "Ana", "  "), Action::Ignore);
    }

    #[test]
    fn long_answers_are_split() {
        let text = format!("{}\n{}", "a".repeat(3_000), "b".repeat(3_000));
        let parts = chunks(&text);
        assert_eq!(parts.len(), 2);
        assert!(parts.iter().all(|p| p.chars().count() <= MAX_MESSAGE));
        assert_eq!(chunks(&"x".repeat(9_000)).len(), 3);
    }
}
