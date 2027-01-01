//! Answering an approval card from somewhere other than the app (R6.21): the linked messenger.
//! Messenger-neutral: what a card may tell the outside ([`Card`]), the single-use tokens its
//! buttons carry, and who decided. A messenger (Telegram, in `integrations/`) implements
//! [`Courier`] and registers itself on [`Remote`], a `ChatState` part; both approval paths offer
//! every waiting card here and settle it here, so the first decision wins wherever it is made.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

use cortex_kernel::approval::RiskLevel;
use cortex_kernel::tool::ChatTool;
use cortex_store::artifacts::ArtifactStore;
use serde_json::Value;

use crate::chat::approval::Why;
use crate::chat::scheduled_runs::ScheduledRuns;
use crate::chat::{audit, store};
use crate::support::error::StoreError;
use crate::tools::approvals::{Answer, PendingApprovals};
use crate::tools::registry::ApprovalDecision;

/// Characters kept of a task's title in a message.
const TITLE: usize = 80;

/// The prefix of a mini app's scope; the window draws those cards in a dialog.
pub(crate) const APP_SCOPE: &str = "app:";

/// The title of what asks, a chat or a mini app (`app:<id>`), and whether its words stay out of
/// messengers and of the activity log. An app's do with its own class or its chat's. `None` for a
/// chat that was never saved; one that cannot be read is an error, and counts as confidential.
fn asker(config_dir: &Path, scope: &str) -> Result<Option<(String, bool)>, StoreError> {
    let Some(app) = scope.strip_prefix(APP_SCOPE) else {
        let chat = store::find_conversation(config_dir, scope)?;
        return Ok(chat.map(|c| (c.title, c.confidential)));
    };
    let id = app.parse().map_err(|_| StoreError::InvalidId {
        kind: "artifact",
        id: app.to_string(),
    })?;
    let app = ArtifactStore::local(config_dir).load(&id)?;
    let mut confidential = app.classification.stays_here();
    if let Some(chat) = app.provenance.origin.and_then(|o| o.chat_id) {
        // The log knows a temporary chat by its id, which an app's calls do not carry.
        confidential |= audit::is_temporary(config_dir, chat.as_str())
            || store::find_conversation(config_dir, chat.as_str())?.is_some_and(|c| c.confidential);
    }
    Ok(Some((app.title, confidential)))
}

/// Whether the words of a call made for `scope` stay out of the activity log ([`asker`]).
pub(crate) fn confidential(config_dir: &Path, scope: &str) -> bool {
    asker(config_dir, scope).map_or(true, |of| of.is_some_and(|(_, confidential)| confidential))
}

/// What a messenger may say about a waiting card: never the call's result, and its arguments only
/// in the chat whose message started the turn ([`Asked`]).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Card {
    pub request_id: String,
    /// The agent the chat runs as, by name; the assistant when `None`.
    pub agent: Option<String>,
    /// The chat's title, clipped; `None` for a confidential chat.
    pub task: Option<String>,
    /// The tool, as `tool_name (connector)`; empty for a confidential chat.
    pub action: String,
    /// The chat let confidential or restricted content through (R5.10): say only that the
    /// agent needs approval.
    pub confidential: bool,
    /// What a yes lets run on the person's computer, not isolated.
    pub computer: Option<OnComputer>,
    /// Irreversible or always asks. Such a card, and one of a command on this computer, is
    /// approved in the app, unless the person allowed it from the messenger and the message shows
    /// all of it ([`Asked`], [`irreversible`]).
    pub irreversible: bool,
    /// Why it asks, in the app's fixed words; none for a confidential chat.
    pub reasons: Vec<&'static str>,
    /// A yes also lets the chat's next isolated commands run ([`Why::task`]).
    pub isolated: bool,
    /// The app's card shows something that a yes covers and a message cannot.
    pub more_in_app: bool,
    /// What the app's card says besides: what the chat had read, and that the next steps will not
    /// ask ([`notes`]).
    pub notes: Vec<&'static str>,
    /// Where the command pushes to ([`Why::pushes`]); `None` for a confidential chat too.
    pub pushes: Option<Vec<String>>,
    /// Without the call's arguments, the message would not say what a yes lets happen.
    pub unsaid: bool,
    /// Set when the turn answers a message from a messenger and may ask there.
    pub asked: Option<Asked>,
}

