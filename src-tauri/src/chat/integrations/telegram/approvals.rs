//! Approving from Telegram (R6.21): the courier that sends a waiting approval card to the paired
//! accounts with ✅ Approve and ❌ Refuse buttons, edits the message once the card is settled, and
//! reads the buttons' presses. What may be said, the tokens and who wins live in
//! `base/remote_approval.rs`; this module only speaks Telegram.
//!
//! Plain text only (no `parse_mode`), so a chat's title cannot add markup. A confidential chat,
//! or Privado, gets one line naming the agent and no buttons. An irreversible call gets none unless
//! the person allowed it and a message from there started the turn, so that it is shown whole.

use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;

use serde_json::{json, Value};
use tauri::{AppHandle, Manager};

use super::{call_at, Settings};
use crate::chat::audit::Channel;
use crate::chat::egress::Pass;
use crate::chat::platform;
use crate::chat::remote_approval::{self, Card, OnComputer, Remote, Reply, Settled};
use crate::tools::approvals::PendingApprovals;

/// Settled requests remembered, for a message whose send finishes after its card settled.
const REMEMBERED: usize = 64;

/// Where the Bot API is, the bot's token, and when it may be asked.
pub(super) struct Api {
    pub pass: Pass,
    pub base: String,
    pub token: String,
}

impl Api {
    async fn call(&self, method: &str, body: Value) -> Result<Value, String> {
        call_at(&self.pass, &self.base, &self.token, method, body).await
    }
}

/// When a card may be sent: while approvals are on.
fn offers(config_dir: &std::path::Path) -> Pass {
    platform::pass(config_dir, "Telegram", |dir| super::load(dir).approvals)
}

/// The messages sent for each waiting card, and the cards settled lately. A `ChatState` part.
#[derive(Default)]
pub(super) struct Sent {
    inner: Mutex<SentInner>,
}

/// A message sent for a card: its chat, its id, and what it says once the card is settled.
type Message = (i64, i64, String);

#[derive(Default)]
struct SentInner {
    messages: HashMap<String, Vec<Message>>,
    settled: VecDeque<(String, Settled)>,
}

impl Sent {
    fn lock(&self) -> std::sync::MutexGuard<'_, SentInner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Keeps a message sent for `request_id`; returns how the card was settled if that happened
    /// while it was being sent, so it is edited at once.
    fn add(&self, request_id: &str, message: Message) -> Option<(Message, Settled)> {
        let mut inner = self.lock();
        if let Some((_, settled)) = inner.settled.iter().find(|(id, _)| id == request_id) {
            return Some((message, *settled));
        }
        inner
            .messages
            .entry(request_id.to_string())
            .or_default()
            .push(message);
        None
    }

    /// The messages to edit now that `request_id` is settled.
    fn settle(&self, request_id: &str, settled: Settled) -> Vec<Message> {
        let mut inner = self.lock();
        inner.settled.push_back((request_id.to_string(), settled));
        if inner.settled.len() > REMEMBERED {
            inner.settled.pop_front();
        }
        inner.messages.remove(request_id).unwrap_or_default()
    }
}

/// The text of a card's message. `buttons` says whether it carries them.
pub(super) fn message(
    card: &Card,
    privado: bool,
    buttons: bool,
    ui_text: &dyn Fn(&str) -> String,
) -> String {
    if card.confidential || privado {
        return ui_text("{0} needs your approval. Open the app to see what it wants to do.")
            .replace("{0}", &agent(card, ui_text));
    }
    let said = said(card, ui_text);
    if buttons {
        return said;
    }
    let whole = !card.more_in_app && card.asked.as_ref().is_none_or(|a| a.arguments.is_some());
    let answer = match (whole, card.irreversible) {
        (false, _) => {
            ui_text("This message cannot show all of it: open the app to see it and answer.")
        }
        (true, true) => ui_text("This cannot be undone: open the app to approve it."),
        (true, false) => ui_text("Open the app to approve it."),
    };
    format!("{said}\n{answer}")
}

