//! The activity log through whole turns (R6.11): no secret and no confidential content reaches
//! its files, a cloud request names its provider and the artifacts it carried, a turn on this
//! computer sends nothing out, and "Always allow" under an agent's policy is kept, listed and
//! revoked.

use std::path::Path;
use std::sync::Arc;

use cortex_artifacts::Classification;
use rig_core::test_utils::MockCompletionModel;
use serde_json::json;

use super::classification_tests::{
    classify, notebook_with_secret, project_chat, CLOUD, HERE, SECRET,
};
use super::turn_tests::{calls, request, run, says};
use super::*;
use crate::chat::artifact_gate::{Gate, Reader};
use crate::chat::audit::{Entry, Kind};
use crate::chat::host::testing::TestHost;
use crate::tools::registry::ApprovalDecision;

const KEY: &str = "sk-proj-AUDITTEST0123456789abcdef";

/// Every file under the log's folder, as stored and as opened, in one text to search.
fn log_text(dir: &Path) -> String {
    let mut out = String::new();
    for file in walkdir::WalkDir::new(store::chat_dir(dir).join("audit"))
        .into_iter()
        .flatten()
        .filter(|e| e.file_type().is_file())
    {
        out.push_str(&String::from_utf8_lossy(
            &std::fs::read(file.path()).unwrap(),
        ));
        out.push_str(&crate::chat::at_rest::read_to_string(file.path()).unwrap_or_default());
    }
    out
}

fn logged(dir: &Path) -> Vec<Entry> {
    crate::chat::audit::entries(dir, None)
}

#[tokio::test]
async fn no_secret_and_no_confidential_content_reaches_the_log() {
    // A key in a tool call's arguments (the tool's error quotes it back).
    let host = Arc::new(TestHost::new());
    host.model(
        HERE,
        MockCompletionModel::from_stream_turns(vec![
            calls(builtins::USE_SKILL, json!({ "name": KEY })),
            says("ok"),
        ])
        .erase(),
    );
    let mut turn = request("Use my key", ApprovalMode::Auto);
    turn.model = HERE.into();
    run(&host, &turn).await.unwrap();
    let text = log_text(host.dir.path());
    assert!(!text.is_empty());
    assert!(!text.contains(KEY), "the key reached the log");
    assert!(logged(host.dir.path())
        .iter()
        .any(|e| e.kind == Kind::Tool && e.tool == builtins::USE_SKILL));

    // A confidential notebook, read by a model on this computer through search_project.
    let host = Arc::new(TestHost::new());
    notebook_with_secret(&host, Classification::Confidential);
    project_chat(&host, "chat-1", HERE, &[]);
    let mock = MockCompletionModel::from_stream_turns(vec![
        calls(builtins::SEARCH_PROJECT, json!({ "query": "salary table" })),
        says("ok"),
    ]);
    host.model(HERE, mock.clone().erase());
    let mut turn = request("What does it say?", ApprovalMode::Auto);
    turn.model = HERE.into();
    run(&host, &turn).await.unwrap();
    assert!(
        mock.requests()
            .iter()
            .any(|r| format!("{r:?}").contains(SECRET)),
        "the local model read it, so the path carried it"
    );
    assert!(
        !log_text(host.dir.path()).contains(SECRET),
        "confidential content reached the log"
    );
    let entries = logged(host.dir.path());
    let search = entries
        .iter()
        .find(|e| e.kind == Kind::Tool && e.tool == builtins::SEARCH_PROJECT)
        .expect("the call is recorded");
    assert!(search.detail.contains("sha256:"), "{search:?}");
    assert!(
        !entries.iter().any(|e| e.kind == Kind::Egress),
        "nothing left"
    );
    assert!(crate::chat::audit::verify(host.dir.path()).ok);
}

