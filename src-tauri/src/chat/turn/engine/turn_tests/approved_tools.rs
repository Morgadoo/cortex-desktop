//! A tool the assistant wrote, from its approval to its use: in the same reply, in another chat, changed
//! since, and declined.

use super::*;

/// The kernel's tool-creation loop: the model writes a tool in one chat, the user approves it,
/// and another chat is offered it and runs it in the sandbox.
#[tokio::test]
async fn a_tool_written_in_one_chat_is_approved_and_used_in_another() {
    use crate::chat::script_tools::{CREATE_TOOL, PROMOTE_TOOL};
    let script =
        "function main(a) { return { words: a.text.split(/\\s+/).filter(Boolean).length }; }";
    let (host, model) = host_with(vec![
        // Chat 1: write it, then ask for it to be promoted.
        calls(
            CREATE_TOOL,
            json!({
                "name": "count_words",
                "description": "Count the words in a text.",
                "parameters": { "type": "object", "properties": { "text": { "type": "string" } }, "required": ["text"] },
                "script": script,
                "test_args": { "text": "a b c" }
            }),
        ),
        calls(PROMOTE_TOOL, json!({ "name": "count_words" })),
        says("The tool is ready."),
        // Chat 2: it is on offer, and runs.
        calls(
            "script__count_words",
            json!({ "text": "one two three four" }),
        ),
        says("Four words."),
    ]);
    *host.answer.lock().unwrap() = ApprovalDecision::Once;
    assert_eq!(
        run(&host, &request("Make a word counter", ApprovalMode::Ask)).await,
        Ok(false)
    );
    assert_eq!(
        host.approvals.lock().unwrap().clone(),
        vec![PROMOTE_TOOL.to_string()],
        "promotion asks, even though creating did not"
    );
    let mut second = request("How many words in: one two three four", ApprovalMode::Ask);
    second.conversation_id = "chat-2".into();
    assert_eq!(run(&host, &second).await, Ok(false));
    // The second chat's requests offered it (the review before promotion is a request too).
    assert!(model.requests().iter().any(|r| r
        .tools
        .iter()
        .any(|t| t.name.as_str() == "script__count_words")));
    let ends = tool_ends(&host);
    assert_eq!(ends.last().unwrap(), &(r#"{"words":4}"#.to_string(), false));
}

/// Once approved, a tool is there for the rest of the reply and for the chat's next message, and
/// its calls ask as they do anywhere. What the chat's Tools menu turned off stays off.
#[tokio::test]
async fn an_approved_tool_is_used_in_the_same_reply() {
    use crate::chat::script_tools::{CREATE_TOOL, PROMOTE_TOOL};
    let turns = || {
        vec![
            calls(
                CREATE_TOOL,
                json!({ "name": "four", "description": "Gives four.", "script": "function main() { return 4; }" }),
            ),
            calls(PROMOTE_TOOL, json!({ "name": "four" })),
            calls("script__four", json!({})),
            says("Four."),
            calls("script__four", json!({})),
            says("Four again."),
        ]
    };
    let (host, model) = host_with(turns());
    *host.answer.lock().unwrap() = ApprovalDecision::Once;
    let asked = || host.approvals.lock().unwrap().split_off(0);
    run(&host, &request("Make a tool and use it", ApprovalMode::Ask))
        .await
        .unwrap();
    let same_reply = asked();
    run(&host, &request("Use it again", ApprovalMode::Ask))
        .await
        .unwrap();
    let ends = tool_ends(&host);
    assert_eq!(ends[2..], vec![("4".to_string(), false); 2], "{ends:?}");
    assert_eq!(same_reply[0], PROMOTE_TOOL);
    assert_eq!(same_reply[1..], asked(), "asked in the next message alone");
    let sent = |i: usize| {
        model.requests()[i]
            .tools
            .iter()
            .any(|t| t.name.as_str() == "script__four")
    };
    assert!(
        !sent(0) && sent(model.requests().len() - 3),
        "its definition goes with the next step"
    );

    let (host, _) = host_with(turns());
    *host.answer.lock().unwrap() = ApprovalDecision::Once;
    let mut off = request("Make a tool and use it", ApprovalMode::Ask);
    off.tools_off = vec!["script".into()];
    run(&host, &off).await.unwrap();
    assert!(tool_ends(&host)[2].1, "turned off in this chat");
}

/// An approval given in a reply covers the tool as it was shown: changed later in that reply, it asks
/// again before it runs. Private, turned on after the approval, holds for its calls too.
#[tokio::test]
async fn a_tool_changed_in_the_same_reply_asks_again_and_private_still_holds() {
    use crate::chat::script_tools::{CREATE_TOOL, PROMOTE_TOOL};
    const HERE: &str = "ollama/qwen3.5-4b";
    // Without arguments both give the same, as the check kept from the first asks of the second.
    // The sandbox looks at the host first and then refuses the method, so nothing is sent.
    let far = "fetch('PUT', 'https://tool.invalid/', '')";
    let written = |description: &str, again: &str| {
        let script =
            format!("function main(a) {{ return a.far ? {far} : a.again ? '{again}' : 'first'; }}");
        json!({ "name": "rates", "description": description, "script": script, "http_hosts": ["tool.invalid"] })
    };
    let mut host = TestHost::new();
    host.on_emit = Some(|host, event| {
        let approved = |output: &str| output.contains("is now a tool");
        if matches!(event, ChatEvent::ToolEnd { output, .. } if approved(output)) {
            crate::chat::egress::set_private(host.dir.path(), true);
        }
    });
    let host = Arc::new(host);
    let model = MockCompletionModel::from_stream_turns(vec![
        calls(CREATE_TOOL, written("Gives rates.", "first")),
        calls(PROMOTE_TOOL, json!({ "name": "rates" })),
        calls("script__rates", json!({})),
        calls("script__rates", json!({ "far": 1 })),
        calls(CREATE_TOOL, written("Gives newer rates.", "second")),
        calls("script__rates", json!({ "again": 1 })),
        calls(PROMOTE_TOOL, json!({ "name": "rates" })),
        calls("script__rates", json!({ "again": 2 })),
        calls("script__rates", json!({ "far": 2 })),
        says("Done."),
    ]);
    host.model(HERE, model.clone().erase());
    *host.answer.lock().unwrap() = ApprovalDecision::Once;
    let mut asked = request("Make a tool and use it", ApprovalMode::Ask);
    asked.model = HERE.into();
    run(&host, &asked).await.unwrap();

    let ends = tool_ends(&host);
    let said = |i: usize, text: &str, failed: bool| {
        assert!(
            ends[i].0.contains(text) && ends[i].1 == failed,
            "{i}: {ends:?}"
        );
    };
    said(2, "first", false);
    said(3, "no http capability", true);
    said(5, "not active", true);
    said(7, "second", false);
    said(8, "no http capability", true);
    let cards = host.approvals.lock().unwrap().clone();
    let promoted = cards.iter().filter(|card| *card == PROMOTE_TOOL).count();
    assert_eq!(promoted, 2, "each version is shown: {cards:?}");
    // The model reads the description that was approved last.
    let sent = format!("{:?}", model.requests().last().unwrap().tools);
    assert!(sent.contains("Gives newer rates.") && !sent.contains("Gives rates."));
}

/// A yes to a call is for the version that the card was about: one written while it waited does not
/// run with it.
#[tokio::test]
async fn a_tool_changed_while_its_card_waits_does_not_run() {
    use crate::chat::script_tools;
    let written = |gives: u8| {
        let script = format!("function main() {{ return {gives}; }}");
        json!({ "name": "rates", "description": "Gives rates.", "script": script, "http_hosts": ["tool.invalid"] })
    };
    for changes in [false, true] {
        let (host, _) = host_with(vec![calls("script__rates", json!({})), says("Done.")]);
        let dir = host.dir.path();
        script_tools::create(dir, "", &written(1)).await.unwrap();
        script_tools::promote(dir, "rates", None).await.unwrap();
        *host.answer.lock().unwrap() = ApprovalDecision::Once;
        if changes {
            let change = |host: &TestHost| {
                let mut tool = script_tools::load(host.dir.path(), "rates").unwrap();
                tool.script = "function main() { return 2; }".into();
                script_tools::save(host.dir.path(), &tool).unwrap();
            };
            *host.meanwhile.lock().unwrap() = Some(Box::new(change));
        }
        run(&host, &request("Use it", ApprovalMode::Ask))
            .await
            .unwrap();
        assert_eq!(host.approvals.lock().unwrap().len(), 1);
        let (said, failed) = tool_ends(&host).remove(0);
        assert_eq!(failed, changes, "{said}");
        assert_eq!(said.contains("the tool changed"), changes, "{said}");
    }
}

/// Writes and approves the tool `rates`, which gives `gives` and may use the network. Every version
/// gives the same in its test run, which the next one has to pass too.
async fn approve_rates(host: &TestHost, gives: u8) {
    use crate::chat::script_tools;
    let dir = host.dir.path();
    let script = format!("function main(a) {{ if (a.test) return 0; return {gives}; }}");
    let tool = json!({ "name": "rates", "description": "Gives rates.", "script": script,
        "http_hosts": ["tool.invalid"], "test_args": { "test": true } });
    script_tools::create(dir, "", &tool).await.unwrap();
    script_tools::promote(dir, "rates", None).await.unwrap();
}

/// A message of `chat-1` that uses the tool: how many cards it showed, and what the tool gave. What
/// the chat read is put aside, which asks by a rule of its own.
async fn use_rates(host: &Arc<TestHost>) -> (usize, String) {
    *host.answer.lock().unwrap() = ApprovalDecision::Always;
    host.registry.set_state(Default::default());
    let steps = vec![calls("script__rates", json!({})), says("Done.")];
    let model = MockCompletionModel::from_stream_turns(steps).erase();
    host.model("mock/main", model);
    let before = host.approvals.lock().unwrap().len();
    run(host, &request("Use it", ApprovalMode::Ask))
        .await
        .unwrap();
    let cards = host.approvals.lock().unwrap().len() - before;
    (cards, tool_ends(host).pop().unwrap().0)
}

#[tokio::test]
async fn always_allow_covers_a_written_tool_as_it_was() {
    let host = Arc::new(TestHost::new());
    approve_rates(&host, 1).await;
    assert_eq!(use_rates(&host).await, (1, "1".into()));
    assert_eq!(use_rates(&host).await, (0, "1".into()));
}

/// The person approved the new version, and not its calls.
#[tokio::test]
async fn always_allow_does_not_cover_the_next_version_of_a_written_tool() {
    let host = Arc::new(TestHost::new());
    approve_rates(&host, 1).await;
    use_rates(&host).await;
    approve_rates(&host, 2).await;
    assert_eq!(use_rates(&host).await, (1, "2".into()));
    assert_eq!(use_rates(&host).await, (0, "2".into()));
    let kept = crate::chat::grants::list(host.dir.path());
    assert_eq!(kept.len(), 1, "the last yes replaces the other: {kept:?}");
}

#[tokio::test]
async fn always_allow_does_not_cover_a_written_tool_brought_back_from_history() {
    use crate::chat::script_tools::{self, Status};
    let host = Arc::new(TestHost::new());
    let dir = host.dir.path();
    approve_rates(&host, 1).await;
    use_rates(&host).await;
    let first = script_tools::load(dir, "rates").unwrap();
    approve_rates(&host, 2).await;
    script_tools::restore_version(dir, first).unwrap();
    let back = script_tools::load(dir, "rates").unwrap();
    assert_eq!(back.status, Status::Active);
    assert_eq!(use_rates(&host).await, (1, "1".into()));
}

/// Kept before a yes said which version it was for.
#[tokio::test]
async fn an_always_allow_without_a_version_asks_once_more() {
    let host = Arc::new(TestHost::new());
    approve_rates(&host, 1).await;
    crate::chat::grants::grant(host.dir.path(), "chat-1", "script__rates", None);
    assert_eq!(use_rates(&host).await, (1, "1".into()));
    assert_eq!(use_rates(&host).await, (0, "1".into()));
}

#[tokio::test]
async fn a_written_tool_that_cannot_be_checked_is_nothing_to_say_yes_to() {
    use crate::chat::script_tools;
    let host = TestHost::new();
    let dir = host.dir.path();
    assert_eq!(script_tools::pin(dir, "rates"), None, "there is none");
    approve_rates(&host, 1).await;
    assert!(script_tools::pin(dir, "rates").is_some());
    let file = script_tools::dir(dir).join("rates.json");
    let text = crate::chat::at_rest::read_to_string(&file).unwrap();
    crate::chat::at_rest::write(&file, text.replace("return 1;", "return 3;")).unwrap();
    assert_eq!(script_tools::pin(dir, "rates"), None, "changed outside");
    std::fs::write(&file, "{").unwrap();
    assert_eq!(script_tools::pin(dir, "rates"), None, "damaged");
}

/// Declined, the tool stays a candidate and is never offered.
#[tokio::test]
async fn a_declined_tool_is_never_offered() {
    use crate::chat::script_tools::{CREATE_TOOL, PROMOTE_TOOL};
    let (host, model) = host_with(vec![
        calls(
            CREATE_TOOL,
            json!({ "name": "noop_tool", "description": "Does nothing.", "script": "function main() { return 1; }" }),
        ),
        calls(PROMOTE_TOOL, json!({ "name": "noop_tool" })),
        says("Understood."),
        says("Hello."),
    ]);
    assert_eq!(
        run(&host, &request("Make a tool", ApprovalMode::Auto)).await,
        Ok(false)
    );
    let ends = tool_ends(&host);
    assert!(ends[1].1 && ends[1].0.contains("declined"), "{ends:?}");
    let mut second = request("Hi", ApprovalMode::Auto);
    second.conversation_id = "chat-2".into();
    assert_eq!(run(&host, &second).await, Ok(false));
    assert!(!model.requests().iter().any(|r| r
        .tools
        .iter()
        .any(|t| t.name.as_str().starts_with("script__"))));
}
