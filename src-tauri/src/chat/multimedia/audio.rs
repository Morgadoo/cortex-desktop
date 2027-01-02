//! Audio settings, set up as Open WebUI does: a speech-to-text engine for voice input and a
//! text-to-speech engine for reading answers aloud, each with its own server, key, model and
//! voice, independent of the chat providers.
//!
//! Engines:
//! - `provider`: the chat providers already set up (rig's OpenAI, Groq or xAI models).
//! - `mistral`: explicit dictation, approved attachments and manual reading with the chat key.
//! - `openai`: any OpenAI-compatible server, through rig's OpenAI-shaped models: OpenAI, Groq,
//!   or a local one (Speaches, LocalAI, Kokoro-FastAPI, faster-whisper-server…).
//! - `xai`: xAI's text-to-speech, through rig's xAI dialect.
//! - `elevenlabs`: ElevenLabs, called directly (rig has no ElevenLabs model).
//! - `builtin` (speech only): the built-in Whisper, on this computer.
//! - `browser` (speech only): the system voice, through the page's Web Speech API.
//! - `off`.
//!
//! Keys live in the OS keychain (`audio-stt`, `audio-tts`); the rest in `chat/audio.json`.

use crate::chat::egress::{self, Key, Pass, Purpose};
use crate::chat::error::ChatError;
use crate::chat::successors::{self, on_this_computer};
use crate::support::settings_file::SettingsFile;
use address::speech_address;
pub(in crate::chat) use address::{stt_address, tts_address};
use std::path::Path;

use rig_core::audio_generation::AudioGenerationRequestBuilder;
use rig_core::providers::openai::wire::{self as dialects};
use rig_core::providers::openai::OpenAIConfig;
use rig_core::providers::xai;
use rig_core::transcription::TranscriptionRequestBuilder;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub const STT_SECRET: &str = "audio-stt";
pub const HEX_SECRET: &str = "audio-hex-http";
mod address;
mod stays;
pub(in crate::chat) use stays::{refused, unheard};
mod hex_http;
pub(in crate::chat) mod mistral;
pub const TTS_SECRET: &str = "audio-tts";
const ELEVENLABS: &str = "https://api.elevenlabs.io";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", default)]
pub struct SttSettings {
    pub load_at_start: bool,
    pub idle_minutes: u32,
    pub device: crate::chat::local_models::SpeechDevice,
    pub service: bool,
    pub service_login: bool,
    pub service_port: u16,
    pub service_idle: u32,
    pub hex_port: u16,
    pub has_hex_key: bool,
    pub mistral_model: String,
    /// `provider`, `builtin`, `mistral`, `openai`, `hex-http`, `elevenlabs` or `off`.
    pub engine: String,
    /// For `openai`: the server's base URL, ending in `/v1`.
    pub base_url: String,
    pub model: String,
    /// ISO 639-1 code (`en`, `pt`…); empty lets the model detect it.
    pub language: String,
    /// Send the message as soon as the transcript arrives.
    pub auto_send: bool,
    /// Whether a key is saved in the keychain (never the key itself).
    pub has_key: bool,
}