#[tokio::test]
async fn local_search_approvals_after_a_confidential_read_keep_only_metadata() {
    use crate::chat::audit::{self, Outcome};
    use rig_core::test_utils::MockStreamEvent;

    let searches = [
        builtins::SEARCH_CHATS,
        builtins::MEMORY_SEARCH,
        builtins::KNOWLEDGE_SEARCH,
    ];
    for (answer, expected) in [
        (ApprovalDecision::Deny, Outcome::Denied),
        (ApprovalDecision::Once, Outcome::Approved),
    ] {
        let host = Arc::new(TestHost {
            audit_approvals_for: Some("chat-1".into()),
            ..TestHost::new()
        });
        *host.answer.lock().unwrap() = answer;
        let dir = host.dir.path();
        let mut agent = agents::templates().remove(0);
        agent.id = "careful".into();
        agent.tools.clear();
        agent.ask_tools = searches.map(String::from).to_vec();
        agents::save(dir, agent).unwrap();
        let mut chat = Conversation::new("chat-1".into(), None, Some(HERE.into()));
        chat.agent_id = Some("careful".into());
        store::save_conversation(dir, &chat).unwrap();
        let mut other = project_chat(&host, "other", HERE, &["Question", SECRET]);
        other.confidential = true;
        store::save_conversation(dir, &other).unwrap();

        // The read runs before the sequential approvals, but the chat is saved only after
        // the entire batch. Looking up confidentiality on disk alone would leak every query.
        let input = json!({"query": "synthetic private search"});
        let mut batch = vec![MockStreamEvent::tool_call(
            "read",
            builtins::READ_CHAT,
            json!({"id":"other"}),
        )];
        for name in searches {
            batch.push(MockStreamEvent::tool_call(name, name, input.clone()));
        }
        batch.push(super::turn_tests::end());
        host.model(
            HERE,
            MockCompletionModel::from_stream_turns(vec![batch, says("Done.")]).erase(),
        );
        let mut turn = request("Check earlier chats", ApprovalMode::Auto);
        turn.model = HERE.into();
        run(&host, &turn).await.unwrap();

        let ends = super::turn_tests::tool_ends(&host);
        assert!(ends[0].0.contains(SECRET));
        assert_eq!(*host.approvals.lock().unwrap(), searches);
        assert_eq!(
            *host.cards.lock().unwrap(),
            vec![input.clone(); searches.len()]
        );
        let entries = logged(dir);
        for (i, name) in searches.iter().enumerate() {
            let find = |kind| {
                entries
                    .iter()
                    .find(|e| e.tool == *name && e.kind == kind)
                    .unwrap()
            };
            let approval = find(Kind::Approval);
            assert_eq!(approval.outcome, expected);
            assert!(approval
                .arguments
                .contains(&audit::sha256(input.to_string())));
            let call = find(Kind::Tool);
            assert_eq!(call.arguments, approval.arguments);
            assert!(call.detail.contains(&audit::sha256(&ends[i + 1].0)));
        }
        for text in [
            log_text(dir),
            audit::to_jsonl(dir, None),
            audit::to_csv(&entries),
        ] {
            assert!(!text.contains(SECRET));
            assert!(!text.contains("synthetic private search"));
            assert!(!text.contains("The user declined"));
        }
        assert!(audit::verify(dir).ok);
    }
}

