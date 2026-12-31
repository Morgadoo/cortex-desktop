//! Conversations, projects and instructions on disk, under `<config>/chat/`.
//!
//! A conversation stores rig's [`Message`] history verbatim, so the next turn sends exactly what
//! the model saw. The page never reads that format: [`ConversationView`] flattens it into turns of
//! text, reasoning and tool steps.

pub mod assignment;
pub mod chat_groups;
pub mod seen;
use crate::error::StoreError;
use crate::references::References;
use crate::settings_file::{self, Storage};
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use rig_core::completion::message::{AssistantContent, Message, ToolResultContent, UserContent};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The conversation file format. Raise it when a change needs [`migrate`] to convert older files;
/// files record the format they were written in, so a migration knows what it is reading.
pub const SCHEMA: u32 = 2;

pub fn chat_dir(config_dir: &Path) -> PathBuf {
    config_dir.join("chat")
}

fn conversations_dir(config_dir: &Path) -> PathBuf {
    chat_dir(config_dir).join("conversations")
}

/// Ids name files, so only a uuid-like alphabet is accepted.
pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn conversation_path(config_dir: &Path, id: &str) -> Result<PathBuf, StoreError> {
    if !valid_id(id) {
        return Err(StoreError::InvalidId {
            kind: "conversation",
            id: id.to_string(),
        });
    }
    Ok(conversations_dir(config_dir).join(format!("{id}.json")))
}

/// Writes through a temporary file, so a crash never leaves half a conversation. Sealed when
/// encryption at rest is on.
pub fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<(), StoreError> {
    settings_file::write_json(path, Storage::Sealed, value)
}

/// Reads a sealed-or-plain JSON file; `None` when it is absent or (logged) unreadable.
pub fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Option<T> {
    settings_file::read_json(path, Storage::Sealed).unwrap_or_else(|e| {
        log::warn!("ignoring {e}");
        None
    })
}

/// The files of `dir` that each hold one record, in no particular order; none when it cannot be
/// read. While a record is saved, a copy of it stands beside it under another ending, and stays
/// after a crash: a list that read it would show the record twice.
pub fn record_files(dir: &Path) -> impl Iterator<Item = PathBuf> {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
}

// Chats and durable run results must use the same execution vocabulary.
pub use cortex_artifacts::{RunPlace, Speed};

/// Immutable origin, even after moving a chat or deleting its project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct ProjectRun {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub revision: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub project_task_id: Option<String>,
    pub project_id: String,
    pub agent_id: String,
    pub repo_id: Option<String>,
    pub task_id: Option<String>,
    pub harness: String,
}

