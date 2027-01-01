//! Tool creation, access, independent review and evaluation in complete turns.

use super::*;

/// `request_capability` and `retire_tool` ask the user, and apply only what was approved.
#[tokio::test]
async fn a_tool_s_access_and_retirement_go_through_the_user() {
    use crate::chat::script_tools;
    let (host, _) = host_with(vec![
        calls(
            script_tools::REQUEST_CAPABILITY,
            json!({ "name": "rates", "http_hosts": ["api.example.com"], "days": 3, "reason": "Live rates." }),
        ),
        calls(script_tools::RETIRE_TOOL, json!({ "name": "rates" })),
        says("Done."),
    ]);
    let d = host.dir.path();
    script_tools::create(
        d,
        "",
        &json!({ "name": "rates", "description": "Exchange rates.", "script": "function main() { return 1; }" }),
    )
    .await
    .unwrap();
    script_tools::promote(d, "rates", None).await.unwrap();
    *host.answer.lock().unwrap() = ApprovalDecision::Once;
    assert_eq!(
        run(&host, &request("Use live rates", ApprovalMode::Ask)).await,
        Ok(false)
    );
    let approvals = host.approvals.lock().unwrap().clone();
    assert_eq!(
        approvals,
        vec![
            script_tools::REQUEST_CAPABILITY.to_string(),
            script_tools::RETIRE_TOOL.to_string()
        ],
        "both asked"
    );
    let tool = script_tools::load(d, "rates").unwrap();
    assert_eq!(tool.granted.http_hosts, vec!["api.example.com".to_string()]);
    assert!(
        tool.expires.contains_key("http:api.example.com"),
        "granted for the days asked: {:?}",
        tool.expires
    );
    assert_eq!(tool.status, script_tools::Status::Deprecated);

    // Declined, nothing changes.
    let (host, _) = host_with(vec![
        calls(
            script_tools::REQUEST_CAPABILITY,
            json!({ "name": "rates", "http_hosts": ["evil.example.com"], "reason": "x" }),
        ),
        says("Fine."),
    ]);
    let d = host.dir.path();
    script_tools::create(
        d,
        "",
        &json!({ "name": "rates", "description": "Exchange rates.", "script": "function main() { return 1; }" }),
    )
    .await
    .unwrap();
    script_tools::promote(d, "rates", None).await.unwrap();
    run(&host, &request("Use live rates", ApprovalMode::Ask))
        .await
        .unwrap();
    assert!(script_tools::load(d, "rates")
        .unwrap()
        .granted
        .http_hosts
        .is_empty());
    assert!(tool_ends(&host)[0].1, "the refusal is an error result");
}

/// The author is not the only reviewer: a separate call reviews the tool, and its verdict is
/// on the card the user decides from.
#[tokio::test]
async fn a_promotion_shows_the_independent_review() {
    use crate::chat::script_tools;
    let (host, _) = host_with(vec![
        calls(script_tools::PROMOTE_TOOL, json!({ "name": "count_words" })),
        says("Promoted."),
    ]);
    // A different model reviews.
    let reviewer = MockCompletionModel::from_turns([rig_core::test_utils::MockTurn::text(
        "SUPPORT: counts words and asks for no access.",
    )]);
    host.model("mock/review", reviewer.clone().erase());
    let d = host.dir.path();
    let mut providers = crate::chat::providers::load(d);
    providers.review_model = Some("mock/review".into());
    crate::chat::providers::save(d, &providers).unwrap();
    script_tools::create(
        d,
        "chat-0",
        &json!({ "name": "count_words", "description": "Count words.", "script": "function main(a) { return 1; }" }),
    )
    .await
    .unwrap();
    *host.answer.lock().unwrap() = ApprovalDecision::Once;
    run(&host, &request("Promote it", ApprovalMode::Ask))
        .await
        .unwrap();
    // Among what the card shows, and not as the reason it asks.
    assert_eq!(
        host.cards.lock().unwrap()[0]["review"],
        "SUPPORT: counts words and asks for no access."
    );
    assert_eq!(*host.reasons.lock().unwrap(), ["it asks every time"]);
    // The reviewer saw the tool and none of this chat.
    let review = format!("{:?}", reviewer.requests()[0]);
    assert!(review.contains("You did not write it"), "{review}");
    assert!(!review.contains("Promote it"), "{review}");
}

