use super::*;
use axum::{
    body::Bytes,
    http::{HeaderMap, Uri},
    routing::{get, post},
    Json, Router,
};

fn frame() -> Vec<u8> {
    let mut bytes = vec![0xff, 0xfb, 0x90, 0];
    bytes.resize(417, 0);
    bytes
}

async fn serve(router: Router) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let root = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    root
}

fn fake<'a>(dir: &Path, root: &'a str) -> Connection<'a> {
    Connection {
        root,
        client: http(dir, root).unwrap().direct(),
        key: Key::new("synthetic", root).unwrap(),
    }
}

#[tokio::test]
async fn both_speech_formats_round_trip_through_multipart() {
    let dir = tempfile::tempdir().unwrap();
    for binary in [false, true] {
        let root = serve(Router::new().route("/v1/audio/speech", post(move |headers: HeaderMap, Json(body): Json<Value>| async move {
            assert_eq!(headers["authorization"], "Bearer synthetic");
            assert_eq!(body, json!({"model":"tts", "input":"Lisboa", "voice_id":"voice_480", "response_format":"mp3"}));
            if binary { ([("content-type", "audio/mpeg")], frame()) }
            else { ([("content-type", "application/json; charset=utf-8")], json!({"audio_data":STANDARD.encode(frame())}).to_string().into_bytes()) }
        })).route("/v1/audio/transcriptions", post(|headers: HeaderMap, body: Bytes| async move {
            assert_eq!(headers["authorization"], "Bearer synthetic");
            let text = String::from_utf8_lossy(&body);
            assert!(text.contains("name=\"model\"\r\n\r\nstt"));
            assert!(text.contains("name=\"file\"; filename=\"speech.mp3\""));
            assert!(text.contains("name=\"language\"\r\n\r\npt"));
            assert!(body.windows(417).any(|w| w == frame()));
            Json(json!({"text":"Lisboa"}))
        }))).await;
        let api = fake(dir.path(), &root);
        let bytes = api.speech("tts", "voice_480", "Lisboa").await.unwrap();
        assert_eq!(bytes, frame());
        assert_eq!(
            api.recording("stt", "pt", bytes, "speech.mp3")
                .await
                .unwrap(),
            "Lisboa"
        );
    }
}

#[tokio::test]
async fn two_pages_and_repeated_token() {
    let dir = tempfile::tempdir().unwrap();
    for cycle in [false, true] {
        let root = serve(Router::new().route("/v2/audio/voices", get(move |uri: Uri| async move {
            match uri.query().unwrap() {
                "type=preset&page_size=50" => Json(json!({"data":[{"type":"preset","name":"Mary","id":"voice_1787"},{"type":"private","id":"other"}], "next_page_token":"a&b"})),
                "type=preset&page_size=50&page_token=a%26b" => Json(json!({"data":[{"type":"preset","id":"opaque","slug":"voice_480","name":"Gabriela","languages":["pt"]}],"next_page_token":cycle.then_some("a&b")})),
                _ => panic!("unexpected query"),
            }
        }))).await;
        let result = fake(dir.path(), &root).presets().await;
        if cycle {
            assert!(result.is_err());
        } else {
            assert_eq!(
                result.unwrap(),
                vec![
                    ("voice_1787".into(), "Mary".into()),
                    ("voice_480".into(), "Gabriela — pt".into())
                ]
            );
        }
    }
}

#[test]
fn invalid_or_oversized_speech_is_rejected() {
    for (mime, bytes) in [
        ("text/html", frame()),
        ("audio/mpeg", b"ID3".to_vec()),
        ("application/json", br#"{"audio_data":"!!!"}"#.to_vec()),
        ("application/json", br#"{"audio_data":"e30="}"#.to_vec()),
    ] {
        assert!(decode(mime, bytes, 500).is_err());
    }
    assert!(decode("audio/mpeg", frame(), 416).is_err());
    assert!(decode(
        "application/json",
        json!({"audio_data":STANDARD.encode(frame())})
            .to_string()
            .into_bytes(),
        416
    )
    .is_err());
}

#[tokio::test]
async fn private_and_changed_destination_stop_before_credentials() {
    let dir = egress::private_folder(true);
    for op in [Operation::Voices, Operation::Speak, Operation::Transcribe] {
        assert!(op.pass(dir.path()).check(ROOT).is_err());
    }
    let mut file = ProvidersFile::default();
    let provider = file.providers.entry("mistral".into()).or_default();
    provider.enabled = true;
    provider.has_key = true;
    provider.base_url = Some(format!("{ROOT}/v1"));
    let model = |id: &str, role: &str, aliases: Vec<&str>| {
        json!({
            "id":id, "aliases":aliases, "capabilities":[role], "context":null, "preview":true
        })
    };
    file.mistral_inventory = Some(
        serde_json::from_value(json!({
            "root":ROOT, "at":"test", "models":[
                model("small", "audio_transcription", vec![]),
                model("live", "audio_transcription_realtime", vec![]),
                model("voxtral-mini-transcribe-realtime-3-1", "audio_transcription", vec![]),
                model("mini", "audio_transcription", vec!["voxtral-mini-transcribe-3-1"]),
                model("tts", "audio_speech", vec![]),
            ]
        }))
        .unwrap(),
    );
    assert_eq!(models(&file, false), ["mini", "small"]);
    assert_eq!(models(&file, true), ["tts"]);
    file.providers.get_mut("mistral").unwrap().base_url =
        Some("https://api.mistral.ai.example/v1".into());
    assert!(!configured(&file));
    assert!(models(&file, true).is_empty());
    let mut settings = super::super::AudioSettings::default();
    assert_eq!(settings.stt.engine, "builtin");
    settings.stt.engine = "mistral".into();
    settings.tts.engine = "mistral".into();
    settings.stt.auto_send = true;
    settings.tts.auto_play = true;
    let settings = super::super::normalize(settings);
    assert!(!settings.stt.auto_send && !settings.tts.auto_play);
    assert!(super::super::transcribe(
        dir.path(),
        frame(),
        "speech.mp3",
        &settings.stt,
        false,
        None
    )
    .await
    .is_err());
}
