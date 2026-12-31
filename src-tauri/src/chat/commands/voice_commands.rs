//! Voice: speech in and out, and the wake word.

use super::*;

/// Reads text aloud; returns base64 audio and its media type. `ui_language` is the interface's,
/// so a realtime voice reads Portuguese with a Portugal accent (R7.0).
#[tauri::command]
pub async fn chat_speak(
    app: AppHandle,
    text: String,
    ui_language: Option<String>,
) -> Result<SpeechOut, String> {
    use base64::Engine as _;
    let dir = config_dir(&app)?;
    let settings = crate::chat::audio::load(&dir).tts;
    let prose = crate::chat::media::speakable(&text);
    if prose.is_empty() {
        return Err("There is nothing to read.".into());
    }
    if let Some(to) = crate::chat::audio::unasked_voice(&dir, &settings) {
        return Ok(SpeechOut::Ask {
            declined: settings.not_to == to,
            to,
            text: prose,
            rate: settings.speed,
            voice: settings.voice,
        });
    }
    Ok(
        match crate::chat::audio::speak(&dir, &prose, &settings, ui_language.as_deref()).await? {
            Some((audio, mime)) => SpeechOut::Audio {
                data: base64::engine::general_purpose::STANDARD.encode(audio),
                mime,
            },
            // The page speaks it with the system voice.
            None => SpeechOut::Browser {
                text: prose,
                rate: settings.speed,
                voice: settings.voice,
            },
        },
    )
}

/// Whether dictation shows the words as they are spoken: only with an engine on this computer
/// (the dictation pill may ask this, though not read the audio settings themselves).
// IPC: own permission (see permissions/windows.toml)
#[tauri::command]
pub fn chat_stt_live(app: AppHandle) -> Result<bool, String> {
    Ok(crate::chat::audio::live_capable(
        &crate::chat::audio::load(&config_dir(&app)?).stt,
    ))
}

#[tauri::command]
pub fn chat_audio_settings(app: AppHandle) -> Result<AudioView, String> {
    let dir = config_dir(&app)?;
    let file = crate::chat::providers::load(&dir);
    let settings = crate::chat::audio::load(&dir);
    Ok(AudioView {
        attachment_destination: crate::chat::audio::attachment_destination(&settings.stt, &file),
        settings,
        provider_speech_model: crate::chat::media::speech_model(&file),
        provider_voice_model: crate::chat::media::voice_model(&file),
    })
}

/// Saves the audio settings; a key is stored in the keychain when given, removed when cleared.
#[tauri::command]
pub async fn chat_save_audio_settings(
    app: AppHandle,
    settings: crate::chat::audio::AudioSettings,
    stt_key: Option<String>,
    tts_key: Option<String>,
    clear_stt_key: bool,
    clear_tts_key: bool,
) -> Result<AudioView, String> {
    let dir = config_dir(&app)?;
    let previous = crate::chat::audio::load(&dir);
    let mut settings = crate::chat::audio::normalize(settings);
    settings.stt.has_key = previous.stt.has_key;
    settings.stt.has_hex_key = previous.stt.has_hex_key;
    settings.tts.has_key = previous.tts.has_key;
    let secrets = secrets()?;
    use crate::chat::audio::{stt_address, tts_address};
    let hex = settings.stt.engine == "hex-http";
    let (name, had) = match hex {
        true => (crate::chat::audio::HEX_SECRET, previous.stt.has_hex_key),
        false => (crate::chat::audio::STT_SECRET, previous.stt.has_key),
    };
    // The local service keeps a key of its own, whatever was chosen before it.
    let was = crate::chat::audio::SttSettings {
        engine: match hex {
            true => "hex-http".into(),
            false => previous.stt.engine.clone(),
        },
        ..previous.stt.clone()
    };
    let was = stt_address(&was).filter(|_| hex || previous.stt.engine != "hex-http");
    let goes = stt_address(&settings.stt);
    let stt = crate::chat::egress::Key::settle(
        &secrets,
        name,
        (was.as_deref(), had),
        goes.as_deref(),
        (stt_key.as_deref(), clear_stt_key),
    );
    let stt = stt.await.map_err(|e| provider_key_error(e.into()))?;
    match hex {
        true => settings.stt.has_hex_key = stt,
        false => settings.stt.has_key = stt,
    }
    let (was, goes) = (tts_address(&previous.tts), tts_address(&settings.tts));
    let tts = crate::chat::egress::Key::settle(
        &secrets,
        crate::chat::audio::TTS_SECRET,
        (was.as_deref(), previous.tts.has_key),
        goes.as_deref(),
        (tts_key.as_deref(), clear_tts_key),
    );
    settings.tts.has_key = tts.await.map_err(|e| provider_key_error(e.into()))?;
    crate::chat::audio::save(&dir, &settings)?;
    if previous.stt != settings.stt {
        crate::speech_service::configure(&app, &previous.stt, &settings.stt)?;
    }
    chat_audio_settings(app)
}