/// The first turn of an agent chat, independent of later replies and settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct RunStart {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub attribution: Option<ProjectRun>,
    pub model: String,
    pub effort: Speed,
    pub place: RunPlace,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Conversation {
    /// The format this file was written in; see [`SCHEMA`].
    #[serde(default)]
    pub schema: u32,
    pub id: String,
    pub title: String,
    /// Only automatic titles based on small talk can be replaced on a later turn.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub greeting_title: bool,
    /// The title is the first message standing in, until an answer finishes and gets a name.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stand_in_title: bool,
    #[serde(default)]
    pub project_id: Option<String>,
    /// The model that answered last.
    #[serde(default)]
    pub model: Option<String>,
    /// What the person chose for that message, when the engine turned it into another model: a
    /// profile, Automático, or a model that may not read what the message needs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chosen_model: Option<String>,
    #[serde(default)]
    pub pinned: bool,
    /// Code sessions: the folder the assistant works in.
    #[serde(default)]
    pub workdir: Option<String>,
    /// Folders the user added to this chat from the composer, readable in this chat only.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub folders: Vec<String>,
    /// The code task (Código pillar) the conversation belongs to: its repository, branch and
    /// worktree. Named apart from `task_id`, which is the scheduled task that started a chat.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code_task_id: Option<String>,
    /// The agent the conversation runs as.
    #[serde(default)]
    pub agent_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run_start: Option<RunStart>,
    /// The scheduled task that started it.
    #[serde(default)]
    pub task_id: Option<String>,
    /// Finished while the user was elsewhere and not opened since.
    #[serde(default)]
    pub unread: bool,
    /// Kept out of the history and deleted on the next start.
    #[serde(default)]
    pub temporary: bool,
    /// The parts of the system prompt the latest turn sent and their sizes, for the context view.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub prompt_parts: Vec<cortex_kernel::prompt::Part>,
    /// Hidden from the main list; still searchable and openable.
    #[serde(default)]
    pub archived: bool,
    /// Free-form labels, lowercase, for finding conversations again.
    #[serde(default)]
    pub tags: Vec<String>,
    /// Branch point saved before branching became a tree; moved into `branches` on first use.
    #[serde(default, skip_serializing)]
    pub versions: Option<Versions>,
    /// Every point where the conversation branched, ordered by position. Branch points inside a
    /// stored branch travel with it and come back when it is shown again.
    #[serde(default)]
    pub branches: Vec<Versions>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    #[serde(default)]
    pub messages: Vec<Message>,
    /// When each user turn was sent and each reply finished, by message index, for the page's
    /// timestamps. Missing entries are fine.
    #[serde(default)]
    pub times: Vec<(usize, DateTime<Utc>)>,
    /// The user's rating of each reply, by the index of its last message.
    #[serde(default)]
    pub ratings: Vec<(usize, i8)>,
    /// What the user said was wrong with a reply they rated down, by the same index.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rating_reasons: Vec<(usize, String)>,
    /// Messages the user bookmarked, by the index of the turn's last message, with a snippet for
    /// the bookmarks list.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bookmarks: Vec<(usize, String)>,
    /// How long the model thought before each reply message, in milliseconds, by message index.
    #[serde(default)]
    pub thought: Vec<(usize, u32)>,
    /// What the model had thought when its reply was stopped or broke off, by the index the reply
    /// has or would have had. Kept to be read again: no request carries it, since a service may
    /// refuse a thought it did not finish.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cut_thoughts: Vec<(usize, CutThought)>,
    /// Replies the engine went on after, by message index: once an answer follows in the same turn,
    /// what they said is an earlier version of it ([`Part::Draft`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub drafts: Vec<(usize, ())>,
    /// Notices shown inline before the message at that index.
    #[serde(default)]
    pub notices: Vec<(usize, String)>,
    #[serde(default)]
    pub limit_stop: Option<LimitStop>,
    /// How the last turn ended without an answer, with the number of messages it left.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unanswered: Option<(usize, Unanswered)>,
    /// How Automático chose the model of the reply starting at that index (R5.8).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub routes: Vec<(usize, RouteNote)>,
    /// Tools loaded on demand with `find_tools`, kept for the rest of the conversation.
    #[serde(default)]
    pub loaded_tools: Vec<String>,
    /// The answer widgets shown in this chat (`show` calls), by call id: when each was shown and
    /// what the person did to it since. The widget's parameters stay in the tool call itself.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub widgets: Vec<WidgetRecord>,
    /// Model settings for this conversation only (temperature, reply length, instructions).
    #[serde(default, skip_serializing_if = "ChatParams::is_empty")]
    pub params: ChatParams,
    /// The note standing in for compacted turns.
    #[serde(default)]
    pub summary: Option<cortex_kernel::context::Summary>,
    /// Tool results in the messages before this index are sent cut to a short head
    /// ([`cortex_kernel::clearing`]); 0 while everything still goes in full.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub cleared_upto: usize,
    #[serde(default)]
    pub usage: cortex_kernel::context::UsageTotals,
    /// What the chat is about, for the project's other chats (see [`ChatCard`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card: Option<ChatCard>,
    /// Whether the project's other chats may see this one. Says nothing about what this chat
    /// receives from them.
    #[serde(default = "yes")]
    pub share_with_project: bool,
    /// Whether the chat let confidential artifact content through to a model on this computer
    /// (R5.10): its history may quote it, so it stays on this computer from then on.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub confidential: bool,
    /// What the tools gave the text of, which its history holds.
    #[serde(default, skip_serializing_if = "References::is_empty")]
    pub tools_read: References,
    /// What was last read or saved of what a person can change ([`seen`]).
    #[serde(skip)]
    pub seen: seen::Seen,
}

