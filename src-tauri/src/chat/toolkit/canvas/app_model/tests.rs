//! The `model` capability: denied without approval, Rápido only, the app's classification
//! enforced, B13, and the versions a permission covers.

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
    /// What happens while the request waits, before it asks the gate.
    meanwhile: Mutex<Option<Box<dyn FnOnce() + Send>>>,
}

impl Fake {
    fn new(rapido: Option<&'static str>, here: Option<&'static str>) -> Self {
        Fake {
            rapido,
            here,
            sent: Mutex::new(Vec::new()),
            meanwhile: Mutex::default(),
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
        if let Some(change) = self.meanwhile.lock().unwrap().take() {
            change();
            use crate::chat::egress::{Pass, Purpose};
            Pass::app(Purpose::Model).check("https://api.example.com")?;
        }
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
    call_from(dir, models, (id, 1)).await
}

async fn call_from(dir: &Path, models: &Fake, app: (&str, usize)) -> Result<AppAnswer, ChatError> {
    ask(
        dir,
        models,
        &AppCalls::default(),
        app,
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
    assert!(grant(dir.path(), &app.id, 1).is_err());
    assert!(fake.sent().is_empty());
}

#[tokio::test]
async fn approved_goes_to_rapido_only() {
    let dir = tempfile::tempdir().unwrap();
    let app = make_app(dir.path(), &["model"]);
    grant(dir.path(), &app.id, 1).unwrap();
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
    grant(dir.path(), &app.id, 1).unwrap();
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
    grant(dir.path(), &app.id, 1).unwrap();
    let fake = Fake::new(Some(CLOUD_RAPIDO), Some(HERE));
    let err = call(dir.path(), &fake, &app.id).await.unwrap_err();
    assert!(err.to_string().contains(NEEDS_ADVANCED));
    assert!(fake.sent().is_empty());
}

/// Saves a new version of `app` whose page says `text`.
fn change(dir: &Path, app: &Canvas, text: &str) {
    let page = format!("<!doctype html><html><body>{text}</body></html>");
    let by = "assistant";
    write_kind(dir, "c", Some(&app.id), None, &page, by, Some("app")).unwrap();
}

/// Which versions of `app`, from the first to `last`, are answered without a question.
async fn answered(dir: &Path, app: &Canvas, last: usize) -> Vec<usize> {
    let fake = Fake::new(Some(CLOUD_RAPIDO), None);
    let mut versions = Vec::new();
    for n in 1..=last {
        match call_from(dir, &fake, (&app.id, n)).await.unwrap() {
            AppAnswer::Answered { .. } => versions.push(n),
            AppAnswer::NeedsApproval { .. } => {}
        }
    }
    assert_eq!(fake.sent().len(), versions.len());
    versions
}

#[tokio::test]
async fn a_permission_covers_the_version_that_ran_and_the_later_ones() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let app = make_app(d, &["model"]);
    change(d, &app, "v2");
    grant(d, &app.id, 2).unwrap();
    change(d, &app, "v3");
    assert_eq!(answered(d, &app, 3).await, [2, 3]);
    // Allowed for the older one too, it covers everything since.
    grant(d, &app.id, 1).unwrap();
    assert_eq!(answered(d, &app, 3).await, [1, 2, 3]);
    // There is no such version: nothing is answered or recorded for it.
    for n in [0, 4] {
        let fake = Fake::new(Some(CLOUD_RAPIDO), None);
        assert!(call_from(d, &fake, (&app.id, n)).await.is_err());
        assert!(grant(d, &app.id, n).is_err());
    }
}

/// The person answered about the version they had in front of them.
#[tokio::test]
async fn a_version_saved_during_the_question_does_not_change_what_was_allowed() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let app = make_app(d, &["model"]);
    change(d, &app, "saved while the question is on screen");
    grant(d, &app.id, 1).unwrap();
    let store = ArtifactStore::local(d);
    let envelope = store.load(&app.id.parse().unwrap()).unwrap();
    let from = envelope.capabilities.unwrap().granted_for_version;
    assert_eq!(from, Some(envelope.versions[0].id));
}

#[tokio::test]
async fn an_app_that_stops_asking_loses_the_permission() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let app = make_app(d, &["model"]);
    grant(d, &app.id, 1).unwrap();
    change(d, &app, "v2");
    request(d, &app.id, &["connection:news".into()]).unwrap();
    change(d, &app, "v3");
    request(d, &app.id, &["model".into()]).unwrap();
    assert!(answered(d, &app, 3).await.is_empty(), "asked for anew");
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
    grant(dir, &app.id, 1).unwrap();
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

/// The permission of a version says that the app may ask, not where its text may go: what becomes
/// confidential after the yes and before the request is not sent.
#[tokio::test]
async fn an_allowed_version_sends_nothing_once_the_app_is_confidential() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path().to_path_buf();
    let _here = crate::chat::egress::in_folder(&d);
    let app = make_app(&d, &["model"]);
    grant(&d, &app.id, 1).unwrap();
    change(&d, &app, "v2");
    let fake = Fake::new(Some(CLOUD_RAPIDO), None);
    let (at, id) = (d.clone(), app.id.parse::<Uuid7>().unwrap());
    *fake.meanwhile.lock().unwrap() = Some(Box::new(move || {
        let store = ArtifactStore::local(&at);
        store
            .set_classification(&id, Classification::Confidential)
            .unwrap();
    }));
    let refused = call_from(&d, &fake, (&app.id, 2)).await.unwrap_err();
    assert!(
        refused.to_string().contains("confidential now"),
        "{refused}"
    );
    assert!(fake.sent().is_empty());
}

/// That everything stays on this computer is no reason to ask for less: a version that no
/// permission covers asks with Private on too.
#[tokio::test]
async fn private_does_not_stand_in_for_a_permission() {
    let dir = crate::chat::egress::private_folder(false);
    let d = dir.path();
    let app = make_app(d, &["model"]);
    change(d, &app, "v2");
    grant(d, &app.id, 2).unwrap();
    let fake = Fake::new(Some(HERE), Some(HERE));
    let first = call_from(d, &fake, (&app.id, 1)).await.unwrap();
    assert!(matches!(first, AppAnswer::NeedsApproval { .. }));
    assert!(fake.sent().is_empty());
}
