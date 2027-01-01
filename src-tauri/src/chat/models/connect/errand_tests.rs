//! With Privado on, no errand outside a turn reaches a cloud model (R5.8): every place in the
//! code that asks a model is listed below with why it is safe, the rule is tested over fake rungs,
//! and the one request errands share (`ask_text`) over a fake cloud server and a fake server here.

use super::*;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use axum::extract::State as AxumState;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{json, Value};

use crate::chat::decisor::routing::Rungs;
use crate::chat::profiles::Profile;

/// Every source file that asks a model for a reply, and why it cannot reach the cloud with
/// Privado on. A new one fails [`every_place_that_asks_a_model_is_listed`] until it is listed.
const ENTRY_POINTS: &[(&str, &str)] = &[
    // Errands: their request goes through `ask_text`/`ask_text_gated`, which applies `errand`.
    (
        "chat/commands/agents_commands.rs",
        "agent and workflow drafts: ask_text",
    ),
    (
        "chat/commands/conversations_commands.rs",
        "follow-ups, autocomplete, rewrites: ask_text; skipped quietly",
    ),
    (
        "chat/commands/search_commands.rs",
        "search answers: ask_text_gated",
    ),
    (
        "chat/commands/writing_commands.rs",
        "Improve with AI, translations: ask_text_gated",
    ),
    (
        "chat/multimedia/recorder.rs",
        "recording to skill: image_reader, then ask_text_gated",
    ),
    (
        "chat/models/image_reader.rs",
        "library OCR: image_reader, then ask_text_gated",
    ),
    (
        "chat/turn/engine/titles.rs",
        "chat titles: ask_text_gated; a title is skipped",
    ),
    (
        "chat/turn/engine/reflection.rs",
        "memory extraction: ask_text_gated; skipped",
    ),
    (
        "chat/turn/engine/routing.rs",
        "agent routing: ask_text; the Decisor's cloud tier only with Privado off",
    ),
    (
        "chat/ui/ui_language.rs",
        "text in the interface's language: ask_text",
    ),
    // Errands that connect themselves: they ask `errand` first.
    (
        "chat/turn/engine/cards.rs",
        "chat cards and the notebook: errand, skipped quietly",
    ),
    (
        "chat/commands/knowledge_commands.rs",
        "instructions preview: errand",
    ),
    (
        "chat/integrations/api_server/asking.rs",
        "another app's request: errand",
    ),
    (
        "chat/toolkit/canvas/app_model.rs",
        "mini apps: Rápido as profiles::resolve gives it, or a model here",
    ),
    (
        "chat/turn/engine/handlers/review.rs",
        "reviewer: only a model here with Privado on, else the chat's",
    ),
    ("chat/models/connect.rs", "the errand rule itself"),
    // Turns and explicit choices: the chat's or the person's named model, under the turn's rules.
    (
        "chat/turn/engine.rs",
        "a turn: refused with Privado on unless its model runs here (refuses_turn)",
    ),
    (
        "chat/turn/engine/steps.rs",
        "a turn's backup model: kept to a model here with Privado on",
    ),
    (
        "chat/turn/host.rs",
        "the host connects what a turn asks for",
    ),
    (
        "chat/turn/headless_host.rs",
        "the host connects what a turn asks for",
    ),
    (
        "chat/automation/live_runs/recorder.rs",
        "the recording host passes the wrapped host's connection through",
    ),
    ("chat/turn/subagents.rs", "sub-agent turns"),
    (
        "chat/turn/engine/set_to_work.rs",
        "an agent's message to another: for_run chose the model, and the sender's host connects it",
    ),
    (
        "chat/automation/evals.rs",
        "evals: the scheduler's model went through errand; the CLI's is named",
    ),
    (
        "chat/automation/evals/trial.rs",
        "eval trials, on the eval's model",
    ),
    (
        "chat/cli/terminal_chat.rs",
        "terminal chat: for_run, then refuses_turn",
    ),
    ("chat/cli/headless.rs", "headless runs: for_run"),
    ("chat/cli/headless_code.rs", "headless code runs: for_run"),
    (
        "chat/commands/providers_commands.rs",
        "testing the model the person names: refused where the client is made (connect_model)",
    ),
];

