//! Reach an agent from Slack (OpenBot's Slack channel): a Slack app of your own, connected with
//! Socket Mode, so Slack's events come over a connection Cortex opens. Nothing has to reach this
//! computer from outside, and no public address is needed.
//!
//! Setup: create an app at api.slack.com/apps, turn on Socket Mode (an app-level token, `xapp-…`,
//! with `connections:write`), add the bot scopes `chat:write`, `im:history` and
//! `app_mentions:read`, subscribe to the bot events `message.im` and `app_mention`, install it,
//! and give Cortex both tokens. Direct messages to the app, and mentions of it in a channel, are
//! answered in a thread. Only Slack members paired with a one-time code are answered.

use crate::chat::egress::{Key, Pass, Purpose};
use crate::chat::platform::{self, Reply};
use std::path::{Path, PathBuf};
use std::time::Duration;

use futures::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::AppHandle;

const APP_TOKEN: &str = "slack-app-token";
const BOT_TOKEN: &str = "slack-bot-token";

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub enabled: bool,
    pub agent_id: Option<String>,
    /// Slack member ids allowed to talk to it.
    pub paired: Vec<String>,
    pub pairing_code: Option<String>,
    /// Slack channel (or DM) id → Cortex conversation id.
    pub chats: Vec<(String, String)>,
    pub allow_changes: bool,
    /// "Send messages and act on websites", whatever `allow_changes` says.
    pub act_outside: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub team: Option<String>,
    pub has_tokens: bool,
}

impl Settings {
    fn rules(&self) -> crate::chat::telegram::Rules {
        crate::chat::telegram::Rules {
            agent_id: self.agent_id.clone(),
            allow_changes: self.allow_changes,
            act_outside: self.act_outside,
            fresh: "new",
            // There are no buttons there to answer with.
            ask_in: None,
        }
    }
}

fn path(config_dir: &Path) -> PathBuf {
    crate::chat::store::chat_dir(config_dir).join("slack.json")
}

pub(crate) fn load(config_dir: &Path) -> Settings {
    crate::chat::store::read_json(&path(config_dir)).unwrap_or_default()
}

pub(crate) fn save(config_dir: &Path, s: &Settings) -> Result<(), String> {
    crate::chat::store::write_json(&path(config_dir), s).map_err(String::from)
}

/// Slack's Web API; `CORTEX_SLACK_API` points elsewhere for testing.
fn api_base() -> String {
    std::env::var("CORTEX_SLACK_API").unwrap_or_else(|_| "https://slack.com/api".into())
}

pub(crate) async fn tokens() -> Option<(String, String)> {
    let app = crate::chat::providers::token(APP_TOKEN).await?;
    let bot = crate::chat::providers::token(BOT_TOKEN).await?;
    Some((app, bot))
}

pub(in crate::chat) async fn set_tokens(app_token: &str, bot_token: &str) -> Result<(), String> {
    let secrets = crate::chat::secrets::local()?;
    for (name, value) in [(APP_TOKEN, app_token), (BOT_TOKEN, bot_token)] {
        if value.trim().is_empty() {
            secrets
                .delete(&crate::chat::providers::secret_name(name))
                .await?;
        } else {
            secrets
                .store(&crate::chat::providers::secret_name(name), value.trim())
                .await?;
        }
    }
    Ok(())
}

/// When something may be sent to Slack, once it is set up.
pub(super) fn pass(config_dir: &Path) -> Pass {
    platform::pass(config_dir, "Slack", |dir| load(dir).enabled)
}

async fn call(pass: &Pass, token: &str, method: &str, body: Value) -> Result<Value, String> {
    let base = api_base();
    pass.check(&base)?;
    let key = Key::new(token, &base).ok_or("There is no Slack token.")?;
    let r = (pass.client(&base, Duration::from_secs(30))?)
        .post(format!("{base}/{method}"))
        .bearer(&key)
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("Slack did not answer: {e}"))?;
    let v: Value = r.json().await.map_err(|e| e.to_string())?;
    if v.get("ok").and_then(Value::as_bool) != Some(true) {
        return Err(format!(
            "Slack: {}",
            v.get("error").and_then(Value::as_str).unwrap_or("refused")
        ));
    }
    Ok(v)
}

