//! What changes between two tries of one request: content that becomes confidential is not sent
//! again, and the personal-data filter counts from the next try. The same for a reply that is asked
//! for once more.

use std::sync::{Arc, Mutex};

use cortex_artifacts::Classification;
use serde_json::Value;

use super::classification_tests::{far_server, project_chat, FAR, HERE, SECRET};
use super::turn_tests::{request, run, saved, says};
use super::*;
use crate::chat::artifact_gate::{for_errand, Ask};
use crate::chat::egress::send::CONTENT_STAYS;
use crate::chat::host::testing::TestHost;

type Between = Box<dyn FnOnce() + Send>;

/// A server elsewhere that fails for a moment, does `between`, and refuses what comes after.
/// Returns the bodies it gets.
async fn failing_once(host: &TestHost, between: Between) -> Arc<Mutex<Vec<String>>> {
    use axum::{http::StatusCode, routing::post, Json, Router};
    let got = Arc::new(Mutex::new(Vec::new()));
    let (kept, between) = (got.clone(), Arc::new(Mutex::new(Some(between))));
    let answer = post(move |Json(body): Json<Value>| async move {
        kept.lock().unwrap().push(body.to_string());
        match between.lock().unwrap().take() {
            Some(between) => {
                between();
                StatusCode::SERVICE_UNAVAILABLE
            }
            None => StatusCode::BAD_REQUEST,
        }
    });
    let app = Router::new().route("/v1/chat/completions", answer);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    far_server(host, format!("http://0.0.0.0:{port}/v1"));
    let model = connect_model(host.dir.path(), FAR).await.unwrap();
    host.model(FAR, model);
    got
}

/// One turn on a model elsewhere that says `text`; what it was refused with.
async fn turn(host: &Arc<TestHost>, text: &str) -> String {
    let mut turn = request(text, ApprovalMode::Auto);
    turn.model = FAR.into();
    run(host, &turn).await.unwrap_err()
}

#[tokio::test]
async fn what_becomes_confidential_between_two_tries_is_not_sent_again() {
    for by_chat in [false, true] {
        let host = Arc::new(TestHost::new());
        let dir = host.dir.path().to_path_buf();
        let canvas = canvas::write(&dir, "other", None, Some("Pay"), SECRET, "user").unwrap();
        let other = project_chat(&host, "asked", FAR, &["What is it?", SECRET]);
        let text = match by_chat {
            true => "Go on from <chat id=\"asked\" title=\"Chat asked\"/>".to_string(),
            false => format!("Sum up <artifact id=\"{}\" title=\"Pay\"/>", canvas.id),
        };
        let between: Between = {
            let (dir, id) = (dir.clone(), canvas.id.clone());
            Box::new(move || match by_chat {
                true => {
                    let confidential = true;
                    let chat = Conversation {
                        confidential,
                        ..other
                    };
                    store::save_conversation(&dir, &chat).unwrap();
                }
                false => {
                    let artifacts = crate::chat::artifacts::ArtifactStore::local(&dir);
                    let class = Classification::Confidential;
                    let id = id.parse().unwrap();
                    artifacts.set_classification(&id, class).unwrap();
                }
            })
        };
        let got = failing_once(&host, between).await;
        assert_eq!(turn(&host, &text).await, CONTENT_STAYS);
        let got = got.lock().unwrap();
        assert!(got.len() == 1 && got[0].contains(SECRET), "{got:?}");
    }
}