#[tokio::test]
async fn cloud_egress_names_the_provider_and_the_artifacts() {
    let host = Arc::new(TestHost::new());
    let dir = host.dir.path().to_path_buf();
    let plan = canvas::write(&dir, "other", None, Some("Plan"), "PLAN-BODY-1234", "user").unwrap();
    classify(&host, &plan.id, Classification::Internal);
    let mut turn = request(
        &format!("Sum up <artifact id=\"{}\" title=\"Plan\"/>", plan.id),
        ApprovalMode::Auto,
    );
    turn.model = CLOUD.into();
    let cloud = MockCompletionModel::from_stream_turns(vec![says("ok")]);
    host.model(CLOUD, cloud.clone().erase());
    run(&host, &turn).await.unwrap();
    assert!(
        format!("{:?}", cloud.requests()).contains("PLAN-BODY-1234"),
        "the internal artifact went out"
    );
    let entries = logged(&dir);
    let route = entries.iter().find(|e| e.kind == Kind::Route).unwrap();
    assert!(!route.model.as_ref().unwrap().local);
    let sent = entries
        .iter()
        .find(|e| e.kind == Kind::Egress && e.tool == "turn")
        .expect("the request is recorded");
    let model = sent.model.as_ref().unwrap();
    assert_eq!(
        (model.provider.as_str(), model.model.as_str()),
        ("mock", CLOUD)
    );
    assert!(sent.artifacts.iter().any(|a| a.id == plan.id), "{sent:?}");
    assert!(sent.bytes.unwrap_or_default() > 0 && sent.request_hash.is_some());
    assert!(sent.messages.unwrap_or_default() >= 1);
    assert!(
        !log_text(&dir).contains("PLAN-BODY-1234"),
        "the log keeps no content"
    );

    // The same on a model here: its route says so, and nothing is recorded as sent.
    let host = Arc::new(TestHost::new());
    let mut turn = request("Hello", ApprovalMode::Auto);
    turn.model = HERE.into();
    host.model(
        HERE,
        MockCompletionModel::from_stream_turns(vec![says("ok")]).erase(),
    );
    run(&host, &turn).await.unwrap();
    let entries = logged(host.dir.path());
    assert!(entries
        .iter()
        .any(|e| e.kind == Kind::Route && e.model.as_ref().is_some_and(|m| m.local)));
    assert!(!entries.iter().any(|e| e.kind == Kind::Egress));
}

#[tokio::test]
async fn always_allow_under_an_agent_policy_is_kept_listed_and_revoked() {
    let host = Arc::new(TestHost::new());
    let d = host.dir.path().to_path_buf();
    let mut agent = crate::chat::agents::templates().remove(0);
    agent.id = "careful".into();
    agent.name = "Careful".into();
    agent.tools = Vec::new();
    agent.ask_tools = vec![builtins::USE_SKILL.into()];
    crate::chat::agents::save(&d, agent).unwrap();
    let mut chat = Conversation::new("chat-1".into(), None, Some(CLOUD.into()));
    chat.agent_id = Some("careful".into());
    store::save_conversation(&d, &chat).unwrap();
    host.model(
        CLOUD,
        MockCompletionModel::from_stream_turns(vec![
            calls(builtins::USE_SKILL, json!({ "name": "a" })),
            says("one"),
            calls(builtins::USE_SKILL, json!({ "name": "b" })),
            says("two"),
            calls(builtins::USE_SKILL, json!({ "name": "c" })),
            says("three"),
        ])
        .erase(),
    );
    *host.answer.lock().unwrap() = ApprovalDecision::Always;
    run(&host, &request("First", ApprovalMode::Auto))
        .await
        .unwrap();
    // The next turn finds the grant on disk: nothing of it lives in memory.
    run(&host, &request("Second", ApprovalMode::Auto))
        .await
        .unwrap();
    assert_eq!(host.approvals.lock().unwrap().len(), 1, "asked once");
    let grants = crate::chat::grants::list(&d);
    assert_eq!(grants.len(), 1);
    assert_eq!(
        (grants[0].tool.as_str(), grants[0].agent.as_deref()),
        (builtins::USE_SKILL, Some("Careful"))
    );
    crate::chat::grants::revoke(&d, &grants[0].id).unwrap();
    *host.answer.lock().unwrap() = ApprovalDecision::Once;
    run(&host, &request("Third", ApprovalMode::Auto))
        .await
        .unwrap();
    assert_eq!(host.approvals.lock().unwrap().len(), 2, "asks again");
    let kinds: Vec<Kind> = logged(&d).iter().map(|e| e.kind).collect();
    assert!(
        kinds.contains(&Kind::Grant) && kinds.contains(&Kind::Revoke),
        "{kinds:?}"
    );
    let route = logged(&d)
        .into_iter()
        .find(|e| e.kind == Kind::Route)
        .unwrap();
    assert_eq!(route.agent.as_deref(), Some("Careful"));
}

