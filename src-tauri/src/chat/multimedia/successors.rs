//! OpenAI's image and speech-to-text models that are shut down or about to be, and the models
//! the app uses in their place.
//!
//! The successors are the ones OpenAI names on its deprecations page
//! (<https://developers.openai.com/api/docs/deprecations>, read on 2026-12-17). Both speak the
//! same API as the models they replace (`/images/generations`, `/audio/transcriptions`), so only
//! the name changes. A saved retired name is replaced where it is read, not migrated, and never
//! on a server on this computer, where `whisper-1` is an alias of the local model.

/// The image model used at OpenAI when none is chosen. OpenAI names the `gpt-image-2.5` and
/// `gpt-image-2.6` "sunburst" and "flare" models as successors of `gpt-image-1` (shut down
/// 2026-10-23) and of `gpt-image-1-mini` and `gpt-image-1.5` (2026-12-01); `flare` is the one it
/// describes as fast, for everyday images, and 2.6 is the newest.
pub const IMAGE_MODEL: &str = "gpt-image-2.6-flare";

/// The speech-to-text model used at OpenAI when none is chosen: the successor OpenAI names for
/// `whisper-1` and the `gpt-4o-*-transcribe` models (shut down 2027-02-26) that still serves
/// `/audio/transcriptions` (`gpt-live-transcribe` serves only Realtime transcription sessions).
pub const TRANSCRIBE_MODEL: &str = "gpt-transcribe";

/// Whether `model` (bare, without a `vendor/`) is an OpenAI image model that is shut down.
pub fn is_retired_image(model: &str) -> bool {
    model == "gpt-image-1"
        || model.starts_with("gpt-image-1-")
        || model.starts_with("gpt-image-1.")
        || model.starts_with("dall-e-")
}

/// Whether `model` (bare) is an OpenAI speech-to-text model that OpenAI shuts down on
/// 2027-02-26, including its dated snapshots and `gpt-4o-transcribe-diarize`.
pub fn is_retired_transcription(model: &str) -> bool {
    model == "whisper-1"
        || model.starts_with("gpt-4o-transcribe")
        || model.starts_with("gpt-4o-mini-transcribe")
}

/// Whether `url` points at `localhost`, `127.0.0.1` or `[::1]`.
pub fn on_this_computer(url: &str) -> bool {
    let url = url.trim();
    let rest = url
        .strip_prefix("http://")
        .or_else(|| url.strip_prefix("https://"))
        .unwrap_or("");
    ["localhost", "127.0.0.1", "[::1]"].iter().any(|host| {
        rest.strip_prefix(host)
            .is_some_and(|after| after.is_empty() || after.starts_with([':', '/']))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_the_retired_names_and_only_those() {
        for m in [
            "gpt-image-1",
            "gpt-image-1-mini",
            "gpt-image-1.5",
            "gpt-image-1.5-2025-12-16",
            "dall-e-2",
            "dall-e-3",
        ] {
            assert!(is_retired_image(m), "{m}");
        }
        for m in [
            "gpt-image-2",
            "gpt-image-2.6-flare",
            "gpt-image-10",
            "grok-imagine-image",
        ] {
            assert!(!is_retired_image(m), "{m}");
        }
        for m in [
            "whisper-1",
            "gpt-4o-transcribe",
            "gpt-4o-transcribe-diarize",
            "gpt-4o-mini-transcribe",
            "gpt-4o-mini-transcribe-2025-12-15",
        ] {
            assert!(is_retired_transcription(m), "{m}");
        }
        for m in ["gpt-transcribe", "whisper-large-v3-turbo", "scribe_v1"] {
            assert!(!is_retired_transcription(m), "{m}");
        }
    }

    #[test]
    fn tells_a_server_on_this_computer() {
        assert!(on_this_computer("http://localhost:8000/v1"));
        assert!(on_this_computer("http://127.0.0.1/v1"));
        assert!(on_this_computer("http://[::1]:8880"));
        assert!(!on_this_computer("https://localhost.example/v1"));
        assert!(!on_this_computer("https://api.openai.com/v1"));
    }
}