/// A card for the chat of the messenger whose message started the turn, and for no other. That
/// chat has the conversation already, and a yes to "send_email" without the text would be a yes
/// to nothing in particular.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Asked {
    pub chat: String,
    /// Why it asks, in the app's fixed words.
    pub reasons: Vec<&'static str>,
    /// Every argument of the call; `None` when one of them cannot be shown as it is.
    pub arguments: Option<String>,
}

/// The sentences of the app's card about what the chat read (`approval-reasons.ts`, which a test
/// keeps in step).
#[rustfmt::skip]
mod says {
    pub const HIDDEN: &str = "What this step sends has characters that cannot be seen. Someone may have hidden something there.";
    pub const WEB: &str = "This chat has read web pages, which other people write. Check that you expected this step.";
    pub const MAIL: &str = "This chat has read mail, which other people write. Check that you expected this step.";
    pub const SERVICE: &str = "This chat has read content from a connected service, which other people may write. Check that you expected this step.";
    pub const SEVERAL: &str = "This chat has read content from outside, such as a web page or a message. Check that you expected this step.";
    pub const OWN: &str = "This chat has read what its commands printed, and this step can change files or send something. Check that you expected it.";
    pub const CONNECTOR: &str = "This chat can use a connection that you added by hand, and Cortex cannot check what it tells the assistant. Check that you expected this step.";
    pub const READ_ELSEWHERE: &str = "You let this chat act here before. Since then it read content from somewhere else, such as another web page or a message. Check that you expected this step. If you allow it, the next ones here run without asking until the chat reads from somewhere else again.";
    pub const READ_THEN_ACTS: &str = "You let it send messages and act on websites by itself. Since then it read content from outside, such as a web page or a message. Check what this step sends, and where. If you allow it, the next ones run without asking until it reads something from outside again.";
}

/// What the app's card says of `why` beside its reasons: that any yes, one from a messenger too,
/// covers the next steps, and else what the chat had read before this one.
fn notes(why: &Why) -> Vec<&'static str> {
    use cortex_kernel::approval::decide::Reason;
    let first = why.reasons.first().copied();
    let is = |reason: Reason| first.is_some() && first == reason.why();
    if !why.once_only {
        if is(Reason::ReadElsewhere) {
            return vec![says::READ_ELSEWHERE];
        }
        if is(Reason::ReadThenActs) {
            return vec![says::READ_THEN_ACTS];
        }
        // Said with where the command runs ([`OnComputer::AfterReading`]).
        if is(Reason::ReadOutside) {
            return Vec::new();
        }
    }
    // The card says one main reason, and this one only where no rule gives another.
    let level = why.decisor.filter(|_| first.is_none());
    let mut said: Vec<_> = level.map(RiskLevel::sentence).into_iter().collect();
    said.extend(
        why.untrusted
            .as_ref()
            .and_then(|read| had_read(read, why.gate)),
    );
    said
}

/// What the chat had read before the call; `asks` when that is why the card is there.
fn had_read(read: &cortex_tools::exposure::ApprovalReason, asks: bool) -> Option<&'static str> {
    if read.kind == "hidden_text" {
        return Some(says::HIDDEN);
    }
    let has = |from: &str| read.sources.contains(&from);
    Some(match (has("web"), has("mail"), has("service")) {
        (true, false, false) => says::WEB,
        (false, true, false) => says::MAIL,
        (false, false, true) => says::SERVICE,
        (false, false, false) if !asks => return None,
        (false, false, false) if has("connector") => says::CONNECTOR,
        (false, false, false) => says::OWN,
        _ => says::SEVERAL,
    })
}

/// Whether a message without the call's arguments leaves out what a yes lets happen. Only what the
/// rules let run, and that asks because the person or the agent's list said so, needs no more than
/// the tool's name.
fn unsaid(why: &Why) -> bool {
    use cortex_kernel::approval::decide::{Raised, Reason};
    let chosen = [Raised::AskFirst, Raised::AskMore].map(|raised| Reason::Raised(raised).why());
    let known = |reason: &&'static str| chosen.contains(&Some(*reason));
    why.untrusted.is_some() || why.decisor.is_some() || !why.reasons.iter().all(known)
}

