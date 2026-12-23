use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

use super::*;

/// A model server on this computer that answers only the paths it is given, and notes what it
/// was asked: the path with its query, and the key.
pub(crate) struct Fake {
    pub(crate) address: String,
    asked: Arc<Mutex<Vec<(String, Option<String>)>>>,
    /// What it answers now, and what from the second request on.
    answers: Arc<Mutex<(Answers, Option<Answers>)>>,
}

type Answers = Vec<(&'static str, Value)>;

impl Fake {
    pub(crate) async fn start(answers: Answers) -> Fake {
        let asked: Arc<Mutex<Vec<(String, Option<String>)>>> = Default::default();
        let answers = Arc::new(Mutex::new((answers, None)));
        let (log, table) = (asked.clone(), answers.clone());
        let app = axum::Router::new().fallback(move |request: axum::extract::Request| async move {
            let path = request.uri().path().to_string();
            let key = request.headers().get("authorization");
            let key = key.map(|v| v.to_str().unwrap().to_string());
            log.lock().unwrap().push((request.uri().to_string(), key));
            let mut table = table.lock().unwrap();
            let found = table.0.iter().find(|(at, _)| *at == path);
            let answer = match found {
                Some((_, body)) => Ok(axum::Json(body.clone())),
                None => Err(axum::http::StatusCode::NOT_FOUND),
            };
            if let Some(then) = table.1.take() {
                table.0 = then;
            }
            answer
        });
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        Fake {
            address,
            asked,
            answers,
        }
    }

    pub(crate) fn now_answers(&self, answers: Answers) {
        self.answers.lock().unwrap().0 = answers;
    }

    /// Answers with `answers` once it has been asked a first time.
    pub(crate) fn then_answers(&self, answers: Answers) {
        self.answers.lock().unwrap().1 = Some(answers);
    }

    pub(crate) fn asked(&self) -> Vec<String> {
        let asked = self.asked.lock().unwrap();
        asked.iter().map(|(path, _)| path.clone()).collect()
    }

    /// Connects it as `vendor` in the settings of `dir`, as Settings saves it.
    pub(crate) fn connect(&self, dir: &Path, vendor: &str) {
        let mut file = providers::load(dir);
        let settings = file.providers.entry(vendor.into()).or_default();
        settings.enabled = true;
        settings.base_url = Some(format!("{}/v1", self.address));
        providers::save(dir, &file).unwrap();
    }
}

/// Ollama's `/api/ps`, with `model` loaded at `size`.
pub(crate) fn ollama_with(model: &str, size: u64) -> Answers {
    let running = json!({ "models": [
        { "name": "other:latest", "model": "other:latest", "context_length": 999_999 },
        { "name": model, "model": model, "context_length": size },
    ] });
    vec![("/api/ps", running)]
}

async fn size(answers: Answers, reference: &str) -> (Option<u64>, Vec<String>) {
    let dir = tempfile::tempdir().unwrap();
    let fake = Fake::start(answers).await;
    fake.connect(dir.path(), reference.split('/').next().unwrap());
    let server = OwnServer::of(&providers::load(dir.path()), reference).unwrap();
    (server.loaded_context(dir.path()).await, fake.asked())
}

#[tokio::test]
async fn ollama_says_what_the_model_is_loaded_with() {
    let (said, asked) = size(ollama_with("qwen3:latest", 16_384), "ollama/qwen3").await;
    assert_eq!(said, Some(16_384));
    assert_eq!(asked, ["/api/ps"]);
    // Another tag of the same model is another model.
    let (said, _) = size(ollama_with("qwen3:4b", 16_384), "ollama/qwen3").await;
    assert_eq!(said, None);
    let (said, _) = size(vec![("/api/ps", json!({ "models": [] }))], "ollama/qwen3").await;
    assert_eq!(said, None, "nothing is loaded yet");
}

#[tokio::test]
async fn a_llama_server_says_the_context_of_one_slot() {
    let props = json!({
        "default_generation_settings": { "id": 0, "n_ctx": 8_192 },
        "total_slots": 4,
    });
    let (said, asked) = size(vec![("/props", props)], "llamacpp/org/qwen3:Q4").await;
    assert_eq!(said, Some(8_192));
    assert_eq!(asked, ["/props?model=org%2Fqwen3%3AQ4&autoload=false"]);
}

#[tokio::test]
async fn lm_studio_says_what_the_copy_in_memory_has() {
    let models = json!({ "models": [
        { "key": "other", "max_context_length": 4_096, "loaded_instances": [] },
        { "key": "qwen/qwen3-8b", "max_context_length": 262_144, "loaded_instances": [
            { "id": "qwen/qwen3-8b", "config": { "context_length": 24_576 } },
            { "id": "qwen/qwen3-8b:2", "config": { "context_length": 12_288 } },
        ] },
    ] });
    let answers = || vec![("/api/v1/models", models.clone())];
    let (said, _) = size(answers(), "llamacpp/qwen/qwen3-8b").await;
    assert_eq!(said, Some(24_576));
    let (said, _) = size(answers(), "llamacpp/qwen/qwen3-8b:2").await;
    assert_eq!(said, Some(12_288));
    // Listed and not in memory: the most it could take is no answer.
    let (said, _) = size(answers(), "llamacpp/other").await;
    assert_eq!(said, None);
}

#[tokio::test]
async fn a_server_that_does_not_say_or_says_nonsense_gives_no_size() {
    // LM Studio answers 200 with an error at a path it does not know.
    let other = vec![(
        "/props",
        json!({ "error": "Unexpected endpoint or method" }),
    )];
    assert_eq!(size(other, "llamacpp/x").await.0, None);
    assert_eq!(size(Vec::new(), "llamacpp/x").await.0, None);
    assert_eq!(size(ollama_with("x:latest", 0), "ollama/x").await.0, None);
}

#[tokio::test]
async fn a_server_that_hangs_does_not_hold_the_message() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let server = OwnServer {
        vendor: "llamacpp",
        address: format!("http://{}", listener.local_addr().unwrap()),
        model: "x".into(),
        has_key: false,
    };
    let started = std::time::Instant::now();
    assert_eq!(server.loaded_context(dir.path()).await, None);
    assert!(started.elapsed() < LIMIT * 3, "{:?}", started.elapsed());
}

