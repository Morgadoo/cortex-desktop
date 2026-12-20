//! The local tier on Laya (R5.11): the `/v1/systemone` reader against a fake server, which
//! reader "Modelo do Decisor" picks, the fallback when Laya is missing, and that the tier never
//! talks to anything off this computer (Privado, #135).

use super::super::local::{on_this_computer, pick, Api, LocalEndpoint, LocalSource};
use super::super::*;
use super::nowhere;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use axum::extract::State as AxumState;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::post;
use axum::{Json, Router};
use serde_json::{json, Value};

use crate::chat::local_models::device::DecisorModel;

/// Every request the fake decision server got: body, `Authorization` header.
type Requests = Arc<Mutex<Vec<(Value, Option<String>)>>>;

/// What the fake decision server answers, and the requests it got.
#[derive(Clone)]
struct Served {
    reply: Result<Value, StatusCode>,
    requests: Requests,
}

async fn systemone(
    AxumState(s): AxumState<Served>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let auth = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .map(String::from);
    s.requests.lock().unwrap().push((body, auth));
    s.reply.clone().map(Json)
}

/// A fake `llama-server` serving a decision model, on a free port.
async fn fake_laya(reply: Result<Value, StatusCode>) -> (LocalEndpoint, Requests) {
    let requests = Arc::new(Mutex::new(Vec::new()));
    let app = Router::new()
        .route("/v1/systemone", post(systemone))
        .with_state(Served {
            reply,
            requests: requests.clone(),
        });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let endpoint = LocalEndpoint {
        base_url: format!("http://{addr}"),
        key: Some("per-start-key".into()),
        model: "laya-multilingual".into(),
        api: Api::SystemOne,
    };
    (endpoint, requests)
}

fn mode_question() -> Question {
    Question {
        id: "mode".into(),
        text: "Which model profile should answer this message?".into(),
        options: ["fast", "balanced", "smart"]
            .iter()
            .map(|o| Opt {
                name: (*o).into(),
                description: format!("{o} things"),
            })
            .collect(),
        threshold: 0.7,
        heuristic: None,
    }
}

/// llama.cpp's reply for one choice question, options in another order than asked.
fn answer(probabilities: Value) -> Value {
    json!({
        "model": "laya",
        "answers": { "mode": { "type": "choice", "choice": "smart",
            "probabilities": probabilities, "confidence": 0.8 } },
        "usage": { "input_tokens": 80, "output_tokens": 0 }
    })
}

#[tokio::test]
async fn laya_answers_by_option_name_in_the_question_s_order() {
    let reply = answer(json!({ "smart": 0.9, "fast": 0.04, "balanced": 0.06 }));
    let (endpoint, requests) = fake_laya(Ok(reply)).await;
    let decisor = Decisor::new().with_local(Arc::new(endpoint));
    let d = decisor
        .decide(&State::text("Corrige este código Rust"), &[mode_question()])
        .await
        .remove(0);
    assert_eq!(d.tier, Tier::Local);
    assert_eq!(d.chosen_name(), "smart");
    assert!(d.confident);
    assert_eq!(d.raw, vec![0.04, 0.06, 0.9]);
    assert!(d.reason.contains("decision model"), "{}", d.reason);

    let requests = requests.lock().unwrap();
    assert_eq!(requests.len(), 1, "one question, one request");
    let (body, auth) = &requests[0];
    assert_eq!(auth.as_deref(), Some("Bearer per-start-key"));
    assert_eq!(body["state"], "Corrige este código Rust");
    let q = &body["questions"]["mode"];
    assert_eq!(q["type"], "choice");
    assert_eq!(
        q["instructions"],
        "Which model profile should answer this message?"
    );
    assert_eq!(q["criteria"]["balanced"], "balanced things");
    assert_eq!(q["criteria"].as_object().unwrap().len(), 3);
}

#[tokio::test]
async fn a_reply_without_every_option_gives_no_answer() {
    let (endpoint, _) = fake_laya(Ok(answer(json!({ "fast": 0.5, "smart": 0.5 })))).await;
    let d = Decisor::new()
        .with_local(Arc::new(endpoint))
        .decide(&State::text("s"), &[mode_question()])
        .await
        .remove(0);
    assert_eq!(d.tier, Tier::None, "the next tier is tried; none is set up");
}