/// Why Automático chose a reply's profile, as the window names it: a signal in the message, or
/// what the chosen profile is for when a decision model chose it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum RouteReason {
    /// A short or simple question.
    Simple,
    /// Everyday writing, summing up, explaining.
    Everyday,
    /// A hard question.
    Hard,
    Code,
    Attachment,
    Image,
    Long,
    /// Several questions at once.
    Questions,
    /// It asks for analysis or design.
    Analysis,
    /// The model on this computer might not answer it well.
    Escalated,
    /// It has personal data, which stays on this computer.
    Sensitive,
    /// Privado keeps it on this computer.
    Private,
    /// It reads a confidential artifact, which stays on this computer (R5.10).
    Confidential,
}

/// How Automático chose the model of one reply (R5.8), and the person's correction.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct RouteNote {
    /// The profile that answered: `fast`, `balanced` or `smart`.
    pub profile: String,
    /// The concrete model, `vendor/model`.
    pub model: String,
    pub reason: RouteReason,
    /// The mode decision's id in the Decisor log; none in a temporary chat.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub decision: Option<String>,
    /// The profile the person said should have answered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub corrected: Option<String>,
}

fn is_zero(n: &usize) -> bool {
    *n == 0
}

fn yes() -> bool {
    true
}

/// One answer widget's own record (change `answer-widgets-core`). The model's parameters are in
/// the `show` call, which the conversation keeps as it was; this holds what the model never
/// reads. Unknown fields are ignored, so an older build reads a newer record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct WidgetRecord {
    /// The `show` call this widget came from; each branch has its own calls, so its own widgets.
    pub call_id: String,
    /// The version of the widget kind's parameters when it was shown.
    pub v: u16,
    /// When it was shown: a timer counts from here.
    pub at: DateTime<Utc>,
    /// What the person changed since, checked by the widget's kind before it is written (a
    /// paused timer, for one).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional, type = "Record<string, unknown>"))]
    pub state: Option<Value>,
}

impl Conversation {
    /// Notes that the turn starting now has not answered yet; until it says otherwise, Cortex
    /// closed before it could.
    pub fn turn_starts(&mut self) {
        self.unanswered = Some((self.messages.len(), Unanswered::Closed));
    }

    /// Notes how the turn that started last ended. False when there is nothing to note: it
    /// answered, or it was refused before it started.
    pub fn turn_ended(&mut self, how: Unanswered) -> bool {
        let started = matches!(self.unanswered, Some((_, Unanswered::Closed)));
        if !started || !how.leaves_unanswered(self.messages.last()) {
            return false;
        }
        self.unanswered = Some((self.messages.len(), how));
        true
    }

    /// How the last turn ended, while the chat still ends in what it left without an answer.
    pub fn unanswered(&self) -> Option<&Unanswered> {
        let (at, how) = self.unanswered.as_ref()?;
        (*at == self.messages.len()).then_some(how)
    }

    pub fn new(id: String, project_id: Option<String>, model: Option<String>) -> Self {
        let now = Utc::now();
        Self {
            schema: SCHEMA,
            id,
            title: String::new(),
            greeting_title: false,
            stand_in_title: false,
            project_id,
            model,
            chosen_model: None,
            pinned: false,
            workdir: None,
            folders: Vec::new(),
            code_task_id: None,
            agent_id: None,
            run_start: None,
            task_id: None,
            unread: false,
            temporary: false,
            prompt_parts: Vec::new(),
            archived: false,
            tags: Vec::new(),
            versions: None,
            branches: Vec::new(),
            created_at: now,
            updated_at: now,
            messages: Vec::new(),
            times: Vec::new(),
            thought: Vec::new(),
            cut_thoughts: Vec::new(),
            drafts: Vec::new(),
            notices: Vec::new(),
            limit_stop: None,
            unanswered: None,
            routes: Vec::new(),
            loaded_tools: Vec::new(),
            widgets: Vec::new(),
            params: ChatParams::default(),
            ratings: Vec::new(),
            rating_reasons: Vec::new(),
            bookmarks: Vec::new(),
            summary: None,
            cleared_upto: 0,
            usage: Default::default(),
            card: None,
            share_with_project: true,
            confidential: false,
            tools_read: References::default(),
            seen: Default::default(),
        }
    }
}

