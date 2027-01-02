//! Default and retired models for saved speech settings.
use super::{SttSettings, TtsSettings};
use crate::chat::successors::{self, on_this_computer};

/// A saved engine the app no longer has (`hex`, the Hex dictation app, removed in R8.2) reads as
/// the built-in Whisper, which Hex itself fell back to, so speech stays on this computer rather
/// than going to a cloud engine the user did not choose. The file changes only at the next save.
pub(super) fn replace_removed_stt_engine(stt: &mut SttSettings) {
    if stt.engine == "hex" {
        stt.engine = "builtin".into();
        stt.model.clear();
    }
}

/// A saved model OpenAI retires on 2027-01-06 becomes its successor, so reading aloud keeps
/// working and the next save writes the new name. Not on a server on this computer, where
/// `tts-1` is an alias of the local model (Kokoro-FastAPI, Speaches, LocalAI).
pub(super) fn replace_retired(tts: &mut TtsSettings) {
    if tts.engine == "openai"
        && crate::chat::realtime_speech::is_retired(&tts.model)
        && !on_this_computer(&tts.base_url)
    {
        tts.model = crate::chat::realtime_speech::DEFAULT_MODEL.into();
    }
}

/// The same for speech-to-text: a saved model OpenAI retires on 2027-02-26 becomes
/// `gpt-transcribe`, except on a server on this computer, where `whisper-1` is an alias of the
/// local model (Speaches, LocalAI, faster-whisper-server).
pub(super) fn replace_retired_stt(stt: &mut SttSettings) {
    if stt.engine == "openai"
        && successors::is_retired_transcription(&stt.model)
        && !on_this_computer(&stt.base_url)
    {
        stt.model = successors::TRANSCRIBE_MODEL.into();
    }
}

/// The speech-to-text model for the `openai` engine. Filled in only at OpenAI's own address; on
/// a server on this computer an unset model stays `whisper-1`, the alias local servers answer
/// to; anywhere else the person names it, since each server serves its own models.
pub(super) fn stt_model_for(settings: &SttSettings) -> Option<String> {
    if !settings.model.is_empty() {
        Some(settings.model.clone())
    } else if is_openai(&settings.base_url) {
        Some(successors::TRANSCRIBE_MODEL.into())
    } else if on_this_computer(&settings.base_url) {
        Some("whisper-1".into())
    } else {
        None
    }
}

/// Whether `url` is OpenAI's own API, where an unset model may be filled in.
pub(super) fn is_openai(url: &str) -> bool {
    let url = url.trim();
    url.strip_prefix("https://api.openai.com")
        .is_some_and(|after| after.is_empty() || after.starts_with('/'))
}
