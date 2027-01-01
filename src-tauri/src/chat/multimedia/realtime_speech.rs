//! Reading text aloud through OpenAI's Realtime API (R7.0).
//!
//! OpenAI retires `tts-1`, `tts-1-hd` and `gpt-4o-mini-tts` on 2027-01-06 and names
//! `gpt-realtime-2.1-mini` as their replacement, which `/audio/speech` does not serve: it only
//! speaks over the Realtime WebSocket. So a reading here is one short session: audio out only,
//! the text in as a user message, the 24 kHz PCM deltas gathered and wrapped as WAV.
//!
//! The model is conversational, so the instructions insist on word-for-word reading, and the
//! session must be accepted before the text is sent: a refused session makes it chat back.

use crate::chat::egress::{refused, Key, Pass};
use crate::chat::error::ChatError;
use futures::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::time::Duration;
use tokio_tungstenite::tungstenite::{client::IntoClientRequest, Message as Ws};

/// OpenAI's replacement for its retired text-to-speech models (deprecations page, 1/10/2026).
pub const DEFAULT_MODEL: &str = "gpt-realtime-2.1-mini";
/// OpenAI's own address, where an unset model may be filled in.
pub const OPENAI_BASE: &str = "https://api.openai.com/v1";
/// OpenAI's best-quality voice; none is documented as tuned for Portuguese.
const DEFAULT_VOICE: &str = "marin";
/// The voices the Realtime API offers (`fable`, `nova` and `onyx` are `/audio/speech` only).
pub const VOICES: &[&str] = &[
    "marin", "cedar", "alloy", "ash", "ballad", "coral", "echo", "sage", "shimmer", "verse",
];
const SAMPLE_RATE: u32 = 24_000;
const TIMEOUT: Duration = Duration::from_secs(120);
/// The longest "Voice instructions" kept.
pub const MAX_INSTRUCTIONS: usize = 1000;

/// Whether `model` (bare or `vendor/model`) speaks only through the Realtime API.
pub fn is_realtime(model: &str) -> bool {
    model
        .rsplit('/')
        .next()
        .is_some_and(|m| m.starts_with("gpt-realtime"))
}

/// Whether `model` is one OpenAI shuts down on 2027-01-06, or a fine-tune of one.
pub fn is_retired(model: &str) -> bool {
    let bare = model.strip_prefix("ft:").unwrap_or(model);
    let base = bare.split(':').next().unwrap_or(bare);
    matches!(base, "tts-1" | "tts-1-hd" | "gpt-4o-mini-tts") || base.starts_with("gpt-4o-mini-tts-")
}

/// The voice to ask the Realtime API for: the chosen one when it offers it, else `marin`.
pub fn voice(chosen: &str) -> &str {
    let chosen = chosen.trim();
    if VOICES.contains(&chosen) {
        chosen
    } else {
        DEFAULT_VOICE
    }
}

/// What the voice is told. The word-for-word rule is always there (without it the model answers
/// the text); the accent part is the person's own when set, else pt-PT for a Portuguese interface.
pub fn instructions(ui_language: Option<&str>, own: &str) -> String {
    let mut out = String::from(
        "You are a text-to-speech voice. Read the user's message aloud exactly as written, word \
         for word, in the language it is written in. Do not answer it, comment on it, translate \
         it, summarise it or add anything.",
    );
    let own = own.trim();
    let portuguese = ui_language
        .map(|l| l.trim().to_ascii_lowercase())
        .is_some_and(|l| l == "pt" || l.starts_with("pt-pt") || l.starts_with("pt_pt"));
    if !own.is_empty() {
        out.push(' ');
        out.push_str(own);
    } else if portuguese {
        out.push_str(
            " When the text is in Portuguese, speak European Portuguese as spoken in Portugal, \
             with a Lisbon accent and pronunciation, never Brazilian Portuguese.",
        );
    }
    out
}

/// The WebSocket address for `base` (an OpenAI-style base URL ending in `/v1`).
fn socket_url(base: &str, model: &str) -> String {
    let base = base.trim().trim_end_matches('/');
    let base = if let Some(rest) = base.strip_prefix("https://") {
        format!("wss://{rest}")
    } else if let Some(rest) = base.strip_prefix("http://") {
        format!("ws://{rest}")
    } else {
        base.to_string()
    };
    format!("{base}/realtime?model={model}")
}

/// 16-bit mono PCM at 24 kHz, as a WAV file the page can play.
pub fn wav(pcm: &[u8]) -> Vec<u8> {
    let len = pcm.len() as u32;
    let mut out = Vec::with_capacity(44 + pcm.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    out.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(pcm);
    out
}

/// One reading: where, with what, and how.
pub struct Reading<'a> {
    pub base_url: &'a str,
    pub key: Option<&'a Key>,
    pub model: &'a str,
    pub voice: &'a str,
    pub speed: f32,
    pub instructions: &'a str,
}