/// Identity comes from the platform: the scope a fact is saved under is the chat's, whatever the
/// model puts in its arguments.
#[tokio::test]
async fn the_model_cannot_choose_a_fact_s_scope() {
    let (host, _) = host_with(vec![
        calls(
            builtins::REMEMBER,
            json!({ "fact": "The user prefers trains.", "scope": "project", "_project": "someone-else", "_agent": "other" }),
        ),
        says("Noted."),
    ]);
    *host.answer.lock().unwrap() = ApprovalDecision::Once;
    run(&host, &request("I prefer trains", ApprovalMode::Ask))
        .await
        .unwrap();
    let memories = crate::chat::memory::load(host.dir.path());
    let fact = memories
        .items
        .iter()
        .find(|m| m.text.contains("trains"))
        .expect("saved");
    assert_eq!(fact.scope, None, "{fact:?}");

    // In a project's chat, the scope is that project's, whatever the model wrote.
    let (host, _) = host_with(vec![
        calls(
            builtins::REMEMBER,
            json!({ "fact": "The release is on Friday.", "scope": "project", "_project": "someone-else" }),
        ),
        says("Noted."),
    ]);
    *host.answer.lock().unwrap() = ApprovalDecision::Once;
    let mut chat = Conversation::new("chat-1".into(), None, Some(MODEL.into()));
    chat.project_id = Some("launch".into());
    store::save_conversation(host.dir.path(), &chat).unwrap();
    run(
        &host,
        &request("Remember the release day", ApprovalMode::Ask),
    )
    .await
    .unwrap();
    let fact = crate::chat::memory::load(host.dir.path())
        .items
        .into_iter()
        .find(|m| m.text.contains("Friday"))
        .expect("saved");
    assert_eq!(fact.scope.as_deref(), Some("project:launch"));
}

/// Long results are kept whole as a reference, and read back in parts; nothing outside the
/// conversation's own outputs can be named.
#[test]
fn a_long_result_is_kept_and_read_back_in_parts() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let text: String = "abcdefghij".repeat(3_000);
    save_tool_output(d, "chat-1", "call-7", &text).unwrap();
    let first = read_tool_output(d, "chat-1", "call-7", 0).unwrap();
    assert!(
        first.starts_with("[characters 0–20000 of 30000]"),
        "{}",
        &first[..60]
    );
    assert!(first.ends_with("[… continue with offset=20000]"));
    let rest = read_tool_output(d, "chat-1", "call-7", 20_000).unwrap();
    assert!(rest.starts_with("[characters 20000–30000 of 30000]"));
    assert!(!rest.contains("continue with"));
    assert!(
        read_tool_output(d, "chat-2", "call-7", 0).is_err(),
        "another chat's"
    );
    assert!(read_tool_output(d, "chat-1", "../call-7", 0).is_err());
    assert!(save_tool_output(d, "..", "x", "y").is_err());
}

/// Attribution: a run records the facts, pages and tools it had, and which it used.
#[tokio::test]
async fn a_run_records_what_it_had_and_what_it_used() {
    let (host, _) = host_with(vec![
        calls(builtins::KNOWLEDGE_READ, json!({ "page": "Porto trip" })),
        says("Done."),
    ]);
    let d = host.dir.path();
    let mut memories = crate::chat::memory::load(d);
    let fact = crate::chat::memory::add(&mut memories, "The user prefers trains.", "user").unwrap();
    crate::chat::memory::save(d, &memories).unwrap();
    let page = crate::chat::knowledge::write(
        d,
        None,
        "Porto trip",
        "Train from Lisbon, two nights by the river.",
        "user",
        &[],
    )
    .unwrap();
    assert_eq!(
        run(&host, &request("Plan the Porto trip", ApprovalMode::Ask)).await,
        Ok(false)
    );
    let run_id = crate::chat::traces::runs(
        d,
        &crate::chat::traces::RunFilter {
            limit: 1,
            ..Default::default()
        },
    )
    .remove(0)
    .id;
    let had = crate::chat::traces::run_detail(d, &run_id)
        .unwrap()
        .artifacts;
    let has = |kind: &str, id: &str, used: bool| {
        had.iter()
            .any(|(k, i, u)| k == kind && i == id && *u == used)
    };
    assert!(has("memory", &fact.id, false), "{had:?}");
    assert!(has("page", &page.id, true), "recalled and read: {had:?}");
    assert!(has("tool", builtins::KNOWLEDGE_READ, true), "{had:?}");
    assert!(
        has("tool", builtins::REMEMBER, false),
        "offered, not called: {had:?}"
    );
}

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