#[test]
fn only_a_persons_own_server_is_asked() {
    let mut file = ProvidersFile::default();
    let mut at = |vendor: &str, url: &str, model: &str| {
        file.providers.entry(vendor.into()).or_default().base_url = Some(url.into());
        OwnServer::of(&file, &format!("{vendor}/{model}")).map(|s| s.address)
    };
    let here = Some("http://127.0.0.1:8080".to_string());
    assert_eq!(at("llamacpp", "http://127.0.0.1:8080/v1/", "x"), here);
    assert_eq!(at("openai", "http://127.0.0.1:8080/v1", "x"), here);
    assert_eq!(
        at("ollama", "http://box.lan:11434", "x").as_deref(),
        Some("http://box.lan:11434")
    );
    // A gateway of a company, and services the app knows.
    assert_eq!(at("openai", "https://gateway.example/v1", "x"), None);
    assert_eq!(at("anthropic", "http://127.0.0.1:8080", "x"), None);
    assert_eq!(OwnServer::of(&file, "local/qwen3.5-9b"), None);
    // Without an address of its own, Ollama is where it installs itself.
    let ollama = OwnServer::of(&ProvidersFile::default(), "ollama/x").unwrap();
    assert_eq!(ollama.address, "http://localhost:11434");
    assert_eq!(OwnServer::of(&ProvidersFile::default(), "openai/x"), None);
}

#[tokio::test]
async fn private_keeps_a_server_elsewhere_from_being_asked() {
    let fake = Fake::start(ollama_with("x:latest", 8_192)).await;
    let private = egress::private_folder(false);
    fake.connect(private.path(), "ollama");
    let mut server = OwnServer::of(&providers::load(private.path()), "ollama/x").unwrap();
    assert_eq!(server.loaded_context(private.path()).await, Some(8_192));
    server.address = "http://box.lan:11434".into();
    let started = std::time::Instant::now();
    assert_eq!(server.loaded_context(private.path()).await, None);
    assert!(started.elapsed() < LIMIT, "refused, not tried");
}