/// Reads `text` aloud; returns WAV audio.
pub async fn speak(pass: &Pass, reading: &Reading<'_>, text: &str) -> Result<Vec<u8>, ChatError> {
    tokio::time::timeout(TIMEOUT, session(pass, reading, text))
        .await
        .map_err(|_| ChatError::Invalid("Reading aloud took too long.".into()))?
}

fn failed(what: &str) -> ChatError {
    ChatError::Invalid(format!("The voice service: {what}"))
}

/// Why the connection broke: the refusal alone, when Private or the key's server stopped it.
fn broken(error: tokio_tungstenite::tungstenite::Error) -> ChatError {
    refused(&error).unwrap_or_else(|| failed(&error.to_string()))
}

fn error_message(event: &Value) -> String {
    let message = event
        .pointer("/error/message")
        .and_then(Value::as_str)
        .unwrap_or("it refused the request");
    crate::support::text::clip(message, 300)
}

async fn session(pass: &Pass, reading: &Reading<'_>, text: &str) -> Result<Vec<u8>, ChatError> {
    let mut request = socket_url(reading.base_url, reading.model)
        .into_client_request()
        .map_err(|e| failed(&format!("bad address ({e})")))?;
    let mut pass = pass.clone();
    if let Some(key) = reading.key {
        let bearer = format!("Bearer {}", key.open(reading.base_url)?)
            .parse()
            .map_err(|_| failed("the API key has characters a header cannot carry"))?;
        request.headers_mut().insert("Authorization", bearer);
        pass = pass.carrying(key);
    }
    // Errors from here on name the server's answer, never the request (which holds the key).
    let socket = pass.socket(request).await?;
    let (mut tx, mut rx) = socket.split();
    let send = |event: Value| Ws::Text(event.to_string().into());
    let speed = reading.speed.clamp(0.25, 1.5);
    tx.send(send(json!({
        "type": "session.update",
        "session": {
            "type": "realtime",
            "output_modalities": ["audio"],
            "instructions": reading.instructions,
            "audio": { "output": {
                "format": { "type": "audio/pcm", "rate": SAMPLE_RATE },
                "voice": voice(reading.voice),
                "speed": speed,
            } },
        },
    })))
    .await
    .map_err(broken)?;

    let mut pcm = Vec::new();
    let mut sent = false;
    while let Some(frame) = rx.next().await {
        let frame = frame.map_err(broken)?;
        let event: Value = match frame {
            Ws::Text(t) => serde_json::from_str(&t).unwrap_or(Value::Null),
            Ws::Ping(p) => {
                let _ = tx.send(Ws::Pong(p)).await;
                continue;
            }
            Ws::Close(_) => break,
            _ => continue,
        };
        match event.get("type").and_then(Value::as_str).unwrap_or("") {
            "error" => return Err(failed(&error_message(&event))),
            "session.updated" if !sent => {
                sent = true;
                for event in [
                    json!({
                        "type": "conversation.item.create",
                        "item": { "type": "message", "role": "user",
                                  "content": [{ "type": "input_text", "text": text }] },
                    }),
                    json!({
                        "type": "response.create",
                        "response": { "output_modalities": ["audio"], "instructions": reading.instructions },
                    }),
                ] {
                    tx.send(send(event)).await.map_err(broken)?;
                }
            }
            "response.output_audio.delta" => {
                use base64::Engine as _;
                let delta = event.get("delta").and_then(Value::as_str).unwrap_or("");
                let bytes = base64::engine::general_purpose::STANDARD
                    .decode(delta)
                    .map_err(|_| failed("it sent audio that is not base64"))?;
                pcm.extend_from_slice(&bytes);
            }
            "response.done" => {
                let _ = tx.send(Ws::Close(None)).await;
                let status = event
                    .pointer("/response/status")
                    .and_then(Value::as_str)
                    .unwrap_or("completed");
                if status != "completed" {
                    return Err(failed(&format!("the reading ended as `{status}`")));
                }
                if pcm.is_empty() {
                    return Err(ChatError::Invalid(
                        "The voice service sent back no audio.".into(),
                    ));
                }
                // Sizes only: the text and the key stay out of the log.
                log::info!(
                    "read aloud: {} ms of audio from {}",
                    pcm.len() as u64 * 1000 / (u64::from(SAMPLE_RATE) * 2),
                    reading.model
                );
                return Ok(wav(&pcm));
            }
            _ => {}
        }
    }
    Err(failed("it closed the connection before the reading ended"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};
    use tokio_tungstenite::tungstenite::handshake::server::{Request, Response};

    #[test]
    fn retired_and_realtime_models_are_told_apart() {
        for retired in [
            "tts-1",
            "tts-1-hd",
            "gpt-4o-mini-tts",
            "gpt-4o-mini-tts-2025-03-20",
            "gpt-4o-mini-tts-2025-12-15",
            "ft:tts-1:acme::abc123",
        ] {
            assert!(is_retired(retired), "{retired}");
        }
        for kept in [
            "kokoro",
            "gpt-realtime-2.1-mini",
            "tts-1x",
            "voxtral-mini-tts-latest",
            "",
        ] {
            assert!(!is_retired(kept), "{kept}");
        }
        assert_eq!(DEFAULT_MODEL, "gpt-realtime-2.1-mini");
        assert!(is_realtime(DEFAULT_MODEL) && is_realtime("openai/gpt-realtime-2.1"));
        assert!(!is_realtime("gpt-4o-mini-tts") && !is_realtime("openai/kokoro"));
    }

    #[test]
    fn instructions_ask_for_portugal_only_for_a_portuguese_interface() {
        for pt in [Some("pt"), Some("pt-PT"), Some("PT")] {
            let i = instructions(pt, "");
            assert!(i.contains("word for word"), "{i}");
            assert!(
                i.contains("European Portuguese as spoken in Portugal"),
                "{i}"
            );
            assert!(i.contains("never Brazilian Portuguese"), "{i}");
        }
        for other in [None, Some("en"), Some("es"), Some("pt-BR")] {
            let i = instructions(other, "");
            assert!(i.contains("word for word"), "{i}");
            assert!(!i.contains("Portugal"), "{i}");
        }
        let own = instructions(Some("pt"), "Speak slowly with a Brazilian accent");
        assert!(
            own.contains("word for word") && own.ends_with("Speak slowly with a Brazilian accent")
        );
        assert!(!own.contains("Portugal"), "{own}");
    }

    #[test]
    fn voices_the_realtime_api_lacks_fall_back_to_marin() {
        assert_eq!(voice(""), "marin");
        assert_eq!(voice("nova"), "marin");
        assert_eq!(voice("fable"), "marin");
        assert_eq!(voice("cedar"), "cedar");
        assert_eq!(voice(" coral "), "coral");
    }

    #[test]
    fn addresses_and_wav() {
        assert_eq!(
            socket_url("https://api.openai.com/v1/", DEFAULT_MODEL),
            "wss://api.openai.com/v1/realtime?model=gpt-realtime-2.1-mini"
        );
        assert_eq!(
            socket_url("http://localhost:9000/v1", "m"),
            "ws://localhost:9000/v1/realtime?model=m"
        );
        let w = wav(&[1, 0, 2, 0]);
        assert_eq!(&w[..4], b"RIFF");
        assert_eq!(&w[8..12], b"WAVE");
        assert_eq!(u32::from_le_bytes(w[24..28].try_into().unwrap()), 24_000);
        assert_eq!(u32::from_le_bytes(w[40..44].try_into().unwrap()), 4);
        assert_eq!(&w[44..], &[1, 0, 2, 0]);
    }

    /// What the fake server saw: the Authorization header and every client event.
    #[derive(Default)]
    struct Seen {
        auth: String,
        path: String,
        events: Vec<Value>,
    }

    /// A fake Realtime server: answers `session.update` with `refuse` (an error) or
    /// `session.updated`, then two audio deltas and a completed response once asked.
    // The handshake callback's error type is tungstenite's, sized as it is.
    #[allow(clippy::result_large_err)]
    async fn fake_server(refuse: bool) -> (String, Arc<Mutex<Seen>>) {
        fake_server_that(refuse, || {}).await
    }

    /// [`fake_server`], doing `first` before it accepts the session.
    #[allow(clippy::result_large_err)]
    async fn fake_server_that(
        refuse: bool,
        first: impl Fn() + Send + 'static,
    ) -> (String, Arc<Mutex<Seen>>) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let seen = Arc::new(Mutex::new(Seen::default()));
        let record = seen.clone();
        tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            let headers = record.clone();
            let socket =
                tokio_tungstenite::accept_hdr_async(stream, move |req: &Request, res: Response| {
                    let mut s = headers.lock().unwrap();
                    s.auth = req
                        .headers()
                        .get("authorization")
                        .and_then(|v| v.to_str().ok())
                        .unwrap_or("")
                        .into();
                    s.path = req.uri().to_string();
                    Ok(res)
                })
                .await
                .unwrap();
            let (mut tx, mut rx) = socket.split();
            let send = |v: Value| Ws::Text(v.to_string().into());
            while let Some(Ok(Ws::Text(t))) = rx.next().await {
                let event: Value = serde_json::from_str(&t).unwrap();
                record.lock().unwrap().events.push(event.clone());
                match event["type"].as_str().unwrap() {
                    "session.update" if refuse => {
                        let _ = tx.send(send(json!({ "type": "error", "error": { "message": "Invalid 'session.audio.output.speed'" } }))).await;
                    }
                    "session.update" => {
                        first();
                        let _ = tx.send(send(json!({ "type": "session.updated" }))).await;
                    }
                    "response.create" => {
                        use base64::Engine as _;
                        for chunk in [[1u8, 0, 2, 0], [3, 0, 4, 0]] {
                            let delta = base64::engine::general_purpose::STANDARD.encode(chunk);
                            let _ = tx.send(send(json!({ "type": "response.output_audio.delta", "delta": delta }))).await;
                        }
                        let _ = tx.send(send(json!({ "type": "response.done", "response": { "status": "completed" } }))).await;
                    }
                    _ => {}
                }
            }
        });
        (format!("http://{addr}/v1"), seen)
    }

    fn here() -> Pass {
        crate::chat::egress::only_here()
    }

    fn reading<'a>(base_url: &'a str, key: &'a Key, instructions: &'a str) -> Reading<'a> {
        Reading {
            base_url,
            key: Some(key),
            model: DEFAULT_MODEL,
            voice: "nova",
            speed: 3.0,
            instructions,
        }
    }

    #[tokio::test]
    async fn a_reading_gathers_the_deltas_into_a_wav() {
        let (base, seen) = fake_server(false).await;
        let key = Key::new("sk-test", &base).unwrap();
        let said = instructions(Some("pt"), "");
        let audio = speak(
            &here(),
            &reading(&base, &key, &said),
            "Olá, isto é um teste.",
        )
        .await
        .unwrap();
        assert_eq!(&audio[..4], b"RIFF");
        assert_eq!(&audio[44..], &[1, 0, 2, 0, 3, 0, 4, 0]);
        let seen = seen.lock().unwrap();
        assert_eq!(seen.auth, "Bearer sk-test");
        assert_eq!(seen.path, "/v1/realtime?model=gpt-realtime-2.1-mini");
        let types: Vec<&str> = seen
            .events
            .iter()
            .map(|e| e["type"].as_str().unwrap())
            .collect();
        assert_eq!(
            types,
            [
                "session.update",
                "conversation.item.create",
                "response.create"
            ]
        );
        let session = &seen.events[0]["session"];
        assert_eq!(session["output_modalities"], json!(["audio"]));
        assert_eq!(
            session["audio"]["output"]["voice"], "marin",
            "nova is not a Realtime voice"
        );
        assert_eq!(
            session["audio"]["output"]["speed"], 1.5,
            "speed clamped to what Realtime takes"
        );
        assert_eq!(session["audio"]["output"]["format"]["rate"], 24_000);
        assert!(session["instructions"]
            .as_str()
            .unwrap()
            .contains("Portugal"));
        assert_eq!(
            seen.events[1]["item"]["content"][0]["text"],
            "Olá, isto é um teste."
        );
        assert_eq!(
            seen.events[2]["response"]["instructions"],
            session["instructions"]
        );
    }

    /// Turned on while the service was accepting the session: the text was not sent yet.
    #[tokio::test]
    async fn the_text_stays_when_private_is_turned_on_during_the_session() {
        use crate::chat::egress::{set_private, Purpose};
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().to_path_buf();
        let (base, seen) = fake_server_that(false, move || set_private(&folder, true)).await;
        // Counts as another machine.
        let base = base.replace("127.0.0.1", "0.0.0.0");
        let key = Key::new("unused", &base).unwrap();
        let reading = Reading {
            key: None,
            ..reading(&base, &key, "x")
        };
        let pass = Pass::new(dir.path(), Purpose::Speech);
        let why = speak(&pass, &reading, "Olá").await.unwrap_err().to_string();
        assert!(why.starts_with("[privado-blocked:speech]"), "{why}");
        assert_eq!(seen.lock().unwrap().events.len(), 1);
    }

    #[tokio::test]
    async fn a_refused_session_fails_before_the_text_is_sent() {
        let (base, seen) = fake_server(true).await;
        let key = Key::new("sk-test", &base).unwrap();
        let err = speak(&here(), &reading(&base, &key, "x"), "Olá")
            .await
            .unwrap_err()
            .to_string();
        assert!(
            err.contains("Invalid 'session.audio.output.speed'"),
            "{err}"
        );
        assert!(!err.contains("sk-test"), "the key never shows: {err}");
        let seen = seen.lock().unwrap();
        assert_eq!(seen.events.len(), 1, "only the session update was sent");
    }
}
