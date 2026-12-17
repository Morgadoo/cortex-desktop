//! The `model` capability: denied without approval, Rápido only, the app's classification
//! enforced, B13, a new version asks again.

use std::sync::Mutex;

use super::*;
use crate::chat::canvas::{write_kind, Canvas};

const CLOUD_RAPIDO: &str = "anthropic/claude-haiku-5-5";
const HERE: &str = "local/qwen3.5-0.8b";

/// Fake models: Rápido is `rapido`, the model here is `here`; every request is recorded.
struct Fake {
    rapido: Option<&'static str>,
    here: Option<&'static str>,
    sent: Mutex<Vec<(String, String)>>,
}

impl Fake {
    fn new(rapido: Option<&'static str>, here: Option<&'static str>) -> Self {
        Fake {
            rapido,
            here,
            sent: Mutex::new(Vec::new()),
        }
    }

    fn sent(&self) -> Vec<(String, String)> {
        self.sent.lock().unwrap().clone()
    }
}

#[async_trait]
impl AppModels for Fake {
    async fn rapido(&self) -> Option<String> {
        self.rapido.map(str::to_string)
    }
    async fn here(&self) -> Option<String> {
        self.here.map(str::to_string)
    }
    async fn complete(&self, model: &str, text: String, _: u64) -> Result<String, ChatError> {
        self.sent.lock().unwrap().push((model.to_string(), text));
        Ok(format!("answer from {model}"))
    }
}

fn make_app(dir: &Path, asks: &[&str]) -> Canvas {
    let app = write_kind(
        dir,
        "c",
        None,
        Some("Budget app"),
        "<!doctype html><html><body>salaries 4200</body></html>",
        "assistant",
        Some("app"),
    )
    .unwrap();
    let asks: Vec<String> = asks.iter().map(|s| s.to_string()).collect();
    request(dir, &app.id, &asks).unwrap();
    app
}

async fn call(dir: &Path, models: &Fake, id: &str) -> Result<AppAnswer, ChatError> {
    ask(
        dir,
        models,
        &AppCalls::default(),
        id,
        "secret salaries",
        None,
    )
    .await
}

#[tokio::test]
async fn denied_without_approval() {
    let dir = tempfile::tempdir().unwrap();
    let app = make_app(dir.path(), &["model"]);
    let fake = Fake::new(Some(CLOUD_RAPIDO), Some(HERE));
    let answer = call(dir.path(), &fake, &app.id).await.unwrap();
    assert_eq!(
        answer,
        AppAnswer::NeedsApproval {
            title: "Budget app".into()
        }
    );
    assert!(fake.sent().is_empty(), "no model is called before approval");
}

#[tokio::test]
async fn undeclared_is_refused_without_asking() {
    let dir = tempfile::tempdir().unwrap();
    let app = make_app(dir.path(), &[]);
    let fake = Fake::new(Some(CLOUD_RAPIDO), None);
    let err = call(dir.path(), &fake, &app.id).await.unwrap_err();
    assert!(err.to_string().contains(UNDECLARED));
    assert!(grant(dir.path(), &app.id).is_err());
    assert!(fake.sent().is_empty());
}

#[tokio::test]
async fn approved_goes_to_rapido_only() {
    let dir = tempfile::tempdir().unwrap();
    let app = make_app(dir.path(), &["model"]);
    grant(dir.path(), &app.id).unwrap();
    let fake = Fake::new(Some(CLOUD_RAPIDO), Some(HERE));
    let answer = call(dir.path(), &fake, &app.id).await.unwrap();
    assert_eq!(
        answer,
        AppAnswer::Answered {
            text: format!("answer from {CLOUD_RAPIDO}"),
            model: CLOUD_RAPIDO.into()
        }
    );
    assert_eq!(
        fake.sent(),
        [(CLOUD_RAPIDO.to_string(), "secret salaries".to_string())]
    );
}

#[tokio::test]
async fn a_confidential_app_stays_here_or_gets_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let app = make_app(dir.path(), &["model"]);
    grant(dir.path(), &app.id).unwrap();
    let store = ArtifactStore::local(dir.path());
    let id: Uuid7 = app.id.parse().unwrap();
    store
        .set_classification(&id, Classification::Confidential)
        .unwrap();

    let with_local = Fake::new(Some(CLOUD_RAPIDO), Some(HERE));
    let answer = call(dir.path(), &with_local, &app.id).await.unwrap();
    assert!(matches!(answer, AppAnswer::Answered { ref model, .. } if model == HERE));
    assert!(with_local.sent().iter().all(|(m, _)| m == HERE));

    let no_local = Fake::new(Some(CLOUD_RAPIDO), None);
    let err = call(dir.path(), &no_local, &app.id).await.unwrap_err();
    assert!(err.to_string().contains("Budget app"), "{err}");
    assert!(no_local.sent().is_empty(), "nothing leaves the computer");
}

