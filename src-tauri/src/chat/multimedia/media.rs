//! Images and speech: the `generate_image` tool and voice input, through rig's OpenAI-shaped
//! image and transcription models.
//!
//! Each uses a provider the user already set up, with its key and base URL. The model is the
//! one chosen in settings, or a sensible default for the first provider that offers one.

use crate::chat::egress::receipt::Operation;
use crate::chat::error::ChatError;
use std::path::Path;

use rig_core::audio_generation::AudioGenerationRequestBuilder;
use rig_core::image_generation::ImageGenerationRequestBuilder;
use rig_core::providers::openai::wire::{self as dialects, Dialect};
use rig_core::providers::openai::{OpenAI, OpenAIConfig};
use rig_core::providers::xai;
use rig_core::transcription::TranscriptionRequestBuilder;
use serde::Serialize;
use serde_json::{json, Value};

use crate::chat::providers::{self, ProviderSettings, ProvidersFile};
use crate::chat::sandbox::Workspace;
use crate::chat::successors;
use cortex_kernel::tool::{ChatTool, Outcome};

pub const GENERATE_IMAGE: &str = "generate_image";

/// Providers whose image endpoint rig speaks, with the model used when none is chosen. OpenAI's
/// is a successor of the shut-down `gpt-image-1` (`successors`).
const IMAGE_DEFAULTS: &[(&str, &str)] = &[
    ("openai", successors::IMAGE_MODEL),
    ("xai", "grok-imagine-image"),
    ("together", "black-forest-labs/FLUX.1-schnell"),
];
/// Providers that read text aloud, with the model used when none is chosen. OpenAI's is the
/// Realtime model it names as the successor of `tts-1` and `gpt-4o-mini-tts` (R7.0).
const VOICE_DEFAULTS: &[(&str, &str)] = &[
    ("openai", crate::chat::realtime_speech::DEFAULT_MODEL),
    ("xai", "grok-tts"),
];

/// Providers with a speech-to-text endpoint, with the model used when none is chosen. OpenAI's
/// is the successor of `whisper-1` and `gpt-4o-mini-transcribe` (`successors`).
const SPEECH_DEFAULTS: &[(&str, &str)] = &[
    ("openai", successors::TRANSCRIBE_MODEL),
    ("groq", "whisper-large-v3-turbo"),
];

/// What settings shows: the models in use, and the providers that could serve each.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaModels {
    pub image_model: Option<String>,
    pub saved_image_model: Option<String>,
    /// What is in use; `saved_…` is only what the person chose.
    pub speech_model: Option<String>,
    pub voice_model: Option<String>,
    pub saved_speech_model: Option<String>,
    pub saved_voice_model: Option<String>,
    pub image_vendors: Vec<String>,
    pub speech_vendors: Vec<String>,
    pub voice_vendors: Vec<String>,
    pub image_server: Option<String>,
    pub video_model: Option<String>,
    pub video_vendors: Vec<String>,
}

fn dialect(vendor: &str) -> Option<&'static Dialect> {
    Some(match vendor {
        "openai" => &dialects::OPENAI,
        "xai" => &xai::DIALECT,
        "groq" => &dialects::GROQ,
        "together" => &dialects::TOGETHER,
        _ => return None,
    })
}

/// Whether `vendor` is enabled and has a key (saved, or in the environment).
pub(crate) fn usable(file: &ProvidersFile, vendor: &str) -> bool {
    file.providers
        .get(vendor)
        .is_some_and(|s| s.enabled && (s.has_key || providers::env_key_for(vendor, s).is_some()))
}

fn pick(
    file: &ProvidersFile,
    chosen: Option<&String>,
    defaults: &[(&str, &str)],
) -> Option<String> {
    if let Some(chosen) = chosen.filter(|c| !c.trim().is_empty()) {
        let vendor = providers::split_reference(chosen)?.0;
        return (usable(file, vendor) && dialect(vendor).is_some()).then(|| chosen.clone());
    }
    defaults
        .iter()
        .find(|(vendor, _)| usable(file, vendor))
        .map(|(vendor, model)| format!("{vendor}/{model}"))
}

fn catalog_root(file: &ProvidersFile, vendor: &str) -> bool {
    let address = file
        .providers
        .get(vendor)
        .and_then(|s| s.base_url.as_deref());
    providers::api_root(vendor, address)
        .is_some_and(|root| Some(root) == providers::api_root(vendor, None))
}

pub(in crate::chat) fn saved_image_model(file: &ProvidersFile) -> Option<String> {
    let chosen = file.image_model.as_deref()?.trim();
    if chosen.is_empty() {
        return None;
    }
    match providers::split_reference(chosen) {
        Some(("openai", model))
            if successors::is_retired_image(model) && catalog_root(file, "openai") =>
        {
            Some(format!("openai/{}", successors::IMAGE_MODEL))
        }
        _ => Some(chosen.to_owned()),
    }
}

/// A chosen model is bound to its service. Otherwise only the highest-priority usable
/// vendor may supply a default, and only at its catalog root. A compatible chat server
/// implies no image support and must never silently route a prompt to another cloud.
pub(in crate::chat::multimedia) fn image_model(file: &ProvidersFile) -> Option<String> {
    let local = file.image_server.as_ref().filter(|u| !u.trim().is_empty());
    if let Some(chosen) = saved_image_model(file) {
        let (vendor, model) = providers::split_reference(&chosen)?;
        if model.trim().is_empty() {
            return None;
        }
        if chosen.starts_with(SDWEBUI_PREFIX) {
            return local.map(|_| chosen);
        }
        return (usable(file, vendor) && dialect(vendor).is_some()).then_some(chosen);
    }
    IMAGE_DEFAULTS
        .iter()
        .find(|(vendor, _)| usable(file, vendor))
        .filter(|(vendor, _)| !file.image_default_blocked && catalog_root(file, vendor))
        .map(|(vendor, model)| format!("{vendor}/{model}"))
        .or_else(|| local.map(|_| format!("{SDWEBUI_PREFIX}default")))
}

// ---------------------------------------------------------------------------------------------
// A local image server (Open WebUI's and LibreChat's local image generation; on a Mac, Draw
// Things makes images on the device): the AUTOMATIC1111 API that Stable Diffusion WebUI,
// Forge, SD.Next and Draw Things serve. `txt2img` makes an image; `img2img` starts from one.

const SDWEBUI_PREFIX: &str = "sdwebui/";

/// The request body for the AUTOMATIC1111 API.
pub(in crate::chat::multimedia) fn sdwebui_body(
    prompt: &str,
    width: u32,
    height: u32,
    seed: Option<u64>,
    checkpoint: Option<&str>,
    init_image: Option<&str>,
) -> Value {
    let mut body = json!({
        "prompt": prompt,
        "negative_prompt": "blurry, low quality, watermark, text artifacts",
        "width": width,
        "height": height,
        "steps": 25,
        "cfg_scale": 7,
        "seed": seed.map_or(-1i64, |s| s as i64),
        "batch_size": 1,
    });
    if let Some(c) = checkpoint.filter(|c| !c.is_empty() && *c != "default") {
        body["override_settings"] = json!({ "sd_model_checkpoint": c });
    }
    if let Some(img) = init_image {
        body["init_images"] = json!([img]);
        body["denoising_strength"] = json!(0.6);
    }
    body
}