#[tokio::test]
async fn a_commands_error_reaches_the_model_and_the_log_without_the_pages_mark() {
    let dir = tempfile::tempdir().unwrap();
    let gate = Gate::new(Reader::Here);
    let args = json!({});
    let refused = crate::chat::error::ChatError::Invalid("[said:git]\nfatal: locked".into());
    let outcome = guarded_call(
        dir.path(),
        "chat-1",
        None,
        None,
        None,
        "code__merge",
        &args,
        &gate,
        // As the window's text, which is what a command hands on.
        async { tools::Outcome::err(String::from(refused)) },
    )
    .await;
    assert_eq!(outcome.text, "fatal: locked");
    assert_eq!(logged(dir.path())[0].detail, "fatal: locked");
}

/// A worker's own chat is always temporary. The chat it works for is only when the person made it so.
#[tokio::test]
async fn a_chat_keeps_its_words_in_the_log_after_it_delegates() {
    for temporary in [false, true] {
        let host = Arc::new(TestHost::new());
        let brief = json!({ "tasks": [{ "title": "Date", "instructions": "Look it up." }] });
        let uses = |words: &str| calls(builtins::USE_SKILL, json!({ "name": words }));
        let turns = vec![
            uses("words-before"),
            calls(builtins::DELEGATE, brief),
            uses("words-of-the-worker"),
            says("The release is planned for March, according to the project's own roadmap page."),
            uses("words-after"),
            says("It ships in March."),
        ];
        host.model(HERE, MockCompletionModel::from_stream_turns(turns).erase());
        let mut turn = request("When is it out?", ApprovalMode::Auto);
        (turn.model, turn.temporary) = (HERE.into(), temporary);
        let cancel = host.state.begin("chat-1").unwrap();
        run_turn_on(host.clone(), turn, cancel).await;
        let dir = host.dir.path();
        let log = logged(dir);
        let used = log.iter().filter(|e| e.tool == builtins::USE_SKILL);
        assert_eq!(used.clone().count(), 3);
        for (entry, words) in used.zip(["words-before", "words-of-the-worker", "words-after"]) {
            let said = entry.arguments.contains(words);
            assert_eq!((said, entry.temporary), (!temporary, temporary), "{words}");
        }
        assert_eq!(log_text(dir).contains("words-"), !temporary);
        assert_eq!(crate::chat::audit::is_temporary(dir, "chat-1"), temporary);
    }
}

/// The words of a confidential chat's worker stay out by its class, not by a mark.
#[tokio::test]
async fn a_worker_of_a_confidential_chat_leaves_no_words_in_the_log() {
    let host = Arc::new(TestHost::new());
    let dir = host.dir.path();
    let mut chat = Conversation::new("chat-1".into(), None, Some(HERE.into()));
    chat.confidential = true;
    store::save_conversation(dir, &chat).unwrap();
    let brief = json!({ "tasks": [{ "title": "Study", "instructions": SECRET }] });
    let turns = vec![
        calls(builtins::DELEGATE, brief),
        calls(builtins::USE_SKILL, json!({ "name": SECRET })),
        says("I have completed the analysis entirely on this computer."),
        says("Done here."),
    ];
    host.model(HERE, MockCompletionModel::from_stream_turns(turns).erase());
    let mut turn = request("Delegate it", ApprovalMode::Auto);
    turn.model = HERE.into();
    run(&host, &turn).await.unwrap();
    assert!(logged(dir).iter().any(|e| e.conversation != "chat-1"));
    assert!(!log_text(dir).contains(SECRET));
    assert!(!crate::chat::audit::is_temporary(dir, "chat-1"));
}
