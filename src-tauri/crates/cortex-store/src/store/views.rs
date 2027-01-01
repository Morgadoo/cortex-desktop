//! What the window is shown of a conversation: its parts, turns and versions.

use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum TurnLimit {
    Steps,
    Cost,
    Time,
    Monthly,
    /// The model repeated itself without progress.
    Loop,
    /// An artifact could not be saved because the keychain did not give the key.
    Storage,
}

/// How a turn ended without an answer, for the card that offers to go on once the chat is opened
/// again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "how", rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum Unanswered {
    /// It never said: Cortex closed in the middle of it.
    Closed,
    /// The person stopped it.
    Stopped,
    /// It failed, with the message the window showed and the models the turn gave up on.
    Failed {
        message: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        models: Vec<String>,
    },
}

impl Unanswered {
    /// Whether a turn that ended so gave no answer, with `last` the chat's last message: a reply
    /// that failed did not, whatever it had said by then.
    pub(super) fn leaves_unanswered(&self, last: Option<&Message>) -> bool {
        matches!(self, Self::Failed { .. }) || matches!(last, Some(Message::User { .. }))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct LimitStop {
    pub limit: TurnLimit,
    pub at: usize,
}

/// The thinking of a reply that did not reach its end.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CutThought {
    pub text: String,
    /// How long the model thought, in milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ms: Option<u32>,
}

/// One step of an assistant turn, as the page draws it.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub enum Part {
    Text {
        text: String,
    },
    /// Something the user should know about the reply, shown inline (Vibe 3.1.0): a backup
    /// model taking over, for example.
    Notice {
        text: String,
    },
    /// What a reply said before the engine had the turn go on, once an answer followed it. The
    /// answer is the whole of it, so this is folded with the steps, and is no part of the text.
    Draft {
        text: String,
    },
    Reasoning {
        text: String,
        /// How long the model thought, in milliseconds, when measured.
        #[serde(skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "typescript", ts(optional))]
        ms: Option<u32>,
    },
    #[serde(rename_all = "camelCase")]
    Image {
        media_type: String,
        data: String,
    },
    #[serde(rename_all = "camelCase")]
    Tool {
        call_id: String,
        name: String,
        #[cfg_attr(feature = "typescript", ts(type = "Record<string, unknown>"))]
        arguments: Value,
        output: Option<String>,
        is_error: bool,
        /// An answer widget's record, for a `show` call that drew one.
        #[serde(skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "typescript", ts(optional))]
        widget: Option<WidgetRecord>,
    },
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub struct Turn {
    /// `user` or `assistant`.
    #[cfg_attr(feature = "typescript", ts(type = "'user' | 'assistant'"))]
    pub role: &'static str,
    pub parts: Vec<Part>,
    /// Index of the turn's last message, which ratings and timestamps key on.
    pub index: usize,
    pub time: Option<DateTime<Utc>>,
    pub rating: i8,
    /// How Automático chose this reply's model.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub route: Option<RouteNote>,
    /// The model that wrote the reply, as its request named it; the chat's may have changed since.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub model: Option<String>,
    // The message each part is from: a reply that went on after a failure is one turn, and the
    // window tells what was there before from what is new.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "typescript", ts(optional, as = "Option<Vec<usize>>"))]
    pub at: Vec<usize>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub struct ConversationView {
    pub id: String,
    pub usage: cortex_kernel::context::UsageTotals,
    /// Index of the first turn requests still carry verbatim, when earlier ones were compacted.
    pub compacted_before: Option<usize>,
    pub title: String,
    pub project_id: Option<String>,
    pub workdir: Option<String>,
    /// Folders added to this chat from the composer.
    pub folders: Vec<String>,
    pub agent_id: Option<String>,
    pub model: Option<String>,
    pub pinned: bool,
    pub archived: bool,
    pub params: ChatParams,
    /// Turn indexes the user bookmarked.
    pub bookmarks: Vec<usize>,
    pub turns: Vec<Turn>,
    /// The branch points along the showing path, each with its switcher position.
    pub versions: Vec<VersionsView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub limit_stop: Option<LimitStop>,
    // How the last turn ended, when it left its message without an answer.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub unanswered: Option<Unanswered>,
    // Kept out of the history and deleted on the next start.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "typescript", ts(optional, as = "Option<bool>"))]
    pub temporary: bool,
}

/// One point where a conversation branched: every continuation it had from there, the one
/// showing and the others in order around it. Regenerating an answer branches after its prompt;
/// editing a sent message branches at that message.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Versions {
    /// Message index where the branches start.
    #[serde(alias = "prompt")]
    pub from: usize,
    /// `answer` (a regenerated reply) or `prompt` (an edited message). Empty for data saved before
    /// branching, whose branches start one message later.
    #[serde(default)]
    pub kind: String,
    /// The continuations not showing, in order, with the showing one at `current` between them.
    pub others: Vec<Vec<Message>>,
    /// Branch points inside each stored continuation, aligned with `others`.
    #[serde(default)]
    pub nested: Vec<Vec<Versions>>,
    pub current: usize,
}

impl Versions {
    /// Index of the first message the branches replace.
    pub(super) fn start(&self) -> usize {
        if self.kind.is_empty() {
            self.from + 1
        } else {
            self.from
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub struct VersionsView {
    /// Message index of the prompt the branches start at.
    pub from: usize,
    /// `answer` or `prompt`: which turn shows the switcher.
    #[cfg_attr(feature = "typescript", ts(type = "'answer' | 'prompt'"))]
    pub kind: String,
    /// 0-based position of the showing branch.
    pub current: usize,
    pub total: usize,
}

/// A sidebar row.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct ConversationSummary {
    pub archived: bool,
    pub tags: Vec<String>,
    pub id: String,
    pub title: String,
    pub project_id: Option<String>,
    pub workdir: Option<String>,
    pub agent_id: Option<String>,
    pub task_id: Option<String>,
    /// The code task the conversation belongs to, for grouping Code chats by repository.
    #[serde(default)]
    pub code_task_id: Option<String>,
    pub unread: bool,
    pub pinned: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    /// Tokens used (in and out) and their cost, for budgets and the agent pages.
    #[serde(default)]
    #[cfg_attr(feature = "typescript", ts(type = "number"))]
    pub tokens: u64,
    #[serde(default)]
    pub cost: f64,
    /// The conservative estimate for calls to a model nobody prices (`UsageTotals`).
    #[serde(default)]
    pub estimated_cost: f64,
    /// The model the conversation last used, for usage by model.
    #[serde(default)]
    pub model: Option<String>,
    /// The start of the latest reply (or message), for the sidebar's hover preview.
    #[serde(default)]
    pub preview: String,
    /// Bookmarked messages: turn index and snippet.
    #[serde(default)]
    pub bookmarks: Vec<(usize, String)>,
    /// Whether the project's other chats may see this one.
    #[serde(default = "yes")]
    pub share_with_project: bool,
    /// Whether it read confidential content (R5.10): only models on this computer may read it.
    #[serde(default)]
    pub confidential: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub run_start: Option<RunStart>,
    // The profile or model the person chose, when another model answered for it: what the
    // composer shows when the chat opens.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub chosen_model: Option<String>,
}
