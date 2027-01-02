//! Explicit use of the Mistral chat connection. Never use an independent audio URL or key.
use super::{egress, http, ChatError, Key, Path, SttSettings, TtsSettings};
use crate::chat::{
    egress::receipt::Operation,
    providers::{self, ProvidersFile},
};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use reqwest::multipart::{Form, Part};
use serde_json::{json, Value};
use std::collections::HashSet;

pub(super) const ROOT: &str = "https://api.mistral.ai";
const MAX_AUDIO: usize = 25 * 1024 * 1024;

pub(super) fn failure() -> ChatError {
    ChatError::Invalid("Check your Mistral connection and voice settings.".into())
}

fn configured(file: &ProvidersFile) -> bool {
    file.providers.get("mistral").is_some_and(|s| {
        let address = providers::address_of("mistral", s);
        s.enabled
            && s.has_key
            && matches!(
                address.trim_end_matches('/'),
                ROOT | "https://api.mistral.ai/v1"
            )
    })
}

pub(in crate::chat) fn models(file: &ProvidersFile, speech: bool) -> Vec<String> {
    if !configured(file) {
        return vec![];
    }
    let Some(inventory) = providers::mistral::inventory(file) else {
        return vec![];
    };
    let (role, preferred) = if speech {
        ("audio_speech", "voxtral-mini-tts-3-1")
    } else {
        ("audio_transcription", "voxtral-mini-transcribe-3-1")
    };
    let mut ids = Vec::new();
    for model in &inventory.models {
        if !model.supports(role)
            || model.id.contains("realtime")
            || model.aliases.iter().any(|id| id.contains("realtime"))
        {
            continue;
        }
        if model.id == preferred || model.aliases.iter().any(|a| a == preferred) {
            ids.insert(0, model.id.clone());
        } else {
            ids.push(model.id.clone());
        }
    }
    ids
}

struct Connection<'a> {
    root: &'a str,
    client: egress::Client,
    key: Key,
}

async fn connect(dir: &Path, op: Operation) -> Result<Connection<'static>, ChatError> {
    op.check(dir, ROOT)?;
    let key = Key::saved(&providers::secret_name("mistral"), ROOT)
        .await?
        .ok_or_else(failure)?;
    Ok(Connection {
        root: ROOT,
        client: http(dir, ROOT)?.direct(),
        key,
    })
}

pub(in crate::chat) async fn voices(dir: &Path) -> Result<Vec<(String, String)>, ChatError> {
    if models(&providers::load(dir), true).is_empty() {
        return Err(failure());
    }
    connect(dir, Operation::Voices).await?.presets().await
}

pub(super) async fn speak(
    dir: &Path,
    settings: &TtsSettings,
    text: &str,
) -> Result<Vec<u8>, ChatError> {
    if !models(&providers::load(dir), true).contains(&settings.mistral_model)
        || settings.mistral_voice.is_empty()
    {
        return Err(failure());
    }
    let connection = connect(dir, Operation::Voices).await?;
    if !connection
        .presets()
        .await?
        .iter()
        .any(|(id, _)| id == &settings.mistral_voice)
    {
        return Err(failure());
    }
    Operation::Speak.check(dir, ROOT)?;
    connection
        .speech(&settings.mistral_model, &settings.mistral_voice, text)
        .await
}

pub(super) async fn transcribe(
    dir: &Path,
    file: &ProvidersFile,
    settings: &SttSettings,
    audio: Vec<u8>,
    name: &str,
) -> Result<String, ChatError> {
    if !models(file, false).contains(&settings.mistral_model) {
        return Err(failure());
    }
    connect(dir, Operation::Transcribe)
        .await?
        .recording(&settings.mistral_model, &settings.language, audio, name)
        .await
}

async fn response(request: egress::Request, limit: usize) -> Result<(String, Vec<u8>), ChatError> {
    let mut res = request.send().await.map_err(egress::Failed::without_url)?;
    if !res.status().is_success() || res.content_length().is_some_and(|n| n > limit as u64) {
        return Err(failure());
    }
    let mime = res
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    let mut body = Vec::new();
    while let Some(chunk) = res.chunk().await.map_err(|_| failure())? {
        if chunk.len() > limit - body.len() {
            return Err(failure());
        }
        body.extend_from_slice(&chunk);
    }
    Ok((mime, body))
}

async fn metadata(request: egress::Request) -> Result<Value, ChatError> {
    let (_, body) = response(request, 2 * 1024 * 1024).await?;
    serde_json::from_slice(&body).map_err(|_| failure())
}

