//! Where each speech engine sends what it is given, and where its key goes.

use super::{hex_http, SttSettings, TtsSettings, ELEVENLABS};

/// Where a speech engine sends the audio or text, for the egress gate: `None` for the engines that
/// stay here (the page's own voice, the built-in Whisper) or go through a provider (`media.rs`
/// asks the gate for those). Empty means the service's own cloud address.
pub(super) fn speech_address<'a>(engine: &str, base_url: &'a str) -> Option<&'a str> {
    match engine {
        "xai" if base_url.is_empty() => Some("https://api.x.ai/v1"),
        "openai" | "xai" => Some(base_url),
        "elevenlabs" if base_url.is_empty() => Some(ELEVENLABS),
        "elevenlabs" => Some(base_url),
        _ => None,
    }
}

/// Where the key of the speech-to-text engine goes; `None` for one that takes none.
pub(in crate::chat) fn stt_address(stt: &SttSettings) -> Option<String> {
    match stt.engine.as_str() {
        "hex-http" => Some(hex_http::address(stt.hex_port)),
        engine => key_address(engine, &stt.base_url),
    }
}

/// [`stt_address`] for the engine that reads aloud.
pub(in crate::chat) fn tts_address(tts: &TtsSettings) -> Option<String> {
    key_address(&tts.engine, &tts.base_url)
}

fn key_address(engine: &str, base_url: &str) -> Option<String> {
    let address = speech_address(engine, base_url)?;
    (!address.is_empty()).then(|| address.to_string())
}