/// Every argument of a call, one after the other, for a person to read before a yes. `None` with
/// a secret, or a character that nobody would see. The next lines of a value are indented, so that
/// none of them reads as another argument.
fn whole(input: &Value) -> Option<String> {
    if cortex_tools::hidden_text::contains_hidden(input) {
        return None;
    }
    let mut lines = Vec::new();
    for (name, value) in input.as_object()? {
        let value = match value {
            Value::String(text) => text.replace("\r\n", "\n"),
            other => other.to_string(),
        };
        lines.push(format!("{name}: {value}").replace('\n', "\n    "));
    }
    let text = lines.join("\n");
    let unseen =
        |c: char| (c.is_control() && c != '\n' && c != '\t') || "\u{2028}\u{2029}".contains(c);
    (masked(&text) == text && !text.contains(unseen)).then_some(text)
}

/// `text` without what looks like a key and without the values of the vault that the call has.
pub(crate) fn masked(text: &str) -> String {
    let masked = cortex_kernel::privacy::mask_secrets(text).0;
    crate::chat::vault::mask(&masked, &crate::chat::vault::current())
}

/// What a card's yes lets run on the person's computer without isolation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OnComputer {
    /// This command.
    Command,
    /// The chat's edits and commands from now on ([`Why::chat`]).
    Chat,
    /// The chat's next commands, though it read content from outside.
    AfterReading,
}

impl OnComputer {
    fn of(why: &Why) -> Option<Self> {
        let again = cortex_kernel::approval::decide::Reason::ReadOutside.why();
        match why.on_computer() {
            false => None,
            true if why.chat => Some(Self::Chat),
            // One that asks each time says nothing of the next ones.
            true if !why.once_only && again.is_some_and(|again| why.reasons.contains(&again)) => {
                Some(Self::AfterReading)
            }
            true => Some(Self::Command),
        }
    }
}

impl Card {
    /// The card for request `request_id`: the title and confidentiality of its chat or mini app
    /// read from `config_dir`, the agent from `why`.
    pub(crate) fn of(
        config_dir: Option<&Path>,
        request_id: &str,
        tool: &ChatTool,
        input: &Value,
        why: &Why,
        conversation: Option<&str>,
    ) -> Card {
        // A read in the current batch can precede the next save of the chat.
        let chat = conversation
            .filter(|_| !why.confidential)
            .zip(config_dir)
            .map(|(id, dir)| asker(dir, id))
            .transpose();
        // One that cannot be read counts as confidential.
        let unread = chat.is_err();
        let chat = chat.ok().flatten().flatten();
        let confidential =
            why.confidential || unread || chat.as_ref().is_some_and(|(_, stays)| *stays);
        let task = chat
            .filter(|(title, _)| !confidential && !title.trim().is_empty())
            // A first message (the title until one is made) may hold a pasted key.
            .map(|(title, _)| clip(&masked(title.trim())));
        let action = if confidential {
            String::new()
        } else {
            let connector = tool.connector_id.as_deref().unwrap_or("app");
            cortex_kernel::privacy::mask_secrets(&format!("{} ({connector})", tool.tool_name)).0
        };
        // The message has room for the ordinary ones.
        let long = why.pushes.as_ref().map(|to| to.concat().len()) > Some(1000);
        Card {
            request_id: request_id.to_string(),
            agent: why.agent.clone(),
            task,
            action,
            confidential,
            computer: OnComputer::of(why),
            irreversible: undone(tool, input, why),
            reasons: match confidential {
                true => Vec::new(),
                false => why.reasons.clone(),
            },
            isolated: why.task,
            // The app's card says what the machine may send to a site once it is allowed.
            more_in_app: long
                || tool.tool_name == "allow_domain"
                || (why.untrusted.as_ref()).is_some_and(|read| read.kind == "hidden_text"),
            notes: notes(why),
            pushes: why.pushes.clone().filter(|_| !confidential && !long),
            unsaid: unsaid(why),
            asked: None,
        }
    }