fn agent(card: &Card, ui_text: &dyn Fn(&str) -> String) -> String {
    let named = card.agent.clone();
    named.unwrap_or_else(|| ui_text("The assistant"))
}

/// What the step was about: all that the call says where the message shows it, else its chat.
fn about(card: &Card, ui_text: &dyn Fn(&str) -> String) -> Option<String> {
    match (&card.asked, &card.task) {
        (Some(asked), _) => (asked.arguments.as_ref()).map(|all| format!("\n{all}\n")),
        (None, Some(task)) => Some(ui_text("Task: {0}").replace("{0}", task)),
        (None, None) => None,
    }
}

/// What the message says once the card is settled: what was asked, and nothing of a yes to give.
fn once_settled(card: &Card, privado: bool, ui_text: &dyn Fn(&str) -> String) -> String {
    let agent = agent(card, ui_text);
    if card.confidential || privado {
        return ui_text("{0} asked for your approval.").replace("{0}", &agent);
    }
    let asked = ui_text("{0} asked to use {1}.");
    let asked = asked.replace("{0}", &agent).replace("{1}", &card.action);
    let lines = std::iter::once(asked).chain(about(card, ui_text));
    lines.collect::<Vec<_>>().join("\n")
}

/// What the message says of a card that waits.
fn said(card: &Card, ui_text: &dyn Fn(&str) -> String) -> String {
    let agent = agent(card, ui_text);
    let mut lines = vec![
        ui_text("{0} needs your approval.").replace("{0}", &agent),
        ui_text("It wants to use {0}.").replace("{0}", &card.action),
    ];
    lines.extend(about(card, ui_text));
    let reasons = card.asked.as_ref().map_or(&card.reasons, |a| &a.reasons);
    let reasons: Vec<_> = reasons.iter().map(|why| ui_text(why)).collect();
    if !reasons.is_empty() {
        lines.push(ui_text("It asks because {0}.").replace("{0}", &reasons.join("; ")));
    }
    if card.isolated {
        lines.push(ui_text("This runs isolated: only the chat’s folder can change, and there is no network. Allowing it lets the next isolated commands run without asking; you can take it back in Settings → Privacy & permissions."));
    }
    lines.extend(card.computer.map(|what| match what {
        OnComputer::Command => {
            ui_text("It runs on your computer, with access to your files and the internet.")
        }
        OnComputer::Chat => ui_text("Cortex cannot isolate its work here. If you allow it, it can change files and run commands on this computer in this chat. You can take it back in Settings → Privacy & permissions."),
        OnComputer::AfterReading => ui_text("After you let this chat work on this computer, it read content from outside, such as a web page or a message. Check that you expected this command. If you allow it, the next ones run without asking until the chat reads something from outside again."),
    }));
    if card.pushes.as_ref().is_some_and(Vec::is_empty) {
        lines.push(ui_text(
            "Cortex cannot tell where this command sends the work. Check the command.",
        ));
    }
    lines.extend(
        card.pushes
            .iter()
            .flatten()
            .map(|at| match at.strip_prefix('\t') {
                Some(at) => ui_text("Large files go to: {0}").replace("{0}", at),
                None => ui_text("This push goes to: {0}").replace("{0}", at),
            }),
    );
    lines.extend(card.notes.iter().map(|note| ui_text(note)));
    lines.join("\n")
}

/// The line a settled card's message ends with.
pub(super) fn settled_line(settled: Settled, ui_text: &dyn Fn(&str) -> String) -> String {
    match settled {
        Settled::ApprovedInApp => ui_text("✅ Approved in the app."),
        Settled::RefusedInApp => ui_text("❌ Refused in the app."),
        Settled::ApprovedThere => ui_text("✅ Approved here."),
        Settled::RefusedThere => ui_text("❌ Refused here."),
        Settled::Expired => ui_text("⌛ Expired: nobody answered in time."),
    }
}