#[tauri::command]
pub async fn chat_speech_service(app: AppHandle) -> Result<(u16, String), String> {
    tauri::async_runtime::spawn_blocking(move || crate::speech_service::start(&app))
        .await
        .map_err(|e| e.to_string())?
}

/// Voices for a text-to-speech engine: the account's voices for ElevenLabs, the known ones else.
#[tauri::command]
pub async fn chat_audio_voices(
    app: AppHandle,
    engine: String,
    base_url: String,
) -> Result<Vec<(String, String)>, String> {
    if engine == "elevenlabs" {
        return crate::chat::audio::elevenlabs_voices(
            &config_dir(&app)?,
            base_url.trim().trim_end_matches('/'),
        )
        .await
        .map_err(String::from);
    }
    Ok(crate::chat::audio::known_voices(&engine))
}

/// Only installed models see this phrase, even if the form has unsaved changes.
#[tauri::command]
pub async fn chat_compare_speech(
    app: AppHandle,
    audio: String,
    language: String,
) -> Result<Vec<crate::chat::local_models::Comparison>, String> {
    let ui = crate::chat::ui_language::shown_code(&config_dir(&app)?);
    let language = crate::chat::local_models::speech_language(&language, &ui);
    crate::chat::local_models::compare_speech(audio, language)
        .await
        .map_err(String::from)
}

/// Transcribes speech recorded in the composer (base64 audio). `live` marks a guess made while
/// the speaker is still talking (see `live.ts` in the page).
#[tauri::command]
pub async fn chat_transcribe(
    app: AppHandle,
    audio: String,
    mime: String,
    live: Option<bool>,
    local_only: Option<bool>,
    history: Option<String>,
    approved: Option<String>,
) -> Result<String, String> {
    use base64::Engine as _;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(audio.as_bytes())
        .map_err(|e| e.to_string())?;
    if bytes.len() > 25 * 1024 * 1024 {
        return Err("That recording is too long.".into());
    }
    let ext = match mime.split(';').next().unwrap_or_default() {
        "audio/ogg" => "ogg",
        "audio/mp4" | "audio/m4a" => "m4a",
        "audio/wav" | "audio/x-wav" => "wav",
        "audio/mpeg" => "mp3",
        _ => "webm",
    };
    let dir = config_dir(&app)?;
    let settings = crate::chat::audio::load(&dir).stt;
    crate::chat::audio::dictate(
        &dir,
        bytes,
        &format!("speech.{ext}"),
        &settings,
        (live.unwrap_or(false), local_only.unwrap_or(false)),
        history.as_deref().unwrap_or_default(),
        approved.as_deref(),
    )
    .await
    .map_err(String::from)
}

#[tauri::command]
pub async fn chat_speech_warm(
    app: AppHandle,
) -> Result<crate::chat::local_models::SpeechState, String> {
    let settings = crate::chat::audio::load(&config_dir(&app)?).stt;
    crate::chat::local_models::warm(settings)
        .await
        .map_err(String::from)
}
#[tauri::command]
pub async fn chat_speech_recommendation(app: AppHandle) -> Result<String, String> {
    let settings = crate::chat::audio::load(&config_dir(&app)?).stt;
    crate::chat::local_models::speech_recommendation(settings.device)
        .await
        .map_err(String::from)
}

#[tauri::command]
pub async fn chat_speech_activity(
    stream: String,
    audio: Option<Vec<f32>>,
) -> Option<crate::chat::local_models::Activity> {
    crate::chat::local_models::activity(stream, audio).await
}

// IPC: own permission (see permissions/windows.toml)
#[tauri::command]
pub fn chat_stt_builtin(app: AppHandle) -> Result<bool, String> {
    Ok(crate::chat::audio::load(&config_dir(&app)?).stt.engine == "builtin")
}
