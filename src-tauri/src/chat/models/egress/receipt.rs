//! Remote operations whose policy decision must be sealed before dispatch.

use super::{on_this_computer, ChatError, Path, Purpose};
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
    pub(crate) fn identity(self) -> (Purpose, &'static str) {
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

    /// The pass of its requests, once it was recorded.
    pub(crate) fn pass(self, dir: &Path) -> super::Pass {
        super::Pass::new(dir, self.identity().0)
    }

    pub(crate) fn check(self, dir: &Path, address: &str) -> Result<(), ChatError> {
        let (_, tool) = self.identity();
        let decision = self.pass(dir).check(address);
        if on_this_computer(address) {
            return decision;
        }
        let host = host(address);
        let confidential = |why: &ChatError| why.to_string() == super::send::CONTENT_STAYS;
        let (outcome, reason) = if decision.as_ref().is_err_and(confidential) {
            (Outcome::Denied, "confidential")
        } else if decision.is_err() {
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
        if let Err(e) = saved {
            log::warn!("could not add a required entry to the activity log: {e}");
            return Err(ChatError::Invalid(refusal(dir, audit::why(dir, &e))));
        }
        if outcome == Outcome::Denied {
            let ui_text = crate::chat::ui_language::shown_text(dir);
            #[rustfmt::skip]
            let said = ui_text("The service address is invalid. Nothing was sent.");
            return Err(ChatError::Invalid(said));
        }
        Ok(())
    }
}

/// Why something is not sent when its entry cannot be written, and what to do. The window knows
/// these sentences (`core/record.ts`) and shows them as they are.
fn refusal(dir: &Path, why: audit::Reason) -> String {
    use audit::Reason;
    let ui_text = crate::chat::ui_language::shown_text(dir);
    // One line each: `scripts/ui-strings.mjs` reads the literal for the translation catalog.
    #[rustfmt::skip]
    let text = match why {
        Reason::NoKey => ui_text("Cortex keeps an activity log of each time it sends sound, pictures or documents to a service, and cannot write to it now: this computer gives it no keychain. Nothing was sent. Set up or unlock a keychain (password manager) and restart Cortex, or use a model on this computer."),
        Reason::DiskFull => ui_text("Cortex keeps an activity log of each time it sends sound, pictures or documents to a service, and cannot write to it now: the disk is full. Nothing was sent. Free some space and try again, or use a model on this computer."),
        Reason::Damaged => ui_text("Cortex keeps an activity log of each time it sends sound, pictures or documents to a service, and cannot write to it now: it is damaged. Nothing was sent. Clear the activity log and try again, or use a model on this computer."),
        Reason::CannotWrite => ui_text("Cortex keeps an activity log of each time it sends sound, pictures or documents to a service, and cannot write to it now: it cannot be saved. Nothing was sent. Check that the disk is not full or read-only and try again, or use a model on this computer."),
    };
    text
}

#[cfg(test)]
mod tests {
    use super::Operation;

    #[test]
    fn a_refusal_for_want_of_a_record_says_why_and_leaves_this_computer_alone() {
        const NAME: &str = "a_refusal_for_want_of_a_record_says_why_and_leaves_this_computer_alone";
        if !crate::chat::audit::isolated(NAME) {
            return;
        }
        let profile = tempfile::tempdir().unwrap();
        let root = profile.path();
        crate::chat::at_rest::unlock(root.to_path_buf(), None);
        let said = Operation::Transcribe
            .check(root, "https://speech.example.com")
            .unwrap_err()
            .to_string();
        assert!(
            said.contains("keeps an activity log") && said.contains("keychain"),
            "{said}"
        );
        Operation::Transcribe
            .check(root, "http://localhost:9000")
            .unwrap();
    }
}