/// Whether a card's message may carry buttons: only where it shows what a yes lets happen, what the
/// chat had read and what else the yes covers.
/// Asked again when one is pressed.
fn with_buttons(card: &Card, settings: &Settings, privado: bool) -> bool {
    let in_app = card.irreversible || card.computer.is_some();
    let shown = match &card.asked {
        Some(asked) => asked.arguments.is_some(),
        // The app's own card: nothing of the call is in the message.
        None => !in_app && !card.unsaid,
    };
    settings.approvals
        && !card.confidential
        && !privado
        && !card.more_in_app
        && shown
        && (!in_app || settings.approve_irreversible)
}

/// `card`, without what the call says when it would not fit in one message: half of it is not
/// what a yes is about.
fn that_fits(card: &Card, privado: bool, ui_text: &dyn Fn(&str) -> String) -> Card {
    let mut card = card.clone();
    let long = message(&card, privado, true, ui_text)
        .encode_utf16()
        .count()
        > super::MAX_MESSAGE;
    if let Some(asked) = card.asked.as_mut().filter(|_| long) {
        asked.arguments = None;
    }
    card
}

/// Sends `card` to every paired account, with buttons where it may. One that a message from there
/// started goes to that chat alone, with all that the call says.
pub(super) async fn deliver(
    api: &Api,
    remote: &Remote,
    sent: &Sent,
    settings: &Settings,
    card: &Card,
    privado: bool,
    ui_text: &(dyn Fn(&str) -> String + Sync),
) {
    let card = &that_fits(card, privado, ui_text);
    let to = |chat: &&i64| (card.asked.as_ref()).is_none_or(|asked| asked.chat == chat.to_string());
    for &chat in settings.paired.iter().filter(to) {
        let tokens = with_buttons(card, settings, privado)
            .then(|| remote.issue(&card.request_id, &chat.to_string()))
            .flatten();
        let text = message(card, privado, tokens.is_some(), ui_text);
        let mut body = json!({ "chat_id": chat, "text": text });
        if let Some((approve, refuse)) = tokens {
            body["reply_markup"] = json!({ "inline_keyboard": [[
                { "text": ui_text("✅ Approve"), "callback_data": approve },
                { "text": ui_text("❌ Refuse"), "callback_data": refuse },
            ]] });
        }
        let id = match api.call("sendMessage", body).await {
            Ok(sent) => sent
                .get("message_id")
                .and_then(Value::as_i64)
                .unwrap_or_default(),
            Err(e) => {
                log::warn!("telegram: an approval was not sent: {e}");
                continue;
            }
        };
        let kept = (chat, id, once_settled(card, privado, ui_text));
        if let Some((late, settled)) = sent.add(&card.request_id, kept) {
            edit(api, &[late], settled, ui_text).await;
        }
    }
}

/// Ends each message with how its card was settled, and removes its buttons.
pub(super) async fn edit(
    api: &Api,
    messages: &[Message],
    settled: Settled,
    ui_text: &(dyn Fn(&str) -> String + Sync),
) {
    let line = settled_line(settled, ui_text);
    for (chat, id, text) in messages {
        let body =
            json!({ "chat_id": chat, "message_id": id, "text": format!("{text}\n\n{line}") });
        if let Err(e) = api.call("editMessageText", body).await {
            log::warn!("telegram: an approval message was not updated: {e}");
        }
    }
}

/// What a button press comes to: only a paired account, in its own chat, with a live token, and
/// where the settings of now would still give the card its buttons.
pub(super) fn press(
    remote: &Remote,
    approvals: &PendingApprovals,
    settings: &Settings,
    privado: bool,
    callback: &Value,
) -> Reply {
    let from = callback.pointer("/from/id").and_then(Value::as_i64);
    let chat = callback.pointer("/message/chat/id").and_then(Value::as_i64);
    let token = callback
        .get("data")
        .and_then(Value::as_str)
        .unwrap_or_default();
    match (from, chat) {
        (Some(from), Some(chat)) if from == chat && settings.paired.contains(&from) => {
            let card = remote.card_of(token);
            if card.is_some_and(|card| !with_buttons(&card, settings, privado)) {
                return Reply::InApp;
            }
            remote.answer(approvals, token, &chat.to_string(), Channel::Telegram)
        }
        _ => Reply::WrongChat,
    }
}