/// An eval suite runs its cases through the same loop, grades them, and saves the run; nothing a
/// case does is kept.
#[tokio::test]
async fn an_eval_suite_runs_through_the_loop_and_is_graded() {
    use crate::chat::evals;
    let (host, _) = host_with(vec![
        calls(
            builtins::UPDATE_PLAN,
            json!({ "steps": ["Back up", "Move", "Check"] }),
        ),
        says("Back up first, then move the files, then check the DNS."),
        says("Just move it."),
    ]);
    let case = |id: &str| evals::Case {
        id: id.into(),
        prompt: "Plan the website move.".into(),
        tools: vec![builtins::UPDATE_PLAN.into()],
        facts: vec!["back up".into()],
        ..evals::Case::default()
    };
    evals::add_case(host.dir.path(), "plans", &case("a-plan-first")).unwrap();
    evals::add_case(host.dir.path(), "plans", &case("b-plan-again")).unwrap();
    let dyn_host: Arc<dyn Host> = host.clone();
    let run = evals::run_suite(&dyn_host, "plans", MODEL, &evals::Without::default())
        .await
        .unwrap();
    assert!(run.cases[0].passed, "{:?}", run.cases[0]);
    assert!(!run.cases[1].passed);
    assert_eq!(run.cases[1].score, 0.0);
    assert_eq!(run.score, 0.5);
    // The run is kept beside the suite; the cases' conversations are not.
    let runs = std::fs::read_dir(evals::evals_dir(host.dir.path()).join("plans").join("runs"))
        .unwrap()
        .count();
    assert_eq!(runs, 1);
    let kept = std::fs::read_dir(store::chat_dir(host.dir.path()).join("conversations"))
        .map(|d| d.count())
        .unwrap_or(0);
    assert_eq!(kept, 0);
}

/// Ablation: a suite runs with everything, then without one skill. The skill is gone from the
/// second run's prompt, and the cases that needed it show up as worse.
#[tokio::test]
async fn ablating_a_skill_shows_whether_it_helps() {
    use crate::chat::evals;
    let (host, model) = host_with(vec![says("Stay by the river."), says("Stay anywhere.")]);
    let d = host.dir.path();
    crate::chat::skills::save(
        d,
        "porto-guide",
        "Use when planning a stay in Porto.",
        "Recommend the riverside.",
    )
    .unwrap();
    evals::add_case(
        d,
        "trips",
        &evals::Case {
            id: "porto".into(),
            prompt: "Where should I stay in Porto?".into(),
            facts: vec!["river".into()],
            ..evals::Case::default()
        },
    )
    .unwrap();
    let dyn_host: Arc<dyn Host> = host.clone();
    let without = evals::Without {
        skills: vec!["porto-guide".into()],
        ..evals::Without::default()
    };
    let (with, without_run, comparison) = evals::ablate(&dyn_host, "trips", MODEL, &without)
        .await
        .unwrap();
    assert_eq!((with.score, without_run.score), (1.0, 0.0));
    assert_eq!(comparison.worse, vec!["porto".to_string()]);
    assert_eq!(without_run.without, vec!["skill:porto-guide".to_string()]);
    // skills_off took it out of the prompt.
    let prompt = |i: usize| format!("{:?}", model.requests()[i]);
    assert!(prompt(0).contains("porto-guide"));
    assert!(!prompt(1).contains("porto-guide"));
}

