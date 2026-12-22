use super::{secret, ChatError, SttSettings, HEX_SECRET};
use crate::chat::egress;
use reqwest::multipart::{Form, Part};
use serde_json::Value;
use std::{net::Ipv4Addr, path::Path, time::Duration};

const MODEL: &str = "whisper-1";

fn failure() -> ChatError {
    ChatError::Invalid("Check the local Hex service, port and API key.".into())
}

pub(super) async fn transcribe(
    dir: &Path,
    settings: &SttSettings,
    audio: Vec<u8>,
) -> Result<String, ChatError> {
    let key = secret(HEX_SECRET)
        .await?
        .filter(|k| !k.trim().is_empty())
        .ok_or_else(failure)?;
    request(dir, settings.hex_port, &settings.language, audio, &key).await
}

// Accept the recorder's canonical mono PCM16 WAV layout only.
fn pcm_wav(bytes: &[u8]) -> bool {
    bytes.len() > 44
        && bytes.len().is_multiple_of(2)
        && &bytes[..4] == b"RIFF"
        && bytes[4..8] == ((bytes.len() - 8) as u32).to_le_bytes()
        && &bytes[8..24] == b"WAVEfmt \x10\0\0\0\x01\0\x01\0"
        && &bytes[32..40] == b"\x02\0\x10\0data"
        && bytes[40..44] == ((bytes.len() - 44) as u32).to_le_bytes()
}

async fn json(request: reqwest::RequestBuilder) -> Result<Value, ChatError> {
    let response = request.send().await.map_err(|_| failure())?;
    if !response.status().is_success() {
        return Err(failure());
    }
    response.json().await.map_err(|_| failure())
}

async fn request(
    dir: &Path,
    port: u16,
    language: &str,
    audio: Vec<u8>,
    key: &str,
) -> Result<String, ChatError> {
    if port == 0 || !pcm_wav(&audio) {
        return Err(failure());
    }
    let language = match language {
        "" | "auto" => "auto",
        "pt" | "en" => language,
        _ => return Err(failure()),
    };
    let base = format!("http://{}:{port}/v1", Ipv4Addr::LOCALHOST);
    egress::check_in(dir, egress::Purpose::Speech, &base)?;
    let client: reqwest::Client =
        crate::support::http::loopback_client(Duration::from_secs(120)).map_err(|_| failure())?;
    let models = json(client.get(format!("{base}/models")).bearer_auth(key)).await?;
    if !models["data"]
        .as_array()
        .is_some_and(|list| list.iter().any(|m| m["id"] == MODEL))
    {
        return Err(failure());
    }
    let wav = Part::bytes(audio)
        .file_name("speech.wav")
        .mime_str("audio/wav")
        .map_err(|_| failure())?;
    let form = Form::new()
        .text("model", MODEL)
        .text("language", language.to_owned())
        .part("file", wav);
    let result = json(
        client
            .post(format!("{base}/audio/transcriptions"))
            .bearer_auth(key)
            .multipart(form),
    )
    .await?;
    result["text"]
        .as_str()
        .map(|s| s.trim().to_owned())
        .ok_or_else(failure)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::realtime_speech::wav;

    #[test]
    fn hex_requires_explicit_selection() {
        use super::super::{load, normalize, save, AudioSettings, STT_SECRET};
        let dir = tempfile::tempdir().unwrap();
        let mut settings = AudioSettings::default();
        assert_eq!(settings.stt.engine, "builtin");
        assert_ne!(HEX_SECRET, STT_SECRET);
        settings.stt.engine = "hex-http".into();
        settings.stt.hex_port = 8765;
        save(dir.path(), &normalize(settings.clone())).unwrap();
        assert_eq!(load(dir.path()).stt, settings.stt);
    }
    use axum::{
        body::Bytes,
        http::HeaderMap,
        response::Redirect,
        routing::{get, post},
        Router,
    };

    async fn serve(router: Router) -> u16 {
        let listener = tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .await
            .unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
        port
    }

    #[tokio::test]
    async fn local_multipart_in_private_mode() {
        let dir = egress::private_folder(true);
        for language in ["auto", "pt", "en"] {
            let router = Router::new()
                .route(
                    "/v1/models",
                    get(|headers: HeaderMap| async move {
                        assert_eq!(headers["authorization"], "Bearer synthetic");
                        r#"{"data":[{"id":"whisper-1"}]}"#
                    }),
                )
                .route(
                    "/v1/audio/transcriptions",
                    post(move |headers: HeaderMap, body: Bytes| async move {
                        assert_eq!(headers["authorization"], "Bearer synthetic");
                        let text = String::from_utf8_lossy(&body);
                        assert!(text.contains("name=\"model\"\r\n\r\nwhisper-1"));
                        assert!(text.contains(&format!("name=\"language\"\r\n\r\n{language}")));
                        assert!(text.contains("name=\"file\"; filename=\"speech.wav\""));
                        assert!(body.windows(46).any(|w| w == wav(&[0, 0])));
                        r#"{"text":" hello "}"#
                    }),
                );
            let port = serve(router).await;
            assert_eq!(
                request(dir.path(), port, language, wav(&[0, 0]), "synthetic")
                    .await
                    .unwrap(),
                "hello"
            );
        }
    }

    #[tokio::test]
    async fn incompatible_models_stop_before_upload() {
        let dir = egress::private_folder(false);
        let router = Router::new()
            .route(
                "/v1/models",
                get(|| async { r#"{"data":[{"id":"other"}]}"# }),
            )
            .route(
                "/v1/audio/transcriptions",
                post(|| async { r#"{"text":"unexpected"}"# }),
            );
        let port = serve(router).await;
        assert!(request(dir.path(), port, "", wav(&[0, 0]), "synthetic")
            .await
            .is_err());
    }

    #[tokio::test]
    async fn rejects_redirects_and_invalid_audio() {
        let dir = egress::private_folder(true);
        let router = Router::new()
            .route(
                "/v1/models",
                get(|| async { Redirect::temporary("/other") }),
            )
            .route(
                "/other",
                get(|| async { r#"{"data":[{"id":"whisper-1"}]}"# }),
            )
            .route(
                "/v1/audio/transcriptions",
                post(|| async { r#"{"text":"unexpected"}"# }),
            );
        let port = serve(router).await;
        assert!(request(dir.path(), port, "", wav(&[0, 0]), "synthetic")
            .await
            .is_err());
        let mut wrong = wav(&[0, 0]);
        wrong[20] = 3;
        assert!(!pcm_wav(&wrong));
        assert!(!pcm_wav(b"RIFF"));
    }
}
