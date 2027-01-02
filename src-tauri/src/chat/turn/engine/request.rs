//! What a turn is asked to do: the message, its images, speed and mode, and where it runs.

use super::*;
use crate::chat::error::ChatError;
use base64::{engine::general_purpose::STANDARD, Engine as _};
use rig_core::completion::message::{ImageMediaType, MimeType, UserContent};

/// An image the user attached, as the page read it.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageInput {
    /// `image/png`, `image/jpeg`, `image/webp` or `image/gif`.
    pub media_type: String,
    /// Base64, without a `data:` prefix.
    pub data: String,
}

/// Images per message, and the size of each once decoded.
pub(super) const MAX_IMAGES: usize = 6;
pub(super) const MAX_IMAGE_BYTES: usize = 8 * 1024 * 1024;

/// Only the last quartet can contain padding or unused bits. Let STANDARD check
/// both and count its bytes; the rest needs only an alphabet check, even at 8 MiB.
fn validate_image_data(data: &str) -> Result<(), ChatError> {
    let invalid = || ChatError::Invalid("That picture could not be read.".into());
    let (body, tail) = data
        .as_bytes()
        .split_last_chunk::<4>()
        .ok_or_else(invalid)?;
    if !body.len().is_multiple_of(4) {
        return Err(invalid());
    }
    let last = STANDARD
        .decode_slice(tail, &mut [0; 3])
        .map_err(|_| invalid())?;
    if body.len() / 4 * 3 + last > MAX_IMAGE_BYTES {
        return Err(ChatError::Invalid("Each image can be at most 8 MB.".into()));
    }
    if !body
        .iter()
        .all(|&b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/'))
    {
        return Err(invalid());
    }
    Ok(())
}

/// Check the whole batch before copying any image into a model message.
pub(super) fn validate_images(images: &[ImageInput]) -> Result<Vec<ImageMediaType>, ChatError> {
    if images.len() > MAX_IMAGES {
        return Err(ChatError::Invalid(format!(
            "Attach at most {MAX_IMAGES} images."
        )));
    }
    images
        .iter()
        .map(|image| {
            let media = ImageMediaType::from_mime_type(&image.media_type).ok_or_else(|| {
                ChatError::Invalid(format!("{} images are not supported.", image.media_type))
            })?;
            validate_image_data(&image.data)?;
            Ok(media)
        })
        .collect()
}

/// The user's message with its images, checked even for callers outside Chat send.
pub(in crate::chat) fn user_message(
    text: &str,
    images: &[ImageInput],
) -> Result<Message, ChatError> {
    if images.is_empty() {
        return Ok(Message::user(text));
    }
    let media_types = validate_images(images)?;
    let mut content = vec![UserContent::text(if text.is_empty() {
        "What is in this image?"
    } else {
        text
    })];
    for (image, media) in images.iter().zip(media_types) {
        content.push(UserContent::image_base64(
            image.data.clone(),
            Some(media),
            None,
        ));
    }
    Ok(Message::User { content })
}

pub use store::Speed;

pub(super) fn effort(speed: Speed) -> Option<Effort> {
    match speed {
        Speed::Fast => None,
        Speed::Low => Some(Effort::Low),
        Speed::Think => Some(Effort::High),
        Speed::Deep => Some(Effort::XHigh),
    }
}

/// A run nobody watches until it ends (`cortex-desktop -p --code`, change `harness-uplift-1`):
/// no one answers a question or reads a message, so the turn checks its own work before it
/// ends ([`super::finish`]). Never set from the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unwatched {
    /// In a worktree on this computer, in the code task's sandbox.
    Worktree,
    /// Inside a disposable container, where every card is answered yes
    /// (`--unattended-container`) and what the run starts may outlive it.
    Container,
}

