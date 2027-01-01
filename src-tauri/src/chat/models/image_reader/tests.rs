//! An image read outside a turn never reaches a fake cloud model with Privado on or when it is
//! confidential, reaches a fake model on this computer then, and reaches the cloud model as
//! before otherwise. The choice is tested over fake models; each path (library OCR, a recording
//! turned into a skill) over fake servers, with the requests they got.

use super::*;
use std::sync::{Arc, Mutex};

use axum::extract::State as AxumState;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{json, Value};

const CLOUD: &str = "anthropic/claude-haiku-5-5";
const HERE: &str = "ollama/qwen3.5-vl";

struct FakeEyes {
    private: bool,
    asked: Option<&'static str>,
    here: Vec<&'static str>,
}

#[async_trait]
impl Eyes for FakeEyes {
    fn private(&self) -> bool {
        self.private
    }
    fn runs_here(&self, model: &str) -> bool {
        crate::chat::profiles::runs_here(&Default::default(), model)
    }
    async fn asked(&self) -> Option<String> {
        self.asked.map(String::from)
    }
    async fn here(&self) -> Vec<String> {
        self.here.iter().map(|m| m.to_string()).collect()
    }
}

fn eyes(private: bool, here: &[&'static str]) -> FakeEyes {
    FakeEyes {
        private,
        asked: Some(CLOUD),
        here: here.to_vec(),
    }
}

async fn chosen(eyes: &FakeEyes, class: Classification) -> Result<String, String> {
    choose(eyes, class).await.map_err(String::from)
}

#[tokio::test]
async fn privado_keeps_the_image_here_or_refuses() {
    for class in [Classification::Public, Classification::Internal] {
        assert_eq!(
            chosen(&eyes(true, &[]), class).await.unwrap_err(),
            PRIVATE_NO_EYES
        );
        assert_eq!(chosen(&eyes(true, &[HERE]), class).await.unwrap(), HERE);
    }
    // A local model asked for that reads images is kept.
    let local = FakeEyes {
        private: true,
        asked: Some("ollama/other-vl"),
        here: vec![HERE, "ollama/other-vl"],
    };
    assert_eq!(
        chosen(&local, Classification::Internal).await.unwrap(),
        "ollama/other-vl"
    );
}

#[tokio::test]
async fn a_confidential_image_stays_here() {
    for class in [Classification::Confidential, Classification::Restricted] {
        assert_eq!(
            chosen(&eyes(false, &[]), class).await.unwrap_err(),
            CONFIDENTIAL_NO_EYES
        );
        assert_eq!(chosen(&eyes(false, &[HERE]), class).await.unwrap(), HERE);
    }
}

#[tokio::test]
async fn a_public_image_in_the_cloud_is_unchanged() {
    for class in [Classification::Public, Classification::Internal] {
        assert_eq!(chosen(&eyes(false, &[HERE]), class).await.unwrap(), CLOUD);
    }
    let none = FakeEyes {
        private: false,
        asked: None,
        here: vec![],
    };
    assert_eq!(
        chosen(&none, Classification::Internal).await.unwrap_err(),
        NO_MODEL
    );
}

#[tokio::test]
async fn a_cloud_model_listed_as_here_by_mistake_is_not_used() {
    let wrong = FakeEyes {
        private: true,
        asked: Some(CLOUD),
        here: vec![CLOUD],
    };
    assert_eq!(
        chosen(&wrong, Classification::Internal).await.unwrap_err(),
        PRIVATE_NO_EYES
    );
}

/// The bodies a fake server got on `/v1/chat/completions`.
type Got = Arc<Mutex<Vec<Value>>>;

/// A fake OpenAI-compatible server that lists `vision-model` and answers `reply`.
async fn server(reply: &'static str) -> (String, Got) {
    let got: Got = Arc::default();
    let app = Router::new()
        .route(
            "/v1/models",
            get(|| async { Json(json!({ "object": "list", "data": [{ "id": "vision-model" }] })) }),
        )
        .route(
            "/v1/chat/completions",
            post(
                move |AxumState(got): AxumState<Got>, Json(body): Json<Value>| async move {
                    got.lock().unwrap().push(body);
                    Json(json!({
                        "id": "1", "object": "chat.completion", "created": 0, "model": "vision-model",
                        "choices": [{ "index": 0, "finish_reason": "stop",
                            "message": { "role": "assistant", "content": reply } }],
                        "usage": { "prompt_tokens": 1, "completion_tokens": 1, "total_tokens": 2 }
                    }))
                },
            ),
        )
        .with_state(got.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (format!("http://{addr}/v1"), got)
}

/// A config folder whose default model is a cloud model at `cloud`, with a llama.cpp server on
/// this computer at `here` when given.
fn setup(
    cloud: &str,
    here: Option<&str>,
    private: bool,
    class: Classification,
) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let mut file = providers::ProvidersFile::default();
    // A gateway in the cloud, as the owner's: no key saved, so a request to it fails with
    // "Add an API key" before the network, and one that got through would show on its server.
    file.providers.insert(
        "openai".into(),
        providers::ProviderSettings {
            enabled: true,
            base_url: Some(cloud.into()),
            ..Default::default()
        },
    );
    if let Some(url) = here {
        file.providers.insert(
            "llamacpp".into(),
            providers::ProviderSettings {
                enabled: true,
                base_url: Some(url.into()),
                ..Default::default()
            },
        );
    }
    file.default_model = Some("openai/gpt-5-mini".into());
    file.backup_model = Some("openai/gpt-5-nano".into());
    file.profiles.private = private;
    providers::save(dir.path(), &file).unwrap();
    crate::chat::privacy::save(
        dir.path(),
        &crate::chat::privacy::PrivacySettings {
            default_classification: class,
            ..Default::default()
        },
    )
    .unwrap();
    dir
}

/// The two paths, each run once in `dir`: their outcomes.
async fn both_paths(dir: &Path) -> [Result<String, String>; 2] {
    let png = dir.join("scan.png");
    // A 1×1 PNG: what the image holds does not matter to the fakes.
    std::fs::write(
        &png,
        base64::Engine::decode(
            &base64::engine::general_purpose::STANDARD,
            "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNkYAAAAAYAAjCB0C8AAAAASUVORK5CYII=",
        )
        .unwrap(),
    )
    .unwrap();
    let ocr = read_text(dir, &png, "image/png", Classification::Internal)
        .await
        .map_err(String::from);
    let frames = [crate::chat::recorder::Frame {
        seconds: 1.0,
        window: "Files".into(),
        image: "/9j/4AAQSkZJRgABAQ==".into(),
    }];
    let draft = crate::chat::recorder::draft(dir, "openai/gpt-5-mini", &frames, "")
        .await
        .map(|d| d.name)
        .map_err(String::from);
    [ocr, draft]
}

const DRAFT: &str =
    r#"{"name": "rename-files", "description": "Renames files.", "body": "1. Open Files."}"#;

#[tokio::test]
async fn privado_with_no_model_here_sends_nothing_on_any_path() {
    let (cloud, cloud_got) = server(DRAFT).await;
    let dir = setup(&cloud, None, true, Classification::Internal);
    for outcome in both_paths(dir.path()).await {
        assert_eq!(outcome.unwrap_err(), PRIVATE_NO_EYES);
    }
    assert!(cloud_got.lock().unwrap().is_empty());
}

#[tokio::test]
async fn privado_reads_on_the_model_here() {
    let (cloud, cloud_got) = server(DRAFT).await;
    let (here, here_got) = server(DRAFT).await;
    let dir = setup(&cloud, Some(&here), true, Classification::Internal);
    let [ocr, draft] = both_paths(dir.path()).await;
    assert_eq!(ocr.unwrap(), DRAFT);
    assert_eq!(draft.unwrap(), "rename-files");
    let here_got = here_got.lock().unwrap();
    assert_eq!(here_got.len(), 2);
    assert!(here_got
        .iter()
        .all(|body| body.to_string().contains("image_url")));
    assert!(cloud_got.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_confidential_image_never_reaches_the_cloud() {
    let (cloud, cloud_got) = server(DRAFT).await;
    let dir = setup(&cloud, None, false, Classification::Confidential);
    for outcome in both_paths(dir.path()).await {
        assert_eq!(outcome.unwrap_err(), CONFIDENTIAL_NO_EYES);
    }
    let (here, here_got) = server(DRAFT).await;
    let dir = setup(&cloud, Some(&here), false, Classification::Confidential);
    for outcome in both_paths(dir.path()).await {
        assert!(outcome.is_ok(), "{outcome:?}");
    }
    assert_eq!(here_got.lock().unwrap().len(), 2);
    assert!(cloud_got.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_public_image_goes_to_the_cloud_model_as_before() {
    let (cloud, cloud_got) = server(DRAFT).await;
    let (here, here_got) = server(DRAFT).await;
    let dir = setup(&cloud, Some(&here), false, Classification::Public);
    let outcomes = both_paths(dir.path()).await;
    // The cloud model was asked: with no key saved it stops before the network, and with a key
    // in the environment its server got both.
    let sent = cloud_got.lock().unwrap().len();
    for outcome in outcomes {
        match outcome {
            Ok(_) => assert_eq!(sent, 2),
            Err(e) => assert!(e.contains("Add an API key for OpenAI"), "{e}"),
        }
    }
    assert!(here_got.lock().unwrap().is_empty());
}