    /// Says what the call would do in full where `conversation` answers a message from a messenger
    /// and may ask there.
    pub(crate) fn asked_in(
        mut self,
        runs: &ScheduledRuns,
        conversation: Option<&str>,
        input: &Value,
        why: &Why,
    ) -> Card {
        let message = conversation.and_then(|id| runs.message(id));
        self.asked = message.and_then(|m| m.ask_in).map(|chat| Asked {
            chat,
            reasons: why.reasons.clone(),
            arguments: whole(input).filter(|_| !self.confidential),
        });
        self
    }
}

fn clip(text: &str) -> String {
    if text.chars().count() > TITLE {
        format!("{}…", crate::support::text::clip(text, TITLE))
    } else {
        text.to_string()
    }
}

/// Whether a call is approved on its own card in the app by default, where the person reads what
/// it does: what works on their computer without isolation, and what is irreversible or always asks.
pub(crate) fn irreversible(tool: &ChatTool, input: &Value, why: &Why) -> bool {
    why.on_computer() || undone(tool, input, why)
}

/// Whether a call is irreversible or always asks: risky by the kernel's rules (deletes, rewrites
/// history), decided as lasting ([`Why::lasting`]: the app's own data, sending or paying), sends or
/// pays by its name, is marked irreversible inside a machine (R6.4), or the Decisor rated it hard
/// to undo or worse.
fn undone(tool: &ChatTool, input: &Value, why: &Why) -> bool {
    use cortex_kernel::approval as rules;
    rules::risk(tool, input).is_some()
        || why.lasting
        || rules::sends_or_pays(&tool.tool_name).is_some()
        || rules::machine_outbound(input).is_some()
        || why
            .decisor
            .is_some_and(|level| level >= RiskLevel::HardToUndo)
}

/// Who answered from a messenger, for the activity log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Messenger {
    pub channel: crate::chat::audit::Channel,
    /// The chat that answered (Telegram's chat id).
    pub chat: String,
}

/// How a card was settled, for the messenger to show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Settled {
    ApprovedInApp,
    RefusedInApp,
    ApprovedThere,
    RefusedThere,
    Expired,
}

/// A messenger that can carry cards. Its methods return at once; sending is its own task.
pub(crate) trait Courier: Send + Sync {
    /// Tell the person about a waiting card; issue tokens with [`Remote::issue`] for buttons.
    fn offer(&self, card: Card);
    /// The card was settled: update what was sent.
    fn settle(&self, request_id: &str, settled: Settled);
}

/// What a press of a button came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Reply {
    /// The decision reached the waiting call.
    Decided { approve: bool },
    /// Unknown token: replayed, forged, or its card already settled.
    NotWaiting,
    /// The settings changed since the button was sent, so the card is answered in the app.
    InApp,
    /// A live token pressed in another chat than the one it was sent to.
    WrongChat,
    /// Nothing is decided from the messenger now, whatever still waits.
    Off,
}

struct Waiting {
    card: Card,
    terminal: bool,
    conversation: Option<String>,
    decided: Option<Messenger>,
}

struct Ticket {
    request_id: String,
    approve: bool,
    chat: String,
}

#[derive(Default)]
struct Inner {
    courier: Option<Arc<dyn Courier>>,
    waiting: HashMap<String, Waiting>,
    tickets: HashMap<String, Ticket>,
}

/// Cards offered to a messenger while they wait, their tokens, and who decided. Lives in
/// `ChatState` (`part::<Remote>()`); lock order is always this, then `PendingApprovals`.
#[derive(Default)]
pub(crate) struct Remote {
    inner: Mutex<Inner>,
}

impl Remote {
    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The messenger that carries cards, or none.
    pub(crate) fn set_courier(&self, courier: Option<Arc<dyn Courier>>) {
        self.lock().courier = courier;
    }

    /// Offers a waiting card to the messenger, if one is registered; `card` is built only then.
    pub(crate) fn offer(&self, conversation: Option<&str>, card: impl FnOnce() -> Card) {
        let (courier, card) = {
            let mut inner = self.lock();
            let Some(courier) = inner.courier.clone() else {
                return;
            };
            let card = card();
            inner.waiting.insert(
                card.request_id.clone(),
                Waiting {
                    card: card.clone(),
                    terminal: false,
                    conversation: conversation.map(str::to_string),
                    decided: None,
                },
            );
            (courier, card)
        };
        courier.offer(card);
    }

