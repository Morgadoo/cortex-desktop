//! Sending something to a website (change `automatic-scope`): a web request that is not a plain GET
//! asks each time, and the browser's steps ask once per website, until the chat reads from
//! somewhere else. A server on this computer counts what reaches it.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use rig_core::test_utils::MockCompletionModel;
use serde_json::json;

use super::turn_tests::{calls, request, run, says, tool_ends};
use super::*;
use crate::chat::host::testing::TestHost;
use crate::chat::scheduled_runs::{Message, ScheduledRuns};
use crate::chat::webpage::{act_definition, BROWSER_ACT, BROWSER_VIEW};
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

/// Whether the chat may act on the website of `input`, asked as before the browser is opened: this
/// computer may have none.
async fn step(host: &TestHost, chat: &str, input: &Value) -> bool {
    step_in(host, chat, input, ApprovalMode::Auto).await
}

async fn step_in(host: &TestHost, chat: &str, input: &Value, mode: ApprovalMode) -> bool {
    let tool = ChatTool {
        name: BROWSER_ACT.into(),
        description: String::new(),
        parameters: json!({}),
        connector_id: None,
        tool_name: BROWSER_ACT.into(),
        read_only: false,
    };
    let call = tools::Call {
        host,
        dir: host.dir.path(),
        chat,
        tool: &tool,
        input,
        mode,
        target: &crate::chat::computer::Target::Host,
        restore_point: false,
        unsaved: None,
        repository: false,
        isolated: false,
        quiet: false,
        confidential: false,
        pin: None,
    };
    let scope = crate::tools::session_scope::SessionScope::global();
    let gate = tools::admit(&call, &scope, None, &|_| None, None);
    gate.await.is_ok()
}

fn cards(host: &TestHost) -> usize {
    host.approvals.lock().unwrap().len()
}

/// Its card shows all that it sends, so a yes is for that request, whatever the chat read since.
#[tokio::test]
async fn a_request_that_sends_asks_each_time() {
    let host = Arc::new(TestHost::new());
    host.registry.register(BrowserConnector::new());
    let ((first, got), (second, _)) = (website().await, website().await);
    let auto = |input: Value| turn(&host, ApprovalMode::Auto, "browser__fetch", input);
    let send = || json!({ "url": first, "method": "POST", "body": { "a": 1 } });

    *host.answer.lock().unwrap() = ApprovalDecision::Deny;
    let (text, failed) = auto(send()).await;
    assert!(failed && text.contains("declined"), "{text}");
    assert_eq!((cards(&host), got.load(Ordering::SeqCst)), (1, 0));

    // "Always allow", which the card does not offer, keeps nothing either.
    *host.answer.lock().unwrap() = ApprovalDecision::Always;
    // Far longer than what the Decisor reads of a call.
    let long = json!({ "url": first, "method": "POST", "body": { "a": "a ".repeat(5_000) } });
    for (asked, input) in [send(), send(), long].into_iter().enumerate() {
        auto(json!({ "url": second })).await;
        let (text, failed) = auto(input).await;
        assert!(!failed, "{text}");
        assert_eq!(
            (cards(&host), got.load(Ordering::SeqCst)),
            (asked + 2, asked + 1)
        );
    }
    assert!(crate::chat::grants::list(host.dir.path()).is_empty());
    let reasons = host.reasons.lock().unwrap().clone();
    let says = |why: &String| why.contains("it sends something") && why.contains("every time");
    assert!(reasons.iter().all(says), "{reasons:?}");
}