fn sources(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn every_place_that_asks_a_model_is_listed() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    sources(&root.join("chat"), &mut files);
    let mut found = Vec::new();
    for file in files {
        let name = file
            .strip_prefix(&root)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        if name.ends_with("tests.rs") || name.contains("/tests/") || name.ends_with("_tests.rs") {
            continue;
        }
        let code = std::fs::read_to_string(&file).unwrap();
        let code = code.split("#[cfg(test)]").next().unwrap_or_default();
        if ["connect_model(", "ask_text(", "ask_text_gated("]
            .iter()
            .any(|call| code.contains(call))
        {
            found.push(name);
        }
    }
    for name in &found {
        assert!(
            ENTRY_POINTS.iter().any(|(listed, _)| listed == name),
            "{name} asks a model: list it in ENTRY_POINTS with why it stays here under Privado"
        );
    }
    for (listed, _) in ENTRY_POINTS {
        assert!(
            found.contains(&listed.to_string()),
            "{listed} no longer asks a model"
        );
    }
}

const CLOUD: &str = "anthropic/claude-haiku-5-5";
const HERE: &str = "ollama/qwen3.5-4b";

struct FakeRungs {
    private: bool,
    here: Option<&'static str>,
}

#[async_trait]
impl Rungs for FakeRungs {
    fn private(&self) -> bool {
        self.private
    }
    fn runs_here(&self, model: &str) -> bool {
        crate::chat::profiles::runs_here(&Default::default(), model)
    }
    async fn model(&self, _: Profile) -> Option<String> {
        Some(CLOUD.into())
    }
    async fn local(&self, _: Profile) -> Option<String> {
        self.here.map(String::from)
    }
}

async fn on(
    private: bool,
    here: Option<&'static str>,
    asked: Result<&str, &str>,
) -> Result<String, String> {
    let asked = asked
        .map(String::from)
        .map_err(|e| ChatError::Invalid(e.into()));
    errand_on(&FakeRungs { private, here }, asked)
        .await
        .map_err(String::from)
}

#[tokio::test]
async fn privado_runs_an_errand_here_or_not_at_all() {
    assert_eq!(on(true, Some(HERE), Ok(CLOUD)).await.unwrap(), HERE);
    assert_eq!(on(true, None, Ok(CLOUD)).await.unwrap_err(), PRIVATE_ERRAND);
    assert_eq!(
        on(true, None, Ok("ollama/other")).await.unwrap(),
        "ollama/other"
    );
    // A profile with no model here does not resolve: the errand goes here, or not at all.
    assert_eq!(on(true, Some(HERE), Err("no model")).await.unwrap(), HERE);
    assert_eq!(
        on(true, None, Err("no model")).await.unwrap_err(),
        PRIVATE_ERRAND
    );
    assert!(skipped(&ChatError::Invalid(PRIVATE_ERRAND.into())));
}

#[tokio::test]
async fn without_privado_an_errand_is_unchanged() {
    assert_eq!(on(false, Some(HERE), Ok(CLOUD)).await.unwrap(), CLOUD);
    assert_eq!(
        on(false, None, Err("no model")).await.unwrap_err(),
        "no model"
    );
}

/// The bodies a fake OpenAI-compatible server got.
type Got = Arc<Mutex<Vec<Value>>>;