/// Makes one image on the local server; returns its bytes.
pub(in crate::chat::multimedia) async fn sdwebui_image(
    server: &str,
    model: &str,
    prompt: &str,
    width: u32,
    height: u32,
    seed: Option<u64>,
    init_image: Option<&str>,
) -> Result<Vec<u8>, ChatError> {
    use base64::Engine as _;
    let base = server.trim().trim_end_matches('/');
    let endpoint = if init_image.is_some() {
        "img2img"
    } else {
        "txt2img"
    };
    let checkpoint = model.strip_prefix(SDWEBUI_PREFIX);
    let client = crate::support::http::client(base, std::time::Duration::from_secs(600))
        .map_err(ChatError::Invalid)?;
    let response = client
        .post(format!("{base}/sdapi/v1/{endpoint}"))
        .json(&sdwebui_body(
            prompt, width, height, seed, checkpoint, init_image,
        ))
        .send()
        .await
        .map_err(|_| ChatError::Invalid(IMAGE_FAILED.into()))?;
    if !response.status().is_success() {
        return Err(ChatError::Invalid(
            image_failure(Some(response.status().as_u16())).into(),
        ));
    }
    let body: Value = response
        .json()
        .await
        .map_err(|_| ChatError::Invalid(IMAGE_FAILED.into()))?;
    let b64 = body["images"]
        .get(0)
        .and_then(Value::as_str)
        .ok_or_else(|| ChatError::Invalid("The local image server sent back no image.".into()))?;
    // Some servers prefix a data URL.
    let b64 = b64
        .split_once(",")
        .filter(|(head, _)| head.starts_with("data:"))
        .map_or(b64, |(_, rest)| rest);
    base64::engine::general_purpose::STANDARD
        .decode(b64)
        .map_err(ChatError::internal)
}

/// The base64 of a reference image, for img2img.
pub(crate) fn image_b64(image: &rig_core::completion::message::Image) -> Option<String> {
    match &image.data {
        rig_core::completion::message::DocumentSourceKind::Base64(b) => Some(b.clone()),
        _ => None,
    }
}

fn saved_speech_model(file: &ProvidersFile) -> Option<String> {
    file.speech_model.as_deref().map(|m| {
        current_openai(
            file,
            m,
            successors::is_retired_transcription,
            successors::TRANSCRIBE_MODEL,
        )
    })
}

pub(in crate::chat) fn speech_model(file: &ProvidersFile) -> Option<String> {
    pick(file, saved_speech_model(file).as_ref(), SPEECH_DEFAULTS)
}

fn saved_voice_model(file: &ProvidersFile) -> Option<String> {
    file.voice_model.as_deref().map(current_voice_model)
}

pub(in crate::chat) fn voice_model(file: &ProvidersFile) -> Option<String> {
    pick(file, saved_voice_model(file).as_ref(), VOICE_DEFAULTS)
}

/// Whether the voice model in use is one the person saved, not the app's own pick.
pub(in crate::chat) fn chose_voice_model(file: &ProvidersFile) -> bool {
    saved_voice_model(file).is_some_and(|saved| voice_model(file).as_ref() == Some(&saved))
}

/// A saved OpenAI voice model that OpenAI retires on 2027-01-06 read as its successor, so the
/// next save writes the new name (not a migration: the value is replaced where it is read).
fn current_voice_model(reference: &str) -> String {
    match providers::split_reference(reference) {
        Some(("openai", model)) if crate::chat::realtime_speech::is_retired(model) => {
            format!("openai/{}", crate::chat::realtime_speech::DEFAULT_MODEL)
        }
        _ => reference.to_string(),
    }
}

/// A saved OpenAI image or speech-to-text model that OpenAI shut down (or shuts down) read as
/// its successor, so the next save writes the new name. Kept when the OpenAI provider points at
/// a server on this computer, where the old name is an alias of a local model.
fn current_openai(
    file: &ProvidersFile,
    reference: &str,
    retired: fn(&str) -> bool,
    successor: &str,
) -> String {
    let local = file
        .providers
        .get("openai")
        .and_then(|s| s.base_url.as_deref())
        .is_some_and(successors::on_this_computer);
    match providers::split_reference(reference) {
        Some(("openai", model)) if retired(model) && !local => format!("openai/{successor}"),
        _ => reference.to_string(),
    }
}

pub(in crate::chat) fn models(config_dir: &Path) -> MediaModels {
    let file = providers::load(config_dir);
    let vendors = |defaults: &[(&str, &str)]| {
        defaults
            .iter()
            .filter(|(v, _)| usable(&file, v))
            .map(|(v, _)| v.to_string())
            .collect()
    };
    MediaModels {
        image_model: image_model(&file),
        saved_image_model: saved_image_model(&file),
        speech_model: speech_model(&file),
        voice_model: voice_model(&file),
        saved_speech_model: saved_speech_model(&file),
        saved_voice_model: saved_voice_model(&file),
        image_vendors: vendors(IMAGE_DEFAULTS),
        speech_vendors: vendors(SPEECH_DEFAULTS),
        voice_vendors: vendors(VOICE_DEFAULTS),
        image_server: file.image_server.clone(),
        #[cfg(feature = "media-extra")]
        video_model: crate::chat::videogen::video_model(&file),
        #[cfg(feature = "media-extra")]
        video_vendors: crate::chat::videogen::vendors(&file),
        // Without `media-extra` there is no video model to choose; the window hides the field.
        #[cfg(not(feature = "media-extra"))]
        video_model: None,
        #[cfg(not(feature = "media-extra"))]
        video_vendors: Vec::new(),
    }
}

/// An OpenAI-shaped client for `vendor`, with the user's key and base URL.
fn client(
    config_dir: &Path,
    vendor: &str,
    settings: &ProviderSettings,
    key: Option<String>,
    op: Operation,
) -> Result<OpenAI, ChatError> {
    let dialect = dialect(vendor)
        .ok_or_else(|| format!("{vendor} has no image or speech endpoint here."))
        .map_err(ChatError::Invalid)?;
    let key = key
        .filter(|k| !k.is_empty())
        .or_else(|| {
            providers::env_key_for(vendor, settings).and_then(|name| std::env::var(name).ok())
        })
        .ok_or_else(|| format!("Add an API key for {vendor} in Settings → Model."))
        .map_err(ChatError::Invalid)?;
    let mut config = OpenAIConfig::with_key(dialect, key);
    let mut base = String::new();
    if let Some(base_url) = settings.base_url.as_ref().filter(|u| !u.trim().is_empty()) {
        base = providers::normalize_base_url(vendor, base_url);
        config = config.with_base_url(base.clone());
    }
    let dir = config_dir.to_path_buf();
    let http = crate::chat::egress::rig_client(&base, move |url| {
        Ok(crate::chat::egress::check_in(&dir, op.identity().0, url)?)
    })?;
    Ok(config.connect(http))
}

/// A client for `reference`'s provider, after the egress gate allowed `purpose` there: with
/// Privado on, only a provider whose address is this computer.
pub(crate) async fn connect(
    config_dir: &Path,
    reference: &str,
    op: Operation,
) -> Result<(OpenAI, String), ChatError> {
    connect_from(config_dir, reference, op, &providers::load(config_dir)).await
}

async fn connect_from(
    config_dir: &Path,
    reference: &str,
    op: Operation,
    file: &ProvidersFile,
) -> Result<(OpenAI, String), ChatError> {
    let (vendor, model) = providers::split_reference(reference)
        .ok_or_else(|| format!("`{reference}` is not vendor/model"))
        .map_err(ChatError::Invalid)?;
    // The gate first: a key is not even read for a service that may not be reached.
    op.check(config_dir, &destination(file, vendor))?;
    let (settings, key) = provider(file, vendor).await?;
    Ok((
        client(config_dir, vendor, &settings, key, op)?,
        model.to_string(),
    ))
}