/// Model settings for one conversation; unset ones follow the model's defaults.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct ChatParams {
    /// 0 (focused) to 2 (inventive).
    #[serde(default)]
    pub temperature: Option<f64>,
    /// The longest reply, in tokens.
    #[serde(default)]
    #[cfg_attr(feature = "typescript", ts(type = "number | null"))]
    pub max_tokens: Option<u64>,
    /// Nucleus sampling: only the likeliest words adding up to this share are considered (0–1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top_p: Option<f64>,
    /// Instructions for this conversation, added to the standing ones.
    #[serde(default)]
    pub instructions: String,
}

impl ChatParams {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Settings within what providers accept.
    pub fn clamped(self) -> Self {
        Self {
            temperature: self
                .temperature
                .filter(|t| t.is_finite())
                .map(|t| t.clamp(0.0, 2.0)),
            max_tokens: self
                .max_tokens
                .filter(|&n| n > 0)
                .map(|n| n.clamp(16, 128_000)),
            top_p: self
                .top_p
                .filter(|p| p.is_finite() && *p > 0.0)
                .map(|p| p.min(1.0)),
            instructions: crate::text::clip(self.instructions.trim(), 8_000),
        }
    }

    /// This chat's settings, with the app-wide defaults filling what it leaves unset.
    pub fn or_defaults(&self, defaults: &ChatParams) -> ChatParams {
        ChatParams {
            temperature: self.temperature.or(defaults.temperature),
            max_tokens: self.max_tokens.or(defaults.max_tokens),
            top_p: self.top_p.or(defaults.top_p),
            instructions: self.instructions.clone(),
        }
    }
}

fn defaults_path(config_dir: &Path) -> PathBuf {
    chat_dir(config_dir).join("chat-defaults.json")
}

/// Model settings every chat starts from (Open WebUI's global model defaults).
pub fn chat_defaults(config_dir: &Path) -> ChatParams {
    read_json(&defaults_path(config_dir)).unwrap_or_default()
}

pub fn save_chat_defaults(config_dir: &Path, params: ChatParams) -> Result<ChatParams, StoreError> {
    let params = ChatParams {
        instructions: String::new(),
        ..params.clamped()
    };
    write_json(&defaults_path(config_dir), &params)?;
    Ok(params)
}

pub fn load_conversation(config_dir: &Path, id: &str) -> Result<Conversation, StoreError> {
    find_conversation(config_dir, id)?.ok_or_else(|| StoreError::NotFound {
        kind: "conversation",
        id: id.to_string(),
    })
}

/// The conversation `id`; `None` only when there is none. One that cannot be read is an error: it
/// may be confidential.
pub fn find_conversation(config_dir: &Path, id: &str) -> Result<Option<Conversation>, StoreError> {
    let path = conversation_path(config_dir, id)?;
    let chat: Option<Conversation> = settings_file::read_json(&path, Storage::Sealed)?;
    if let Some(chat) = &chat {
        seen::saw(chat);
    }
    Ok(chat)
}

/// Whether results made in chat `id` may be named outside it: `None` when the chat is gone or
/// unreadable. Checks the current file, not a cached sidebar row, and skips its messages.
pub fn may_summarize_results(config_dir: &Path, id: &str) -> Option<bool> {
    #[derive(Deserialize)]
    struct Header {
        id: String,
        #[serde(default)]
        confidential: bool,
        #[serde(default)]
        temporary: bool,
    }
    conversation_path(config_dir, id)
        .ok()
        .and_then(|path| read_json::<Header>(&path))
        .filter(|chat| chat.id == id)
        .map(|chat| !chat.confidential && !chat.temporary)
}