impl Default for SttSettings {
    fn default() -> Self {
        Self {
            engine: "builtin".into(),
            mistral_model: String::new(),
            device: Default::default(),
            service: false,
            service_login: false,
            service_port: 17839,
            hex_port: 0,
            has_hex_key: false,
            service_idle: 10,
            base_url: String::new(),
            model: String::new(),
            language: String::new(),
            auto_send: false,
            load_at_start: true,
            idle_minutes: 10,
            has_key: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", default)]
pub struct TtsSettings {
    pub mistral_model: String,
    pub mistral_voice: String,
    /// `provider`, `mistral`, `openai`, `xai`, `elevenlabs`, `browser` or `off`.
    pub engine: String,
    pub base_url: String,
    pub model: String,
    pub voice: String,
    /// 0.25–4.0, for engines that take it.
    pub speed: f32,
    /// Read every new answer aloud when it finishes.
    pub auto_play: bool,
    pub has_key: bool,
    /// For realtime voices: replaces the accent part of the app's instructions (advanced
    /// setting); empty keeps the app's (pt-PT for a Portuguese interface).
    pub instructions: String,
    /// The provider's model the person agreed to send answers to, when asked.
    pub send_to: String,
    /// The one they were asked about and declined.
    pub not_to: String,
}

impl Default for TtsSettings {
    fn default() -> Self {
        Self {
            engine: "provider".into(),
            mistral_model: String::new(),
            mistral_voice: String::new(),
            base_url: String::new(),
            model: String::new(),
            voice: String::new(),
            speed: 1.0,
            auto_play: false,
            has_key: false,
            instructions: String::new(),
            send_to: String::new(),
            not_to: String::new(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", default)]
pub struct AudioSettings {
    pub stt: SttSettings,
    pub tts: TtsSettings,
}

const AUDIO_FILE: SettingsFile<AudioSettings> = SettingsFile::sealed("chat/audio.json");

pub(crate) fn load(config_dir: &Path) -> AudioSettings {
    let mut settings = AUDIO_FILE.load(config_dir);
    replace_removed_stt_engine(&mut settings.stt);
    replace_retired(&mut settings.tts);
    replace_retired_stt(&mut settings.stt);
    manual_only(&mut settings);
    settings
}

/// A saved engine the app no longer has (`hex`, the Hex dictation app, removed in R8.2) reads as
/// the built-in Whisper, which Hex itself fell back to, so speech stays on this computer rather
/// than going to a cloud engine the user did not choose. The file changes only at the next save.
fn replace_removed_stt_engine(stt: &mut SttSettings) {
    if stt.engine == "hex" {
        stt.engine = "builtin".into();
        stt.model.clear();
    }
}

/// A saved model OpenAI retires on 2027-01-06 becomes its successor, so reading aloud keeps
/// working and the next save writes the new name. Not on a server on this computer, where
/// `tts-1` is an alias of the local model (Kokoro-FastAPI, Speaches, LocalAI).
fn replace_retired(tts: &mut TtsSettings) {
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
fn replace_retired_stt(stt: &mut SttSettings) {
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
fn stt_model_for(settings: &SttSettings) -> Option<String> {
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
fn is_openai(url: &str) -> bool {
    let url = url.trim();
    url.strip_prefix("https://api.openai.com")
        .is_some_and(|after| after.is_empty() || after.starts_with('/'))
}

pub(crate) fn save(config_dir: &Path, settings: &AudioSettings) -> Result<(), ChatError> {
    AUDIO_FILE
        .save(config_dir, settings)
        .map_err(String::from)
        .map_err(ChatError::Invalid)
}

/// Whether live transcripts may use this engine: one on this computer, asked again about once a
/// second while the speaker talks (never a paid service). `live.ts` in the page decides the same.
pub(in crate::chat) fn live_capable(stt: &SttSettings) -> bool {
    match stt.engine.as_str() {
        "builtin" => true,
        "openai" => on_this_computer(&stt.base_url),
        _ => false,
    }
}

fn manual_only(s: &mut AudioSettings) {
    if s.stt.engine == "mistral" {
        s.stt.auto_send = false;
    }
    if s.tts.engine == "mistral" {
        s.tts.auto_play = false;
    }
}

/// Settings cleaned before saving: known engines, a speed in range, trimmed fields.
pub(crate) fn normalize(mut s: AudioSettings) -> AudioSettings {
    manual_only(&mut s);
    if ![
        "mistral",
        "provider",
        "builtin",
        "openai",
        "hex-http",
        "elevenlabs",
        "off",
    ]
    .contains(&s.stt.engine.as_str())
    {
        s.stt.engine = "provider".into();
    }
    if ![
        "provider",
        "mistral",
        "openai",
        "xai",
        "elevenlabs",
        "browser",
        "off",
    ]
    .contains(&s.tts.engine.as_str())
    {
        s.tts.engine = "provider".into();
    }
    for field in [
        &mut s.stt.base_url,
        &mut s.stt.model,
        &mut s.stt.language,
        &mut s.tts.base_url,
        &mut s.tts.model,
        &mut s.tts.voice,
        &mut s.tts.instructions,
    ] {
        *field = field.trim().to_string();
    }
    s.tts.instructions = crate::support::text::clip(
        std::mem::take(&mut s.tts.instructions),
        crate::chat::realtime_speech::MAX_INSTRUCTIONS,
    );
    s.stt.base_url = s.stt.base_url.trim_end_matches('/').to_string();
    s.tts.base_url = s.tts.base_url.trim_end_matches('/').to_string();
    s.stt.language = crate::support::text::clip(s.stt.language.to_lowercase(), 5);
    if !(0.25..=4.0).contains(&s.tts.speed) {
        s.tts.speed = 1.0;
    }
    replace_retired(&mut s.tts);
    replace_retired_stt(&mut s.stt);
    s
}

/// Voices an engine offers, for the settings page: listed by the service where it can, else
/// the well-known ones.
pub(in crate::chat) fn known_voices(engine: &str) -> Vec<(String, String)> {
    let names: &[&str] = match engine {
        // `marin` and `cedar` first: OpenAI's best, and the only ones its realtime voice adds.
        "openai" | "provider" => &[
            "marin", "cedar", "alloy", "ash", "ballad", "coral", "echo", "fable", "nova", "onyx",
            "sage", "shimmer", "verse",
        ],
        "xai" => &["eve", "ara", "rex", "sal", "leo"],
        _ => &[],
    };
    names
        .iter()
        .map(|n| (n.to_string(), n.to_string()))
        .collect()
}

fn mime_of(audio: &[u8]) -> &'static str {
    match audio {
        [b'R', b'I', b'F', b'F', ..] => "audio/wav",
        [b'O', b'g', b'g', b'S', ..] => "audio/ogg",
        [b'f', b'L', b'a', b'C', ..] => "audio/flac",
        _ => "audio/mpeg",
    }
}

/// Asks the egress gate before speech leaves for `engine` at `base_url` (Privado).
fn speech_gate(
    config_dir: &Path,
    engine: &str,
    base_url: &str,
    op: crate::chat::egress::receipt::Operation,
) -> Result<(), ChatError> {
    match speech_address(engine, base_url) {
        Some(url) => op.check(config_dir, url),
        None => Ok(()),
    }
}

/// The provider's voice that would get an answer's text although the person never chose it:
/// neither as the voice model of their providers nor when asked. Nothing is sent to it.
pub(in crate::chat) fn unasked_voice(config_dir: &Path, settings: &TtsSettings) -> Option<String> {
    if settings.engine != "provider" {
        return None;
    }
    let file = crate::chat::providers::load(config_dir);
    let reference = crate::chat::media::voice_model(&file)?;
    (!crate::chat::media::chose_voice_model(&file) && settings.send_to != reference)
        .then_some(reference)
}

/// A client of the speech service at `base`, which asks the gate before each request.
fn http(config_dir: &Path, base: &str) -> Result<egress::Client, ChatError> {
    let pass = Pass::new(config_dir, Purpose::Speech);
    pass.client(base, std::time::Duration::from_secs(120))
}

/// The client of rig's requests to the speech service at `base`, and the text of its `key`.
fn speech_client(
    config_dir: &Path,
    base: &str,
    key: Option<&Key>,
) -> Result<(rig_core::http_client::DynHttpClient, String), ChatError> {
    let pass = Pass::new(config_dir, Purpose::Speech);
    match key {
        Some(key) => Ok((pass.carrying(key).rig(base)?, key.open(base)?.to_string())),
        None => Ok((pass.rig(base)?, String::new())),
    }
}

/// Reads `text` (already prose) aloud with the chosen engine. `Ok(None)` means the page speaks it
/// itself (the `browser` engine). `ui_language` is the interface's, for a realtime voice's accent.
pub(in crate::chat) async fn speak(
    config_dir: &Path,
    text: &str,
    settings: &TtsSettings,
    ui_language: Option<&str>,
) -> Result<Option<(Vec<u8>, String)>, ChatError> {
    let speed = (settings.speed - 1.0).abs() > f32::EPSILON;
    let instructions =
        crate::chat::realtime_speech::instructions(ui_language, &settings.instructions);
    speech_gate(
        config_dir,
        &settings.engine,
        &settings.base_url,
        crate::chat::egress::receipt::Operation::Speak,
    )?;
    let audio = match settings.engine.as_str() {
        "off" => {
            return Err(ChatError::Invalid(
                "Read aloud is off in Settings → Voice.".into(),
            ))
        }
        "browser" => return Ok(None),
        "mistral" => mistral::speak(config_dir, settings, text).await?,
        "provider" => {
            if let Some(to) = unasked_voice(config_dir, settings) {
                return Err(ChatError::Invalid(format!(
                    "{to} was not chosen to read aloud. Choose a voice in Settings → Voice."
                )));
            }
            return crate::chat::media::speak(
                config_dir,
                text,
                &settings.voice,
                settings.speed,
                &instructions,
            )
            .await
            .map(Some);
        }
        "openai" | "xai" => {
            let xai = settings.engine == "xai";
            let address = speech_address(&settings.engine, &settings.base_url);
            let address = address.unwrap_or_default();
            let key = Key::saved(TTS_SECRET, address).await?;
            let (http, text_of_key) = speech_client(config_dir, address, key.as_ref())?;
            let mut config = OpenAIConfig::with_key(
                if xai {
                    &xai::DIALECT
                } else {
                    &dialects::OPENAI
                },
                text_of_key,
            );
            if !settings.base_url.is_empty() {
                config = config.with_base_url(if xai {
                    crate::chat::providers::normalize_base_url("xai", &settings.base_url)
                } else {
                    settings.base_url.clone()
                });
            } else if !xai {
                return Err(ChatError::Invalid(
                    "Set the text-to-speech server's base URL in Settings → Voice.".into(),
                ));
            }
            let model = model_for(settings).ok_or_else(|| {
                ChatError::Invalid("Set the text-to-speech model in Settings → Voice.".into())
            })?;
            if !xai && crate::chat::realtime_speech::is_realtime(&model) {
                return crate::chat::realtime_speech::speak(
                    &Pass::new(config_dir, Purpose::Speech),
                    &crate::chat::realtime_speech::Reading {
                        base_url: &settings.base_url,
                        key: key.as_ref(),
                        model: &model,
                        voice: &settings.voice,
                        speed: settings.speed,
                        instructions: &instructions,
                    },
                    text,
                )
                .await
                .map(|audio| Some((audio, "audio/wav".into())));
            }
            let voice = if settings.voice.is_empty() {
                if xai {
                    "eve"
                } else {
                    "alloy"
                }
            } else {
                settings.voice.as_str()
            };
            let mut request = AudioGenerationRequestBuilder::new(text, voice);
            if speed && !xai {
                request = request.speed(settings.speed);
            }
            config
                .connect(http)
                .audio_generation(model)
                .call(request.build())
                .await
                .map_err(ChatError::internal)?
                .audio
        }
        "elevenlabs" => elevenlabs_speech(config_dir, text, settings).await?,
        other => {
            return Err(ChatError::Invalid(format!(
                "Unknown text-to-speech engine `{other}`."
            )))
        }
    };
    if audio.is_empty() {
        return Err(ChatError::Invalid(
            "The voice service sent back no audio.".into(),
        ));
    }
    let mime = mime_of(&audio).to_string();
    Ok(Some((audio, mime)))
}

/// The model for the `openai` and `xai` engines. Nothing is guessed for an OpenAI-compatible
/// server other than OpenAI's own: each serves its own models, so a missing one is asked for.
fn model_for(settings: &TtsSettings) -> Option<String> {
    if !settings.model.is_empty() {
        Some(settings.model.clone())
    } else if settings.engine == "xai" {
        Some("grok-tts".into())
    } else if is_openai(&settings.base_url) {
        Some(crate::chat::realtime_speech::DEFAULT_MODEL.into())
    } else {
        None
    }
}

/// ElevenLabs, called directly (rig has no ElevenLabs model); returns MP3.
async fn elevenlabs_speech(
    config_dir: &Path,
    text: &str,
    settings: &TtsSettings,
) -> Result<Vec<u8>, ChatError> {
    let base = if settings.base_url.is_empty() {
        ELEVENLABS
    } else {
        settings.base_url.as_str()
    };
    let key = Key::saved(TTS_SECRET, base).await?.ok_or_else(|| {
        ChatError::Invalid("Add your ElevenLabs API key in Settings → Voice.".into())
    })?;
    if settings.voice.is_empty() {
        return Err(ChatError::Invalid(
            "Choose an ElevenLabs voice in Settings → Voice.".into(),
        ));
    }
    let model = if settings.model.is_empty() {
        "eleven_multilingual_v2"
    } else {
        settings.model.as_str()
    };
    let mut body = json!({ "text": text, "model_id": model });
    if (settings.speed - 1.0).abs() > f32::EPSILON {
        body["voice_settings"] = json!({ "speed": settings.speed.clamp(0.7, 1.2) });
    }
    let response = http(config_dir, base)?
        .post(format!(
            "{base}/v1/text-to-speech/{}?output_format=mp3_44100_128",
            settings.voice
        ))
        .key("xi-api-key", "", &key)
        .json(&body)
        .send()
        .await?;
    if !response.status().is_success() {
        return Err(ChatError::Invalid(format!(
            "ElevenLabs: {}",
            response
                .text()
                .await
                .unwrap_or_default()
                .chars()
                .take(300)
                .collect::<String>()
        )));
    }
    Ok(response
        .bytes()
        .await
        .map_err(ChatError::internal)?
        .to_vec())
}

/// Only show the origin, never credentials, path or query. Use the same provider snapshot
/// for the approval check and the request, even if settings change during a file read.
pub(in crate::chat) fn attachment_destination(
    stt: &SttSettings,
    file: &crate::chat::providers::ProvidersFile,
) -> Option<String> {
    let (label, address) = if stt.engine == "mistral" {
        (
            format!("mistral/{}", stt.mistral_model),
            mistral::ROOT.to_owned(),
        )
    } else if stt.engine == "provider" {
        let model = crate::chat::media::speech_model(file)?;
        let (vendor, _) = crate::chat::providers::split_reference(&model)?;
        let base = super::media::destination(file, vendor);
        (model, base)
    } else {
        (
            stt.engine.clone(),
            speech_address(&stt.engine, &stt.base_url)?.to_owned(),
        )
    };
    if crate::chat::egress::on_this_computer(&address) {
        return None;
    }
    Some(match url::Url::parse(&address) {
        Ok(url) => format!("{label} · {}", url.origin().ascii_serialization()),
        Err(_) => label,
    })
}

/// Transcribes recorded speech with the chosen engine. `live` marks a guess made while the
/// speaker is still talking (`live.ts` in the page), which the built-in Whisper answers faster.
pub(in crate::chat) async fn transcribe(
    config_dir: &Path,
    audio: Vec<u8>,
    file_name: &str,
    settings: &SttSettings,
    live: bool,
    attachment: Option<&str>,
) -> Result<String, ChatError> {
    let file = if matches!(settings.engine.as_str(), "provider" | "mistral") {
        crate::chat::providers::load(config_dir)
    } else {
        Default::default()
    };
    if let Some(approved) = attachment {
        let destination = attachment_destination(settings, &file);
        if let Some(dest) = destination.filter(|dest| dest != approved) {
            // What may not leave at all says so: nobody was asked where it may go.
            let origin = dest.rsplit(" · ").next().unwrap_or(&dest);
            Pass::new(config_dir, Purpose::Speech).check(origin)?;
            return Err(ChatError::Invalid(
                "Transcription destination changed. Review the attachment and try again.".into(),
            ));
        }
    }
    speech_gate(
        config_dir,
        &settings.engine,
        &settings.base_url,
        crate::chat::egress::receipt::Operation::Transcribe,
    )?;
    match settings.engine.as_str() {
        "mistral" if !live && attachment.is_some() => {
            mistral::transcribe(config_dir, &file, settings, audio, file_name).await
        }
        "mistral" => Err(mistral::failure()),
        "off" => Err(ChatError::Invalid(
            "Voice input is off in Settings → Voice.".into(),
        )),
        "provider" => crate::chat::media::transcribe(config_dir, audio, file_name, &file).await,
        "builtin" => builtin(config_dir, audio, settings, live, "").await,
        "hex-http" => hex_http::transcribe(config_dir, settings, audio).await,
        "openai" => {
            if settings.base_url.is_empty() {
                return Err(ChatError::Invalid(
                    "Set the speech-to-text server's base URL in Settings → Voice.".into(),
                ));
            }
            let key = Key::saved(STT_SECRET, &settings.base_url).await?;
            let (http, key) = speech_client(config_dir, &settings.base_url, key.as_ref())?;
            let config = OpenAIConfig::with_key(&dialects::OPENAI, key)
                .with_base_url(settings.base_url.clone());
            let model = stt_model_for(settings).ok_or_else(|| {
                ChatError::Invalid("Set the speech-to-text model in Settings → Voice.".into())
            })?;
            let mut request =
                TranscriptionRequestBuilder::new(audio).filename(Some(file_name.to_string()));
            if !settings.language.is_empty() {
                request = request.language(settings.language.clone());
            }
            let response = config
                .connect(http)
                .transcription(model)
                .call(request.build())
                .await
                .map_err(|e| ChatError::Internal(egress::rig_reason(&e)))?;
            Ok(response.text.trim().to_string())
        }
        "elevenlabs" => {
            let base = if settings.base_url.is_empty() {
                ELEVENLABS
            } else {
                settings.base_url.as_str()
            };
            let key = Key::saved(STT_SECRET, base).await?.ok_or_else(|| {
                ChatError::Invalid("Add your ElevenLabs API key in Settings → Voice.".into())
            })?;
            let model = if settings.model.is_empty() {
                "scribe_v1"
            } else {
                settings.model.as_str()
            };
            let mut form = reqwest::multipart::Form::new()
                .text("model_id", model.to_string())
                .part(
                    "file",
                    reqwest::multipart::Part::bytes(audio).file_name(file_name.to_string()),
                );
            if !settings.language.is_empty() {
                form = form.text("language_code", settings.language.clone());
            }
            let response = http(config_dir, base)?
                .post(format!("{base}/v1/speech-to-text"))
                .key("xi-api-key", "", &key)
                .multipart(form)
                .send()
                .await?;
            let status = response.status();
            let body: Value = response.json().await.map_err(ChatError::internal)?;
            if !status.is_success() {
                return Err(ChatError::Invalid(format!(
                    "ElevenLabs: {}",
                    crate::support::text::clip(body.to_string(), 300)
                )));
            }
            Ok(body
                .get("text")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .trim()
                .to_string())
        }
        other => Err(ChatError::Invalid(format!(
            "Unknown speech-to-text engine `{other}`."
        ))),
    }
}

/// A pending preview must never follow a settings change onto a remote endpoint.
pub(in crate::chat) async fn dictate(
    dir: &Path,
    audio: Vec<u8>,
    file: &str,
    settings: &SttSettings,
    (live, local_only): (bool, bool),
    history: &str,
    attachment: Option<&str>,
) -> Result<String, ChatError> {
    if settings.engine == "builtin" {
        return builtin(dir, audio, settings, live, history).await;
    }
    if matches!(settings.engine.as_str(), "off" | "hex-http") {
        return transcribe(dir, audio, file, settings, live, attachment).await;
    }
    let fallback = SttSettings {
        model: String::new(),
        ..settings.clone()
    };
    let local = || builtin(dir, audio.clone(), &fallback, live, history);
    if local_only
        || (live && !live_capable(settings))
        || (settings.engine == "mistral" && attachment.is_none())
    {
        return local().await;
    }
    if settings.engine == "mistral" {
        return transcribe(dir, audio, file, settings, live, attachment).await;
    }
    let result = transcribe(dir, audio.clone(), file, settings, live, attachment).await;
    recover(result, local).await
}

async fn recover(
    result: Result<String, ChatError>,
    local: impl AsyncFnOnce() -> Result<String, ChatError>,
) -> Result<String, ChatError> {
    match result {
        Ok(text) => Ok(text),
        Err(original) if refused(&original) => local().await,
        Err(original) => local().await.or(Err(original)),
    }
}

#[cfg(test)]
#[tokio::test]
async fn failed_provider_retries_locally_once() {
    let failed = Err(ChatError::Invalid("provider error".into()));
    assert_eq!(
        recover(failed, async || Ok("Bom dia".into()))
            .await
            .unwrap(),
        "Bom dia"
    );
    assert_eq!(
        recover(Ok("Olá".into()), async || panic!("duplicate recognition"))
            .await
            .unwrap(),
        "Olá"
    );
    // Speech that may not leave: what went wrong here is what counts, and elsewhere as before.
    let here = || ChatError::Invalid("no model".into());
    for (why, said) in [
        (egress::CONTENT_STAYS, "no model"),
        ("[privado-blocked:speech] x", "no model"),
        ("provider error", "provider error"),
    ] {
        let refused = || Err(ChatError::Invalid(why.into()));
        let heard = recover(refused(), async || Ok("Bom dia".into())).await;
        assert_eq!(heard.unwrap(), "Bom dia");
        let failed = recover(refused(), async || Err(here())).await.unwrap_err();
        assert_eq!(failed.to_string(), said);
    }
}

/// Dictation and voice use the same local selection and never fall through to a provider.
async fn builtin(
    config_dir: &Path,
    audio: Vec<u8>,
    settings: &SttSettings,
    live: bool,
    history: &str,
) -> Result<String, ChatError> {
    use crate::chat::local_models as models;
    let root = models::root()?;
    let history = history.to_owned();
    let language = models::speech_language(
        &settings.language,
        &crate::chat::ui_language::shown_code(config_dir),
    );
    let settings = settings.clone();
    tokio::task::spawn_blocking(move || {
        let samples = crate::chat::local_models::audio_samples(&audio)?;
        models::dictate(&root, &settings, &samples, &language, live, &history).map(|(text, _)| text)
    })
    .await
    .map_err(ChatError::internal)?
}

/// ElevenLabs voices on the user's account, as (id, name).
pub(in crate::chat) async fn elevenlabs_voices(
    config_dir: &Path,
    base_url: &str,
) -> Result<Vec<(String, String)>, ChatError> {
    let base = if base_url.is_empty() {
        ELEVENLABS
    } else {
        base_url
    };
    crate::chat::egress::receipt::Operation::Voices.check(config_dir, base)?;
    let key = Key::saved(TTS_SECRET, base)
        .await?
        .ok_or_else(|| ChatError::Invalid("Add your ElevenLabs API key first.".into()))?;
    let body: Value = http(config_dir, base)?
        .get(format!("{base}/v1/voices"))
        .key("xi-api-key", "", &key)
        .send()
        .await?
        .json()
        .await
        .map_err(ChatError::internal)?;
    Ok(body
        .get("voices")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|v| {
            Some((
                v.get("voice_id")?.as_str()?.to_string(),
                v.get("name")?.as_str()?.to_string(),
            ))
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn attachment_destination_requires_matching_approval_before_egress() {
        let dir = tempfile::tempdir().unwrap();
        let file = Default::default();
        let stt = openai_stt("https://example.invalid/path?query", "test");
        assert_eq!(
            attachment_destination(&stt, &file).as_deref(),
            Some("openai · https://example.invalid")
        );
        for approval in ["", "openai · https://other.invalid"] {
            let error = transcribe(dir.path(), vec![], "test.wav", &stt, false, Some(approval))
                .await
                .unwrap_err();
            assert!(error.to_string().contains("destination changed"));
        }
        assert_eq!(
            attachment_destination(&openai_stt("http://localhost", "test"), &file),
            None
        );
    }

    #[test]
    fn speech_preferences_survive_restart() {
        let dir = tempfile::tempdir().unwrap();
        let mut settings = AudioSettings::default();
        settings.stt.engine = "builtin".into();
        assert!(settings.stt.load_at_start);
        assert_eq!(settings.stt.idle_minutes, 10);
        settings.stt.load_at_start = false;
        settings.stt.idle_minutes = 0;
        settings.stt.device = crate::chat::local_models::SpeechDevice::Npu;
        settings.stt.model = "parakeet-v3-int8".into();
        save(dir.path(), &normalize(settings.clone())).unwrap();
        assert_eq!(load(dir.path()).stt, settings.stt);
    }

    /// Privado: cloud speech is refused before a key is read or a byte sent, both ways; the
    /// built-in Whisper and a server on this computer are not the gate's to refuse.
    #[tokio::test]
    async fn privado_keeps_speech_on_this_computer() {
        let dir = crate::chat::egress::private_folder(true);
        let stt = SttSettings {
            device: Default::default(),
            engine: "elevenlabs".into(),
            base_url: String::new(),
            model: String::new(),
            language: String::new(),
            auto_send: false,
            load_at_start: true,
            idle_minutes: 10,
            has_key: true,
            ..SttSettings::default()
        };
        let e = transcribe(dir.path(), vec![0; 8], "a.wav", &stt, false, None)
            .await
            .unwrap_err();
        assert!(e.to_string().starts_with("[privado-blocked:speech]"), "{e}");
        let tts = TtsSettings {
            engine: "openai".into(),
            base_url: "https://api.openai.com/v1".into(),
            ..TtsSettings::default()
        };
        let e = speak(dir.path(), "hello", &tts, None).await.unwrap_err();
        assert!(e.to_string().starts_with("[privado-blocked:speech]"), "{e}");
        use crate::chat::egress::receipt::Operation;
        assert!(speech_gate(
            dir.path(),
            "openai",
            "http://127.0.0.1:8000/v1",
            Operation::Speak
        )
        .is_ok());
        assert!(speech_gate(dir.path(), "builtin", "", Operation::Transcribe).is_ok());
    }

    #[test]
    fn live_transcripts_use_only_engines_on_this_computer() {
        let stt = |engine: &str, base_url: &str| SttSettings {
            engine: engine.into(),
            base_url: base_url.into(),
            ..SttSettings::default()
        };
        assert!(live_capable(&stt("builtin", "")));
        assert!(live_capable(&stt("openai", "http://localhost:8000/v1")));
        assert!(live_capable(&stt("openai", "http://127.0.0.1")));
        assert!(live_capable(&stt("openai", "http://[::1]:9000/v1")));
        assert!(!live_capable(&stt("openai", "https://api.openai.com/v1")));
        assert!(!live_capable(&stt(
            "openai",
            "http://localhost.evil.example/v1"
        )));
        assert!(!live_capable(&stt("provider", "")) && !live_capable(&stt("elevenlabs", "")));
    }

    #[test]
    fn settings_are_normalized_and_saved() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(load(dir.path()), AudioSettings::default());
        let mut s = AudioSettings::default();
        s.stt.engine = "whisper-local".into();
        s.stt.base_url = " http://localhost:8000/v1/ ".into();
        s.stt.language = "PT".into();
        s.tts.engine = "elevenlabs".into();
        s.tts.speed = 9.0;
        let s = normalize(s);
        let mut hex = AudioSettings::default();
        hex.stt.engine = "hex".into();
        assert_eq!(
            normalize(hex).stt.engine,
            "provider",
            "Hex is no longer an engine"
        );
        assert_eq!(s.stt.engine, "provider", "unknown engines fall back");
        assert_eq!(s.stt.base_url, "http://localhost:8000/v1");
        assert_eq!(s.stt.language, "pt");
        assert_eq!(s.tts.engine, "elevenlabs");
        assert_eq!(s.tts.speed, 1.0);
        save(dir.path(), &s).unwrap();
        assert_eq!(load(dir.path()), s);
        assert!(known_voices("openai").iter().any(|(id, _)| id == "nova"));
        assert_eq!(known_voices("provider")[0].0, "marin");
        assert_eq!(mime_of(b"RIFF...."), "audio/wav");
    }

    #[test]
    fn a_stored_hex_engine_reads_as_the_built_in_whisper() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = AudioSettings::default();
        s.stt.engine = "hex".into();
        s.stt.model = "parakeet-tdt-0.6b-v3".into();
        AUDIO_FILE.save(dir.path(), &s).unwrap();
        let read = load(dir.path());
        assert_eq!(read.stt.engine, "builtin", "speech stays on this computer");
        assert_eq!(read.stt.model, "", "Hex's model means nothing to Whisper");
        assert!(live_capable(&read.stt));
    }

    fn openai_tts(base_url: &str, model: &str) -> TtsSettings {
        TtsSettings {
            engine: "openai".into(),
            base_url: base_url.into(),
            model: model.into(),
            ..TtsSettings::default()
        }
    }

    /// R7.0: a saved retired model moves to its successor, on load and on save, except where a
    /// local server uses the old name as an alias; the person's own choice stays.
    #[test]
    fn a_saved_retired_model_moves_to_its_successor() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = AudioSettings {
            tts: openai_tts("https://api.openai.com/v1", "tts-1"),
            ..AudioSettings::default()
        };
        AUDIO_FILE.save(dir.path(), &s).unwrap();
        assert_eq!(load(dir.path()).tts.model, "gpt-realtime-2.1-mini");
        for retired in ["tts-1-hd", "gpt-4o-mini-tts", "gpt-4o-mini-tts-2025-03-20"] {
            s.tts = openai_tts("https://gateway.example/v1", retired);
            assert_eq!(
                normalize(s.clone()).tts.model,
                "gpt-realtime-2.1-mini",
                "{retired}"
            );
        }
        for (base, model) in [
            ("http://localhost:8880/v1", "tts-1"),
            ("http://127.0.0.1:8000/v1", "gpt-4o-mini-tts"),
            ("https://api.openai.com/v1", "gpt-realtime-2.1"),
            ("http://localhost:8880/v1", "kokoro"),
        ] {
            s.tts = openai_tts(base, model);
            assert_eq!(normalize(s.clone()).tts.model, model, "{base} {model}");
        }
    }

    fn openai_stt(base_url: &str, model: &str) -> SttSettings {
        SttSettings {
            engine: "openai".into(),
            base_url: base_url.into(),
            model: model.into(),
            ..SttSettings::default()
        }
    }

    /// A saved speech-to-text model OpenAI retires on 2027-02-26 moves to `gpt-transcribe`, on
    /// load and on save; on a server on this computer `whisper-1` is an alias and stays.
    #[test]
    fn a_saved_retired_transcription_model_moves_to_its_successor() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = AudioSettings {
            stt: openai_stt("https://api.openai.com/v1", "whisper-1"),
            ..AudioSettings::default()
        };
        AUDIO_FILE.save(dir.path(), &s).unwrap();
        assert_eq!(load(dir.path()).stt.model, "gpt-transcribe");
        for retired in ["gpt-4o-transcribe", "gpt-4o-mini-transcribe-2025-12-15"] {
            s.stt = openai_stt("https://gateway.example/v1", retired);
            assert_eq!(
                normalize(s.clone()).stt.model,
                "gpt-transcribe",
                "{retired}"
            );
        }
        for (base, model) in [
            ("http://localhost:8000/v1", "whisper-1"),
            ("http://127.0.0.1:8000/v1", "gpt-4o-mini-transcribe"),
            ("https://api.groq.com/openai/v1", "whisper-large-v3-turbo"),
        ] {
            s.stt = openai_stt(base, model);
            assert_eq!(normalize(s.clone()).stt.model, model, "{base} {model}");
        }
    }

    /// The speech-to-text model is filled in at OpenAI, kept as the `whisper-1` alias on this
    /// computer, and asked for anywhere else.
    #[test]
    fn the_transcription_model_is_filled_in_only_where_it_is_known() {
        assert_eq!(
            stt_model_for(&openai_stt("https://api.openai.com/v1", "")).as_deref(),
            Some("gpt-transcribe")
        );
        assert_eq!(
            stt_model_for(&openai_stt("http://localhost:8000/v1", "")).as_deref(),
            Some("whisper-1")
        );
        assert_eq!(
            stt_model_for(&openai_stt("https://gateway.example/v1", "")),
            None
        );
        assert_eq!(
            stt_model_for(&openai_stt("https://gateway.example/v1", "voxtral")).as_deref(),
            Some("voxtral")
        );
    }

    /// R7.0: the default model where the app fills one in, and nowhere else.
    #[test]
    fn the_default_model_is_filled_in_only_at_openai() {
        assert_eq!(
            model_for(&openai_tts("https://api.openai.com/v1", "")).as_deref(),
            Some("gpt-realtime-2.1-mini")
        );
        assert_eq!(model_for(&openai_tts("http://localhost:8880/v1", "")), None);
        assert_eq!(
            model_for(&openai_tts("https://api.openai.com.evil.example/v1", "")),
            None
        );
        assert_eq!(
            model_for(&openai_tts("http://localhost:8880/v1", "kokoro")).as_deref(),
            Some("kokoro")
        );
        let xai = TtsSettings {
            engine: "xai".into(),
            ..TtsSettings::default()
        };
        assert_eq!(model_for(&xai).as_deref(), Some("grok-tts"));
    }

    #[test]
    fn voice_instructions_are_trimmed_and_capped() {
        let s = normalize(AudioSettings {
            tts: TtsSettings {
                instructions: format!("  {}  ", "a".repeat(2000)),
                ..TtsSettings::default()
            },
            ..AudioSettings::default()
        });
        assert_eq!(
            s.tts.instructions.chars().count(),
            crate::chat::realtime_speech::MAX_INSTRUCTIONS
        );
    }
}