#[tokio::test]
async fn model_and_a_ligacao_need_advanced_mode() {
    let dir = tempfile::tempdir().unwrap();
    let app = make_app(dir.path(), &["model"]);
    let store = ArtifactStore::local(dir.path());
    let id: Uuid7 = app.id.parse().unwrap();
    store
        .request_capabilities(
            &id,
            vec![Capability::Model, Capability::Connection("gmail".into())],
        )
        .unwrap();
    grant(dir.path(), &app.id).unwrap();
    let fake = Fake::new(Some(CLOUD_RAPIDO), Some(HERE));
    let err = call(dir.path(), &fake, &app.id).await.unwrap_err();
    assert!(err.to_string().contains(NEEDS_ADVANCED));
    assert!(fake.sent().is_empty());
}

#[tokio::test]
async fn a_new_version_asks_again() {
    let dir = tempfile::tempdir().unwrap();
    let app = make_app(dir.path(), &["model"]);
    grant(dir.path(), &app.id).unwrap();
    write_kind(
        dir.path(),
        "c",
        Some(&app.id),
        None,
        "<!doctype html><html><body>v2</body></html>",
        "assistant",
        Some("app"),
    )
    .unwrap();
    let fake = Fake::new(Some(CLOUD_RAPIDO), None);
    let answer = call(dir.path(), &fake, &app.id).await.unwrap();
    assert!(matches!(answer, AppAnswer::NeedsApproval { .. }));
}

#[test]
fn fifty_calls_an_hour() {
    let calls = AppCalls::default();
    for _ in 0..PER_HOUR {
        assert!(calls.take("a"));
    }
    assert!(!calls.take("a"));
    assert!(calls.take("b"), "each app has its own count");
}

#[test]
fn model_and_ligacoes_can_be_asked_for_and_nothing_else() {
    let dir = tempfile::tempdir().unwrap();
    let app = make_app(dir.path(), &[]);
    // R6.10: a Ligação is a capability an app can ask for now.
    request(
        dir.path(),
        &app.id,
        &["connection:gmail".into(), "model".into()],
    )
    .unwrap();
    assert!(request(dir.path(), &app.id, &["storage".into()]).is_err());
    assert!(request(dir.path(), &app.id, &["network".into()]).is_err());
    assert!(request(dir.path(), &app.id, &["connection:".into()]).is_err());
}

/// Turns the advanced setting "Apps may use the model and tools together" on or off.
fn allow_both(dir: &Path, on: bool) {
    let mut privacy = crate::chat::privacy::load(dir);
    privacy.apps_model_with_connections = on;
    crate::chat::privacy::save(dir, &privacy).unwrap();
}

/// An approved app that declares `model` and the Ligação `news`, with `classification`.
fn both(dir: &Path, classification: Classification) -> Canvas {
    let app = make_app(dir, &["model", "connection:news"]);
    let id: Uuid7 = app.id.parse().unwrap();
    ArtifactStore::local(dir)
        .set_classification(&id, classification)
        .unwrap();
    grant(dir, &app.id).unwrap();
    app
}

#[tokio::test]
async fn b13_off_refuses_and_on_allows() {
    let dir = tempfile::tempdir().unwrap();
    let app = both(dir.path(), Classification::Internal);
    let fake = Fake::new(Some(CLOUD_RAPIDO), Some(HERE));
    allow_both(dir.path(), false);
    let err = call(dir.path(), &fake, &app.id).await.unwrap_err();
    assert!(err.to_string().contains(NEEDS_ADVANCED));
    assert!(fake.sent().is_empty());
    allow_both(dir.path(), true);
    let answer = call(dir.path(), &fake, &app.id).await.unwrap();
    assert!(matches!(answer, AppAnswer::Answered { ref model, .. } if model == CLOUD_RAPIDO));
}

#[tokio::test]
async fn b13_on_still_keeps_a_confidential_app_here() {
    let dir = tempfile::tempdir().unwrap();
    let app = both(dir.path(), Classification::Confidential);
    allow_both(dir.path(), true);
    let fake = Fake::new(Some(CLOUD_RAPIDO), Some(HERE));
    let answer = call(dir.path(), &fake, &app.id).await.unwrap();
    assert!(matches!(answer, AppAnswer::Answered { ref model, .. } if model == HERE));
    assert!(
        fake.sent().iter().all(|(m, _)| m == HERE),
        "nothing went to the cloud"
    );
    let no_local = Fake::new(Some(CLOUD_RAPIDO), None);
    assert!(call(dir.path(), &no_local, &app.id).await.is_err());
    assert!(no_local.sent().is_empty());
}