pub fn save_conversation(config_dir: &Path, conversation: &Conversation) -> Result<(), StoreError> {
    let path = conversation_path(config_dir, &conversation.id)?;
    let _writer = crate::file_lock::hold(&path);
    // Turns keep a snapshot across model calls. Only a widget's own state edits existing
    // records; carry those edits forward without restoring deleted or replaced calls.
    let mut current = std::borrow::Cow::Borrowed(conversation);
    if !conversation.widgets.is_empty() {
        #[derive(Deserialize)]
        struct Saved {
            #[serde(default)]
            widgets: Vec<WidgetRecord>,
        }
        if let Some(saved) = read_json::<Saved>(&path) {
            let states: std::collections::HashMap<_, _> = saved
                .widgets
                .into_iter()
                .filter_map(|w| Some(((w.call_id, w.at), w.state?)))
                .collect();
            for (i, w) in conversation.widgets.iter().enumerate() {
                if let Some(state) = states
                    .get(&(w.call_id.clone(), w.at))
                    .filter(|s| w.state.as_ref() != Some(*s))
                {
                    current.to_mut().widgets[i].state = Some(state.clone());
                }
            }
        }
    }
    seen::keep_newer(&path, &mut current);
    write_conversation(config_dir, &path, &current)?;
    seen::saw(conversation);
    if current.confidential || current.temporary {
        crate::activity_days::forget_chat(config_dir, &current.id);
    }
    Ok(())
}

/// Changes the chat as it is on disk, with no other save between the read and the write: for work
/// that ends after a reply, when the next one may already be saving. `edit` says whether it changed
/// anything; the answer is the chat as saved, or `None` when nothing was.
pub fn update_conversation(
    config_dir: &Path,
    id: &str,
    edit: impl FnOnce(&mut Conversation) -> bool,
) -> Result<Option<Conversation>, StoreError> {
    let path = conversation_path(config_dir, id)?;
    let _writer = crate::file_lock::hold(&path);
    let mut conversation = load_conversation(config_dir, id)?;
    if !edit(&mut conversation) {
        return Ok(None);
    }
    write_conversation(config_dir, &path, &conversation)?;
    seen::saw(&conversation);
    Ok(Some(conversation))
}

/// As [`update_conversation`], for a change a person asks for, which can be refused: then nothing
/// is written. A reply may be saving the same chat. `edit` must not save a chat itself.
pub fn edit_conversation<T, E: From<StoreError>>(
    config_dir: &Path,
    id: &str,
    edit: impl FnOnce(&mut Conversation) -> Result<T, E>,
) -> Result<T, E> {
    let path = conversation_path(config_dir, id)?;
    let _writer = crate::file_lock::hold(&path);
    let mut conversation = load_conversation(config_dir, id)?;
    let done = edit(&mut conversation)?;
    write_conversation(config_dir, &path, &conversation)?;
    Ok(done)
}

fn write_conversation(
    config_dir: &Path,
    path: &Path,
    conversation: &Conversation,
) -> Result<(), StoreError> {
    if !conversation.temporary {
        crate::backup::before_overwrite(config_dir, path);
    }
    if conversation.schema < SCHEMA {
        let mut current = conversation.clone();
        current.schema = SCHEMA;
        write_json(path, &current)?;
    } else {
        write_json(path, conversation)?;
    }
    crate::index::saved(config_dir, path, conversation);
    Ok(())
}

/// The sidebar rows, from the index (see [`super::index`]), so a long history stays fast.
pub fn list_conversations(config_dir: &Path) -> Vec<ConversationSummary> {
    crate::index::list(config_dir)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct Project {
    pub id: String,
    pub name: String,
    /// Instructions added to every conversation in the project.
    #[serde(default)]
    pub instructions: String,
    /// A tone preset for the project's conversations; the user's own when empty.
    #[serde(default)]
    pub tone: String,
    /// An emoji shown beside the name.
    #[serde(default)]
    pub icon: String,
    /// The library holding the project's files.
    #[serde(default)]
    pub library_id: Option<String>,
    /// Whether the project's chats see the cards of its other chats.
    #[serde(default)]
    pub share_mode: ShareMode,
    /// The folders, libraries and links the project draws on (report 10 §6.2: the project's
    /// `fontes`), which R9 turns into the Hub's source records. A list for people: no chat
    /// reads them.
    #[serde(default)]
    pub sources: Vec<ProjectSource>,
    // Ownership is metadata only. A repository never becomes a project source.
    #[serde(default, alias = "repoId", deserialize_with = "repository_ids")]
    pub repo_ids: Vec<String>,
    #[serde(default)]
    pub agent_ids: Vec<String>,
}

// R4.10 stored a single nullable shortcut. Never write both representations.
fn repository_ids<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Links {
        Many(Vec<String>),
        Legacy(Option<String>),
    }
    Ok(match Links::deserialize(d)? {
        Links::Many(ids) => ids,
        Links::Legacy(id) => id.into_iter().collect(),
    })
}

