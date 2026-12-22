//! Remote operations whose policy decision must be sealed before dispatch.

use super::{check_in, on_this_computer, ChatError, Path, Purpose};
use crate::chat::audit::{self, Entry, Kind, Outcome};

/// Local-only callers (for example the built-in benchmark) have no profile.
/// Never let such a caller contact a remote service.
pub(crate) fn vector(dir: Option<&Path>, op: Operation, address: &str) -> Result<(), ChatError> {
    match dir {
        Some(dir) => op.check(dir, address),
        None => super::decide(true, false, Purpose::Embeddings, address).map_err(Into::into),
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Operation {
    Speak,
    Transcribe,
    Voices,
    Image,
    ImageProbe,
    VideoEvidence,
    #[cfg(feature = "media-extra")]
    Video,
    #[cfg(feature = "media-extra")]
    VideoDownload,
    Embed,
    Rerank,
    VectorSync {
        libraries: usize,
        passages: usize,
    },
    VectorSearch,
    VectorProbe,
}

pub(in crate::chat) fn host(address: &str) -> Option<String> {
    url::Url::parse(address.trim())
        .ok()
        .filter(|url| matches!(url.scheme(), "http" | "https" | "ws" | "wss"))
        .and_then(|url| url.host_str().map(str::to_owned))
}

impl Operation {
    fn identity(self) -> (Purpose, &'static str) {
        match self {
            Self::Speak => (Purpose::Speech, "speech_synthesis"),
            Self::Transcribe => (Purpose::Speech, "transcription"),
            Self::Voices => (Purpose::Speech, "voice_list"),
            Self::Image => (Purpose::Media, "image_generation"),
            Self::ImageProbe => (Purpose::Media, "image_server"),
            Self::VideoEvidence => (Purpose::Media, "video_evidence"),
            #[cfg(feature = "media-extra")]
            Self::Video => (Purpose::Media, "video_generation"),
            #[cfg(feature = "media-extra")]
            Self::VideoDownload => (Purpose::Media, "video_download"),
            Self::Embed => (Purpose::Embeddings, "embedding"),
            Self::Rerank => (Purpose::Embeddings, "rerank"),
            Self::VectorSync { .. } => (Purpose::Embeddings, "vector_store"),
            Self::VectorSearch => (Purpose::Embeddings, "vector_search"),
            Self::VectorProbe => (Purpose::Embeddings, "vector_probe"),
        }
    }

    pub(crate) fn check(self, dir: &Path, address: &str) -> Result<(), ChatError> {
        let (purpose, tool) = self.identity();
        let decision = check_in(dir, purpose, address);
        if on_this_computer(address) {
            return decision.map_err(Into::into);
        }
        let host = host(address);
        let (outcome, reason) = if decision.is_err() {
            (Outcome::Denied, "private")
        } else if host.is_none() {
            (Outcome::Denied, "invalid_destination")
        } else {
            (Outcome::Approved, "configured_destination")
        };
        let mut entry = Entry::new(Kind::Egress, outcome, "", tool);
        entry.arguments = host.unwrap_or_default();
        entry.detail = reason.into();
        if let Self::VectorSync {
            libraries,
            passages,
        } = self
        {
            entry.detail = format!(
                "{reason}; {passages} passages (text and vectors) of {libraries} libraries"
            );
            entry.messages = Some(passages.min(u32::MAX as usize) as u32);
        }
        let saved = audit::receipt(dir, entry);
        decision?;
        if saved.is_err() || outcome == Outcome::Denied {
            let ui_text = crate::chat::ui_language::shown_text(dir);
            return Err(ChatError::Invalid(if saved.is_err() {
                ui_text("The activity log is unavailable. Nothing was sent.")
            } else {
                ui_text("The service address is invalid. Nothing was sent.")
            }));
        }
        Ok(())
    }
}