/// One yes covers the steps on a website, and its own pages, until the chat reads from somewhere
/// else: another website, a search or a message. Then the next step asks once more and says why.
#[tokio::test]
async fn a_website_asks_once_more_after_the_chat_read_from_somewhere_else() {
    let host = TestHost::new();
    let chat = "chat-1";
    let input = json!({ "url": "https://www.shop.example/cart", "steps": [{ "click": "#add" }] });
    let act = || step(&host, chat, &input);
    let page = |site: &str| {
        let page = json!({ "url": format!("https://{site}/"), "text": "Hello" });
        let registry = &host.registry;
        registry.record_page(BROWSER_VIEW, chat, Some(&page), None);
    };
    *host.answer.lock().unwrap() = ApprovalDecision::Always;
    host.registry.record_outside(chat, None);
    assert!(act().await && cards(&host) == 1);
    for _ in 0..3 {
        page("shop.example");
        assert!(act().await);
    }
    assert_eq!(cards(&host), 1, "its own pages ask nothing");

    *host.answer.lock().unwrap() = ApprovalDecision::Once;
    for (asked, elsewhere) in ["other.example", "", "shop.example.net"].iter().enumerate() {
        match *elsewhere {
            "" => host.registry.record_outside("chat-1-worker-00c0ffee", None),
            site => page(site),
        }
        page("shop.example");
        assert!(act().await && cards(&host) == asked + 2);
        let why = host.reasons.lock().unwrap().last().unwrap().clone();
        assert!(why.contains("somewhere else"), "{why}");
        assert!(act().await && cards(&host) == asked + 2);
    }
    // A no answers for that step alone, and the yes to one website is not one to another.
    page("other.example");
    *host.answer.lock().unwrap() = ApprovalDecision::Deny;
    assert!(!act().await && !act().await);
    assert_eq!(cards(&host), 6);
    let another = json!({ "url": "https://other.example/", "steps": [] });
    assert!(!step(&host, chat, &another).await);
    let why = host.reasons.lock().unwrap().last().unwrap().clone();
    assert!(why.contains("acts on a website"), "{why}");
}

#[tokio::test]
async fn a_run_nobody_watches_sends_only_with_its_own_switch() {
    let (site, got) = website().await;
    for (mode, act_outside, sent) in [
        (ApprovalMode::Unattended, false, 0),
        (ApprovalMode::Autonomous, false, 0),
        (ApprovalMode::Unattended, true, 1),
        (ApprovalMode::Autonomous, true, 2),
    ] {
        let host = Arc::new(TestHost::new());
        let runs = host.state.part::<ScheduledRuns>();
        runs.begin_message(
            "chat-1",
            Message {
                act_outside,
                ..Default::default()
            },
        );
        host.registry.register(BrowserConnector::new());
        let input = json!({ "url": site, "method": "POST" });
        turn(&host, mode, "browser__fetch", input).await;
        assert_eq!(
            (cards(&host), got.load(Ordering::SeqCst)),
            (0, sent),
            "{mode:?} {act_outside}"
        );
    }
}

/// A run that may act on websites by itself uses one from start to end with no card. What another
/// website shows, one that the first led to included, stops the next step.
#[tokio::test]
async fn a_run_nobody_watches_works_on_one_website() {
    let at =
        |site: &str| json!({ "url": format!("https://{site}/"), "steps": [{ "click": "#a" }] });
    for (pages, next, done) in [
        (
            vec!["shop.example", "www.shop.example"],
            "shop.example",
            true,
        ),
        (vec!["shop.example", "other.example"], "shop.example", false),
        (vec!["shop.example"], "other.example", false),
        (vec![], "other.example", true),
    ] {
        let host = TestHost::new();
        let runs = host.state.part::<ScheduledRuns>();
        runs.begin_message(
            "chat-1",
            Message {
                act_outside: true,
                ..Default::default()
            },
        );
        assert!(
            step_in(
                &host,
                "chat-1",
                &at("shop.example"),
                ApprovalMode::Unattended
            )
            .await
        );
        for page in &pages {
            // Where the page ended up, whatever address the call named.
            let (named, ended) = ("https://shop.example/", format!("https://{page}/"));
            let page = json!({ "url": named, "final_url": ended, "text": "Hello" });
            let registry = &host.registry;
            registry.record_page(BROWSER_VIEW, "chat-1", Some(&page), None);
        }
        let went_on = step_in(&host, "chat-1", &at(next), ApprovalMode::Unattended).await;
        assert_eq!(went_on, done, "{pages:?} {next}");
        assert_eq!(cards(&host), 0);
    }
}

/// Runs only where a browser is installed.
#[tokio::test]
async fn the_browser_opens_nothing_before_the_answer() {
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