/// One of a project's sources.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct ProjectSource {
    pub kind: ProjectSourceKind,
    /// An absolute folder path, a library id or an `http`/`https` address, by `kind`.
    pub target: String,
    /// What the person calls it; empty shows the target.
    #[serde(default)]
    pub name: String,
    #[cfg_attr(feature = "typescript", ts(type = "string"))]
    pub added: DateTime<Utc>,
}

/// What a project's source is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum ProjectSourceKind {
    Folder,
    Library,
    Link,
}

/// What a project's chats share with each other.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum ShareMode {
    /// Nothing: each chat stands alone.
    Off,
    /// Each chat's card reaches the others' prompts. On by default (decision C2).
    #[default]
    Cards,
}

/// A chat's summary for the project's other chats (report 08 §4.2): what it is about, what was
/// decided or found, and what is still open. Written after each turn from the messages it does
/// not cover yet, so it never rereads the whole chat.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ChatCard {
    pub topic: String,
    /// What was decided or found.
    pub found: Vec<CardItem>,
    /// Questions still open.
    pub open: Vec<CardItem>,
    /// `messages[..covers_upto]` are summarised here.
    pub covers_upto: usize,
    pub by: CardSource,
    pub updated_at: Option<DateTime<Utc>>,
}

/// One line of a card, with the messages it came from.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CardItem {
    pub text: String,
    /// Indexes in the conversation's messages, the ones the transcript's turns carry, so a
    /// citation can open the message.
    pub messages: Vec<usize>,
    /// What those messages cite (`chat:<id>`, `decision:<id>`, from their cite tags): where the
    /// line came from when another chat or a decision gave it, so it can be retracted (R4.4).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub from: Vec<String>,
}

/// What wrote a card.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CardSource {
    /// A model the user set up.
    #[default]
    Model,
    /// The extract made without a model.
    Extract,
}

fn projects_path(config_dir: &Path) -> PathBuf {
    chat_dir(config_dir).join("projects.json")
}

pub fn load_projects(config_dir: &Path) -> Vec<Project> {
    let mut projects: Vec<Project> = read_json(&projects_path(config_dir)).unwrap_or_default();
    // Older versions allowed two shortcuts to the same board. Keep the first.
    let mut repos = std::collections::HashSet::new();
    let mut agents = std::collections::HashSet::new();
    for p in &mut projects {
        p.repo_ids.retain(|id| repos.insert(id.clone()));
        p.agent_ids.retain(|id| agents.insert(id.clone()));
    }
    projects
}

pub fn save_projects(config_dir: &Path, projects: &[Project]) -> Result<(), StoreError> {
    write_json(&projects_path(config_dir), &projects)
}

/// The user's standing instructions: a tone preset and free text.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct Instructions {
    pub tone: String,
    pub custom: String,
    /// How the assistant should call the user.
    pub name: String,
}

fn instructions_path(config_dir: &Path) -> PathBuf {
    chat_dir(config_dir).join("instructions.json")
}

pub fn load_instructions(config_dir: &Path) -> Instructions {
    read_json(&instructions_path(config_dir)).unwrap_or_default()
}

pub fn save_instructions(config_dir: &Path, instructions: &Instructions) -> Result<(), StoreError> {
    crate::versions::keep(
        config_dir,
        "instructions",
        "user",
        &load_instructions(config_dir),
        instructions,
    )?;
    write_json(&instructions_path(config_dir), instructions)
}

mod deletion;
mod editing;
mod rendering;
mod views;
mod workplace;
pub use deletion::*;
pub use editing::*;
pub use rendering::*;
pub use views::*;
pub use workplace::*;

#[cfg(test)]
mod cut_thought_tests;
#[cfg(test)]
mod draft_tests;
#[cfg(test)]
mod tests;
