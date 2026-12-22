//! Sending something to a website asks once per website (change `automatic-scope`): a web
//! request that is not a plain GET, and the browser's steps. A server on this computer counts
//! what reaches it.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use rig_core::test_utils::MockCompletionModel;
use serde_json::json;

use super::turn_tests::{calls, request, run, says, tool_ends};
use super::*;
use crate::chat::host::testing::TestHost;
use crate::tools::connectors::browser::BrowserConnector;
use crate::tools::registry::ApprovalDecision;

/// A website that counts every request, whatever its method.
async fn website() -> (String, Arc<AtomicUsize>) {
    let got = Arc::new(AtomicUsize::new(0));
    let count = got.clone();
    let app = axum::Router::new().fallback(move || async move {
        count.fetch_add(1, Ordering::SeqCst);
        "ok"
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (format!("http://{address}/"), got)
}

/// One turn whose model makes the call; what came back.
async fn turn(
    host: &Arc<TestHost>,
    mode: ApprovalMode,
    name: &str,
    input: Value,
) -> (String, bool) {
    let turns = vec![calls(name, input), says("Done."), says("Nothing more.")];
    let model = MockCompletionModel::from_stream_turns(turns).erase();
    host.model("mock/main", model);
    run(host, &request("Send it", mode)).await.unwrap();
    tool_ends(host).pop().unwrap()
}

fn cards(host: &TestHost) -> usize {
    host.approvals.lock().unwrap().len()
}

#[tokio::test]
async fn a_request_that_sends_asks_once_per_website() {
    let host = Arc::new(TestHost::new());
    host.registry.register(BrowserConnector::new());
    let ((first, got), (second, elsewhere)) = (website().await, website().await);
    let send = |url: &str| json!({ "url": url, "method": "POST", "body": { "a": 1 } });
    let auto = |url: String| turn(&host, ApprovalMode::Auto, "browser__fetch", send(&url));

    *host.answer.lock().unwrap() = ApprovalDecision::Deny;
    let (text, failed) = auto(first.clone()).await;
    assert!(failed && text.contains("declined"), "{text}");
    assert_eq!((cards(&host), got.load(Ordering::SeqCst)), (1, 0));

    // "Always allow" is for this website. Its next page asks only because the chat has read the
    // website's answer, as anything that can send then does; another website asks for itself.
    *host.answer.lock().unwrap() = ApprovalDecision::Always;
    for path in ["one", "two"] {
        let (text, failed) = auto(format!("{first}{path}")).await;
        assert!(!failed, "{text}");
    }
    assert_eq!((cards(&host), got.load(Ordering::SeqCst)), (3, 2));
    let reasons = host.reasons.lock().unwrap().clone();
    let website = |i: usize| reasons[i].contains("acts on a website");
    assert!(website(1) && !website(2), "{reasons:?}");
    *host.answer.lock().unwrap() = ApprovalDecision::Deny;
    auto(second.clone()).await;
    assert_eq!((cards(&host), elsewhere.load(Ordering::SeqCst)), (4, 0));
}

#[tokio::test]
async fn a_routine_sends_only_with_allow_changes() {
    let (site, got) = website().await;
    for (mode, sent) in [(ApprovalMode::Unattended, 0), (ApprovalMode::Autonomous, 1)] {
        let host = Arc::new(TestHost::new());
        host.registry.register(BrowserConnector::new());
        let input = json!({ "url": site, "method": "POST" });
        turn(&host, mode, "browser__fetch", input).await;
        assert_eq!(
            (cards(&host), got.load(Ordering::SeqCst)),
            (0, sent),
            "{mode:?}"
        );
    }
}

/// Runs only where a browser is installed.
#[tokio::test]
async fn the_browser_opens_nothing_before_the_answer() {
    use crate::chat::webpage::{act_definition, BROWSER_ACT};
    if act_definition().is_none() {
        eprintln!("not checked here: browser_act needs a browser");
        return;
    }
    let host = Arc::new(TestHost::new());
    let (site, got) = website().await;
    *host.answer.lock().unwrap() = ApprovalDecision::Deny;
    let input = json!({ "url": site, "steps": [{ "press": "Enter" }] });
    let (text, failed) = turn(&host, ApprovalMode::Auto, BROWSER_ACT, input).await;
    assert!(failed && text.contains("declined"), "{text}");
    assert_eq!((cards(&host), got.load(Ordering::SeqCst)), (1, 0));
    // What cannot be opened is refused without a card, and so is what Privado keeps in.
    let nowhere = json!({ "url": "file:///etc/hosts", "steps": [] });
    let (text, _) = turn(&host, ApprovalMode::Auto, BROWSER_ACT, nowhere).await;
    assert!(text.contains("http:// and https://"), "{text}");
    assert_eq!(cards(&host), 1);
}