#[tokio::test]
async fn failed_flash_request_uses_the_local_chat_reader() {
    struct Readers(LocalEndpoint, LocalEndpoint);
    #[async_trait::async_trait]
    impl LocalSource for Readers {
        async fn endpoint(&self) -> Option<LocalEndpoint> {
            Some(self.0.clone())
        }
        fn chat_reader(&self) -> Option<LocalEndpoint> {
            Some(self.1.clone())
        }
    }
    let (mut flash, requests) = fake_laya(Err(StatusCode::NOT_IMPLEMENTED)).await;
    flash.model = crate::chat::local_models::FLASH.into();
    let (chat, _) = super::fake_llama(super::Fake {
        top: vec![(501, "1", 0.95), (500, "0", 0.04)],
        ..Default::default()
    })
    .await;
    let d = Decisor::new()
        .with_local(Arc::new(Readers(flash, chat)))
        .decide(&State::text("s"), &[mode_question()])
        .await
        .remove(0);
    assert_eq!(requests.lock().unwrap().len(), 1);
    assert_eq!(d.tier, Tier::Local);
}

#[tokio::test]
async fn a_server_that_is_not_a_decision_model_gives_no_answer() {
    // llama-server answers 501 when the model it serves is not a decision model.
    let (endpoint, requests) = fake_laya(Err(StatusCode::NOT_IMPLEMENTED)).await;
    let d = Decisor::new()
        .with_local(Arc::new(endpoint))
        .decide(&State::text("s"), &[mode_question()])
        .await
        .remove(0);
    assert_eq!(d.tier, Tier::None);
    assert_eq!(requests.lock().unwrap().len(), 1);
}

#[test]
fn a_long_state_is_cut_to_fit_one_batch() {
    let long = "á".repeat(systemone::MAX_STATE_CHARS * 2);
    let body = systemone::request(&State::text(long), &mode_question());
    assert_eq!(
        body["state"].as_str().unwrap().chars().count(),
        systemone::MAX_STATE_CHARS
    );
}

// ---- which reader -------------------------------------------------------------------------

fn at(url: &str, api: Api) -> LocalEndpoint {
    LocalEndpoint {
        base_url: url.into(),
        key: None,
        model: "m".into(),
        api,
    }
}

/// `pick` with counters on both sources.
fn picked(
    choice: DecisorModel,
    laya: Option<LocalEndpoint>,
    generative: Option<LocalEndpoint>,
) -> (Option<LocalEndpoint>, usize, usize) {
    let (asked_laya, asked_generative) = (AtomicUsize::new(0), AtomicUsize::new(0));
    let got = pick(
        choice,
        |_| {
            asked_laya.fetch_add(1, Ordering::SeqCst);
            laya
        },
        || {
            asked_generative.fetch_add(1, Ordering::SeqCst);
            generative
        },
    );
    (got, asked_laya.into_inner(), asked_generative.into_inner())
}

#[test]
fn flash_is_opt_in_and_uses_chat_when_missing() {
    let chat = at("http://localhost", Api::Grammar);
    let mut flash = at("http://localhost", Api::SystemOne);
    let got = pick(
        DecisorModel::Flash,
        |id| {
            assert_eq!(id, crate::chat::local_models::FLASH);
            flash.model = id.into();
            Some(flash.clone())
        },
        || panic!("Flash is ready"),
    );
    assert_eq!(got, Some(flash.clone()));
    assert_eq!(
        picked(DecisorModel::Flash, None, Some(chat.clone())),
        (Some(chat.clone()), 1, 1)
    );
    assert_eq!(
        picked(DecisorModel::default(), Some(flash), Some(chat.clone())),
        (Some(chat), 0, 1)
    );
}

#[test]
fn laya_falls_back_to_the_generative_model() {
    let laya = at("http://127.0.0.1:1", Api::SystemOne);
    let chat = at("http://127.0.0.1:2/v1", Api::Grammar);

    // Laya ready: it answers, and the chat model is not asked.
    let (got, l, g) = picked(DecisorModel::Laya, Some(laya.clone()), Some(chat.clone()));
    assert_eq!((got.map(|e| e.api), l, g), (Some(Api::SystemOne), 1, 0));

    // Laya missing or still starting: the chat model's generative reader.
    let (got, l, g) = picked(DecisorModel::Laya, None, Some(chat.clone()));
    assert_eq!((got.map(|e| e.api), l, g), (Some(Api::Grammar), 1, 1));

    // Neither: no local tier.
    assert_eq!(picked(DecisorModel::Laya, None, None).0, None);
}

#[test]
fn generative_is_the_default_never_asks_for_laya_and_off_asks_nothing() {
    // The measured default (R5.11 D9): R5.7's reader was right more often than Laya.
    assert_eq!(DecisorModel::default(), DecisorModel::Generative);
    let laya = at("http://127.0.0.1:1", Api::SystemOne);
    let chat = at("http://127.0.0.1:2/v1", Api::Grammar);
    // Asking for Laya would start its server: "generative" must not.
    let (got, l, g) = picked(
        DecisorModel::Generative,
        Some(laya.clone()),
        Some(chat.clone()),
    );
    assert_eq!((got.map(|e| e.api), l, g), (Some(Api::Grammar), 0, 1));
    let (got, l, g) = picked(DecisorModel::Off, Some(laya), Some(chat));
    assert_eq!((got, l, g), (None, 0, 0));
}