/// [`press`] as things are now: with approvals turned off, or Private on, it decides nothing.
fn press_now(
    config_dir: &std::path::Path,
    remote: &Remote,
    approvals: &PendingApprovals,
    callback: &Value,
) -> Reply {
    let settings = super::load(config_dir);
    let privado = crate::chat::egress::private_in(config_dir);
    match settings.approvals && !privado {
        true => press(remote, approvals, &settings, privado, callback),
        false => Reply::Off,
    }
}

/// What the person sees on the phone after pressing.
fn pressed_text(reply: &Reply, ui_text: &dyn Fn(&str) -> String) -> String {
    match reply {
        Reply::Decided { approve: true } => ui_text("Approved."),
        Reply::Decided { approve: false } => ui_text("Refused."),
        Reply::InApp => ui_text("Open the app to approve it."),
        Reply::NotWaiting => ui_text("This request is no longer waiting."),
        Reply::Off => ui_text("Approvals here are off now. If it still waits, answer in Cortex."),
        Reply::WrongChat => ui_text("Only the linked chat can answer this request."),
    }
}

/// A `callback_query` from the polling loop: decide, and answer the press.
pub(super) async fn pressed(app: &AppHandle, token: &str, callback: &Value) {
    let Ok(dir) = crate::settings::get_config_dir(app) else {
        return;
    };
    let approvals = app.state::<PendingApprovals>();
    let remote = crate::chat::approval::remote(app);
    let reply = press_now(&dir, &remote, &approvals, callback);
    if !matches!(reply, Reply::Decided { .. }) {
        log::info!("telegram: a button press was refused ({reply:?})");
    }
    let ui_text = crate::chat::ui_language::shown_text(&dir);
    let api = Api {
        pass: super::pass(&dir),
        base: super::api_base(),
        token: token.to_string(),
    };
    let id = callback.get("id").cloned().unwrap_or(Value::Null);
    let body = json!({ "callback_query_id": id, "text": pressed_text(&reply, &ui_text) });
    if let Err(e) = api.call("answerCallbackQuery", body).await {
        log::warn!("telegram: a button press was not answered: {e}");
    }
}

/// Telegram's courier, registered on [`Remote`] while the polling loop runs.
pub(super) struct Courier {
    app: AppHandle,
}

impl Courier {
    pub(super) fn new(app: &AppHandle) -> Self {
        Courier { app: app.clone() }
    }
}

impl remote_approval::Courier for Courier {
    fn offer(&self, card: Card) {
        let app = self.app.clone();
        tauri::async_runtime::spawn(async move {
            let Ok(dir) = crate::settings::get_config_dir(&app) else {
                return;
            };
            let settings = super::load(&dir);
            if !settings.approvals || settings.paired.is_empty() {
                return;
            }
            let Some(token) = super::token().await else {
                return;
            };
            let privado = crate::chat::providers::load(&dir).profiles.private;
            let ui_text = crate::chat::ui_language::shown_text(&dir);
            let api = Api {
                pass: offers(&dir),
                base: super::api_base(),
                token,
            };
            let state = app.state::<crate::chat::ChatState>();
            let (remote, sent) = (crate::chat::approval::remote(&app), state.part::<Sent>());
            deliver(&api, &remote, &sent, &settings, &card, privado, &ui_text).await;
        });
    }

    fn settle(&self, request_id: &str, settled: Settled) {
        let sent = self.app.state::<crate::chat::ChatState>().part::<Sent>();
        let messages = sent.settle(request_id, settled);
        if messages.is_empty() {
            return;
        }
        let app = self.app.clone();
        tauri::async_runtime::spawn(async move {
            let (Ok(dir), Some(token)) =
                (crate::settings::get_config_dir(&app), super::token().await)
            else {
                return;
            };
            let ui_text = crate::chat::ui_language::shown_text(&dir);
            let api = Api {
                pass: super::pass(&dir),
                base: super::api_base(),
                token,
            };
            edit(&api, &messages, settled, &ui_text).await;
        });
    }
}

#[cfg(test)]
mod tests;
