//! Voice: speech in and out, and the wake word.

use super::*;
use crate::chat::artifact_gate::Ask;

/// What the settings read to try a voice: the app's own words, of no chat (`settings/audio.ts`).
const VOICE_TEST: &str = "Hello! This is how answers will sound.";

/// Reads text aloud; returns base64 audio and its media type. `ui_language` is the interface's,
/// so a realtime voice reads Portuguese with a Portugal accent (R7.0). Text of a `chat` that stays on
/// this computer, or of one that is not known, is read only here.
#[tauri::command]
pub async fn chat_speak<R: tauri::Runtime>(
    app: AppHandle<R>,
    state: State<'_, ChatState>,
    text: String,
    chat: Option<String>,
    ui_language: Option<String>,
    manual: Option<bool>,
) -> Result<SpeechOut, String> {
    use base64::Engine as _;
    let dir = config_dir(&app)?;
    let settings = crate::chat::audio::load(&dir).tts;
    let prose = crate::chat::media::speakable(&text);
    if prose.is_empty() {
        return Err("There is nothing to read.".into());
    }
    let known = chat.filter(|id| matches!(store::find_conversation(&dir, id), Ok(Some(_))));
    let stays = match known {
        Some(id) => engine::text_stays(&state, &dir, Some(&id), &text),
        None => Ask::new(move || text != VOICE_TEST),
    };
    let unasked = crate::chat::audio::unasked_voice(&dir, &settings);
    if let Some(to) = unasked.filter(|_| !stays.stays()) {
        return Ok(SpeechOut::Ask {
            declined: settings.not_to == to,
            to,
            text: prose,
            rate: settings.speed,
            voice: settings.voice,
        });
    }
    if settings.engine == "mistral" && manual != Some(true) {
        return Ok(SpeechOut::Browser {
            text: prose,
            rate: settings.speed,
            voice: String::new(),
            here: true,
        });
    }
    let speaking = crate::chat::audio::speak(&dir, &prose, &settings, ui_language.as_deref());
    let spoken = match crate::chat::egress::only_while(stays.open(), speaking).await {
        // The chosen voice is elsewhere: this computer's reads it.
        Err(_) if settings.engine != "off" && stays.stays() => None,
        spoken => spoken?,
    };
    Ok(match spoken {
        Some((audio, mime)) => SpeechOut::Audio {
            data: base64::engine::general_purpose::STANDARD.encode(audio),
            mime,
        },
        // The page speaks it with the system voice.
        None => SpeechOut::Browser {
            text: prose,
            rate: settings.speed,
            voice: settings.voice,
            here: stays.stays() || crate::chat::egress::private_in(&dir),
        },
    })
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

/// The audio settings, with no destination for speech of `place` that stays here now.
#[tauri::command]
pub fn chat_audio_settings<R: tauri::Runtime>(
    app: AppHandle<R>,
    place: Option<engine::Place>,
) -> Result<AudioView, String> {
    let dir = config_dir(&app)?;
    let stays = place.is_some()
        && (crate::chat::egress::private_in(&dir)
            || engine::speech_stays(&app.state::<ChatState>(), &dir, place).stays());
    let file = crate::chat::providers::load(&dir);
    let settings = crate::chat::audio::load(&dir);
    let elsewhere = crate::chat::audio::attachment_destination(&settings.stt, &file);
    Ok(AudioView {
        mistral_transcription: crate::chat::audio::mistral::models(&file, false),
        mistral_speech: crate::chat::audio::mistral::models(&file, true),
        stays: stays && elsewhere.is_some(),
        attachment_destination: elsewhere.filter(|_| !stays),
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
    chat_audio_settings(app, None)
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
    if engine == "mistral" {
        return crate::chat::audio::mistral::voices(&config_dir(&app)?)
            .await
            .map_err(String::from);
    }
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
/// the speaker is still talking (see `live.ts` in the page); `place` is the chat it is said in.
#[tauri::command]
#[allow(clippy::too_many_arguments)] // what the window sends
pub async fn chat_transcribe<R: tauri::Runtime>(
    app: AppHandle<R>,
    audio: String,
    mime: String,
    live: Option<bool>,
    local_only: Option<bool>,
    history: Option<String>,
    approved: Option<String>,
    place: Option<engine::Place>,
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
    let file = format!("speech.{ext}");
    let hearing = crate::chat::audio::dictate(
        &dir,
        bytes,
        &file,
        &settings,
        (live.unwrap_or(false), local_only.unwrap_or(false)),
        history.as_deref().unwrap_or_default(),
        approved.as_deref(),
    );
    let stays = engine::speech_stays(&app.state::<ChatState>(), &dir, place);
    let heard = crate::chat::egress::only_while(stays.open(), hearing).await;
    heard.map_err(|failed| {
        let confidential = stays.stays();
        if settings.engine == "off" || !(confidential || crate::chat::egress::private_in(&dir)) {
            return failed.into();
        }
        // By the code the window keeps the recording (`staysSentence` in `core/privado.ts`).
        "[speech-stays] ".to_string() + &crate::chat::audio::unheard(&dir, confidential, &failed)
    })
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

#[cfg(test)]
mod speak_tests {
    use super::super::testing::{call, window};
    use super::*;
    use serde_json::json;

    #[tokio::test(flavor = "multi_thread")]
    async fn automatic_reading_never_dispatches_to_mistral() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        crate::chat::at_rest::hold(dir, crate::chat::at_rest::new_key());
        let mut settings = crate::chat::audio::load(dir);
        settings.tts.engine = "mistral".into();
        crate::chat::audio::save(dir, &settings).unwrap();
        let (app, window) = window(dir, tauri::generate_handler![super::chat_speak]);
        app.manage(ChatState::default());
        for manual in [None, Some(false)] {
            let result = call(
                &window,
                "chat_speak",
                json!({"text":VOICE_TEST, "manual":manual}),
            )
            .unwrap();
            assert_eq!(result["kind"], "browser");
            assert_eq!(result["here"], true);
        }
    }

    /// The voice service may be asked to read the text of an open chat and the settings' own sentence,
    /// and nothing of a chat that is confidential, refers to what is, or is not known. Asked through
    /// the activity log's entry, which comes before the key: no test reaches a keychain.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_voice_elsewhere_reads_no_text_that_stays() {
        use crate::chat::at_rest;
        use crate::chat::audit::{self, Outcome};
        if !audit::isolated("a_voice_elsewhere_reads_no_text_that_stays") {
            return;
        }
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        at_rest::hold(dir, at_rest::new_key());
        let mut settings = crate::chat::audio::load(dir);
        settings.tts.engine = "openai".into();
        settings.tts.base_url = "https://voice.example.org/v1".into();
        crate::chat::audio::save(dir, &settings).unwrap();
        for (id, said, confidential) in [
            ("open", "Hello", false),
            ("closed", "Hello", true),
            ("refers", r#"See <chat id="closed"/>"#, false),
        ] {
            let mut chat = store::Conversation::new(id.into(), None, None);
            chat.confidential = confidential;
            chat.messages = vec![rig_core::completion::Message::user(said)];
            store::save_conversation(dir, &chat).unwrap();
        }
        let (app, window) = window(dir, tauri::generate_handler![super::chat_speak]);
        app.manage(ChatState::default());
        let speak = |chat: Option<&str>, text: &str| {
            let said = call(&window, "chat_speak", json!({ "text": text, "chat": chat }));
            let entry = audit::entries(dir, None).pop().unwrap();
            (said, entry.outcome, entry.detail)
        };
        for (chat, text) in [(Some("open"), "Words"), (None, VOICE_TEST)] {
            let (_, outcome, _) = speak(chat, text);
            assert_eq!(outcome, Outcome::Approved);
        }
        for chat in [Some("closed"), Some("refers"), Some("gone"), None] {
            let (said, outcome, why) = speak(chat, "Words");
            let said = said.unwrap();
            assert_eq!(
                (&said["kind"], &said["here"]),
                (&json!("browser"), &json!(true))
            );
            assert_eq!((outcome, why.as_str()), (Outcome::Denied, "confidential"));
        }
        let page = include_str!("../../../../webview/pages/app/settings/audio.ts");
        assert!(page.contains(VOICE_TEST));
    }
}

#[cfg(test)]
mod speech_tests {
    use super::super::testing::{call, window};
    use super::*;
    use crate::chat::audit::{self, Outcome};
    use serde_json::{json, Value};

    const ELSEWHERE: &str = "https://voice.example.org/v1";

    /// A folder whose dictation goes to a service elsewhere, with an open and a confidential chat,
    /// and no model here. Only in a process of its own.
    fn folder() -> tempfile::TempDir {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        crate::chat::at_rest::hold(dir, crate::chat::at_rest::new_key());
        crate::chat::local_models::init(dir);
        let mut settings = crate::chat::audio::load(dir);
        settings.stt.engine = "openai".into();
        settings.stt.base_url = ELSEWHERE.into();
        crate::chat::audio::save(dir, &settings).unwrap();
        for id in ["open", "closed"] {
            let mut chat = store::Conversation::new(id.into(), None, None);
            chat.confidential = id == "closed";
            store::save_conversation(dir, &chat).unwrap();
        }
        tmp
    }

    fn private(dir: &std::path::Path, on: bool) {
        crate::chat::providers::update(dir, |file| file.profiles.private = on).unwrap();
    }

    /// A tenth of a second of sound, in base64.
    fn sound() -> String {
        use base64::Engine as _;
        let mut wav = b"RIFF\x00\x00\x00\x00WAVEfmt \x10\x00\x00\x00\x01\x00\x01\x00".to_vec();
        wav.extend([16_000u32.to_le_bytes(), 32_000u32.to_le_bytes()].concat());
        wav.extend(b"\x02\x00\x10\x00data\x80\x0c\x00\x00");
        wav.extend([7; 3200]);
        base64::engine::general_purpose::STANDARD.encode(wav)
    }

    fn place(chat: &str) -> Value {
        json!({ "chat": chat, "project": null, "text": "" })
    }

    /// Recorded and attached sound. With an approval for another service an open chat gets the
    /// answer it always got, which comes before any key: no test reaches a keychain.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_service_elsewhere_hears_nothing_that_stays() {
        if !audit::isolated("a_service_elsewhere_hears_nothing_that_stays") {
            return;
        }
        let tmp = folder();
        let dir = tmp.path();
        let (app, window) = window(
            dir,
            tauri::generate_handler![super::chat_transcribe, super::chat_audio_settings],
        );
        app.manage(ChatState::default());
        let hear = |place: Value, approved: Option<&str>| {
            let args = json!({ "audio": sound(), "mime": "audio/wav", "place": place, "approved": approved });
            let refused = call(&window, "chat_transcribe", args).unwrap_err();
            refused.as_str().unwrap().to_string()
        };
        let denied = || {
            let entry = audit::entries(dir, None).pop().unwrap();
            assert_eq!(
                (entry.outcome, entry.arguments.as_str()),
                (Outcome::Denied, "voice.example.org")
            );
            entry.detail
        };
        let settings = |place: Value| {
            let view = call(&window, "chat_audio_settings", json!({ "place": place })).unwrap();
            (
                view["stays"] == true,
                view["attachmentDestination"].is_null(),
            )
        };
        const CONFIDENTIAL: &str = "[speech-stays] This is confidential and there is no speech model here. Get one in Settings → Model.";
        const PRIVATE: &str = "[speech-stays] Private is on and there is no speech model here. Get one in Settings → Model.";

        assert_eq!(hear(place("closed"), None), CONFIDENTIAL);
        assert_eq!(denied(), "confidential");
        assert_eq!(hear(place("closed"), Some("")), CONFIDENTIAL);
        for ordinary in [place("open"), Value::Null] {
            assert!(hear(ordinary, Some("")).contains("destination changed"));
        }
        assert_eq!(settings(place("closed")), (true, true));
        assert_eq!(settings(place("open")), (false, false));

        private(dir, true);
        for anywhere in [place("open"), Value::Null] {
            assert_eq!(hear(anywhere, None), PRIVATE);
            assert_eq!(denied(), "private");
        }
        assert_eq!(settings(place("open")), (true, true));
        // The settings page names the service whatever Private says.
        assert_eq!(settings(Value::Null), (false, false));
    }

    /// What becomes confidential after the first look, while the key is read, is refused as the
    /// request starts, and that refusal is still known as one: nothing leaves, and the model here
    /// takes over.
    #[tokio::test]
    async fn speech_that_becomes_confidential_on_the_way_is_known_as_refused() {
        use crate::chat::{audio, egress, providers};
        use std::sync::atomic::{AtomicUsize, Ordering};
        let name = "speech_that_becomes_confidential_on_the_way_is_known_as_refused";
        if !audit::isolated_with_env(name, &[("OPENAI_API_KEY", "test")]) {
            return;
        }
        let tmp = folder();
        let dir = tmp.path();
        providers::update(dir, |file| {
            file.providers.entry("openai".into()).or_default().enabled = true;
        })
        .unwrap();
        let stt = audio::SttSettings {
            engine: "provider".into(),
            ..Default::default()
        };
        let asked = std::sync::Arc::new(AtomicUsize::new(0));
        let looks = asked.clone();
        let may_leave = move || looks.fetch_add(1, Ordering::SeqCst) == 0;
        let hearing = audio::transcribe(dir, vec![7; 3200], "a.wav", &stt, false, None);
        let why = egress::only_while(may_leave, hearing).await.unwrap_err();
        assert!(asked.load(Ordering::SeqCst) > 1, "asked again");
        assert!(audio::refused(&why), "{why}");
        let first = audit::entries(dir, None).pop().unwrap();
        assert_eq!(first.outcome, Outcome::Approved);
    }

    /// The soundtrack of an attached video, which the person is told about without the code.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_soundtrack_that_stays_is_not_sent() {
        let ffmpeg = |args: &[&str]| std::process::Command::new("ffmpeg").args(args).output();
        if ffmpeg(&["-version"]).is_err() || !audit::isolated("a_soundtrack_that_stays_is_not_sent")
        {
            return;
        }
        let tmp = folder();
        let dir = tmp.path();
        let video = dir.join("clip.mp4");
        let sources = "-v error -f lavfi -i testsrc=duration=3:size=64x64:rate=10 -f lavfi -i sine=duration=3 -pix_fmt yuv420p";
        let mut args: Vec<&str> = sources.split(' ').collect();
        args.push(video.to_str().unwrap());
        assert!(ffmpeg(&args).unwrap().status.success());
        use base64::Engine as _;
        let data = base64::engine::general_purpose::STANDARD.encode(std::fs::read(&video).unwrap());
        let (app, window) = window(
            dir,
            tauri::generate_handler![crate::chat::commands::chat_read_video],
        );
        app.manage(ChatState::default());
        let note = |chat: &str| {
            let args =
                json!({ "name": "clip.mp4", "data": data, "approved": "", "place": place(chat) });
            let read = call(&window, "chat_read_video", args).unwrap();
            read["note"].as_str().unwrap().to_string()
        };
        let why = |what: &str| format!("The soundtrack could not be transcribed: {what}");
        assert_eq!(note("closed"), why("This is confidential and there is no speech model here. Get one in Settings → Model."));
        assert!(note("open").contains("destination changed"));
        private(dir, true);
        assert_eq!(
            note("open"),
            why("Private is on and there is no speech model here. Get one in Settings → Model.")
        );
    }
}