async fn server() -> (String, Got) {
    let got: Got = Arc::default();
    let app = Router::new()
        .route(
            "/v1/models",
            get(|| async { Json(json!({ "object": "list", "data": [{ "id": "small" }] })) }),
        )
        .route(
            "/v1/chat/completions",
            post(
                |AxumState(got): AxumState<Got>, Json(body): Json<Value>| async move {
                    got.lock().unwrap().push(body);
                    Json(json!({
                        "id": "1", "object": "chat.completion", "created": 0, "model": "small",
                        "choices": [{ "index": 0, "finish_reason": "stop",
                            "message": { "role": "assistant", "content": "A title" } }],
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

fn setup(cloud: &str, here: Option<&str>) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let mut file = providers::ProvidersFile::default();
    // A gateway in the cloud with no key saved: a request that got through would fail with
    // "Add an API key", and one with a key in the environment would show on its server.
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
    file.profiles.private = true;
    providers::save(dir.path(), &file).unwrap();
    dir
}

fn request() -> CompletionRequest {
    CompletionRequest::new(rig_core::completion::Message::user("Name this chat."))
}

#[tokio::test]
async fn privado_errands_never_reach_the_cloud_server() {
    let (cloud, cloud_got) = server().await;
    let dir = setup(&cloud, None);
    for reference in ["openai/gpt-5-mini", "auto/router", "profile/fast"] {
        let error = ask_text(dir.path(), reference, request(), 5)
            .await
            .unwrap_err();
        assert!(
            skipped(&error) || error.to_string().contains("on this computer"),
            "{reference}: {error}"
        );
    }
    assert!(errand(dir.path(), "openai/gpt-5-mini").await.is_err());
    assert!(cloud_got.lock().unwrap().is_empty());

    let (here, here_got) = server().await;
    let dir = setup(&cloud, Some(&here));
    assert_eq!(
        ask_text(dir.path(), "openai/gpt-5-mini", request(), 5)
            .await
            .unwrap(),
        "A title"
    );
    assert_eq!(here_got.lock().unwrap().len(), 1);
    assert!(cloud_got.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_turn_elsewhere_is_refused_only_with_privado() {
    let rungs = |private| FakeRungs {
        private,
        here: Some(HERE),
    };
    assert!(refuses_on(&rungs(true), Ok(CLOUD.into())));
    assert!(refuses_on(&rungs(true), Ok("agent_cli/claude-code".into())));
    assert!(!refuses_on(&rungs(true), Ok(HERE.into())));
    assert!(!refuses_on(&rungs(false), Ok(CLOUD.into())));
    // A profile with no model here keeps its own error.
    assert!(!refuses_on(
        &rungs(true),
        Err(ChatError::Invalid("no model".into()))
    ));
}

#[tokio::test]
async fn a_run_nobody_watches_never_reaches_the_cloud_server() {
    let (cloud, cloud_got) = server().await;
    let dir = setup(&cloud, None);
    // A scheduled task, Telegram, the command line or another agent's message on the default.
    assert_eq!(
        for_run(dir.path(), "openai/gpt-5-mini")
            .await
            .unwrap_err()
            .to_string(),
        PRIVATE_ERRAND
    );
    let (here, here_got) = server().await;
    let dir = setup(&cloud, Some(&here));
    let model = for_run(dir.path(), "openai/gpt-5-mini").await.unwrap();
    assert!(model.starts_with("llamacpp/"), "{model}");
    assert_eq!(
        ask_text(dir.path(), &model, request(), 5).await.unwrap(),
        "A title"
    );
    assert_eq!(here_got.lock().unwrap().len(), 1);
    assert!(cloud_got.lock().unwrap().is_empty());
}

/// "Test" in the settings of a service, as the window calls it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn testing_a_model_elsewhere_is_refused_with_privado_in_the_words_of_a_chat() {
    use crate::chat::commands::testing;
    use tauri::Manager as _;
    let (server, got) = server().await;
    // The same server, at an address that counts as another machine.
    let dir = setup(&server, Some(&server.replace("127.0.0.1", "0.0.0.0")));
    let (app, window) = testing::window(
        dir.path(),
        tauri::generate_handler![crate::chat::commands::chat_test_model],
    );
    app.manage(crate::chat::ChatState::default());
    let test = || {
        let arguments = json!({ "reference": "llamacpp/small" });
        testing::call(&window, "chat_test_model", arguments)
    };
    assert_eq!(test().unwrap_err(), PRIVATE_CHAT);
    assert!(got.lock().unwrap().is_empty());

    crate::chat::egress::set_private(dir.path(), false);
    assert_eq!(test().unwrap(), "A title");
    assert_eq!(got.lock().unwrap().len(), 1);
}

/// The preview of the instructions, as the window calls it: filtered and recorded as an errand.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_preview_of_the_instructions_elsewhere_has_placeholders_and_is_recorded() {
    use crate::chat::commands::testing;
    let (server, got) = server().await;
    let dir = setup(&server, Some(&server.replace("127.0.0.1", "0.0.0.0")));
    crate::chat::egress::set_private(dir.path(), false);
    let on = crate::chat::privacy::PrivacySettings {
        enabled: true,
        ..Default::default()
    };
    crate::chat::privacy::save(dir.path(), &on).unwrap();
    let (_app, window) = testing::window(
        dir.path(),
        tauri::generate_handler![crate::chat::commands::chat_preview_instructions],
    );
    let instructions = crate::chat::store::Instructions::default();
    let arguments = json!({ "instructions": instructions, "model": "llamacpp/small",
        "prompt": "Write to ana@example.org" });
    let said = testing::call(&window, "chat_preview_instructions", arguments);
    assert_eq!(said.unwrap(), "A title");
    let sent = got.lock().unwrap()[0].to_string();
    assert!(
        !sent.contains("ana@example.org") && sent.contains("[EMAIL_1]"),
        "{sent}"
    );
    let log = crate::chat::audit::entries(dir.path(), None);
    let left = log
        .iter()
        .filter(|e| e.kind == crate::chat::audit::Kind::Egress);
    assert_eq!(left.count(), 1);
}

/// The rule is where the client is made, so that a caller that forgets to ask gets none.
#[tokio::test]
async fn no_client_is_made_for_a_model_elsewhere_with_privado_on() {
    let dir = setup("http://127.0.0.1:9/v1", Some("http://127.0.0.1:9/v1"));
    let named = ["openai/gpt-5-mini", "anthropic/claude-haiku-5-5"];
    for reference in named {
        let refused = connect_model(dir.path(), reference).await;
        assert_eq!(refused.err().unwrap().to_string(), PRIVATE_CHAT);
    }
    assert!(connect_model(dir.path(), "llamacpp/small").await.is_ok());
    crate::chat::egress::set_private(dir.path(), false);
    for reference in named {
        let other = connect_model(dir.path(), reference).await.err();
        assert!(other.is_none_or(|e| e.to_string() != PRIVATE_CHAT));
    }
}

/// The rule is asked again before every request, so that a client from before sends nothing more.
#[tokio::test]
async fn a_client_made_before_sends_nothing_once_privado_is_on() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let asked = Arc::new(AtomicUsize::new(0));
    let seen = asked.clone();
    let app = Router::new().fallback(move || async move {
        seen.fetch_add(1, Ordering::SeqCst);
        axum::http::StatusCode::BAD_REQUEST
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    // One address counts as another machine, the other is this one.
    let elsewhere = setup("", Some(&format!("http://0.0.0.0:{port}/v1")));
    let here = setup("", Some(&format!("http://127.0.0.1:{port}/v1")));
    for (dir, sent) in [(&elsewhere, 0), (&here, 2)] {
        crate::chat::egress::set_private(dir.path(), false);
        let model = connect_model(dir.path(), "llamacpp/small").await.unwrap();
        asked.store(0, Ordering::SeqCst);
        assert!(model.call(request()).await.is_err());
        assert_eq!(asked.swap(0, Ordering::SeqCst), 1);
        crate::chat::egress::set_private(dir.path(), true);
        let called = model.call(request()).await.unwrap_err();
        let mut stream = model.stream(request()).unwrap();
        while futures::StreamExt::next(&mut stream).await.is_some() {}
        let streamed = stream.finish().await.unwrap_err();
        assert_eq!(asked.load(Ordering::SeqCst), sent);
        for error in [called, streamed] {
            let why = crate::chat::egress::refusal(&error);
            assert_eq!(why.as_deref(), (sent == 0).then_some(PRIVATE_CHAT));
            assert!(sent > 0 || !error.is_retryable());
        }
    }
}