/// Ablation of what is remembered: a fact and the instructions can be left out of a run, and the
/// comparison shows what they contributed.
#[tokio::test]
async fn ablating_a_fact_and_the_instructions_shows_what_they_add() {
    use crate::chat::evals;
    let (host, model) = host_with(vec![
        says("Your office is in Porto."),
        says("I do not know."),
    ]);
    let d = host.dir.path();
    let mut memories = crate::chat::memory::load(d);
    let fact =
        crate::chat::memory::add(&mut memories, "The user's office is in Porto.", "user").unwrap();
    crate::chat::memory::save(d, &memories).unwrap();
    let mut instructions = store::load_instructions(d);
    instructions.custom = "Always answer in one sentence.".into();
    store::save_instructions(d, &instructions).unwrap();
    evals::add_case(
        d,
        "office",
        &evals::Case {
            id: "where".into(),
            prompt: "Where is my office?".into(),
            facts: vec!["Porto".into()],
            ..evals::Case::default()
        },
    )
    .unwrap();
    let without =
        evals::Without::parse(&[format!("fact:{}", fact.id), "instructions".into()]).unwrap();
    let dyn_host: Arc<dyn Host> = host.clone();
    let (with, without_run, comparison) = evals::ablate(&dyn_host, "office", MODEL, &without)
        .await
        .unwrap();
    assert_eq!((with.score, without_run.score), (1.0, 0.0));
    assert_eq!(comparison.worse, vec!["where".to_string()]);
    assert_eq!(
        without_run.without,
        vec![format!("fact:{}", fact.id), "instructions".to_string()]
    );
    let prompt = |i: usize| format!("{:?}", model.requests()[i]);
    assert!(prompt(0).contains("office is in Porto") && prompt(0).contains("one sentence"));
    assert!(!prompt(1).contains("office is in Porto") && !prompt(1).contains("one sentence"));
}

/// With the user's eval suites, a promotion measures the suite without and with the tool, and a
/// tool that makes it worse goes back to being a candidate.
#[tokio::test]
async fn a_promotion_is_gated_on_the_user_s_evals() {
    use crate::chat::{evals, script_tools, versions};
    let gated = |base_answer: &'static str, with_answer: &'static str| async move {
        let (host, _) = host_with(vec![
            calls(
                script_tools::CREATE_TOOL,
                json!({ "name": "counter", "description": "Counts.", "script": "function main() { return 4; }" }),
            ),
            calls(script_tools::PROMOTE_TOOL, json!({ "name": "counter" })),
            // The trial, before the card: the suite without the tool, then with it.
            says(base_answer),
            says(with_answer),
            // A worse run is checked once more; a run that held is not.
            says(with_answer),
            says("Done."),
        ]);
        *host.answer.lock().unwrap() = ApprovalDecision::Once;
        evals::add_case(
            host.dir.path(),
            "counting",
            &evals::Case {
                id: "count".into(),
                prompt: "How many?".into(),
                facts: vec!["4 words".into()],
                ..evals::Case::default()
            },
        )
        .unwrap();
        assert_eq!(
            run(&host, &request("Make a counter", ApprovalMode::Ask)).await,
            Ok(false)
        );
        let d = host.dir.path();
        // The trial ran in a copy: nothing of it is left, and the live history holds no version
        // the user did not approve.
        let left = std::fs::read_dir(d.join("cache").join("trials"))
            .map(|r| r.count())
            .unwrap_or(0);
        assert_eq!(left, 0);
        let unapproved_active = versions::list(d, "tools", "script-counter")
            .unwrap()
            .into_iter()
            .filter(|v| v.value["status"] == "active")
            .count();
        let ends = tool_ends(&host);
        let active = script_tools::load(d, "counter").map(|t| t.status);
        let cards = host.cards.lock().unwrap().clone();
        (ends[1].clone(), active, cards, unapproved_active)
    };
    // Measured before the card: the user sees the scores; the model is only told it held.
    let ((text, failed), status, cards, history) = gated("I don't know.", "It has 4 words.").await;
    assert!(
        !failed && text.contains("none got worse") && !text.contains("1.00"),
        "{text}"
    );
    assert_eq!(status, Some(script_tools::Status::Active));
    assert_eq!(cards.len(), 1);
    assert_eq!(cards[0]["evals"][0]["suite"], "counting");
    assert_eq!(cards[0]["evals"][0]["before"], 0.0);
    assert_eq!(cards[0]["evals"][0]["after"], 1.0);
    assert_eq!(history, 0);

    // Worse with it: never offered, still a candidate, and the model learns nothing about cases.
    let ((text, failed), status, cards, history) = gated("It has 4 words.", "I don't know.").await;
    assert!(
        failed && text.contains("not offered") && !text.contains("count"),
        "{text}"
    );
    assert_eq!(status, Some(script_tools::Status::Candidate));
    assert!(cards.is_empty(), "never asked");
    assert_eq!(history, 0);
}