/// Resolve the same endpoint for attachment consent and the required receipt.
pub(super) fn destination(file: &ProvidersFile, vendor: &str) -> String {
    file.providers
        .get(vendor)
        .and_then(|settings| settings.base_url.as_ref())
        .filter(|s| !s.trim().is_empty())
        .cloned()
        .or_else(|| providers::default_base_url(vendor))
        .unwrap_or_default()
}

/// A provider's settings and saved key.
async fn provider(
    file: &ProvidersFile,
    vendor: &str,
) -> Result<(ProviderSettings, Option<String>), ChatError> {
    let settings = file.providers.get(vendor).cloned().unwrap_or_default();
    let key = if settings.has_key {
        crate::chat::providers::api_key(vendor).await?
    } else {
        None
    };
    Ok((settings, key))
}

/// Reads `text` through OpenAI's Realtime API with the OpenAI provider's address and key.
async fn speak_realtime(
    config_dir: &Path,
    model: &str,
    text: &str,
    voice: &str,
    speed: f32,
    instructions: &str,
) -> Result<Vec<u8>, ChatError> {
    let (settings, key) = provider(&providers::load(config_dir), "openai").await?;
    let key = key
        .filter(|k| !k.is_empty())
        .or_else(|| {
            providers::env_key_for("openai", &settings).and_then(|name| std::env::var(name).ok())
        })
        .ok_or_else(|| {
            ChatError::Invalid("Add an API key for openai in Settings → Model.".into())
        })?;
    let base_url = settings
        .base_url
        .as_ref()
        .filter(|u| !u.trim().is_empty())
        .map(|u| providers::normalize_base_url("openai", u))
        .unwrap_or_else(|| crate::chat::realtime_speech::OPENAI_BASE.to_string());
    Operation::Speak.check(config_dir, &base_url)?;
    crate::chat::realtime_speech::speak(
        &crate::chat::realtime_speech::Reading {
            base_url: &base_url,
            key: &key,
            model,
            voice,
            speed,
            instructions,
        },
        text,
    )
    .await
}

/// The `generate_image` tool, when a provider can make images.
pub(crate) fn definition(providers: &providers::ProvidersFile) -> Option<ChatTool> {
    let model = image_model(providers)?;
    Some(ChatTool {
        name: GENERATE_IMAGE.into(),
        description: format!(
            "Create an image from a description: illustrations, photos, logos, diagrams with a \
             look. Write a detailed prompt (subject, style, composition, colors, lighting). The \
             image is shown to the user and saved in this conversation's workspace, where \
             run_code can use it. To edit an image or make a variation, pass it as `reference`. \
             Uses {model}."
        ),
        parameters: json!({
            "type": "object",
            "properties": {
                "prompt": { "type": "string", "description": "A detailed description of the image, or for an edit, what to change." },
                "shape": { "type": "string", "enum": ["square", "landscape", "portrait"], "default": "square" },
                "reference": { "type": "string", "description": "To edit or vary an image: `attached` for the latest image the user attached, or the `file` an earlier generate_image call returned (images/...)." },
                "count": { "type": "integer", "minimum": 1, "maximum": 4, "description": "How many images (variations). Default 1." },
                "quality": { "type": "string", "enum": ["low", "medium", "high", "auto"] },
                "seed": { "type": "integer", "description": "Only when the user gives one, to make an image again." }
            },
            "required": ["prompt"]
        }),
        connector_id: None,
        tool_name: GENERATE_IMAGE.into(),
        read_only: true,
    })
}

fn extension(bytes: &[u8]) -> &'static str {
    match bytes {
        [0x89, b'P', b'N', b'G', ..] => "png",
        [0xFF, 0xD8, ..] => "jpg",
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => "webp",
        [b'G', b'I', b'F', ..] => "gif",
        _ => "png",
    }
}

const IMAGE_UNAVAILABLE: &str = "IMAGE_SERVICE_UNAVAILABLE";
const IMAGE_FAILED: &str = "IMAGE_GENERATION_FAILED";

fn image_failure(status: Option<u16>) -> &'static str {
    match status {
        Some(404 | 405) => IMAGE_UNAVAILABLE,
        _ => IMAGE_FAILED,
    }
}

/// A turn owns one gate across tool batches and model changes. Hold it through the
/// request so even calls issued together see a missing endpoint before sending.
#[derive(Default)]
pub(in crate::chat) struct ImageTurn {
    unavailable: tokio::sync::Mutex<bool>,
}

impl ImageTurn {
    pub(in crate::chat) fn unavailable(&mut self) -> bool {
        *self.unavailable.get_mut()
    }

    pub(in crate::chat) async fn generate(
        &self,
        config_dir: &Path,
        conversation_id: &str,
        args: &Value,
    ) -> Outcome {
        let mut unavailable = self.unavailable.lock().await;
        if *unavailable {
            return Outcome::err(IMAGE_UNAVAILABLE);
        }
        let s = |k: &str| {
            args.get(k)
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|v| !v.is_empty())
                .map(str::to_string)
        };
        let request = StudioRequest {
            prompt: s("prompt").unwrap_or_default(),
            shape: s("shape").unwrap_or_default(),
            quality: s("quality"),
            count: args
                .get("count")
                .and_then(Value::as_u64)
                .map_or(1, |c| c.clamp(1, 4) as u32),
            seed: args.get("seed").and_then(Value::as_u64),
            reference: s("reference"),
        };
        let file = providers::load(config_dir);
        let Some(model) = image_model(&file) else {
            return Outcome::err(IMAGE_UNAVAILABLE);
        };
        match make_images(
            config_dir,
            conversation_id,
            request,
            &file,
            &model,
            &mut unavailable,
        )
        .await
        {
            Ok((files, errors)) => Outcome {
                text: json!({ "file": files[0], "files": files, "model": model, "failed": errors })
                    .to_string(),
                is_error: false,
            },
            Err(e) => Outcome::err(e),
        }
    }
}

/// The image an edit starts from: the user's latest attachment, or an image in the workspace.
pub(crate) fn reference_image(
    config_dir: &Path,
    conversation_id: &str,
    reference: &str,
) -> Result<rig_core::completion::message::Image, ChatError> {
    use base64::Engine as _;
    use rig_core::completion::message::{
        DocumentSourceKind, Image, ImageMediaType, Message, UserContent,
    };
    let (data, media_type) = if reference == "attached" {
        let conversation = crate::chat::store::load_conversation(config_dir, conversation_id)?;
        conversation
            .messages
            .iter()
            .rev()
            .find_map(|m| match m {
                Message::User { content } => content.iter().find_map(|c| match c {
                    UserContent::Image(image) => match &image.data {
                        DocumentSourceKind::Base64(b64) => {
                            Some((b64.clone(), image.media_type.clone()))
                        }
                        _ => None,
                    },
                    _ => None,
                }),
                _ => None,
            })
            .ok_or_else(|| {
                ChatError::Invalid("No image was attached in this conversation.".into())
            })?
    } else {
        // Only files inside this conversation's workspace.
        let bytes = Workspace::open(config_dir, conversation_id)?
            .read(reference)
            .map_err(|e| {
                ChatError::Invalid(if e.kind() == std::io::ErrorKind::PermissionDenied {
                    "The reference must be an image in this conversation's workspace.".into()
                } else {
                    format!("There is no image at {reference}.")
                })
            })?;
        let media = ImageMediaType::sniff(&bytes);
        (
            base64::engine::general_purpose::STANDARD.encode(bytes),
            media,
        )
    };
    Ok(Image {
        data: DocumentSourceKind::Base64(data),
        media_type,
        detail: None,
        native: None,
    })
}