#[tokio::test]
async fn without_laya_downloaded_nothing_starts() {
    // Tests have no models folder with Laya in it: no server is started or served, so the
    // app's source falls back to the chat model, which is not served either.
    assert_eq!(
        crate::chat::local_models::decisor_server(crate::chat::local_models::LAYA),
        None
    );
    assert_eq!(local::SidecarSource.endpoint().await, None);
}

#[test]
fn the_setting_is_kept_per_computer() {
    use crate::chat::local_models::device::{self, Stored};
    let dir = tempfile::tempdir().unwrap();
    let models = dir.path().join("models");
    assert_eq!(device::load(&models).decisor, DecisorModel::Generative);
    let stored = Stored {
        decisor: DecisorModel::Off,
        ..Default::default()
    };
    device::save(&models, &stored).unwrap();
    assert_eq!(device::load(&models).decisor, DecisorModel::Off);
    let file = std::fs::read_to_string(dir.path().join("models/device.json")).unwrap();
    assert!(file.contains(r#""decisor": "off""#), "{file}");
}

// ---- never the cloud ----------------------------------------------------------------------

#[test]
fn only_addresses_on_this_computer_count() {
    for here in [
        "http://127.0.0.1:8080",
        "http://127.0.0.1:8080/v1",
        "http://127.1.2.3",
        "http://localhost:9",
        "http://LOCALHOST/v1",
        "http://[::1]:7",
    ] {
        assert!(on_this_computer(here), "{here}");
    }
    for away in [
        "https://api.anthropic.com/v1",
        "http://192.168.1.10:8080",
        "http://10.0.0.2",
        "http://0.0.0.0:8080",
        "http://localhost.example.com",
        "http://[::2]:7",
        "not a url",
        "",
    ] {
        assert!(!on_this_computer(away), "{away}");
    }
}

#[tokio::test]
async fn the_local_tier_sends_nothing_off_this_computer() {
    // A fake server on this computer, reached through a name that is not loopback: the tier
    // must refuse before any request, so the server sees nothing.
    let (laya, requests) = fake_laya(Ok(answer(json!({})))).await;
    let port = laya.base_url.rsplit(':').next().unwrap().to_string();
    for api in [Api::SystemOne, Api::Grammar] {
        let away = LocalEndpoint {
            base_url: format!("http://127.0.0.1.nip.invalid:{port}"),
            ..at("", api)
        };
        let started = std::time::Instant::now();
        let d = Decisor::new()
            .with_local(Arc::new(away))
            .decide(&State::text("O meu NIF é 123456789"), &[mode_question()])
            .await
            .remove(0);
        assert_eq!(d.tier, Tier::None);
        assert!(started.elapsed() < std::time::Duration::from_secs(1));
    }
    assert!(requests.lock().unwrap().is_empty());
    // And no request either when nothing listens on this computer.
    let d = Decisor::new()
        .with_local(Arc::new(nowhere()))
        .decide(&State::text("s"), &[mode_question()])
        .await
        .remove(0);
    assert_eq!(d.tier, Tier::None);
}

#[test]
fn with_privado_on_no_cloud_decision_model_is_used() {
    use crate::chat::providers::{self, ProviderSettings, ProvidersFile};
    let dir = tempfile::tempdir().unwrap();
    let mut file = ProvidersFile::default();
    file.providers.insert(
        "anthropic".into(),
        ProviderSettings {
            enabled: true,
            has_key: true,
            custom_models: vec![cloud::CLOUD_MODEL.into()],
            ..Default::default()
        },
    );
    providers::save(dir.path(), &file).unwrap();
    let state = State::text("Resume esta reunião");
    // Privado off: the router may ask Haiku 5.5 on the provider the person set up.
    assert!(routing::cloud_reference(dir.path(), &state).is_some());
    // Privado on: no cloud tier, whatever the local tier is (Laya by default).
    file.profiles.private = true;
    providers::save(dir.path(), &file).unwrap();
    assert_eq!(routing::cloud_reference(dir.path(), &state), None);
    let deciders = routing::deciders(dir.path(), None, false);
    assert!(deciders.router.cloud.is_none() && deciders.guard.cloud.is_none());
    assert!(deciders.router.local.is_some() && deciders.guard.local.is_some());
}
