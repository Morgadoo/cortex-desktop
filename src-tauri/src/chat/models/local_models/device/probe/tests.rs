//! The startup test against a fake OpenAI-compatible server, and through the real sidecar with
//! `tests/fixtures/fake-llama-server.py` standing in for llama-server.

use super::super::{chain, Cpu, Gpu, GpuKind, GpuVendor, Hardware};
use super::*;
use std::sync::{Arc, Mutex};

/// A fake OpenAI-compatible server on 127.0.0.1 that answers every completion with `body`
/// (after `delay`) and records the requests.
async fn fake_server(
    body: serde_json::Value,
    delay: Duration,
) -> (String, Arc<Mutex<Vec<(Option<String>, serde_json::Value)>>>) {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = seen.clone();
    let app = axum::Router::new().route(
        "/v1/chat/completions",
        axum::routing::post(
            move |headers: axum::http::HeaderMap,
                  axum::Json(request): axum::Json<serde_json::Value>| {
                let body = body.clone();
                let log = log.clone();
                async move {
                    let auth = headers
                        .get("authorization")
                        .and_then(|v| v.to_str().ok())
                        .map(str::to_string);
                    log.lock().unwrap().push((auth, request));
                    tokio::time::sleep(delay).await;
                    axum::Json(body)
                }
            },
        ),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (format!("http://127.0.0.1:{port}/v1"), seen)
}

fn endpoint(base_url: &str) -> ServerEndpoint {
    ServerEndpoint {
        base_url: base_url.into(),
        key: Some("secret".into()),
        model: "qwen3.5:4b".into(),
    }
}

#[tokio::test]
async fn speed_comes_from_llama_servers_timings() {
    let (url, seen) = fake_server(
        serde_json::json!({
            "choices": [{ "message": { "content": "ok" } }],
            "usage": { "completion_tokens": 64 },
            "timings": { "predicted_per_second": 38.5, "prompt_per_second": 412.0 },
        }),
        Duration::ZERO,
    )
    .await;
    let (speed, prompt) = measure(&endpoint(&url)).await.unwrap();
    assert_eq!((speed, prompt), (38.5, Some(412.0)));
    let seen = seen.lock().unwrap();
    let (auth, request) = &seen[0];
    assert_eq!(auth.as_deref(), Some("Bearer secret"));
    assert_eq!(request["model"], "qwen3.5:4b");
    assert_eq!(request["max_tokens"], 64);
    assert_eq!(request["stream"], false);
    // About 512 tokens of text to read: ~4 characters a token.
    let prompt = request["messages"][0]["content"].as_str().unwrap();
    assert!((1_800..3_000).contains(&prompt.len()), "{}", prompt.len());
}

#[tokio::test]
async fn without_timings_speed_is_tokens_over_time() {
    let (url, _) = fake_server(
        serde_json::json!({ "choices": [], "usage": { "completion_tokens": 64 } }),
        Duration::from_millis(400),
    )
    .await;
    let (speed, prompt) = measure(&endpoint(&url)).await.unwrap();
    // 64 tokens in a little over 0.4 s.
    assert!((100.0..=160.0).contains(&speed), "{speed}");
    assert_eq!(prompt, None);
    let (url, _) = fake_server(serde_json::json!({ "choices": [] }), Duration::ZERO).await;
    assert!(
        measure(&endpoint(&url)).await.is_err(),
        "no tokens, no speed"
    );
}

#[tokio::test]
async fn only_this_computer_is_asked() {
    for url in [
        "http://192.168.1.10:8080/v1",
        "https://api.example.com/v1",
        "not a url",
    ] {
        let err = measure(&endpoint(url)).await.unwrap_err().to_string();
        assert!(
            err.contains("only talks to a server on this computer"),
            "{url}: {err}"
        );
    }
    assert!(crate::chat::egress::on_this_computer(
        "http://localhost:11434/v1"
    ));
    assert!(crate::chat::egress::on_this_computer(
        "http://[::1]:8080/v1"
    ));
    assert!(crate::chat::egress::on_this_computer(
        "http://127.0.0.1:1234/v1"
    ));
}

/// A fake server per device: `Some(speed)` answers at that speed, `None` fails to load.
struct Devices {
    speeds: Vec<(Option<&'static str>, Option<f64>)>,
    asked: Mutex<Vec<Option<String>>>,
}

impl LocalServer for Devices {
    fn picks_device(&self) -> bool {
        true
    }

    async fn endpoint(&self, device: &Device) -> Result<ServerEndpoint, ChatError> {
        let device = device.llama_device.as_deref();
        self.asked.lock().unwrap().push(device.map(str::to_string));
        let speed = self
            .speeds
            .iter()
            .find(|(d, _)| *d == device)
            .and_then(|(_, s)| *s)
            .ok_or_else(|| ChatError::Invalid("the driver could not load the model".into()))?;
        let (url, _) = fake_server(
            serde_json::json!({ "timings": { "predicted_per_second": speed } }),
            Duration::ZERO,
        )
        .await;
        Ok(endpoint(&url))
    }
}

fn hardware(gpus: Vec<Gpu>) -> Hardware {
    Hardware {
        ram_total_mb: Some(16_384),
        ram_free_mb: Some(10_000),
        gpus,
        cpu: Cpu::default(),
        apple_silicon: false,
        runtime_listed: false,
    }
}

fn gpu(name: &str, kind: GpuKind, llama: &str) -> Gpu {
    Gpu {
        name: name.into(),
        vendor: GpuVendor::Nvidia,
        kind,
        vram_mb: Some(8_192),
        free_mb: None,
        driver: Some("1".into()),
        llama_device: Some(llama.into()),
    }
}

#[tokio::test]
async fn a_device_that_fails_hands_over_to_the_next() {
    let chain = chain(
        &hardware(vec![gpu("Broken", GpuKind::Dedicated, "Vulkan1")]),
        false,
    );
    let server = Devices {
        speeds: vec![(Some("Vulkan1"), None), (Some("none"), Some(9.0))],
        asked: Mutex::new(Vec::new()),
    };
    let outcome = run(&server, &chain, &[]).await.unwrap();
    assert_eq!(outcome.failed[0].id, "gpu:Broken");
    assert_eq!(outcome.measured.len(), 1);
    assert_eq!(outcome.measured[0].device_id, "cpu");
    assert_eq!(outcome.measured[0].tokens_per_second, 9.0);
    // Known to fail on this driver: not tried again.
    let again = Devices {
        speeds: server.speeds.clone(),
        asked: Mutex::new(Vec::new()),
    };
    run(&again, &chain, &outcome.failed).await.unwrap();
    assert_eq!(*again.asked.lock().unwrap(), [Some("none".to_string())]);
}

#[tokio::test]
async fn a_dedicated_card_stops_the_test_and_an_integrated_one_is_compared() {
    let dedicated = chain(
        &hardware(vec![gpu("Big", GpuKind::Dedicated, "Vulkan1")]),
        false,
    );
    let server = Devices {
        speeds: vec![(Some("Vulkan1"), Some(40.0)), (Some("none"), Some(9.0))],
        asked: Mutex::new(Vec::new()),
    };
    let outcome = run(&server, &dedicated, &[]).await.unwrap();
    assert_eq!(outcome.measured.len(), 1, "the processor is not needed");
    let integrated = chain(
        &hardware(vec![gpu("Shared", GpuKind::Integrated, "Vulkan0")]),
        false,
    );
    let server = Devices {
        speeds: vec![(Some("Vulkan0"), Some(14.0)), (Some("none"), Some(9.0))],
        asked: Mutex::new(Vec::new()),
    };
    let outcome = run(&server, &integrated, &[]).await.unwrap();
    let ids: Vec<_> = outcome
        .measured
        .iter()
        .map(|m| m.device_id.as_str())
        .collect();
    assert_eq!(ids, ["gpu:Shared", "cpu"]);
    let test = TestResult {
        model: "local/x".into(),
        billions: Some(4.0),
        measured: outcome.measured,
        at: String::new(),
    };
    assert_eq!(
        super::super::automatic(&integrated, &[], Some(&test))
            .unwrap()
            .id,
        "gpu:Shared",
        "it measured faster than the processor"
    );
}

#[tokio::test]
async fn every_device_failing_is_an_error() {
    let chain = chain(&hardware(vec![]), false);
    let server = Devices {
        speeds: vec![],
        asked: Mutex::new(Vec::new()),
    };
    assert!(run(&server, &chain, &[]).await.is_err());
}

#[tokio::test]
async fn a_server_that_picks_its_own_device_is_measured_once() {
    let (url, seen) = fake_server(
        serde_json::json!({ "timings": { "predicted_per_second": 21.0 } }),
        Duration::ZERO,
    )
    .await;
    let chain = chain(
        &hardware(vec![gpu("Big", GpuKind::Dedicated, "Vulkan1")]),
        false,
    );
    let outcome = run(&ConfiguredServer(endpoint(&url)), &chain, &[])
        .await
        .unwrap();
    assert_eq!(outcome.measured.len(), 1);
    assert_eq!(outcome.measured[0].device_id, "gpu:Big");
    assert_eq!(seen.lock().unwrap().len(), 1);
}

/// A card that says nothing of itself: the startup test names each device anyway.
struct UnknownCard;

impl crate::chat::local_models::gpu::Probe for UnknownCard {
    fn read(&self) -> Option<crate::chat::local_models::gpu::Card> {
        Some(Default::default())
    }
}

/// The fake llama-server, copied out and made executable.
#[cfg(unix)]
fn fake_llama(dir: &Path) -> PathBuf {
    use std::os::unix::fs::PermissionsExt as _;
    let path = dir.join("llama-server");
    std::fs::copy(
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/fake-llama-server.py"
        ),
        &path,
    )
    .unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

#[cfg(unix)]
#[tokio::test]
async fn through_the_real_sidecar_on_each_device() {
    use crate::chat::local_models::gpu::{GpuMemory, Owner, Request, BUSY};
    use crate::chat::local_models::sidecar::{Sidecar, Timing};
    let dir = tempfile::tempdir().unwrap();
    let binary = fake_llama(dir.path());
    let model_dir = dir.path().join("qwen2.5-0.5b");
    std::fs::create_dir_all(&model_dir).unwrap();
    // `'static`, as the app's: the manager keeps how to unload it.
    let sidecar: &'static Sidecar = Box::leak(Box::new(Sidecar::with_timing(Timing {
        health_timeout: Duration::from_secs(15),
        backoff: Duration::from_millis(20),
        backoff_cap: Duration::from_millis(100),
        stable_after: Duration::from_secs(60),
        max_crashes: 3,
    })));
    let manager = GpuMemory::new(Arc::new(UnknownCard));
    // A card whose driver fails, then an integrated card and the processor to compare it with.
    let hw = hardware(vec![
        gpu("Broken", GpuKind::Dedicated, "Broken0"),
        gpu("Shared", GpuKind::Integrated, "Vulkan0"),
    ]);
    let server = SidecarServer {
        gpu: &manager,
        sidecar,
        hardware: &hw,
        binary,
        model_dir: model_dir.clone(),
        model: "qwen2.5-0.5b".into(),
    };
    let outcome = run(&server, &chain(&hw, false), &[]).await.unwrap();
    assert_eq!(outcome.failed.len(), 1, "{outcome:?}");
    assert_eq!(outcome.failed[0].id, "gpu:Broken");
    let speeds: Vec<_> = outcome
        .measured
        .iter()
        .map(|m| (m.device_id.as_str(), m.tokens_per_second))
        .collect();
    assert_eq!(speeds, [("gpu:Shared", 40.0), ("cpu", 8.0)]);
    // Each device was a start of its own, with `--device`.
    let starts = std::fs::read_to_string(model_dir.join("record.jsonl")).unwrap();
    for device in ["Broken0", "Vulkan0", "none"] {
        assert!(
            starts.contains(&format!("\"--device\", \"{device}\"")),
            "{device}: {starts}"
        );
    }
    // A chat answering with another built-in model keeps the card: the test waits its turn.
    manager
        .load(
            Request::new(Owner::Chat, "qwen3-4b", 3_000, || {}),
            |_| async { Ok::<_, ChatError>(()) },
        )
        .await
        .unwrap();
    let answering = manager.hold(Owner::Chat, "qwen3-4b").unwrap();
    let busy = run(&server, &chain(&hw, false), &[]).await.unwrap_err();
    assert_eq!(busy.to_string(), BUSY);
    drop(answering);
    sidecar.stop().await;
}