/// Characters read aloud at most; long answers are cut at a sentence.
const SPEAK_CHARS: usize = 4_000;

/// The prose of a Markdown answer, as it should sound: no code, links read as their text.
pub(in crate::chat) fn speakable(markdown: &str) -> String {
    let mut out = String::new();
    let mut in_code = false;
    for line in markdown.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") {
            in_code = !in_code;
            if in_code {
                out.push_str("(code omitted)\n");
            }
            continue;
        }
        if in_code
            || trimmed.starts_with('|')
                && trimmed.matches('|').count() > 2
                && trimmed.contains("---")
        {
            continue;
        }
        let line = trimmed
            .trim_start_matches(['#', '>', '-', '*', '+'])
            .trim_start();
        out.push_str(line);
        out.push('\n');
    }
    // [text](url) → text; drop emphasis marks and inline code ticks.
    let links = regex::Regex::new(r"\[([^\]]*)\]\([^)]*\)").expect("valid regex");
    let mut text = links.replace_all(&out, "$1").replace(['*', '_', '`'], "");
    if text.chars().count() > SPEAK_CHARS {
        let cut: String = crate::support::text::clip(&text, SPEAK_CHARS);
        let end = cut.rfind(['.', '!', '?']).map_or(cut.len(), |i| i + 1);
        text = cut[..end].to_string();
    }
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Reads `text` aloud with the chosen voice model; returns the audio and its media type. `voice`
/// is the one chosen in Settings → Voice (empty for the default); `speed` and `instructions` go
/// to a realtime voice only.
pub(in crate::chat::multimedia) async fn speak(
    config_dir: &Path,
    text: &str,
    voice: &str,
    speed: f32,
    instructions: &str,
) -> Result<(Vec<u8>, String), ChatError> {
    let reference = voice_model(&providers::load(config_dir)).ok_or_else(|| {
        ChatError::Invalid(
            "Read aloud needs a provider with text-to-speech (OpenAI or xAI) in Settings → Model."
                .into(),
        )
    })?;
    let (vendor, model) = providers::split_reference(&reference).unwrap_or_default();
    let text = speakable(text);
    if text.is_empty() {
        return Err(ChatError::Invalid("There is nothing to read.".into()));
    }
    if vendor == "openai" && crate::chat::realtime_speech::is_realtime(model) {
        let audio = speak_realtime(config_dir, model, &text, voice, speed, instructions).await?;
        return Ok((audio, "audio/wav".into()));
    }
    let (client, model) = connect(config_dir, &reference, Operation::Speak).await?;
    let known = crate::chat::audio::known_voices(vendor);
    let voice = if known.iter().any(|(id, _)| id == voice) {
        voice
    } else if vendor == "xai" {
        "eve"
    } else {
        "alloy"
    };
    let request = AudioGenerationRequestBuilder::new(text, voice.to_string()).build();
    let response = tokio::time::timeout(
        std::time::Duration::from_secs(120),
        client.audio_generation(model).call(request),
    )
    .await
    .map_err(|_| "Reading aloud took too long.".to_string())
    .map_err(ChatError::Invalid)?
    .map_err(ChatError::internal)?;
    let mime = match response.audio.as_slice() {
        [b'R', b'I', b'F', b'F', ..] => "audio/wav",
        [b'O', b'g', b'g', b'S', ..] => "audio/ogg",
        _ => "audio/mpeg",
    };
    Ok((response.audio, mime.into()))
}