/// A text that one of the app's own buttons put in a message: the chats it was taken from, and
/// whether others wrote some of it, as on a web page.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Carried {
    pub text: String,
    pub chats: Vec<String>,
    pub outside: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TurnRequest {
    #[serde(default)]
    pub project_task_id: Option<String>,
    #[serde(default)]
    pub project_review: Option<(String, String)>,
    /// Validated before entering the task queue. Later role edits cannot retarget it.
    #[serde(skip)]
    pub project_agent: Option<(store::ProjectRun, crate::chat::agents::Agent)>,
    pub conversation_id: String,
    /// The user's message; empty with no images to regenerate the last reply.
    #[serde(default)]
    pub text: String,
    pub model: String,
    #[serde(default)]
    pub speed: Speed,
    #[serde(default)]
    pub approval: ApprovalMode,
    #[serde(default)]
    pub project_id: Option<String>,
    /// Images sent with the message, for models that can see.
    #[serde(default)]
    pub images: Vec<ImageInput>,
    /// Answer again from the prompt at this index, with `text` in its place. `chat_send` sets it.
    #[serde(skip)]
    pub edit_index: Option<usize>,
    /// Keep the conversation out of the history; it is deleted on the next start.
    #[serde(default)]
    pub temporary: bool,
    /// The agent to run as; only read when the conversation is created.
    #[serde(default)]
    pub agent_id: Option<String>,
    /// Pick up where a failed or stopped turn left off, with nothing added or removed.
    #[serde(default)]
    pub resume: bool,
    /// Identifies the saved limit stop the person saw, even across windows.
    pub stop_key: Option<String>,
    /// Code sessions: the folder to work in. Only read when the conversation is created, and
    /// only accepted inside a folder approved for Code chats (`chat_send` checks).
    #[serde(default)]
    pub workdir: Option<String>,
    /// Folders the user added from the composer before the first message, readable in this
    /// chat only. Only read when the conversation is created, and only accepted if chosen in the
    /// folder picker (`chat_send` checks).
    #[serde(default)]
    pub folders: Vec<String>,
    /// The texts that the app's own buttons put in this message.
    #[serde(default)]
    pub carried: Vec<Carried>,
    /// The person wrote this message. Only `chat_send` sets it: no request that is read brings it.
    #[serde(skip)]
    pub own: bool,
    /// Connector ids to offer; all enabled ones when absent.
    #[serde(default)]
    pub connectors: Option<Vec<String>>,
    /// Notes shown above the answer, each its own notice so each is translated: who sent it,
    /// which agent took the chat.
    #[serde(skip)]
    pub route_notes: Vec<String>,
    /// What the person chose, when routing turned it into another `model`: the chat keeps it as
    /// its choice.
    #[serde(skip)]
    pub chosen_model: Option<String>,
    /// How Automático chose this request's model, kept by the reply (R5.8).
    #[serde(skip)]
    pub route: Option<crate::chat::store::RouteNote>,
    /// Built-in tools turned off for this chat in the composer's Tools menu (`generate_image`,
    /// `web_search`, …).
    #[serde(default)]
    pub tools_off: Vec<String>,
    /// Model calls before the turn must answer; the chat's or the code task's limit when absent
    /// ([`super::limits::for_turn`]).
    #[serde(default)]
    pub max_steps: Option<usize>,
    /// Offer only these tools, by name. For runs with a narrow job, such as a headless run that
    /// only reads.
    #[serde(default)]
    pub only_tools: Option<Vec<String>>,
    /// The whole system prompt, for a run that brings its own brief (a `delegate` worker).
    #[serde(default)]
    pub system: Option<String>,
    /// Skills left out of this turn, to measure what one contributes (an eval's ablation).
    #[serde(default)]
    pub skills_off: Vec<String>,
    /// Saved facts (by id) and knowledge pages (by id) left out of this turn, and whether the
    /// user's standing instructions are: the rest of an eval's ablation.
    #[serde(default)]
    pub facts_off: Vec<String>,
    #[serde(default)]
    pub pages_off: Vec<String>,
    #[serde(default)]
    pub instructions_off: bool,
    /// The interface language the message was sent from (`pt`, `en`…), so a new chat's title is
    /// written in it. Absent for runs without a window (agents, schedules, the CLI).
    #[serde(default)]
    pub ui_language: Option<String>,
    /// Set by a headless code run only; see [`Unwatched`].
    #[serde(skip)]
    pub unwatched: Option<Unwatched>,
    /// Supports of change `harness-uplift-1` left out of this turn, to measure what each adds
    /// (a headless run's `--without`): [`WITHOUT_PLAIN_VIEW`], [`WITHOUT_DONE_CHECK`],
    /// [`WITHOUT_TEST_GATE`], [`WITHOUT_FOLD`].
    #[serde(skip)]
    pub without: Vec<String>,
    /// The whole time the run has (a headless run's `--time-limit`): the model is told when
    /// little of it is left, and the turn ends with an answer shortly before it. See `engine/time.rs`.
    #[serde(skip)]
    pub time_limit: Option<std::time::Duration>,
    /// The percent of the context at which the model is told it can fold its earlier steps
    /// (a headless run's `--fold-at`); the app's own mark when absent. See `engine/fold.rs`.
    #[serde(skip)]
    pub fold_at: Option<u8>,
    /// A headless run's `--review`: before the run ends, one call reads the task against the
    /// changes and its list joins the check. Off unless asked for: with a weak model it added
    /// a sixth more model calls and no solved task. See `engine/review.rs`.
    #[serde(skip)]
    pub review: bool,
}

/// `--without plain-view`: tool reports go to the model as JSON, as before.
pub const WITHOUT_PLAIN_VIEW: &str = "plain-view";
/// `--without done-check`: a run nobody watches ends at its first claim that it is done.
pub const WITHOUT_DONE_CHECK: &str = "done-check";
/// `--without fold`: the steps of a long turn are never folded into a note.
pub const WITHOUT_FOLD: &str = "fold";
/// `--without test-gate`: the turn says nothing about file changes no test has run against.
pub const WITHOUT_TEST_GATE: &str = "test-gate";

impl TurnRequest {
    /// An image alone is a new prompt, even before user_message supplies its question.
    pub(super) fn has_prompt(&self) -> bool {
        !self.images.is_empty() || !self.text.trim().is_empty()
    }

    /// The window says whether the person wrote the message. What a project hands to an agent is the
    /// project's, and a review's message also holds the diff.
    pub(in crate::chat) fn written_by_person(&mut self, own: Option<bool>) {
        let handed = self.project_task_id.is_some() || self.project_review.is_some();
        self.own = own == Some(true) && !handed;
    }

    /// Counts for the chat what the message brings from outside, itself or through other chats:
    /// each text once, whatever the person writes around it and wherever else it is.
    pub(super) fn note_sources(&self, registry: &crate::tools::registry::ToolRegistry) {
        let own = store::owner_chat(&self.conversation_id);
        let marked = |chat: &String| chat != own && registry.outside(chat).seen() > 0;
        for carried in &self.carried {
            if carried.outside || carried.chats.iter().any(marked) {
                registry.record_text(&self.conversation_id, &carried.text);
            }
        }
    }

    /// Whether this turn leaves out the support `name`.
    pub fn is_without(&self, name: &str) -> bool {
        self.without.iter().any(|w| w == name)
    }
}

impl TurnRequest {
    /// Keep the nudge out of the transcript so the original prompt remains the same turn.
    pub(super) fn continuation(&self) -> Option<String> {
        self.stop_key.as_ref().map(|_| {
            "Continue from the saved work. Do not repeat completed actions or sends.".into()
        })
    }
}
