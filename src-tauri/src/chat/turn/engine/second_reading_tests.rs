//! The reading of a run's changes against its task ([`super::review`]) goes by what counts right
//! before it, as every other request, and is counted and stopped as they are.

use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

use super::classification_tests::{far_server, FAR};
use super::turn_tests::{request, run, saved};
use super::*;
use crate::chat::host::testing::TestHost;
use crate::tools::registry::ApprovalDecision;

const ANA: &str = "ana@example.org";
const RITA: &str = "rita@example.org";
const NEW: &str = "carla@example.org.txt";
const CLAIM: &str = "Done:\n- kv.proto has the owner\n- the server is running";
const SUMMARY: &str =
    "Checked each requirement:\n- kv.proto has the owner\nNothing is left undone.";

fn repository() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("kv.proto"), "message Pair {}\n").unwrap();
    for args in [
        &["init", "-q"][..],
        &["add", "."],
        &["commit", "-q", "-m", "start"],
    ] {
        let git = cortex_machines::task_shell::host_git_at(dir.path())
            .args(["-c", "user.name=t", "-c", "user.email=test"])
            .args(args)
            .output();
        assert!(git.unwrap().status.success());
    }
    std::fs::write(dir.path().join(NEW), "new\n").unwrap();
    dir
}

/// A server elsewhere that gives `replies` in turn, and does `meanwhile` with the second: right
/// before the changes are read. Without a reply left it never answers. `{owner}` in a reply is the
/// name that the request shows in the changes.
async fn server(
    host: &TestHost,
    replies: Vec<Value>,
    meanwhile: impl Fn() + Send + Sync + 'static,
) -> Arc<Mutex<Vec<String>>> {
    use axum::{routing::post, Json, Router};
    let got = Arc::new(Mutex::new(Vec::new()));
    let (kept, shared) = (got.clone(), Arc::new((replies, meanwhile)));
    let answer = post(move |Json(body): Json<Value>| async move {
        let n = {
            let mut kept = kept.lock().unwrap();
            kept.push(body["messages"].to_string());
            kept.len()
        };
        if n == 2 {
            shared.1();
        }
        let Some(delta) = shared.0.get(n - 1) else {
            return std::future::pending().await;
        };
        let sent = body["messages"].to_string();
        let owner = sent.split("+// ").nth(1).and_then(|s| s.split('\\').next());
        let delta = delta
            .to_string()
            .replace("{owner}", owner.unwrap_or_default());
        let delta: Value = serde_json::from_str(&delta).unwrap();
        let chunk = json!({
            "id": "1", "object": "chat.completion.chunk", "created": 0, "model": "small",
            "choices": [{ "index": 0, "finish_reason": "stop", "delta": delta }],
            "usage": { "prompt_tokens": 10, "completion_tokens": 1, "total_tokens": 11 }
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

/// A run nobody watches that changes `repository`, and the host it runs on.
fn prepared(repository: &tempfile::TempDir) -> (Arc<TestHost>, TurnRequest) {
    let host = Arc::new(TestHost::new());
    let files = crate::tools::connectors::FilesystemConnector::new(Vec::new(), false);
    host.registry.register(files);
    *host.code_folders.lock().unwrap() = vec![repository.path().into()];
    *host.answer.lock().unwrap() = ApprovalDecision::Once;
    // With a title of its own, so that no request for one comes after the run.
    let mut chat = Conversation::new("chat-1".into(), None, Some(FAR.into()));
    chat.title = "The owner".into();
    chat.workdir = Some(repository.path().display().to_string());
    store::save_conversation(host.dir.path(), &chat).unwrap();
    let mut asked = request(&format!("Name {ANA} as the owner."), ApprovalMode::Auto);
    asked.model = FAR.into();
    asked.unwatched = Some(Unwatched::Container);
    asked.workdir = Some(repository.path().display().to_string());
    asked.review = true;
    (host, asked)
}

fn replies(list: &str) -> Vec<Value> {
    let write = json!({ "path": "kv.proto", "content": format!("// {RITA}\n") }).to_string();
    let call = json!({ "tool_calls": [{ "index": 0, "id": "c1", "type": "function",
        "function": { "name": "filesystem__fs_write", "arguments": write } }] });
    let says = |text: &str| json!({ "content": text });
    vec![call, says(CLAIM), says(list), says(SUMMARY)]
}

fn recorded(host: &TestHost) -> usize {
    let log = crate::chat::audit::entries(host.dir.path(), None);
    log.iter()
        .filter(|e| e.kind == crate::chat::audit::Kind::Egress)
        .count()
}

#[tokio::test]
async fn the_changes_are_read_by_what_counts_then() {
    for (filter_at, private) in [(0, false), (1, false), (2, false), (2, true)] {
        let repository = repository();
        let (host, asked) = prepared(&repository);
        let dir = host.dir.path().to_path_buf();
        let filter = move || {
            let mut settings = privacy::load(&dir);
            settings.enabled = true;
            privacy::save(&dir, &settings).unwrap();
        };
        if filter_at == 1 {
            filter();
        }
        let dir = host.dir.path().to_path_buf();
        let meanwhile = move || match (private, filter_at) {
            (true, _) => crate::chat::egress::set_private(&dir, true),
            (_, 2) => filter(),
            _ => {}
        };
        let got = server(&host, replies("- the owner: {owner} is named"), meanwhile).await;
        let ended = run(&host, &asked).await;
        let got = got.lock().unwrap();
        let case = format!("filter {filter_at}, private {private}");
        assert_eq!(ended.is_err(), private, "{case}: {ended:?}");
        assert_eq!(got.len(), if private { 2 } else { 4 }, "{case}");
        assert_eq!(recorded(&host), got.len(), "only what was sent: {case}");
        if private {
            continue;
        }
        assert!(got[2].contains("## New files not shown"), "{}", got[2]);
        for named in [ANA, RITA, NEW] {
            assert_eq!(got[2].contains(named), filter_at == 0, "{case}: {}", got[2]);
        }
        // The chat keeps the list with the names, and the model gets it as it gets the rest.
        let chat = saved(&host);
        let kept = format!("- the owner: {RITA} is named");
        let check = chat.messages.iter().map(context::message_text);
        assert!(
            check.into_iter().any(|text| text.ends_with(&kept)),
            "{case}"
        );
        assert_eq!(
            got[3].contains(&format!("{RITA} is named")),
            filter_at == 0,
            "{case}"
        );
        assert!(got[3].contains(" is named"), "{case}");
        assert_eq!(chat.usage.output_tokens, 4, "counted with the rest: {case}");
    }
}

/// Stop does not wait for a reading that nobody answers.
#[tokio::test]
async fn stop_ends_the_reading_of_the_changes() {
    let repository = repository();
    let (host, asked) = prepared(&repository);
    let mut replies = replies("");
    replies.truncate(2);
    let got = server(&host, replies, || {}).await;
    let stop = async {
        while got.lock().unwrap().len() < 3 {
            tokio::task::yield_now().await;
        }
        assert!(host.state.cancel("chat-1"));
    };
    let (ended, ()) = tokio::join!(run(&host, &asked), stop);
    assert_eq!(ended, Ok(true));
    assert_eq!(got.lock().unwrap().len(), 3);
}