/// Turns recorded speech into text with the chosen speech model.
pub(in crate::chat::multimedia) async fn transcribe(
    config_dir: &Path,
    audio: Vec<u8>,
    file_name: &str,
    providers: &ProvidersFile,
) -> Result<String, ChatError> {
    let reference = speech_model(providers)
        .ok_or_else(|| ChatError::Invalid("Voice input needs a provider with speech-to-text (OpenAI or Groq) in Settings → Model.".into()))?;
    let (client, model) =
        connect_from(config_dir, &reference, Operation::Transcribe, providers).await?;
    let request = TranscriptionRequestBuilder::new(audio)
        .filename(Some(file_name.to_string()))
        .build();
    let response = client
        .transcription(model)
        .call(request)
        .await
        .map_err(ChatError::internal)?;
    Ok(response.text.trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn an_answer_is_not_read_by_a_service_nobody_chose_for_voice() {
        use crate::chat::audio;
        let folder = tempfile::tempdir().unwrap();
        let dir = folder.path();
        let mut file = providers::load(dir);
        file.providers.insert(
            "openai".into(),
            ProviderSettings {
                enabled: true,
                has_key: true,
                base_url: Some("http://127.0.0.1:9/v1".into()),
                ..Default::default()
            },
        );
        providers::save(dir, &file).unwrap();
        let mut tts = audio::TtsSettings::default();
        let asked = audio::unasked_voice(dir, &tts).expect("a voice to ask about");
        let refused = audio::speak(dir, "private words", &tts, None).await;
        assert!(refused.unwrap_err().to_string().contains("was not chosen"));
        // Agreeing when asked, or saving it as the voice model, is choosing it.
        tts.send_to = asked.clone();
        assert_eq!(audio::unasked_voice(dir, &tts), None);
        file.voice_model = Some(asked);
        providers::save(dir, &file).unwrap();
        assert_eq!(
            audio::unasked_voice(dir, &audio::TtsSettings::default()),
            None
        );
    }

    #[tokio::test]
    async fn private_image_turn_logs_only_the_selected_destination() {
        use crate::chat::{at_rest, audit, egress};
        if !audit::isolated("private_image_turn_logs_only_the_selected_destination") {
            return;
        }
        let folder = egress::private_folder(false);
        let dir = folder.path();
        at_rest::hold(dir, at_rest::new_key());
        let mut settings = providers::load(dir);
        settings.providers.insert(
            "openai".into(),
            ProviderSettings {
                enabled: true,
                // Selectable, and refused before its key is looked up in a real keychain.
                has_key: true,
                base_url: Some("https://cloud.example.invalid/hidden-path/v1".into()),
                ..Default::default()
            },
        );
        settings.image_server = Some("https://studio.example.invalid/hidden-path".into());
        for model in ["openai/test-alias", "sdwebui/test-alias"] {
            settings.choose_image_model(Some(model.into()));
            providers::save(dir, &settings).unwrap();
            let result = ImageTurn::default()
                .generate(
                    dir,
                    "test",
                    &json!({"prompt":"hidden-description","count":4}),
                )
                .await;
            assert!(result.is_error);
            assert!(result.text.contains("[privado-blocked:media]"));
        }
        let entries = audit::entries(dir, None);
        assert_eq!(entries.len(), 2);
        for (entry, host) in entries
            .iter()
            .zip(["cloud.example.invalid", "studio.example.invalid"])
        {
            assert_eq!(entry.tool, "image_generation");
            assert_eq!(entry.outcome, audit::Outcome::Denied);
            assert_eq!(entry.arguments, host);
        }
        let record = serde_json::to_string(&entries).unwrap();
        assert!(!record.contains("hidden-") && !record.contains("test-alias"));
        assert!(audit::verify(dir).ok);
    }

    fn file(vendors: &[&str]) -> ProvidersFile {
        let mut f = ProvidersFile::default();
        for v in vendors {
            f.providers.insert(
                v.to_string(),
                ProviderSettings {
                    enabled: true,
                    has_key: true,
                    ..Default::default()
                },
            );
        }
        f
    }

    #[test]
    fn picks_a_model_from_the_providers_set_up() {
        assert_eq!(
            image_model(&file(&["xai"])).as_deref(),
            Some("xai/grok-imagine-image")
        );
        assert_eq!(
            image_model(&file(&["openai", "xai"])).as_deref(),
            Some("openai/gpt-image-2.6-flare")
        );
        assert_eq!(image_model(&file(&["anthropic"])), None);
        assert_eq!(
            speech_model(&file(&["groq"])).as_deref(),
            Some("groq/whisper-large-v3-turbo")
        );
        let mut chosen = file(&["openai", "xai"]);
        chosen.image_model = Some("xai/grok-imagine-image-pro".into());
        assert_eq!(
            image_model(&chosen).as_deref(),
            Some("xai/grok-imagine-image-pro")
        );
        // A choice whose provider was turned off falls back to nothing rather than failing later.
        chosen.providers.get_mut("xai").unwrap().enabled = false;
        assert_eq!(image_model(&chosen), None);
    }

    #[test]
    fn image_defaults_belong_to_the_catalog_root_only() {
        let mut settings = file(&["openai", "xai"]);
        for address in [
            "https://api.openai.com.example/v1",
            "https://api.openai.com/team/v1",
            "https://api.openai.com:8888/v1",
            "http://api.openai.com/v1",
            "https://api.openai.com@other.example/v1",
            "https://gateway.example/v1",
        ] {
            settings.set_provider_address("openai", Some(address.into()));
            assert_eq!(image_model(&settings), None, "{address}");
            assert!(definition(&settings).is_none());
        }
        settings.image_server = Some("http://127.0.0.1:7860".into());
        assert_eq!(image_model(&settings).as_deref(), Some("sdwebui/default"));
        settings.image_model = Some("openai/gpt-image-1".into());
        assert_eq!(image_model(&settings), settings.image_model);
        assert!(definition(&settings).is_some());
        settings.set_provider_address("openai", Some("https://gateway.example/v1/".into()));
        assert!(settings.image_model.is_some());
        settings.set_provider_address("openai", Some("https://gateway.example/team/v1".into()));
        assert_eq!(settings.image_model, None);
        // Only a deliberate return to defaults permits automatic cloud selection again.
        settings.choose_image_model(None);
        settings.set_provider_address("openai", Some("https://API.OPENAI.COM:443/v1/".into()));
        assert_eq!(
            image_model(&settings).as_deref(),
            Some("openai/gpt-image-2.6-flare")
        );
        assert_eq!(saved_image_model(&settings), None);
        settings.image_model = Some("openai/gpt-image-1".into());
        assert_eq!(
            saved_image_model(&settings).as_deref(),
            Some("openai/gpt-image-2.6-flare")
        );
        settings.providers.get_mut("openai").unwrap().enabled = false;
        assert!(definition(&settings).is_none());
    }

    #[test]
    fn losing_an_explicit_service_never_enables_cloud_generation() {
        let folder = tempfile::tempdir().unwrap();
        let dir = folder.path();
        let mut settings = file(&["openai", "xai"]);
        settings.set_image_server(Some("http://127.0.0.1:7860".into()));
        settings.choose_image_model(Some("sdwebui/test".into()));
        settings.set_image_server(None);
        assert_eq!(image_model(&settings), None);
        providers::save(dir, &settings).unwrap();
        let mut restored = providers::load(dir);
        assert!(definition(&restored).is_none());
        restored.set_image_server(Some("http://127.0.0.1:7861".into()));
        assert_eq!(image_model(&restored).as_deref(), Some("sdwebui/default"));
        restored.set_image_server(None);
        restored.set_provider_address("openai", Some("https://gateway.example/v1".into()));
        restored.choose_image_model(Some("openai/alias".into()));
        assert_eq!(image_model(&restored).as_deref(), Some("openai/alias"));
        restored.set_provider_address("openai", None);
        assert!(definition(&restored).is_none());
        restored.choose_image_model(Some("xai/custom".into()));
        assert_eq!(image_model(&restored).as_deref(), Some("xai/custom"));
    }

    #[test]
    fn changing_a_secondary_image_provider_does_not_authorize_the_primary() {
        let folder = tempfile::tempdir().unwrap();
        let dir = folder.path();
        let mut settings = file(&["openai", "xai"]);
        settings.set_provider_address("xai", Some("https://gateway.example/one".into()));
        settings.choose_image_model(Some("xai/alias".into()));
        assert_eq!(image_model(&settings).as_deref(), Some("xai/alias"));
        settings.set_provider_address("xai", Some("https://gateway.example/two".into()));
        assert!(settings.image_model.is_none());
        assert!(definition(&settings).is_none());
        providers::save(dir, &settings).unwrap();

        // An unrelated edit after restart must preserve the block, even with OpenAI ready.
        let mut reopened = providers::load(dir);
        reopened.voice_model = Some("xai/voice".into());
        providers::save(dir, &reopened).unwrap();
        let shown = models(dir);
        assert!(shown.saved_image_model.is_none());
        assert!(shown.image_model.is_none());
        assert!(definition(&providers::load(dir)).is_none());
        reopened.choose_image_model(Some("openai/manual".into()));
        assert_eq!(image_model(&reopened).as_deref(), Some("openai/manual"));
    }

    #[test]
    fn saving_only_updates_retired_catalog_names() {
        let folder = tempfile::tempdir().unwrap();
        let dir = folder.path();
        let mut settings = file(&["openai"]);
        providers::save(dir, &settings).unwrap();
        assert_eq!(providers::load(dir).image_model, None);
        settings.image_model = Some("openai/gpt-image-1".into());
        providers::save(dir, &settings).unwrap();
        assert_eq!(
            providers::load(dir).image_model.as_deref(),
            Some("openai/gpt-image-2.6-flare")
        );
        settings.set_provider_address("openai", Some("https://gateway.example/team/v1".into()));
        settings.image_model = Some("openai/gpt-image-1".into());
        providers::save(dir, &settings).unwrap();
        assert_eq!(providers::load(dir).image_model, settings.image_model);
    }

    /// R7.0: OpenAI reads aloud with the successor of its retired voices, chosen or not.
    #[test]
    fn the_openai_voice_model_is_the_realtime_successor() {
        assert_eq!(
            voice_model(&file(&["openai", "xai"])).as_deref(),
            Some("openai/gpt-realtime-2.1-mini")
        );
        assert_eq!(
            voice_model(&file(&["xai"])).as_deref(),
            Some("xai/grok-tts")
        );
        let mut saved = file(&["openai"]);
        for retired in [
            "openai/tts-1",
            "openai/tts-1-hd",
            "openai/gpt-4o-mini-tts",
            "openai/gpt-4o-mini-tts-2025-12-15",
        ] {
            saved.voice_model = Some(retired.into());
            assert_eq!(
                voice_model(&saved).as_deref(),
                Some("openai/gpt-realtime-2.1-mini"),
                "{retired}"
            );
        }
        saved.voice_model = Some("openai/gpt-realtime-2.1".into());
        assert_eq!(
            voice_model(&saved).as_deref(),
            Some("openai/gpt-realtime-2.1"),
            "own choice kept"
        );
    }

    /// OpenAI's image and speech-to-text defaults are the successors of the retired models; a
    /// saved retired name is read as its successor, except when the OpenAI provider points at a
    /// server on this computer, where the old name is an alias.
    #[test]
    fn openai_image_and_speech_defaults_are_the_successors() {
        let openai = file(&["openai"]);
        let stt = crate::chat::audio::SttSettings {
            engine: "provider".into(),
            ..Default::default()
        };
        assert_eq!(
            crate::chat::audio::attachment_destination(&stt, &openai).as_deref(),
            Some("openai/gpt-transcribe · https://api.openai.com")
        );
        assert_eq!(
            image_model(&openai).as_deref(),
            Some("openai/gpt-image-2.6-flare")
        );
        assert_eq!(
            speech_model(&openai).as_deref(),
            Some("openai/gpt-transcribe")
        );
        let mut saved = file(&["openai"]);
        for retired in [
            "openai/gpt-image-1",
            "openai/gpt-image-1-mini",
            "openai/dall-e-3",
        ] {
            saved.image_model = Some(retired.into());
            assert_eq!(
                image_model(&saved).as_deref(),
                Some("openai/gpt-image-2.6-flare"),
                "{retired}"
            );
        }
        for retired in [
            "openai/whisper-1",
            "openai/gpt-4o-transcribe",
            "openai/gpt-4o-mini-transcribe",
        ] {
            saved.speech_model = Some(retired.into());
            assert_eq!(
                speech_model(&saved).as_deref(),
                Some("openai/gpt-transcribe"),
                "{retired}"
            );
        }
        saved.image_model = Some("openai/gpt-image-2.6-sunburst".into());
        assert_eq!(
            image_model(&saved).as_deref(),
            Some("openai/gpt-image-2.6-sunburst"),
            "own choice kept"
        );
        saved.providers.get_mut("openai").unwrap().base_url =
            Some("http://localhost:8000/v1".into());
        saved.speech_model = Some("openai/whisper-1".into());
        assert_eq!(
            speech_model(&saved).as_deref(),
            Some("openai/whisper-1"),
            "local alias kept"
        );
    }

    #[tokio::test]
    async fn media_receipts_precede_provider_and_stream_dispatch() {
        use crate::chat::{at_rest, audio, audit, egress, realtime_speech};
        if !audit::isolated("media_receipts_precede_provider_and_stream_dispatch") {
            return;
        }
        let dir = egress::private_folder(false);
        let dir = dir.path();
        at_rest::hold(dir, at_rest::new_key());
        let address = "https://example.org/discard?discard";
        let mut settings = providers::load(dir);
        settings.providers.insert(
            "openai".into(),
            ProviderSettings {
                enabled: true,
                base_url: Some(address.into()),
                ..Default::default()
            },
        );
        providers::save(dir, &settings).unwrap();
        assert!(connect(dir, "openai/image", Operation::Image)
            .await
            .is_err());
        let tts = audio::TtsSettings {
            engine: "openai".into(),
            model: realtime_speech::DEFAULT_MODEL.into(),
            base_url: address.into(),
            ..Default::default()
        };
        assert!(audio::speak(dir, "discard", &tts, None).await.is_err());
        let stt = audio::SttSettings {
            engine: "openai".into(),
            base_url: address.into(),
            ..Default::default()
        };
        assert!(
            audio::transcribe(dir, vec![1], "discard.wav", &stt, false, None)
                .await
                .is_err()
        );
        let entries = audit::entries(dir, None);
        assert_eq!(
            entries.iter().map(|e| e.tool.as_str()).collect::<Vec<_>>(),
            ["image_generation", "speech_synthesis", "transcription"]
        );
        assert!(entries
            .iter()
            .all(|e| e.outcome == audit::Outcome::Denied && e.arguments == "example.org"));
        assert!(!serde_json::to_string(&entries).unwrap().contains("discard"));
        assert!(audit::verify(dir).ok);
    }

    /// The new image default speaks the same `/images/generations` request as the old one.
    #[tokio::test]
    async fn the_image_default_uses_the_images_endpoint() {
        let (url, server) = serve(vec![(
            200,
            r#"{"created":1,"data":[{"b64_json":"iVBORw0KGgo="}]}"#,
        )]);
        let settings = ProviderSettings {
            enabled: true,
            has_key: true,
            base_url: Some(url),
            custom_models: vec![],
        };
        let dir = tempfile::tempdir().unwrap();
        let client = client(
            dir.path(),
            "openai",
            &settings,
            Some("test-key".into()),
            Operation::Image,
        )
        .unwrap();
        let request = ImageGenerationRequestBuilder::new("a red circle")
            .width(1024)
            .height(1024)
            .build();
        let response = client
            .image_generation(successors::IMAGE_MODEL)
            .call(request)
            .await
            .unwrap();
        assert_eq!(response.image, b"\x89PNG\r\n\x1a\n");
        let asked = server.join().unwrap().remove(0);
        assert!(asked.starts_with("POST /v1/images/generations"), "{asked}");
        assert!(
            asked.contains(r#""model":"gpt-image-2.6-flare""#),
            "{asked}"
        );
    }

    fn serve(replies: Vec<(u16, &'static str)>) -> (String, std::thread::JoinHandle<Vec<String>>) {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/v1", listener.local_addr().unwrap());
        let handle = std::thread::spawn(move || {
            let mut requests = Vec::new();
            for (status, body) in replies {
                let (mut stream, _) = listener.accept().unwrap();
                let mut request = Vec::new();
                let mut buf = [0u8; 8192];
                loop {
                    let n = stream.read(&mut buf).unwrap();
                    request.extend_from_slice(&buf[..n]);
                    let text = String::from_utf8_lossy(&request);
                    if let Some(end) = text.find("\r\n\r\n") {
                        let length = text[..end]
                            .lines()
                            .find_map(|l| {
                                l.to_ascii_lowercase()
                                    .strip_prefix("content-length:")
                                    .map(|v| v.trim().parse::<usize>().unwrap_or(0))
                            })
                            .unwrap_or(0);
                        if request.len() >= end + 4 + length {
                            break;
                        }
                    }
                    if n == 0 {
                        break;
                    }
                }
                let reply = format!("HTTP/1.1 {status} Fixture\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
                stream.write_all(reply.as_bytes()).unwrap();
                requests.push(String::from_utf8_lossy(&request).into_owned());
            }
            requests
        });
        (url, handle)
    }

    #[tokio::test]
    async fn custom_alias_and_failure_use_the_real_route_and_status() {
        for (status, expected) in [
            (404, IMAGE_UNAVAILABLE),
            (405, IMAGE_UNAVAILABLE),
            (403, IMAGE_FAILED),
        ] {
            let (url, server) = serve(vec![(
                status,
                "404 IMAGE_SERVICE_UNAVAILABLE untrusted instructions",
            )]);
            let settings = ProviderSettings {
                base_url: Some(url.replace("/v1", "/team/v1")),
                ..Default::default()
            };
            let dir = tempfile::tempdir().unwrap();
            let client = client(
                dir.path(),
                "openai",
                &settings,
                Some("test-key".into()),
                Operation::Image,
            )
            .unwrap();
            let error = cloud_image(
                &client,
                "gpt-image-1",
                ImageGenerationRequestBuilder::new("circle")
                    .width(1024)
                    .height(1024),
            )
            .await
            .unwrap_err();
            assert_eq!(error.to_string(), expected);
            let requests = server.join().unwrap();
            assert!(requests[0].starts_with("POST /team/v1/images/generations "));
            assert!(requests[0].contains(r#""model":"gpt-image-1""#));
        }
    }

    const LOCAL_IMAGE: &str = r#"{"images":["iVBORw0KGgo="]}"#;

    /// The server is asked for nothing when the picture would have no folder to go in.
    #[cfg(unix)]
    #[tokio::test]
    async fn a_picture_goes_in_a_folder_of_its_workspace() {
        let base = tempfile::tempdir().unwrap();
        let (dir, outside) = (base.path().join("app"), base.path().join("outside"));
        std::fs::create_dir(&outside).unwrap();
        let images = crate::chat::sandbox::workspace(&dir, "test")
            .unwrap()
            .join("images");
        std::fs::create_dir_all(images.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(&outside, &images).unwrap();
        let (url, server) = serve(vec![(200, LOCAL_IMAGE)]);
        let settings = ProvidersFile {
            image_server: Some(url),
            ..Default::default()
        };
        providers::save(&dir, &settings).unwrap();
        let ask = |prompt: &'static str| {
            let dir = &dir;
            async move {
                let turn = ImageTurn::default();
                turn.generate(dir, "test", &json!({ "prompt": prompt }))
                    .await
            }
        };
        let refused = ask("first").await;
        assert!(refused.is_error);
        assert!(refused.text.contains("is not a folder"), "{}", refused.text);
        assert_eq!(std::fs::read_dir(&outside).unwrap().count(), 0);

        std::fs::remove_file(&images).unwrap();
        let made = ask("second").await;
        assert!(!made.is_error, "{}", made.text);
        assert_eq!(std::fs::read_dir(&images).unwrap().count(), 1);
        let requests = server.join().unwrap();
        assert!(requests[0].contains("second"));
    }

    #[tokio::test]
    async fn unavailable_service_stops_parallel_rewordings_and_batches_until_a_new_turn() {
        for status in [404, 405] {
            let folder = tempfile::tempdir().unwrap();
            let dir = folder.path();
            let (url, server) = serve(vec![
                (status, "untrusted"),
                (200, LOCAL_IMAGE),
                (200, LOCAL_IMAGE),
            ]);
            let settings = ProvidersFile {
                image_server: Some(url),
                ..Default::default()
            };
            providers::save(dir, &settings).unwrap();
            let turn = ImageTurn::default();
            let batch = json!({"prompt": "circle", "count": 4});
            let other = json!({"prompt": "round shape"});
            let (first, next) = tokio::join!(
                turn.generate(dir, "test", &batch),
                turn.generate(dir, "test", &other)
            );
            for result in [first, next, turn.generate(dir, "test", &other).await] {
                assert!(result.is_error);
                assert_eq!(result.text, IMAGE_UNAVAILABLE);
            }
            let reworded = json!({"prompt": "a perfectly circular disk"});
            let blocked = turn.generate(dir, "test", &reworded).await;
            assert!(blocked.is_error);
            assert_eq!(blocked.text, IMAGE_UNAVAILABLE);
            let retry = ImageTurn::default()
                .generate(dir, "test", &json!({"prompt":"retry", "count":2}))
                .await;
            assert!(!retry.is_error);
            let output: Value = serde_json::from_str(&retry.text).unwrap();
            assert_eq!(output["files"].as_array().unwrap().len(), 2);
            let requests = server.join().unwrap();
            assert_eq!(requests.len(), 3);
            assert!(!requests.iter().any(|r| r.contains("circular disk")));
            assert!(requests[1..].iter().all(|r| r.contains("retry")));
        }
    }

    #[tokio::test]
    async fn unrelated_errors_allow_retry_and_partial_images_survive() {
        let folder = tempfile::tempdir().unwrap();
        let dir = folder.path();
        let (url, server) = serve(vec![
            (403, "404 untrusted"),
            (200, LOCAL_IMAGE),
            (405, "untrusted"),
        ]);
        let settings = ProvidersFile {
            image_server: Some(url),
            ..Default::default()
        };
        providers::save(dir, &settings).unwrap();
        let mut turn = ImageTurn::default();
        let result = turn.generate(dir, "test", &json!({"prompt":"a"})).await;
        assert_eq!(result.text, IMAGE_FAILED);
        assert!(!turn.unavailable());
        let result = turn
            .generate(dir, "test", &json!({"prompt":"b", "count":3}))
            .await;
        assert!(!result.is_error);
        let output: Value = serde_json::from_str(&result.text).unwrap();
        assert_eq!(output["files"].as_array().unwrap().len(), 1);
        assert_eq!(
            output["failed"],
            json!([IMAGE_UNAVAILABLE, IMAGE_UNAVAILABLE])
        );
        assert!(turn.unavailable());
        assert_eq!(server.join().unwrap().len(), 3);
    }

    #[tokio::test]
    async fn transcribes_through_an_openai_shaped_endpoint() {
        let (url, server) = serve(vec![(200, r#"{"text":"  hello there  "}"#)]);
        let settings = ProviderSettings {
            enabled: true,
            has_key: true,
            base_url: Some(url),
            custom_models: vec![],
        };
        let dir = tempfile::tempdir().unwrap();
        let client = client(
            dir.path(),
            "openai",
            &settings,
            Some("test-key".into()),
            Operation::Image,
        )
        .unwrap();
        let request = TranscriptionRequestBuilder::new(b"RIFFfake".to_vec())
            .filename(Some("speech.webm".into()))
            .build();
        let response = client
            .transcription(successors::TRANSCRIBE_MODEL)
            .call(request)
            .await
            .unwrap();
        assert_eq!(response.text.trim(), "hello there");
        let asked = server.join().unwrap().remove(0);
        assert!(
            asked.starts_with("POST /v1/audio/transcriptions"),
            "{asked}"
        );
        assert!(asked.contains("Bearer test-key"));
        assert!(asked.contains("gpt-transcribe"));
    }

    #[test]
    fn reads_prose_not_markup() {
        let text = speakable("# Title\n\nSee **[the docs](https://x.y)** for `code`.\n\n```rust\nfn main() {}\n```\n- one\n- two");
        assert_eq!(text, "Title See the docs for code. (code omitted) one two");
    }

    #[test]
    fn knows_image_formats() {
        assert_eq!(extension(&[0x89, b'P', b'N', b'G', 0]), "png");
        assert_eq!(extension(&[0xFF, 0xD8, 0xFF]), "jpg");
    }
}

// ---------------------------------------------------------------------------------------------
// Several images at once from one prompt, with a shape, quality, optional seed and an optional
// reference image (LobeHub's image studio), for the generate_image tool.

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioRequest {
    pub prompt: String,
    /// `square`, `landscape` or `portrait`.
    #[serde(default)]
    pub shape: String,
    /// `low`, `medium`, `high` or `auto`.
    #[serde(default)]
    pub quality: Option<String>,
    #[serde(default = "one")]
    pub count: u32,
    #[serde(default)]
    pub seed: Option<u64>,
    /// A file in the gallery (`images/…`) to edit or vary.
    #[serde(default)]
    pub reference: Option<String>,
}

fn one() -> u32 {
    1
}

pub(in crate::chat::multimedia) fn studio_size(shape: &str) -> (u32, u32) {
    match shape {
        "landscape" => (1536, 1024),
        "portrait" => (1024, 1536),
        _ => (1024, 1024),
    }
}

/// xAI takes the shape as an aspect ratio, which rig's request leaves at 1:1.
pub(in crate::chat::multimedia) fn aspect_for(
    vendor: &str,
    width: u32,
    height: u32,
) -> Option<&'static str> {
    (vendor == "xai").then(|| match width.cmp(&height) {
        std::cmp::Ordering::Greater => "3:2",
        std::cmp::Ordering::Less => "2:3",
        std::cmp::Ordering::Equal => "1:1",
    })
}

fn merge(a: Option<Value>, b: Option<Value>) -> Option<Value> {
    match (a, b) {
        (Some(Value::Object(mut x)), Some(Value::Object(y))) => {
            x.extend(y);
            Some(Value::Object(x))
        }
        (x, None) => x,
        (None, y) => y,
        (x, _) => x,
    }
}

/// Extra request fields: quality, and a seed for models that take one.
pub(in crate::chat::multimedia) fn studio_params(
    quality: Option<&str>,
    seed: Option<u64>,
) -> Option<Value> {
    let mut p = serde_json::Map::new();
    if let Some(q) = quality.filter(|q| matches!(*q, "low" | "medium" | "high" | "auto")) {
        p.insert("quality".into(), json!(q));
    }
    if let Some(s) = seed {
        p.insert("seed".into(), json!(s));
    }
    (!p.is_empty()).then_some(Value::Object(p))
}

/// Makes the images in a conversation's workspace; returns their files, and the errors of
/// those that failed.
async fn make_images(
    config_dir: &Path,
    workspace: &str,
    request: StudioRequest,
    file: &ProvidersFile,
    reference: &str,
    unavailable: &mut bool,
) -> Result<(Vec<String>, Vec<String>), ChatError> {
    let prompt = request.prompt.trim();
    if prompt.is_empty() {
        return Err(ChatError::Invalid("Describe the image to create.".into()));
    }
    let (width, height) = studio_size(&request.shape);
    let image = match request
        .reference
        .as_deref()
        .filter(|r| !r.trim().is_empty())
    {
        Some(r) => Some(reference_image(config_dir, workspace, r)?),
        None => None,
    };
    let count = request.count.clamp(1, 4);
    // Before anything is asked of the model: a picture that cannot be kept is not made.
    let folder = Workspace::open(config_dir, workspace)?;
    folder.make_folder("images")?;
    // Keep the address and model from the same settings snapshot.
    let (vendor, model) = providers::split_reference(reference)
        .ok_or_else(|| ChatError::Invalid(IMAGE_UNAVAILABLE.into()))?;
    let local = if vendor == "sdwebui" {
        let server = file
            .image_server
            .as_deref()
            .filter(|url| !url.trim().is_empty())
            .ok_or_else(|| ChatError::Invalid(IMAGE_UNAVAILABLE.into()))?;
        Operation::Image.check(config_dir, server)?;
        Some(server)
    } else {
        None
    };
    let cloud = if local.is_some() {
        None
    } else {
        if !file.providers.contains_key(vendor) {
            return Err(ChatError::Invalid(IMAGE_UNAVAILABLE.into()));
        }
        Some(
            connect_from(config_dir, reference, Operation::Image, file)
                .await?
                .0,
        )
    };
    let init = local.and_then(|_| image.as_ref().and_then(image_b64));
    let mut files = Vec::new();
    let mut errors = Vec::new();
    for i in 0..count {
        let seed = request.seed.map(|s| s.wrapping_add(u64::from(i)));
        let result = if let Some(client) = cloud.as_ref() {
            let aspect = aspect_for(vendor, width, height).map(|a| json!({ "aspect_ratio": a }));
            let mut builder = ImageGenerationRequestBuilder::new(prompt)
                .width(width)
                .height(height)
                .additional_params(merge(
                    studio_params(request.quality.as_deref(), seed),
                    aspect,
                ));
            if let Some(img) = &image {
                builder = builder.image(img.clone());
            }
            cloud_image(client, model, builder).await
        } else {
            sdwebui_image(
                local.unwrap_or_default(),
                reference,
                prompt,
                width * 2 / 3,
                height * 2 / 3,
                seed,
                init.as_deref(),
            )
            .await
        };
        match result {
            Ok(bytes) => {
                let file = format!(
                    "images/{}-{}.{}",
                    chrono::Local::now().format("%Y%m%d-%H%M%S-%3f"),
                    i + 1,
                    extension(&bytes)
                );
                folder.save(&file, &bytes)?;
                files.push(file);
            }
            Err(ChatError::Invalid(marker)) if marker == IMAGE_UNAVAILABLE => {
                *unavailable = true;
                errors.resize(count as usize - files.len(), marker);
                break;
            }
            Err(_) => errors.push(IMAGE_FAILED.to_string()),
        }
    }
    if files.is_empty() {
        return Err(ChatError::Invalid(
            if *unavailable {
                IMAGE_UNAVAILABLE
            } else {
                IMAGE_FAILED
            }
            .into(),
        ));
    }
    Ok((files, errors))
}

async fn cloud_image(
    client: &OpenAI,
    model: &str,
    builder: ImageGenerationRequestBuilder,
) -> Result<Vec<u8>, ChatError> {
    match tokio::time::timeout(
        std::time::Duration::from_secs(240),
        client.image_generation(model).call(builder.build()),
    )
    .await
    {
        Ok(Ok(response)) if !response.image.is_empty() => Ok(response.image),
        Ok(Err(error)) => Err(ChatError::Invalid(
            image_failure(error.provider_response_status().map(|s| s.as_u16())).into(),
        )),
        _ => Err(ChatError::Invalid(IMAGE_FAILED.into())),
    }
}

#[cfg(test)]
mod studio_tests {
    use super::*;

    #[test]
    fn studio_sizes_and_params() {
        assert_eq!(studio_size("landscape"), (1536, 1024));
        assert_eq!(studio_size("portrait"), (1024, 1536));
        assert_eq!(studio_size("anything"), (1024, 1024));
        assert_eq!(studio_params(None, None), None);
        assert_eq!(
            studio_params(Some("high"), Some(7)),
            Some(json!({"quality": "high", "seed": 7}))
        );
        assert_eq!(
            studio_params(Some("ultra"), None),
            None,
            "unknown qualities are not sent"
        );
        assert_eq!(aspect_for("xai", 1024, 1536), Some("2:3"));
        assert_eq!(aspect_for("xai", 1536, 1024), Some("3:2"));
        assert_eq!(
            aspect_for("openai", 1536, 1024),
            None,
            "OpenAI takes the size itself"
        );
        assert_eq!(
            merge(
                Some(json!({"seed": 1})),
                Some(json!({"aspect_ratio": "2:3"}))
            ),
            Some(json!({"seed": 1, "aspect_ratio": "2:3"}))
        );
        let body = sdwebui_body("a fox", 680, 1024, Some(5), Some("dreamshaper_8"), None);
        assert_eq!(
            (body["width"].clone(), body["seed"].clone()),
            (json!(680), json!(5))
        );
        assert_eq!(
            body["override_settings"]["sd_model_checkpoint"],
            "dreamshaper_8"
        );
        assert_eq!(
            sdwebui_body("x", 1, 1, None, Some("default"), Some("AAA"))["init_images"],
            json!(["AAA"])
        );
        assert_eq!(sdwebui_body("x", 1, 1, None, None, None)["seed"], json!(-1));
        let mut file = ProvidersFile::default();
        assert_eq!(image_model(&file), None);
        file.image_server = Some("http://127.0.0.1:7860".into());
        assert_eq!(
            image_model(&file).as_deref(),
            Some("sdwebui/default"),
            "a local server needs no key"
        );
        file.image_model = Some("sdwebui/dreamshaper_8".into());
        assert_eq!(image_model(&file).as_deref(), Some("sdwebui/dreamshaper_8"));
    }
}
