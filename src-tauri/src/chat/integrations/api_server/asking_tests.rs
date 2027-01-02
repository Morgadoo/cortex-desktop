//! What another app asks goes by a chat's rules: over a fake model server on this computer,
//! reached at `0.0.0.0` so that it counts as another machine.

use super::*;
use crate::chat::{agents, audit, privacy, providers, traces};
use axum::extract::State as AxumState;

type Got = Arc<Mutex<Vec<Value>>>;

const MODEL: &str = "llamacpp/small";
/// What a million tokens cost here, each way.
const PRICE: f64 = 100.0;

async fn reply(AxumState(got): AxumState<Got>, Json(body): Json<Value>) -> Response {
    let streamed = body["stream"] == true;
    got.lock().unwrap().push(body);
    let usage =
        json!({ "prompt_tokens": 10_000, "completion_tokens": 10_000, "total_tokens": 20_000 });
    if !streamed {
        return Json(json!({
            "id": "1", "object": "chat.completion", "created": 0, "model": "small",
            "choices": [{ "index": 0, "finish_reason": "stop",
                "message": { "role": "assistant", "content": "Written to [EMAIL_1]." } }],
            "usage": usage,
        }))
        .into_response();
    }
    let chunk = |delta: Value, finish: Value| {
        json!({ "id": "1", "object": "chat.completion.chunk", "created": 0, "model": "small",
            "choices": [{ "index": 0, "delta": delta, "finish_reason": finish }] })
    };
    let mut last = chunk(json!({}), json!("stop"));
    last["usage"] = usage;
    let mut out = String::new();
    // The placeholder arrives in two pieces.
    for piece in ["Written to [EMA", "IL_1]."] {
        out.push_str(&format!(
            "data: {}\n\n",
            chunk(json!({ "content": piece }), Value::Null)
        ));
    }
    out.push_str(&format!("data: {last}\n\ndata: [DONE]\n\n"));
    ([("content-type", "text/event-stream")], out).into_response()
}