#[tokio::test]
async fn an_errand_is_not_tried_again_with_what_became_confidential() {
    let host = TestHost::new();
    let dir = host.dir.path().to_path_buf();
    let canvas = canvas::write(&dir, "other", None, Some("Pay"), SECRET, "user").unwrap();
    let (at, id) = (dir.clone(), canvas.id.clone());
    let between = Box::new(move || {
        let artifacts = crate::chat::artifacts::ArtifactStore::local(&at);
        let class = Classification::Confidential;
        artifacts
            .set_classification(&id.parse().unwrap(), class)
            .unwrap();
    });
    let got = failing_once(&host, between).await;
    let open = Ask::new(|| false);
    let (model, gate) = for_errand(&dir, FAR, Some(canvas.id), open).await.unwrap();
    let request = CompletionRequest::new(Message::user(SECRET));
    let asked = crate::chat::connect::ask_text_gated(&dir, &model, request, 20, Some(&gate));
    assert!(asked.await.unwrap_err().to_string().contains(CONTENT_STAYS));
    assert_eq!(got.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn the_filter_counts_from_the_next_try() {
    let host = Arc::new(TestHost::new());
    let dir = host.dir.path().to_path_buf();
    let between = Box::new(move || {
        let mut settings = privacy::load(&dir);
        settings.enabled = true;
        privacy::save(&dir, &settings).unwrap();
    });
    let got = failing_once(&host, between).await;
    turn(&host, "Write to ana@example.org").await;
    let got = got.lock().unwrap();
    let hidden: Vec<bool> = got.iter().map(|b| !b.contains("ana@example.org")).collect();
    assert_eq!(hidden, [false, true], "{got:?}");
}

const CALL: &str = "Once more: [called tool canvas with {\"id\":\"a\"}]";
const GOOD: &str = "The dinners are planned.";

/// A server elsewhere whose first reply is a tool call written as text, after which it does `between`.
/// Returns the bodies it gets.
async fn writing_a_call_once(host: &TestHost, between: Between) -> Arc<Mutex<Vec<String>>> {
    use axum::{routing::post, Json, Router};
    let got = Arc::new(Mutex::new(Vec::new()));
    let (kept, between) = (got.clone(), Arc::new(Mutex::new(Some(between))));
    let answer = post(move |Json(body): Json<Value>| async move {
        kept.lock().unwrap().push(body.to_string());
        let first = between.lock().unwrap().take().map(|between| between());
        let content = first.map_or(GOOD, |()| CALL);
        let chunk = serde_json::json!({
            "id": "1", "object": "chat.completion.chunk", "created": 0, "model": "small",
            "choices": [{ "index": 0, "finish_reason": "stop", "delta": { "content": content } }],
            "usage": { "prompt_tokens": 1, "completion_tokens": 1, "total_tokens": 2 }
        });
        let kind = [("content-type", "text/event-stream")];
        (kind, format!("data: {chunk}\n\ndata: [DONE]\n\n"))
    });
    let app = Router::new().route("/v1/chat/completions", answer);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    far_server(host, format!("http://0.0.0.0:{port}/v1"));
    let model = connect_model(host.dir.path(), FAR).await.unwrap();
    host.model(FAR, model);
    got
}

/// The reply that is asked for once more goes by what counts then, as every other request.
#[tokio::test]
async fn an_answer_is_asked_for_once_more_by_what_counts_then() {
    for meanwhile in ["nothing", "private", "class", "filter"] {
        let host = Arc::new(TestHost::new());
        let dir = host.dir.path().to_path_buf();
        let canvas = canvas::write(&dir, "other", None, Some("Pay"), SECRET, "user").unwrap();
        let text = format!(
            "Tell ana@example.org about <artifact id=\"{}\" title=\"Pay\"/>",
            canvas.id
        );
        let between = Box::new(move || match meanwhile {
            "private" => crate::chat::egress::set_private(&dir, true),
            "class" => {
                let artifacts = crate::chat::artifacts::ArtifactStore::local(&dir);
                let id = canvas.id.parse().unwrap();
                let class = Classification::Confidential;
                artifacts.set_classification(&id, class).unwrap();
            }
            "filter" => {
                let mut settings = privacy::load(&dir);
                settings.enabled = true;
                privacy::save(&dir, &settings).unwrap();
            }
            _ => {}
        });
        let got = writing_a_call_once(&host, between).await;
        let mut turn = request(&text, ApprovalMode::Auto);
        turn.model = FAR.into();
        turn.max_steps = Some(1);
        run(&host, &turn).await.unwrap();
        let got = got.lock().unwrap();
        let open = matches!(meanwhile, "nothing" | "filter");
        assert_eq!(got.len(), 1 + usize::from(open), "{meanwhile}: {got:?}");
        let last = context::message_text(saved(&host).messages.last().unwrap());
        assert_eq!(last == GOOD, open, "{meanwhile}: {last}");
        if meanwhile == "private" {
            let log = crate::chat::audit::entries(host.dir.path(), None);
            let left = log
                .iter()
                .filter(|e| e.kind == crate::chat::audit::Kind::Egress);
            assert_eq!(left.count(), 1, "only what was sent is recorded");
        }
        assert!(got[0].contains(SECRET) && got[0].contains("ana@example.org"));
        if let Some(again) = got.get(1) {
            let named = again.contains("ana@example.org");
            assert_eq!(named, meanwhile == "nothing", "{meanwhile}: {again}");
        }
    }
}

/// On a model here that read what is confidential, that answer leaves the chat here as any other.
#[tokio::test]
async fn an_answer_asked_for_once_more_counts_for_what_was_read() {
    let host = Arc::new(TestHost::new());
    let dir = host.dir.path();
    let canvas = canvas::write(dir, "other", None, Some("Pay"), SECRET, "user").unwrap();
    let artifacts = crate::chat::artifacts::ArtifactStore::local(dir);
    let id = canvas.id.parse().unwrap();
    artifacts
        .set_classification(&id, Classification::Confidential)
        .unwrap();
    let model =
        rig_core::test_utils::MockCompletionModel::from_stream_turns(vec![says(CALL), says(GOOD)]);
    host.model(HERE, model.clone().erase());
    let text = format!("Sum up <artifact id=\"{}\" title=\"Pay\"/>", canvas.id);
    let mut turn = request(&text, ApprovalMode::Auto);
    turn.model = HERE.into();
    turn.max_steps = Some(1);
    run(&host, &turn).await.unwrap();
    assert_eq!(model.requests().len(), 2);
    assert!(format!("{:?}", model.requests()[1]).contains(SECRET));
    let chat = saved(&host);
    assert_eq!(context::message_text(chat.messages.last().unwrap()), GOOD);
    assert!(chat.confidential);
}

/// A server elsewhere that gives `replies` one after the other, and does `between` after the second.
/// Returns the bodies it gets.
async fn saying(host: &TestHost, replies: Vec<Value>, between: Between) -> Arc<Mutex<Vec<String>>> {
    use axum::{routing::post, Json, Router};
    let got = Arc::new(Mutex::new(Vec::new()));
    let (kept, between) = (got.clone(), Arc::new(Mutex::new(Some(between))));
    let answer = post(move |Json(body): Json<Value>| async move {
        let n = {
            let mut kept = kept.lock().unwrap();
            kept.push(body.to_string());
            kept.len()
        };
        if let Some(between) = (n == 2).then(|| between.lock().unwrap().take()).flatten() {
            between();
        }
        let delta = replies.get(n - 1).cloned();
        let delta = delta.unwrap_or_else(|| serde_json::json!({ "content": GOOD }));
        let chunk = serde_json::json!({
            "id": "1", "object": "chat.completion.chunk", "created": 0, "model": "small",
            "choices": [{ "index": 0, "finish_reason": "stop", "delta": delta }],
            "usage": { "prompt_tokens": 1, "completion_tokens": 1, "total_tokens": 2 }
        });
        let kind = [("content-type", "text/event-stream")];
        (kind, format!("data: {chunk}\n\ndata: [DONE]\n\n"))
    });
    let app = Router::new().route("/v1/chat/completions", answer);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    far_server(host, format!("http://0.0.0.0:{port}/v1"));
    let model = connect_model(host.dir.path(), FAR).await.unwrap();
    host.model(FAR, model);
    got
}

/// The reply that a fault still open in an app gets goes by what counts then, as every other request.
#[tokio::test]
async fn an_open_fault_is_told_by_what_counts_then() {
    const TOLD: &str = "Your last trial of the app showed this";
    for meanwhile in ["nothing", "private", "class", "filter"] {
        let host = Arc::new(TestHost::new());
        let dir = host.dir.path().to_path_buf();
        let canvas = canvas::write(&dir, "other", None, Some("Pay"), SECRET, "user").unwrap();
        let text = format!("An app for <artifact id=\"{}\" title=\"Pay\"/>", canvas.id);
        let between = Box::new(move || match meanwhile {
            "private" => crate::chat::egress::set_private(&dir, true),
            "class" => {
                let artifacts = crate::chat::artifacts::ArtifactStore::local(&dir);
                let id = canvas.id.parse().unwrap();
                let class = Classification::Confidential;
                artifacts.set_classification(&id, class).unwrap();
            }
            "filter" => {
                let mut settings = privacy::load(&dir);
                settings.enabled = true;
                privacy::save(&dir, &settings).unwrap();
            }
            _ => {}
        });
        *host.looks.lock().unwrap() = vec![canvas::trial::Look {
            reports: vec![serde_json::json!({ "error": "no ana@example.org", "line": 3 })],
            ..Default::default()
        }];
        let page = serde_json::json!({ "kind": "app", "title": "Pay", "content": "<b>12</b>", "try": [{ "click": "Go" }] });
        let call = serde_json::json!({ "tool_calls": [{ "index": 0, "id": "c1", "type": "function",
            "function": { "name": builtins::CANVAS, "arguments": page.to_string() } }] });
        let replies = vec![call, serde_json::json!({ "content": "Done." })];
        let got = saying(&host, replies, between).await;
        let mut turn = request(&text, ApprovalMode::Auto);
        turn.model = FAR.into();
        let ended = run(&host, &turn).await;
        let got = got.lock().unwrap();
        let open = matches!(meanwhile, "nothing" | "filter");
        assert_eq!(got.len() > 2, open, "{meanwhile}: {got:?}");
        assert_eq!(ended.is_ok(), open, "{meanwhile}: {ended:?}");
        assert!(got[0].contains(SECRET), "{}", got[0]);
        assert!(got[1].contains("no ana@example.org") && !got[1].contains(TOLD));
        let Some(told) = got.get(2) else { continue };
        assert!(told.contains(TOLD), "{told}");
        // The report itself is a tool's result, which the filter leaves as it is in every request.
        let note = told.split(TOLD).nth(1).unwrap();
        let named = note.contains("- no ana@example.org");
        assert_eq!(named, meanwhile == "nothing", "{meanwhile}: {note}");
        let hidden = note.contains("- no [EMAIL_1]");
        assert_eq!(hidden, meanwhile == "filter", "{meanwhile}: {note}");
    }
}