/// Checks both tokens; returns the workspace's name.
pub async fn check(app_token: &str, bot_token: &str) -> Result<String, String> {
    if !app_token.starts_with("xapp-") {
        return Err(
            "The app-level token starts with xapp- (Basic Information → App-Level Tokens).".into(),
        );
    }
    if !bot_token.starts_with("xoxb-") {
        return Err("The bot token starts with xoxb- (OAuth & Permissions).".into());
    }
    let pass = &Pass::app(Purpose::Messaging);
    let who = call(pass, bot_token, "auth.test", json!({})).await?;
    call(pass, app_token, "apps.connections.open", json!({})).await?;
    Ok(who
        .get("team")
        .and_then(Value::as_str)
        .unwrap_or("Slack")
        .to_string())
}

/// A message's text without the mention of the app at its start.
pub(in crate::chat::integrations) fn clean(text: &str) -> String {
    let t = text.trim();
    let t = if t.starts_with("<@") {
        t.split_once('>').map_or(t, |(_, rest)| rest)
    } else {
        t
    };
    t.trim().to_string()
}

#[derive(Debug, PartialEq)]
pub enum Action {
    Reply(String),
    Pair(String),
    Ask(String),
    Reset,
    Ignore,
}

/// What an event means. Messages from bots (including this one) are ignored.
pub(in crate::chat::integrations) fn decide(settings: &Settings, event: &Value) -> Action {
    let kind = event
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if event.get("bot_id").is_some()
        || event.get("subtype").is_some()
        || !matches!(kind, "message" | "app_mention")
    {
        return Action::Ignore;
    }
    // Direct messages arrive as `message` (channel_type im); in channels, only mentions count.
    if kind == "message" && event.get("channel_type").and_then(Value::as_str) != Some("im") {
        return Action::Ignore;
    }
    let user = event
        .get("user")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let text = clean(
        event
            .get("text")
            .and_then(Value::as_str)
            .unwrap_or_default(),
    );
    if text.is_empty() || user.is_empty() {
        return Action::Ignore;
    }
    match platform::gate(&text, "pair", settings.pairing_code.as_deref(), &settings.paired, &user) {
        platform::Gate::Pair => Action::Pair(user),
        platform::Gate::WrongCode => Action::Reply("That code is not right, or pairing is closed. Open Cortex → Connections → Messengers → Slack to get a code.".into()),
        platform::Gate::Stranger => Action::Reply("I answer only my owner. If that is you, send `pair` followed by the code shown in Cortex (Connections → Messengers → Slack).".into()),
        platform::Gate::Owner("new" | "/new") => Action::Reset,
        platform::Gate::Owner(text) => Action::Ask(text.to_string()),
    }
}

static RUNNING: platform::OneAtATime = platform::OneAtATime::new();

/// Connects to Slack when set up (at start, and after the settings change).
pub fn start(app: &AppHandle) {
    platform::keep_connected::<Slack>(app, &RUNNING);
}

struct Slack;

#[async_trait::async_trait]
impl platform::Connection for Slack {
    const NAME: &'static str = "slack";
    type Credentials = (String, String);

    fn enabled(config_dir: &Path) -> bool {
        load(config_dir).enabled
    }

    async fn credentials() -> Option<Self::Credentials> {
        tokens().await
    }

    async fn session(
        app: &AppHandle,
        config_dir: &Path,
        (app_token, bot_token): &Self::Credentials,
    ) -> Result<(), String> {
        session(app, config_dir, app_token, bot_token).await
    }
}

