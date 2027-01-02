//! Reach an agent from your phone through Telegram (OpenBot's mobile and chat channels, Osaurus's
//! agent channels): you create a bot with @BotFather, give Cortex its token, and pair your Telegram
//! account with a one-time code. Messages you send the bot become a chat with the chosen agent
//! (or the assistant) in Cortex, and the answer comes back to Telegram.
//!
//! Cortex asks Telegram for new messages (long polling), so nothing has to reach this computer
//! from outside, and it works only while Cortex runs. Only paired accounts are answered; anyone
//! else gets "not paired". Runs are unattended: the assistant reads and searches, but anything
//! that would change something is refused, as in a scheduled task (unless allowed in settings), or
//! asked about in the chat it came from, where both approval settings are on.
//!
//! With "Ask for approval through the messenger" on, an approval card waiting in the app is also
//! sent to the paired accounts, with buttons to approve or refuse it ([`approvals`], R6.21).

mod approvals;

use crate::chat::artifact_gate::{GivenSoFar, Handed};
use crate::chat::egress::{Key, Pass, Purpose};
use crate::chat::platform::{self, Reply};
use crate::chat::scheduled_runs::StepLeftOut;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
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
    /// `chat`: the person's own chat with the bot, when that is where they wrote. A step that asks
    /// can wait there for its answer where any card can be answered from the messenger.
    fn rules(&self, chat: Option<i64>) -> Rules {
        let asks = self.approvals && self.approve_irreversible;
        Rules {
            agent_id: self.agent_id.clone(),
            allow_changes: self.allow_changes,
            act_outside: self.act_outside,
            fresh: "/new",
            ask_in: chat.filter(|_| asks).map(|chat| chat.to_string()),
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
    crate::chat::providers::token(SECRET).await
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

/// When something may be sent to Telegram, once it is set up: for messages or approvals.
fn pass(config_dir: &Path) -> Pass {
    platform::pass(config_dir, "Telegram", |dir| {
        let settings = load(dir);
        settings.enabled || settings.approvals
    })
}

async fn call(pass: &Pass, token: &str, method: &str, body: Value) -> Result<Value, String> {
    call_at(pass, &api_base(), token, method, body).await
}

/// [`call`] on the Bot API at `base`. An error never carries the request's URL, which holds the
/// token.
async fn call_at(
    pass: &Pass,
    base: &str,
    token: &str,
    method: &str,
    body: Value,
) -> Result<Value, String> {
    pass.check(base)?;
    // The token is in the address.
    let key = Key::new(token, base).ok_or("There is no Telegram token.")?;
    let r = (pass.clone().carrying(&key))
        .client(base, Duration::from_secs(60))?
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
    let me = call(&Pass::app(Purpose::Messaging), token, "getMe", json!({})).await?;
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

/// Who answers a messenger's messages, and what the person lets that do by itself.
pub(in crate::chat::integrations) struct Rules {
    pub agent_id: Option<String>,
    pub allow_changes: bool,
    pub act_outside: bool,
    /// What starts a new chat there.
    pub fresh: &'static str,
    /// The chat there where a step that asks may wait for its answer; without one it is left out.
    pub ask_in: Option<String>,
}

/// `answer`, then what the turn left out and what the person can do, in the app's own words:
/// the model's may not say it.
fn with_left_out(
    answer: String,
    left_out: &[StepLeftOut],
    fresh: &str,
    ui_text: &impl Fn(&str) -> String,
) -> String {
    let mut said: Vec<String> = Vec::new();
    for step in left_out {
        let sentence = step.reply(fresh, ui_text);
        if !said.contains(&sentence) {
            said.push(sentence);
        }
    }
    [vec![answer], said].concat().join("\n\n")
}

/// The linked chat `old`, or `new` only once it is gone: one that cannot be read may be confidential.
fn chat_for(
    config_dir: &Path,
    old: Option<&str>,
    new: crate::chat::store::Conversation,
    fresh: &str,
) -> Result<String, String> {
    use crate::chat::store::{find_conversation, save_conversation};
    let e = match old.map(|id| find_conversation(config_dir, id)).transpose() {
        Ok(Some(Some(chat))) => return Ok(chat.id),
        Ok(_) => return Ok(save_conversation(config_dir, &new).map(|()| new.id)?),
        Err(e) => e,
    };
    log::warn!("a linked chat cannot be read: {e}");
    let ui_text = crate::chat::ui_language::shown_text(config_dir);
    Err(ui_text("This chat cannot be read on the computer, so your message was not answered. Send {0} to start another.").replace("{0}", fresh))
}

/// Runs a message from a channel (Telegram, Slack) as a turn in a Cortex chat: the chat
/// `existing` when it still exists, else a new one titled `title`. Returns the chat's id and the
/// answer. What `rules` do not allow is left out, or asked about where they say.
pub(in crate::chat::integrations) async fn run_message(
    app: &AppHandle,
    config_dir: &Path,
    rules: Rules,
    existing: Option<String>,
    title: &str,
    text: &str,
) -> (Option<String>, Reply) {
    use crate::chat::engine::{run_turn, TurnRequest};
    use crate::chat::scheduled_runs::{Message, ScheduledRuns};
    let Rules {
        agent_id,
        allow_changes,
        act_outside,
        fresh,
        ask_in,
    } = rules;
    let agent = agent_id
        .as_deref()
        .and_then(|a| crate::chat::agents::find(config_dir, a));
    let Some(model) = agent
        .as_ref()
        .and_then(|a| a.model.clone())
        .or(crate::chat::providers::load(config_dir).default_model)
    else {
        let none = "Choose a default model in Cortex first.".to_string();
        return (None, none.into());
    };
    // With Privado on the reply comes from a model here, or the message says why not (R5.8).
    let model = match crate::chat::connect::for_run(config_dir, &model).await {
        Ok(model) => model,
        Err(e) => return (None, e.to_string().into()),
    };
    let id = uuid::Uuid::new_v4().to_string();
    let mut new = crate::chat::store::Conversation::new(id, None, Some(model.clone()));
    new.agent_id = agent_id.clone();
    new.title = title.into();
    let id = match chat_for(config_dir, existing.as_deref(), new, fresh) {
        Ok(id) => id,
        Err(why) => return (None, why.into()),
    };
    let Some(cancel) = app.state::<crate::chat::ChatState>().begin(&id) else {
        let busy = "I am still answering your last message.".to_string();
        return (Some(id), busy.into());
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
        carried: Vec::new(),
        own: false,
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
    runs.begin_message(
        &id,
        Message {
            act_outside,
            ask_in,
        },
    );
    let chats = app.state::<crate::chat::ChatState>();
    let given = chats.part::<Handed>().to(&id, &GivenSoFar::default());
    run_turn(app.clone(), request, cancel).await;
    let ended = runs.end_message(&id);
    let ui_text = crate::chat::ui_language::shown_text(config_dir);
    let answer = match crate::chat::store::load_conversation(config_dir, &id) {
        _ if ended.timed_out => Err(ui_text("Nobody answered in time, so Cortex stopped before a step that asks you first. Ask for it again when you can answer.")),
        Ok(c) => answer_in(&c).map(|said| with_left_out(said, &ended.left_out, fresh, &ui_text)),
        Err(e) => Err(e.to_string()),
    };
    let reply = match answer {
        Ok(text) => Reply {
            text,
            stays: crate::chat::engine::answer_stays(&chats, config_dir, &id, given),
        },
        Err(why) => why.into(),
    };
    (Some(id), reply)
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

/// The messages that wait for an answer, apart from the loop that reads them: the answer to one
/// can wait for a button, whose press comes through that loop. One at a time and in order for each
/// chat, so nobody waits for what another person was asked.
#[derive(Default)]
struct Queues {
    chats: HashMap<Option<i64>, tokio::sync::mpsc::UnboundedSender<Value>>,
    saving: Arc<Mutex<()>>,
}

impl Queues {
    fn add(&mut self, app: &AppHandle, chat: Option<i64>, message: Value) {
        let queue = self.chats.entry(chat).or_insert_with(|| {
            let (queue, mut waiting) = tokio::sync::mpsc::unbounded_channel::<Value>();
            let (app, saving) = (app.clone(), self.saving.clone());
            tauri::async_runtime::spawn(async move {
                while let Some(message) = waiting.recv().await {
                    answer(&app, &saving, &message).await;
                }
            });
            queue
        });
        let _ = queue.send(message);
    }
}

/// Changes the settings as they are now; `saving` keeps two answers from doing it at once.
fn change(
    config_dir: &Path,
    saving: &Mutex<()>,
    with: impl FnOnce(&mut Settings),
) -> Result<(), String> {
    let _one = saving.lock().unwrap_or_else(|e| e.into_inner());
    let mut settings = load(config_dir);
    with(&mut settings);
    save(config_dir, &settings)
}

/// Answers one message, with the settings as they are now.
async fn answer(app: &AppHandle, saving: &Mutex<()>, message: &Value) {
    let Ok(config_dir) = crate::settings::get_config_dir(app) else {
        return;
    };
    let settings = load(&config_dir);
    let Some(token) = token().await.filter(|_| settings.enabled) else {
        return;
    };
    // Approvals alone answer no message.
    let pass = &platform::pass(&config_dir, "Telegram", |dir| load(dir).enabled);
    let number = |at: &str| message.pointer(at).and_then(Value::as_i64).unwrap_or(0);
    let (chat_id, user_id) = (number("/chat/id"), number("/from/id"));
    let name = message
        .pointer("/from/first_name")
        .and_then(Value::as_str)
        .unwrap_or("someone");
    let text = message["text"].as_str().unwrap_or_default();
    let send = |t: String| {
        let token = token.clone();
        async move {
            for piece in chunks(&t) {
                let body = json!({ "chat_id": chat_id, "text": piece });
                if let Err(e) = call(pass, &token, "sendMessage", body).await {
                    log::warn!("telegram: could not send: {e}");
                }
            }
        }
    };
    match decide(&settings, user_id, name, text) {
        Action::Ignore => {}
        Action::Reply(t) => send(t).await,
        Action::Pair(id, who) => {
            let _ = change(&config_dir, saving, |settings| {
                if !settings.paired.contains(&id) {
                    settings.paired.push(id);
                    settings.paired_names.push(who.clone());
                }
                settings.pairing_code = None;
            });
            send(format!("Paired, {who}. Ask me anything.")).await;
        }
        Action::Reset => {
            let _ = change(&config_dir, saving, |settings| {
                settings.chats.retain(|(c, _)| *c != chat_id);
            });
            send("Started a fresh conversation.".into()).await;
        }
        Action::Ask(t) => {
            let typing = json!({ "chat_id": chat_id, "action": "typing" });
            let _ = call(pass, &token, "sendChatAction", typing).await;
            // A button answers only in the person's own chat with the bot.
            let ask_in = (user_id == chat_id).then_some(chat_id);
            let rules = settings.rules(ask_in);
            let existing = settings.chats.iter().find(|(c, _)| *c == chat_id);
            let existing = existing.map(|(_, id)| id.clone());
            let (id, answer) =
                run_message(app, &config_dir, rules, existing.clone(), "Telegram", &t).await;
            if let Some(id) = id.filter(|id| existing.as_ref() != Some(id)) {
                let saved = change(&config_dir, saving, |settings| {
                    settings.chats.retain(|(c, _)| *c != chat_id);
                    settings.chats.push((chat_id, id));
                });
                if let Err(e) = saved {
                    log::warn!("telegram: could not save the chat: {e}");
                }
            }
            answer.deliver(&config_dir, send).await;
        }
    }
}

/// Starts listening when Telegram is set up (at start, and after the settings change).
pub fn start(app: &AppHandle) {
    let Some(claim) = RUNNING.claim() else {
        return;
    };
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let _claim = claim;
        let mut offset: i64 = 0;
        let mut queues = Queues::default();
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
                &pass(&config_dir),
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
            // As they are now: the answer can take half a minute.
            let settings = load(&config_dir);
            for update in updates.as_array().cloned().unwrap_or_default() {
                offset =
                    offset.max(update.get("update_id").and_then(Value::as_i64).unwrap_or(0) + 1);
                if let Some(press) = update.get("callback_query") {
                    approvals::pressed(&app, &token, press).await;
                    continue;
                }
                // With only approvals on, messages are not answered.
                if let Some(message) = update.get("message").filter(|_| settings.enabled) {
                    let chat = message.pointer("/chat/id").and_then(Value::as_i64);
                    // Who is not paired has no queue of their own.
                    let chat = chat.filter(|chat| settings.paired.contains(chat));
                    queues.add(&app, chat, message.clone());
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

    /// Only a linked chat that is gone is replaced; one that cannot be read is answered with a sentence,
    /// and no chat is made.
    #[test]
    fn only_a_chat_that_is_gone_is_replaced_by_a_new_one() {
        use crate::chat::store::{chat_dir, find_conversation, save_conversation, Conversation};
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        let chat = |id: &str| Conversation::new(id.into(), None, None);
        save_conversation(dir, &chat("c1")).unwrap();
        let chosen = |existing, new: &str| chat_for(dir, existing, chat(new), "/new");
        let made = |id: &str| find_conversation(dir, id).unwrap().is_some();
        assert_eq!(chosen(Some("c1"), "n1"), Ok("c1".into()));
        assert_eq!(chosen(Some("gone"), "n2"), Ok("n2".into()));
        assert_eq!(chosen(None, "n3"), Ok("n3".into()));
        assert_eq!(["n1", "n2", "n3"].map(made), [false, true, true]);
        std::fs::write(chat_dir(dir).join("conversations/c1.json"), "{ damaged").unwrap();
        let why = chosen(Some("c1"), "n4").unwrap_err();
        assert!(why.contains("Send /new to start another"), "{why}");
        assert!(!made("n4"));
    }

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

    /// The app adds what the turn did not do, whatever the model wrote, and each thing once.
    #[test]
    fn a_reply_says_what_was_not_done() {
        let same = |text: &str| text.to_string();
        let reply =
            |left_out: &[StepLeftOut]| with_left_out("Sent!".into(), left_out, "/new", &same);
        assert_eq!(reply(&[]), "Sent!");
        let said = reply(&[StepLeftOut::SendNotAllowed]);
        assert!(
            said.starts_with("Sent!\n\nCortex did not send something"),
            "{said}"
        );
        assert!(
            said.contains("“Send messages and act on websites”") && said.contains("Connections")
        );
        let said = reply(&[StepLeftOut::AfterReading]);
        assert!(said.contains("read content from outside") && said.contains("Send /new to start"));
        // Two steps that are said the same way.
        let said = reply(&[StepLeftOut::Publish, StepLeftOut::Service]);
        assert_eq!(
            said.matches("Cortex did not do a step").count(),
            1,
            "{said}"
        );
    }

    /// A step waits for an answer there only where both settings let any card be answered there,
    /// and only in the person's own chat with the bot.
    #[test]
    fn a_step_is_asked_about_only_where_it_can_be_answered() {
        for (approvals, approve_irreversible) in [(false, false), (true, false), (false, true)] {
            let settings = Settings {
                approvals,
                approve_irreversible,
                ..Default::default()
            };
            assert_eq!(settings.rules(Some(7)).ask_in, None);
        }
        let settings = Settings {
            approvals: true,
            approve_irreversible: true,
            ..Default::default()
        };
        assert_eq!(settings.rules(Some(7)).ask_in.as_deref(), Some("7"));
        assert_eq!(settings.rules(None).ask_in, None);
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