#[cfg(feature = "self-improvement")]
/// A proposed change is reviewed, shown to the user with the review, and applied only on yes.
#[tokio::test]
async fn a_proposed_change_is_reviewed_and_applied_only_when_approved() {
    use crate::chat::proposals::PROPOSE_CHANGE;
    let proposal = json!({
        "summary": "Remember the user's time zone",
        "evidence": "They gave it twice this week",
        "change": { "layer": "memory", "fact": "Works on Lisbon time" }
    });
    let (host, _) = host_with(vec![
        calls(PROPOSE_CHANGE, proposal.clone()),
        says("Noted."),
    ]);
    with_reviewer(&host, "SUPPORT: a stable fact the user gave twice.");
    *host.answer.lock().unwrap() = ApprovalDecision::Once;
    assert_eq!(
        run(&host, &request("Remember that", ApprovalMode::Auto)).await,
        Ok(false)
    );
    // It asked even in Auto, with the reviewer's verdict on the card and in the result.
    assert_eq!(
        host.approvals.lock().unwrap().clone(),
        vec![PROPOSE_CHANGE.to_string()]
    );
    assert_eq!(
        host.cards.lock().unwrap()[0]["review"],
        "SUPPORT: a stable fact the user gave twice."
    );
    assert_eq!(*host.reasons.lock().unwrap(), ["it asks every time"]);
    let ends = tool_ends(&host);
    assert!(
        !ends[0].1 && ends[0].0.contains("Reviewer: SUPPORT: a stable fact"),
        "{ends:?}"
    );
    assert!(crate::chat::memory::load(host.dir.path())
        .items
        .iter()
        .any(|m| m.text == "Works on Lisbon time"));

    let (declined, _) = host_with(vec![calls(PROPOSE_CHANGE, proposal), says("Fine.")]);
    assert_eq!(
        run(&declined, &request("Remember that", ApprovalMode::Auto)).await,
        Ok(false)
    );
    assert!(crate::chat::memory::load(declined.dir.path())
        .items
        .is_empty());
}

/// The fallback reviewer: with no Reviewer model (or the chat's own one set as it), the chat's
/// model reviews in a fresh request that holds only the review prompt, and gives one line.
#[tokio::test]
async fn without_a_reviewer_model_the_chat_s_model_reviews_afresh() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    assert_eq!(super::handlers::reviewer_reference(d, MODEL), None);
    let mut providers = crate::chat::providers::load(d);
    providers.review_model = Some(MODEL.into());
    crate::chat::providers::save(d, &providers).unwrap();
    assert_eq!(
        super::handlers::reviewer_reference(d, MODEL),
        None,
        "the same model is no second reviewer"
    );
    providers.review_model = Some("mock/review".into());
    crate::chat::providers::save(d, &providers).unwrap();
    assert_eq!(
        super::handlers::reviewer_reference(d, MODEL).as_deref(),
        Some("mock/review")
    );

    let chat_model = MockCompletionModel::from_turns([rig_core::test_utils::MockTurn::text(
        "DOUBT: it asks for more access than it needs.\nMore detail here.",
    )]);
    let verdict =
        super::handlers::review_with(&chat_model.clone().erase(), "Review this tool.").await;
    assert_eq!(verdict, "DOUBT: it asks for more access than it needs.");
    let request = &chat_model.requests()[0];
    assert_eq!(request.chat_history.len(), 1, "only the review prompt");
    assert!(format!("{:?}", request.chat_history).contains("Review this tool."));
    // A model that does not answer leaves the user to judge.
    let silent = MockCompletionModel::from_turns(Vec::<rig_core::test_utils::MockTurn>::new());
    assert!(super::handlers::review_with(&silent.erase(), "x")
        .await
        .contains("could not be reached"));
}