impl Connection<'_> {
    async fn presets(&self) -> Result<Vec<(String, String)>, ChatError> {
        let mut tokens = HashSet::new();
        let mut ids = HashSet::new();
        let mut result = Vec::new();
        let mut token = String::new();
        for _ in 0..20 {
            let mut request = self
                .client
                .get(format!("{}/v2/audio/voices", self.root))
                .bearer(&self.key)
                .query(&[("type", "preset"), ("page_size", "50")]);
            if !token.is_empty() {
                request = request.query(&[("page_token", &token)]);
            }
            let page = metadata(request).await?;
            for item in page["data"].as_array().ok_or_else(failure)? {
                if item["type"] != "preset" {
                    continue;
                }
                let Some(id) = item["slug"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .or_else(|| item["id"].as_str())
                else {
                    continue;
                };
                if id.is_empty() || !ids.insert(id.to_owned()) {
                    continue;
                }
                let name = item["name"].as_str().unwrap_or(id);
                let languages = item["languages"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(", ");
                let label = if languages.is_empty() {
                    name.to_owned()
                } else {
                    format!("{name} — {languages}")
                };
                result.push((id.to_owned(), label));
            }
            match &page["next_page_token"] {
                Value::Null => return Ok(result),
                Value::String(next) if next.is_empty() => return Ok(result),
                Value::String(next) if next.len() <= 4096 && tokens.insert(next.clone()) => {
                    token.clone_from(next)
                }
                _ => return Err(failure()),
            }
        }
        Err(failure())
    }

    async fn recording(
        &self,
        model: &str,
        language: &str,
        audio: Vec<u8>,
        name: &str,
    ) -> Result<String, ChatError> {
        if audio.is_empty() || audio.len() > MAX_AUDIO {
            return Err(failure());
        }
        let mut form = Form::new()
            .text("model", model.to_owned())
            .part("file", Part::bytes(audio).file_name(name.to_owned()));
        if !matches!(language, "" | "auto") {
            form = form.text("language", language.to_owned());
        }
        let data = metadata(
            self.client
                .post(format!("{}/v1/audio/transcriptions", self.root))
                .bearer(&self.key)
                .multipart(form),
        )
        .await?;
        data["text"]
            .as_str()
            .map(|t| t.trim().to_owned())
            .ok_or_else(failure)
    }

    async fn speech(&self, model: &str, voice: &str, text: &str) -> Result<Vec<u8>, ChatError> {
        let request = self
            .client
            .post(format!("{}/v1/audio/speech", self.root))
            .bearer(&self.key)
            .json(&json!({"model":model, "input":text, "voice_id":voice, "response_format":"mp3"}));
        let (mime, body) = response(request, MAX_AUDIO.div_ceil(3) * 4 + 65536).await?;
        decode(&mime, body, MAX_AUDIO)
    }
}

fn decode(mime: &str, body: Vec<u8>, limit: usize) -> Result<Vec<u8>, ChatError> {
    let audio = match mime {
        "application/json" => {
            #[derive(serde::Deserialize)]
            struct Envelope {
                audio_data: String,
            }
            let data: Envelope = serde_json::from_slice(&body).map_err(|_| failure())?;
            if data.audio_data.len() > limit.div_ceil(3) * 4 {
                return Err(failure());
            }
            STANDARD.decode(data.audio_data).map_err(|_| failure())?
        }
        "audio/mpeg" | "audio/mp3" | "application/octet-stream" => body,
        _ => return Err(failure()),
    };
    if audio.len() > limit || !mp3_frame(&audio) {
        return Err(failure());
    }
    Ok(audio)
}

// Skip an optional ID3v2 tag and require a complete MPEG Layer III frame.
fn mp3_frame(bytes: &[u8]) -> bool {
    let mut frame = bytes;
    if bytes.starts_with(b"ID3") {
        let Some(size) = bytes.get(6..10) else {
            return false;
        };
        if size.iter().any(|b| b & 128 != 0) {
            return false;
        }
        let len = size.iter().fold(0usize, |n, b| n * 128 + *b as usize);
        frame = bytes.get(10 + len..).unwrap_or_default();
    }
    let [0xff, flags, rate, _, ..] = *frame else {
        return false;
    };
    let version = (flags >> 3) & 3;
    let index = (rate >> 4) as usize;
    let sample = ((rate >> 2) & 3) as usize;
    if flags & 0xe6 != 0xe2 || version == 1 || index == 0 || index == 15 || sample == 3 {
        return false;
    }
    let bitrate = if version == 3 {
        [
            0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320,
        ][index]
    } else {
        [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160][index]
    };
    let hz = [44100usize, 48000, 32000][sample] >> if version == 0 { 2 } else { 3 - version };
    frame.len()
        >= (if version == 3 { 144000 } else { 72000 }) * bitrate / hz + ((rate >> 1) & 1) as usize
}

#[cfg(test)]
mod tests;
