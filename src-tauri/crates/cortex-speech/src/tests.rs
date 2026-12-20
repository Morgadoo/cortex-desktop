//! Contract tests without weights or microphone access.
use super::*;
use tower::ServiceExt;
#[test]
fn malformed_credentials_name_the_file_without_printing_contents() {
    let path = Path::new("example.token");
    for data in [vec![0xff; 64], vec![b'a'; 63], vec![b'z'; 64]] {
        let error = validate_credential(path, data).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
        assert!(error.to_string().contains("example.token"));
        assert!(error.to_string().contains("64 hexadecimal characters"));
        assert!(!error.to_string().contains("zzz"));
    }
    assert!(validate_credential(path, vec![b'A'; 64]).is_ok());
}
#[tokio::test]
async fn browser_stream_keeps_identical_segments() {
    use futures_util::{SinkExt, StreamExt};
    use tokio_tungstenite::tungstenite::{client::IntoClientRequest, Message};
    let app = router(Arc::new(App {
        token: "test".into(),
        model: "tiny".into(),
        worker: Mutex::new(worker()),
    }));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mut req = format!("ws://{}/v1/audio/stream", listener.local_addr().unwrap())
        .into_client_request()
        .unwrap();
    req.headers_mut()
        .insert("sec-websocket-protocol", "speech, test".parse().unwrap());
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let (mut socket, _) = tokio_tungstenite::connect_async(req).await.unwrap();
    socket.send(Message::Text("pt".into())).await.unwrap();
    for _ in 0..2 {
        socket
            .send(Message::Binary(vec![64; 32000].into()))
            .await
            .unwrap();
        socket
            .send(Message::Binary(vec![0; 19200].into()))
            .await
            .unwrap();
    }
    socket.send(Message::Text("end".into())).await.unwrap();
    let mut finals = Vec::new();
    let mut partials = 0;
    while let Some(Ok(msg)) = socket.next().await {
        let value: Value = serde_json::from_str(msg.to_text().unwrap()).unwrap();
        match value["type"].as_str() {
            Some("final") => finals.push(value["text"].clone()),
            Some("partial") => partials += 1,
            Some("done") => break,
            _ => panic!("unexpected event"),
        }
    }
    assert!(partials >= 2);
    assert_eq!(finals, vec!["again again", "again again"]);
    server.abort();
}
struct Fake;
impl engine::Engine for Fake {
    fn decode(&mut self, audio: &[f32], language: &str, live: bool) -> Option<String> {
        if live {
            assert_eq!(language, "pt");
            assert!(audio.len() >= 16000);
        }
        Some("again again".into())
    }
}
fn worker() -> Worker {
    Worker {
        load: Box::new(|| {
            Some(engine::Loaded {
                device: "cpu".into(),
                engine: Box::new(Fake),
            })
        }),
        loaded: None,
        used: Instant::now(),
    }
}
#[test]
fn idle_releases_only_after_deadline() {
    let mut w = worker();
    w.run(&[], "", Decode::File);
    w.used -= Duration::from_secs(601);
    w.expire(Duration::ZERO);
    assert!(w.loaded.is_some());
    w.expire(Duration::from_secs(600));
    assert!(w.loaded.is_none());
    assert!(w.run(&[], "", Decode::File).is_some());
}
#[tokio::test]
async fn authenticated_api() {
    use axum::body::{to_bytes, Body};
    let app = router(Arc::new(App {
        token: "test".into(),
        model: "tiny".into(),
        worker: Mutex::new(worker()),
    }));
    for path in ["/v1/models", "/v1/audio/stream"] {
        let req = Request::builder().uri(path).body(Body::empty()).unwrap();
        assert_eq!(app.clone().oneshot(req).await.unwrap().status(), 401);
    }
    for format in ["json", "text", "verbose_json"] {
        let mut body = Vec::new();
        for (key, value) in [
            ("model", "whisper-1"),
            ("language", "pt"),
            ("response_format", format),
        ] {
            write!(
                body,
                "--x\r\nContent-Disposition: form-data; name=\"{key}\"\r\n\r\n{value}\r\n"
            )
            .unwrap();
        }
        write!(
            body,
            "--x\r\nContent-Disposition: form-data; name=\"file\"; filename=\"a.wav\"\r\n\r\n"
        )
        .unwrap();
        let mut bytes = io::Cursor::new(Vec::new());
        let mut wav = hound::WavWriter::new(
            &mut bytes,
            hound::WavSpec {
                channels: 1,
                sample_rate: 16000,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            },
        )
        .unwrap();
        wav.write_sample(10i16).unwrap();
        wav.finalize().unwrap();
        body.extend(bytes.into_inner());
        body.extend(b"\r\n--x--\r\n");
        let req = Request::post("/v1/audio/transcriptions")
            .header("Authorization", "Bearer test")
            .header("Content-Type", "multipart/form-data; boundary=x")
            .body(Body::from(body))
            .unwrap();
        let res = app.clone().oneshot(req).await.unwrap();
        assert_eq!(res.status(), 200);
        let bytes = to_bytes(res.into_body(), 1024).await.unwrap();
        if format == "text" {
            assert_eq!(bytes, "again again")
        } else {
            let v: Value = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(v["text"], "again again");
            assert_eq!(v.get("duration").is_some(), format == "verbose_json");
        }
    }
    let req = Request::get("/v1/models")
        .header("Authorization", "Bearer test")
        .body(Body::empty())
        .unwrap();
    let bytes = to_bytes(app.oneshot(req).await.unwrap().into_body(), 1024)
        .await
        .unwrap();
    assert_eq!(
        serde_json::from_slice::<Value>(&bytes).unwrap()["data"][0]["device"],
        "cpu"
    );
}