async fn setup() -> (tempfile::TempDir, Got) {
    let got = Got::default();
    let app = Router::new()
        .route(
            "/v1/models",
            get(|| async { Json(json!({ "object": "list", "data": [{ "id": "small" }] })) }),
        )
        .route("/v1/chat/completions", post(reply))
        .with_state(got.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let dir = tempfile::tempdir().unwrap();
    let mut file = providers::ProvidersFile::default();
    file.providers.insert(
        "llamacpp".into(),
        providers::ProviderSettings {
            enabled: true,
            base_url: Some(format!("http://0.0.0.0:{port}/v1")),
            ..Default::default()
        },
    );
    file.default_model = Some(MODEL.into());
    providers::save(dir.path(), &file).unwrap();
    let price = crate::chat::pricing::ModelPrice {
        input: PRICE,
        output: PRICE,
        cache_read: None,
    };
    crate::chat::pricing::set(dir.path(), MODEL, Some(price)).unwrap();
    let agent = json!({ "id": "brief", "name": "Brief", "instructions": "Write to luis@example.org.", "monthlyBudget": 3.0, "createdAt": "2026-01-01T00:00:00Z" });
    agents::save(dir.path(), serde_json::from_value(agent).unwrap()).unwrap();
    (dir, got)
}

fn request() -> CompletionRequest {
    CompletionRequest::new(Message::user("Tell ana@example.org I agree."))
}

fn filter_on(dir: &Path) {
    let on = privacy::PrivacySettings {
        enabled: true,
        ..Default::default()
    };
    privacy::save(dir, &on).unwrap();
}

#[tokio::test]
async fn the_personal_data_filter_covers_what_another_app_sends() {
    let (dir, got) = setup().await;
    // Nothing costs anything here, so that no budget ends the test.
    crate::chat::pricing::set(dir.path(), MODEL, Some(Default::default())).unwrap();
    let ask = || Asking::begin(dir.path(), "agent/brief", request());
    // Off, it leaves as it is written.
    ask().await.unwrap().answer().await.unwrap();
    assert!(got.lock().unwrap()[0]
        .to_string()
        .contains("ana@example.org"));

    filter_on(dir.path());
    let answer = ask().await.unwrap().answer().await.unwrap();
    let mut reply = ask().await.unwrap().stream().unwrap();
    let mut streamed = String::new();
    while let Some(text) = reply.next().await {
        assert!(!text.contains("[EMA"), "{text}");
        streamed.push_str(&text);
    }
    for body in &got.lock().unwrap()[1..] {
        let sent = body.to_string();
        assert!(!sent.contains("@example.org"), "{sent}");
        assert!(
            sent.contains("[EMAIL_1]") && sent.contains("[EMAIL_2]"),
            "{sent}"
        );
    }
    // The answer names the real address again, whole or streamed.
    assert!(answer.text.contains("@example.org"), "{}", answer.text);
    assert_eq!(streamed, answer.text);
}

#[tokio::test]
async fn an_agent_past_its_budget_answers_no_other_app() {
    let (dir, got) = setup().await;
    let ask = || Asking::begin(dir.path(), "agent/brief", request());
    // Two dollars each, of a budget of three.
    ask().await.unwrap().answer().await.unwrap();
    let mut reply = ask().await.unwrap().stream().unwrap();
    while reply.next().await.is_some() {}
    drop(reply);
    let refused = ask().await.err().unwrap();
    let (status, why) = refused.said(StatusCode::BAD_REQUEST, "Use an id from /v1/models.");
    assert_eq!(status, StatusCode::PAYMENT_REQUIRED);
    assert!(why.contains("monthly budget ($4.00 of $3.00)"), "{why}");
    assert!(!why.contains("/v1/models"), "{why}");
    assert_eq!(got.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn what_another_app_sends_elsewhere_is_in_the_activity_log_and_the_traces() {
    let (dir, _got) = setup().await;
    let asking = Asking::begin(dir.path(), MODEL, request()).await.unwrap();
    asking.answer().await.unwrap();
    let log = audit::entries(dir.path(), None);
    let sent: Vec<_> = log
        .iter()
        .filter(|e| e.kind == audit::Kind::Egress)
        .collect();
    assert_eq!(sent.len(), 1, "{log:?}");
    assert_eq!(sent[0].about.as_deref(), Some("other_app"));
    assert!(sent[0].request_hash.is_some());
    // An app that leaves half way is counted by what had arrived.
    let mut reply = Asking::begin(dir.path(), MODEL, request())
        .await
        .unwrap()
        .stream()
        .unwrap();
    reply.next().await.unwrap();
    drop(reply);
    let filter = traces::RunFilter {
        limit: 10,
        ..Default::default()
    };
    let runs = traces::runs(dir.path(), &filter);
    let outcomes: Vec<_> = runs.iter().filter_map(|r| r.outcome.as_deref()).collect();
    assert_eq!(runs.len(), 2);
    assert!(
        outcomes.contains(&"done") && outcomes.contains(&"cancelled"),
        "{outcomes:?}"
    );
    assert!(runs.iter().all(|r| r.cost > 0.0), "{runs:?}");
    // A budget reads only the cost of a run in no chat, so nothing of it may stand beside it.
    assert!(runs.iter().all(|r| r.estimate == Some(0.0)), "{runs:?}");
    for run in &runs {
        let call = traces::run_detail(dir.path(), &run.id).unwrap().model_calls;
        let done = run.outcome.as_deref() == Some("done");
        let ended = if done { "ok" } else { "stopped" };
        assert_eq!(call[0].outcome.as_deref(), Some(ended));
        assert_eq!(
            (call[0].counted, call[0].first_ms.is_some()),
            (Some(done), !done)
        );
        assert!(run.millis.is_some());
    }
}

#[tokio::test]
async fn with_privado_on_another_app_reaches_no_model_elsewhere() {
    let (dir, got) = setup().await;
    crate::chat::egress::set_private(dir.path(), true);
    for model in [MODEL, "agent/brief"] {
        assert!(Asking::begin(dir.path(), model, request()).await.is_err());
    }
    assert!(got.lock().unwrap().is_empty());
}

/// What another app writes that looks like a file of a chat gives the log no name.
#[tokio::test]
async fn the_activity_log_takes_no_file_names_from_another_apps_text() {
    let (dir, _got) = setup().await;
    let text = "<attachment name=\"pay of Marta.txt\">\nx\n</attachment>";
    let request = || CompletionRequest::new(Message::user(text));
    let names = |from_app: bool| {
        let log = audit::entries(dir.path(), None);
        let mut sent = log.iter().filter(|e| {
            e.kind == audit::Kind::Egress && (e.about.as_deref() == Some("other_app")) == from_app
        });
        sent.next().unwrap().files.clone()
    };
    let asking = Asking::begin(dir.path(), MODEL, request()).await.unwrap();
    asking.answer().await.unwrap();
    assert_eq!(names(true), None);
    crate::chat::connect::record_egress(
        dir.path(),
        "turn",
        "c",
        None,
        MODEL,
        &request(),
        Vec::new(),
    );
    assert_eq!(names(false), Some(vec!["pay of Marta.txt".into()]));
}

/// With nowhere to count what a request costs, a budget would never be reached.
#[tokio::test]
async fn an_agent_with_a_budget_is_not_asked_when_its_cost_cannot_be_counted() {
    let (dir, got) = setup().await;
    let database = dir.path().join("chat/traces.db");
    traces::forget(dir.path());
    let _ = std::fs::remove_file(&database);
    std::fs::create_dir_all(&database).unwrap();
    let refused = Asking::begin(dir.path(), "agent/brief", request()).await;
    let (status, _) = refused.err().unwrap().said(StatusCode::BAD_REQUEST, "");
    assert_eq!(status, StatusCode::PAYMENT_REQUIRED);
    assert!(got.lock().unwrap().is_empty());
    // A model asked for by its own name has no budget.
    let asking = Asking::begin(dir.path(), MODEL, request()).await.unwrap();
    asking.answer().await.unwrap();
}