/// On a machine where `run_code` would not be isolated, a run asks the user even in Auto, and
/// says why; declined, nothing runs.
#[tokio::test]
async fn unsandboxed_code_asks_even_in_auto() {
    let (host, _) = host_with(vec![
        calls(
            sandbox::RUN_CODE,
            json!({ "language": "python", "code": "open('ran.txt', 'w').write('yes')" }),
        ),
        says("I did not run it."),
    ]);
    if sandbox::definition(&Default::default(), host.dir.path()).is_none() {
        // In CI the runner has Python, so a skip there would hide a failure.
        assert!(
            std::env::var_os("CI").is_none(),
            "CI needs Python for this test"
        );
        return;
    }
    let reviewer = with_reviewer(&host, "ALLOW");
    sandbox::unsandboxed_for_test()
        .lock()
        .unwrap()
        .push(host.dir.path().to_path_buf());
    run(&host, &request("Run this", ApprovalMode::Auto))
        .await
        .unwrap();
    assert_eq!(
        host.approvals.lock().unwrap().clone(),
        vec![sandbox::RUN_CODE.to_string()]
    );
    assert_eq!(
        host.reasons.lock().unwrap().clone(),
        vec!["it runs on your computer, with access to your files and the internet; it asks every time"]
    );
    let ends = tool_ends(&host);
    assert!(ends[0].1 && ends[0].0.contains("declined"), "{ends:?}");
    // The rules ask already, so no reviewer is needed to.
    assert!(reviewer.requests().is_empty());
    let workspace = sandbox::workspace(host.dir.path(), "chat-1").unwrap();
    assert!(!workspace.join("ran.txt").exists());
}

/// `find_tools` by meaning: the query and each tool are embedded, and the tool closest in meaning
/// comes first even with no word in common; each tool is embedded once.
#[tokio::test]
async fn tools_are_ranked_by_meaning_from_their_embeddings() {
    let tool = |name: &str, description: &str| ChatTool {
        name: name.into(),
        description: description.into(),
        parameters: json!({}),
        connector_id: Some("mcp-x".into()),
        tool_name: name.into(),
        read_only: true,
    };
    let offered = vec![
        tool("mcp-x__send_mail", "Send an email message."),
        tool("mcp-x__list_events", "List calendar events."),
    ];
    // A stand-in embedding model: dates and plans point one way, mail the other.
    let vector = |text: &str| {
        let t = text.to_lowercase();
        if t.contains("schedule") || t.contains("calendar") {
            vec![1.0, 0.1]
        } else {
            vec![0.1, 1.0]
        }
    };
    let asked = std::sync::Mutex::new(Vec::new());
    let vectors = Default::default();
    let ranked = super::handlers::rank_by_meaning(
        &vectors,
        &offered,
        "my schedule tomorrow",
        "test-embedder-ranking",
        |texts: Vec<String>| {
            asked.lock().unwrap().push(texts.clone());
            async move { Ok(texts.iter().map(|t| vector(t)).collect()) }
        },
    )
    .await
    .unwrap();
    assert_eq!(ranked, vec!["mcp-x__list_events", "mcp-x__send_mail"]);
    assert_eq!(asked.lock().unwrap()[0][0], "my schedule tomorrow");
    // A second search embeds only the query: the tools' vectors are kept.
    super::handlers::rank_by_meaning(
        &vectors,
        &offered,
        "send a note",
        "test-embedder-ranking",
        |texts: Vec<String>| {
            asked.lock().unwrap().push(texts.clone());
            async move { Ok(texts.iter().map(|t| vector(t)).collect()) }
        },
    )
    .await
    .unwrap();
    assert_eq!(asked.lock().unwrap()[1], vec!["send a note".to_string()]);
    // An embedding server that fails leaves the word ranking alone.
    assert!(super::handlers::rank_by_meaning(
        &vectors,
        &offered,
        "x",
        "test-embedder-failing",
        |_| async {
            Err::<Vec<Vec<f32>>, _>(crate::chat::error::ChatError::network(
                "the embedder",
                "down",
            ))
        }
    )
    .await
    .is_none());
}