    /// Two fresh tokens (approve, refuse) for `request_id`'s buttons in `chat`; `None` once the
    /// card is no longer waiting.
    pub(crate) fn issue(&self, request_id: &str, chat: &str) -> Option<(String, String)> {
        let mut inner = self.lock();
        if !inner.waiting.contains_key(request_id) {
            return None;
        }
        let mut pair = Vec::with_capacity(2);
        for approve in [true, false] {
            let token = token();
            inner.tickets.insert(
                token.clone(),
                Ticket {
                    request_id: request_id.to_string(),
                    approve,
                    chat: chat.to_string(),
                },
            );
            pair.push(token);
        }
        let refuse = pair.pop()?;
        Some((pair.pop()?, refuse))
    }

    /// The waiting card that the button with `token` is of.
    pub(crate) fn card_of(&self, token: &str) -> Option<Card> {
        let inner = self.lock();
        let ticket = inner.tickets.get(token)?;
        inner
            .waiting
            .get(&ticket.request_id)
            .map(|w| w.card.clone())
    }

    /// A button pressed in `chat` with `token`. The first decision wins: the request's tokens
    /// are all spent, and the decision reaches the waiting call only if nothing answered first.
    pub(crate) fn answer(
        &self,
        approvals: &PendingApprovals,
        token: &str,
        chat: &str,
        channel: crate::chat::audit::Channel,
    ) -> Reply {
        let mut inner = self.lock();
        let Some(ticket) = inner.tickets.get(token) else {
            return Reply::NotWaiting;
        };
        if ticket.chat != chat {
            return Reply::WrongChat;
        }
        let (request_id, approve) = (ticket.request_id.clone(), ticket.approve);
        inner.tickets.retain(|_, t| t.request_id != request_id);
        let Some(waiting) = inner.waiting.get_mut(&request_id) else {
            return Reply::NotWaiting;
        };
        let decision = if approve {
            ApprovalDecision::Once
        } else {
            ApprovalDecision::Deny
        };
        match approvals.respond(&request_id, waiting.conversation.as_deref(), decision) {
            Answer::Delivered => {
                waiting.decided = Some(Messenger {
                    channel,
                    chat: chat.to_string(),
                });
                Reply::Decided { approve }
            }
            Answer::Unknown | Answer::WrongConversation => Reply::NotWaiting,
        }
    }

    pub(crate) fn answered_here(&self, id: &str) {
        if let Some(waiting) = self.lock().waiting.get_mut(id) {
            waiting.terminal = true;
        }
    }

    /// The card `request_id` was decided (`decision`, or nobody answered when `timed_out`):
    /// its tokens are spent, the messenger is told, and the answer's messenger is returned when
    /// it came from one.
    pub(crate) fn settle(
        &self,
        request_id: &str,
        decision: ApprovalDecision,
        timed_out: bool,
    ) -> Option<Messenger> {
        let (courier, decided, terminal) = {
            let mut inner = self.lock();
            inner.tickets.retain(|_, t| t.request_id != request_id);
            let waiting = inner.waiting.remove(request_id)?;
            (inner.courier.clone(), waiting.decided, waiting.terminal)
        };
        let approved = decision != ApprovalDecision::Deny;
        let settled = match (&decided, approved) {
            _ if timed_out => Settled::Expired,
            _ if terminal && approved => Settled::ApprovedThere,
            _ if terminal => Settled::RefusedThere,
            (Some(_), true) => Settled::ApprovedThere,
            (Some(_), false) => Settled::RefusedThere,
            (None, true) => Settled::ApprovedInApp,
            (None, false) => Settled::RefusedInApp,
        };
        if let Some(courier) = courier {
            courier.settle(request_id, settled);
        }
        decided
    }
}

/// 128 random bits as 32 hex characters: unguessable, and within Telegram's 64-byte limit for
/// a button's data.
pub(crate) fn token() -> String {
    let mut bytes = [0u8; 16];
    rand::fill(&mut bytes);
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests;