/// One Socket Mode connection, until Slack closes it.
async fn session(
    app: &AppHandle,
    config_dir: &Path,
    app_token: &str,
    bot_token: &str,
) -> Result<(), String> {
    use tokio_tungstenite::tungstenite::client::IntoClientRequest as _;
    use tokio_tungstenite::tungstenite::Message as Ws;
    let pass = pass(config_dir);
    let open = call(&pass, app_token, "apps.connections.open", json!({})).await?;
    let url = open
        .get("url")
        .and_then(Value::as_str)
        .ok_or("Slack gave no connection address.")?;
    let keyed = pass.clone().when(crate::chat::egress::check_key);
    let ws = keyed.socket(url.into_client_request().map_err(|e| e.to_string())?);
    let ws = ws.await?;
    let (mut tx, mut rx) = ws.split();
    while let Some(frame) = rx.next().await {
        let text = match frame.map_err(|e| e.to_string())? {
            Ws::Text(t) => t.to_string(),
            Ws::Ping(p) => {
                let _ = tx.send(Ws::Pong(p)).await;
                continue;
            }
            Ws::Close(_) => break,
            _ => continue,
        };
        let envelope: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
        match envelope.get("type").and_then(Value::as_str) {
            Some("disconnect") => break,
            Some("events_api") => {}
            _ => continue,
        }
        // Acknowledge at once, or Slack sends the event again.
        if let Some(id) = envelope.get("envelope_id").and_then(Value::as_str) {
            tx.send(Ws::Text(json!({ "envelope_id": id }).to_string().into()))
                .await
                .map_err(|e| e.to_string())?;
        }
        let Some(event) = envelope.pointer("/payload/event").cloned() else {
            continue;
        };
        let channel = event
            .get("channel")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        // In a channel, answer in the thread of the mention; in a DM, plainly.
        let thread = if event.get("channel_type").and_then(Value::as_str) == Some("im") {
            None
        } else {
            event
                .get("thread_ts")
                .or_else(|| event.get("ts"))
                .and_then(Value::as_str)
                .map(str::to_string)
        };
        let mut settings = load(config_dir);
        let reply: Reply = match decide(&settings, &event) {
            Action::Ignore => continue,
            Action::Reply(t) => t.into(),
            Action::Pair(user) => {
                if !settings.paired.contains(&user) {
                    settings.paired.push(user);
                }
                settings.pairing_code = None;
                let _ = save(config_dir, &settings);
                "Paired. Ask me anything.".to_string().into()
            }
            Action::Reset => {
                settings.chats.retain(|(c, _)| *c != channel);
                let _ = save(config_dir, &settings);
                "Started a fresh conversation.".to_string().into()
            }
            Action::Ask(question) => {
                let key = format!("{channel}:{}", thread.clone().unwrap_or_default());
                let existing = settings
                    .chats
                    .iter()
                    .find(|(c, _)| *c == key)
                    .map(|(_, id)| id.clone());
                let (id, answer) = crate::chat::telegram::run_message(
                    app,
                    config_dir,
                    settings.rules(),
                    existing,
                    "Slack",
                    &question,
                )
                .await;
                if let Some(id) = id {
                    let mut s = load(config_dir);
                    s.chats.retain(|(c, _)| *c != key);
                    s.chats.push((key, id));
                    let _ = save(config_dir, &s);
                }
                answer
            }
        };
        let send = |text: String| {
            let mut body = json!({ "channel": channel, "text": text });
            if let Some(ts) = &thread {
                body["thread_ts"] = json!(ts);
            }
            let sent = call(&pass, bot_token, "chat.postMessage", body);
            async move {
                if let Err(e) = sent.await {
                    log::warn!("slack: could not reply: {e}");
                }
            }
        };
        reply.deliver(config_dir, send).await;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_are_read_and_only_paired_members_answered() {
        let mut s = Settings {
            pairing_code: Some("123456".into()),
            ..Default::default()
        };
        let dm = |user: &str, text: &str| json!({"type": "message", "channel_type": "im", "user": user, "text": text, "channel": "D1", "ts": "1.0"});
        assert!(
            matches!(decide(&s, &dm("U1", "hi")), Action::Reply(t) if t.contains("only my owner") && t.contains("Connections → Messengers → Slack"))
        );
        assert_eq!(
            decide(&s, &dm("U1", "pair 123456")),
            Action::Pair("U1".into())
        );
        s.paired.push("U1".into());
        assert_eq!(
            decide(&s, &dm("U1", "What's next?")),
            Action::Ask("What's next?".into())
        );
        assert_eq!(
            decide(
                &s,
                &json!({"type": "app_mention", "user": "U1", "text": "<@B9> summarize this", "channel": "C1", "ts": "2.0"})
            ),
            Action::Ask("summarize this".into())
        );
        // Bot messages, edits and channel chatter without a mention are not for it.
        assert_eq!(
            decide(
                &s,
                &json!({"type": "message", "channel_type": "im", "bot_id": "B9", "user": "U1", "text": "x"})
            ),
            Action::Ignore
        );
        assert_eq!(
            decide(
                &s,
                &json!({"type": "message", "channel_type": "im", "subtype": "message_changed", "user": "U1", "text": "x"})
            ),
            Action::Ignore
        );
        assert_eq!(
            decide(
                &s,
                &json!({"type": "message", "channel_type": "channel", "user": "U1", "text": "x"})
            ),
            Action::Ignore
        );
        assert_eq!(decide(&s, &dm("U1", "new")), Action::Reset);
        assert_eq!(clean("<@U0ABC> hello there "), "hello there");
    }
}
