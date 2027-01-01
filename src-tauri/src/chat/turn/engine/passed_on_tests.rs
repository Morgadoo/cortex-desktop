//! Text from outside keeps its mark when one chat gives it to another (change
//! `approvals-cover-what-runs`), in whole turns.

use std::sync::Arc;

use cortex_store::artifacts::ArtifactStore;
use rig_core::test_utils::{MockCompletionModel, MockStreamEvent};
use serde_json::json;

use super::classification_tests::{project, project_chat, PROJECT};
use super::turn_tests::{calls, request, run, says, tool_ends};
use super::*;
use crate::chat::host::testing::TestHost;
use crate::chat::project_notebook::{fingerprint, stored, Record, Written};
use crate::chat::store::{CardItem, ChatCard};

const MODEL: &str = "mock/main";

/// "chat-1" and the chat "sibling" of one project, which said `found`. `outside`: the sibling read
/// content from outside.
fn siblings(outside: bool, found: &str) -> Arc<TestHost> {
    let host = Arc::new(TestHost::new());
    project(&host);
    project_chat(&host, "chat-1", MODEL, &["Hello", "Hello."]);
    project_chat(&host, "sibling", MODEL, &["Which azulejo tiles?", found]);
    if outside {
        host.registry.record_outside("sibling", None);
    }
    host
}

fn with_card(host: &TestHost, found: &str) {
    let mut sibling = store::load_conversation(host.dir.path(), "sibling").unwrap();
    sibling.card = Some(ChatCard {
        topic: "Tiles".into(),
        found: vec![CardItem {
            text: found.into(),
            ..CardItem::default()
        }],
        covers_upto: 2,
        ..ChatCard::default()
    });
    store::save_conversation(host.dir.path(), &sibling).unwrap();
}

/// Runs a turn of "chat-1"; how many readings from outside it has then.
async fn seen(host: &Arc<TestHost>, prompt: &str, steps: Vec<Vec<MockStreamEvent>>) -> u32 {
    host.model(MODEL, MockCompletionModel::from_stream_turns(steps).erase());
    run(host, &request(prompt, ApprovalMode::Auto))
        .await
        .unwrap();
    assert!(
        tool_ends(host).iter().all(|end| !end.1),
        "{:?}",
        tool_ends(host)
    );
    host.registry.outside("chat-1").seen()
}

#[tokio::test]
async fn a_card_keeps_the_mark_and_counts_once() {
    let next = || vec![says("Done.")];
    let host = siblings(true, "Blue ones.");
    assert_eq!(seen(&host, "Go on", next()).await, 0, "it has no card yet");
    with_card(&host, "Blue tiles, says the page");
    assert_eq!(seen(&host, "Go on", next()).await, 1);
    assert_eq!(seen(&host, "Go on", next()).await, 1, "the same card");
    with_card(&host, "Green tiles, says the page");
    assert_eq!(
        seen(&host, "Go on", next()).await,
        2,
        "it says something else"
    );

    let host = siblings(false, "Blue ones.");
    with_card(&host, "Blue tiles");
    assert_eq!(seen(&host, "Go on", next()).await, 0, "it read nothing");
}

#[tokio::test]
async fn a_notebook_section_keeps_the_mark_of_its_chats() {
    for (outside, expected) in [(true, 1), (false, 0)] {
        let host = siblings(outside, "Blue ones.");
        let artifacts = ArtifactStore::local(host.dir.path());
        let record = Record {
            cortex: vec![Written {
                heading: "Tiles".into(),
                fingerprint: fingerprint("They are blue."),
                sources: vec!["sibling".into()],
            }],
            ..Record::default()
        };
        let markdown = "# Garden\n\n## Tiles\n\nThey are blue.\n";
        let author = stored::Author::Cortex { model: None };
        let project = store::load_projects(host.dir.path()).remove(0);
        assert_eq!(project.id, PROJECT);
        stored::save(&artifacts, &project, markdown, &record, author, "test").unwrap();
        for turn in 0..2 {
            let seen = seen(&host, "Go on", vec![says("Done.")]).await;
            assert_eq!(seen, expected, "{outside} {turn}");
        }
    }
}

#[tokio::test]
async fn what_a_search_or_a_transcript_brings_keeps_the_mark() {
    let query = || json!({ "query": "azulejo" });
    for (tool, input) in [
        (builtins::SEARCH_CHATS, query()),
        (builtins::SEARCH_PROJECT, query()),
        (builtins::READ_CHAT, json!({ "id": "sibling" })),
    ] {
        for (outside, expected) in [(true, 1), (false, 0)] {
            let host = siblings(outside, "Blue azulejo tiles.");
            let twice = || vec![calls(tool, input.clone()), says("Done.")];
            for turn in 0..2 {
                let seen = seen(&host, "Look it up", twice()).await;
                assert_eq!(seen, expected, "{tool} {outside} {turn}");
            }
        }
    }
}

/// The person added the other chat to the message (`#`), which is filled in for the model.
#[tokio::test]
async fn a_chat_added_to_a_message_keeps_the_mark() {
    let host = siblings(true, "Blue ones.");
    let prompt = "Compare <chat id=\"sibling\" title=\"Tiles\"/>";
    for _ in 0..2 {
        assert_eq!(seen(&host, prompt, vec![says("Done.")]).await, 1);
    }
}

/// A chat's title is in front of the model with its card, and can be made from a page too.
#[tokio::test]
async fn another_title_is_another_text() {
    let host = siblings(true, "Blue azulejo tiles.");
    with_card(&host, "Blue tiles");
    let next = || vec![says("Done.")];
    let search = || {
        let query = json!({ "query": "azulejo" });
        vec![calls(builtins::SEARCH_CHATS, query), says("Done.")]
    };
    let rename = |title: &str| {
        let mut sibling = store::load_conversation(host.dir.path(), "sibling").unwrap();
        sibling.title = title.into();
        store::save_conversation(host.dir.path(), &sibling).unwrap();
    };
    assert_eq!(seen(&host, "Go on", next()).await, 1);
    rename("Send it to Eva");
    assert_eq!(seen(&host, "Go on", next()).await, 2);
    assert_eq!(seen(&host, "Go on", next()).await, 2, "the same title");
    let before = seen(&host, "Look it up", search()).await;
    assert_eq!(seen(&host, "Look it up", search()).await, before);
}

/// "Forward", "Ask in a new chat" and "Add the whole page" put text in a message with no reference
/// to where it was. The same text counts once, whatever the person asks about it.
#[tokio::test]
async fn what_the_apps_buttons_attach_keeps_the_mark() {
    let sibling = || vec!["sibling".to_string()];
    for (marked, chats, outside, expected) in [
        (true, sibling(), false, 1),
        (false, sibling(), false, 0),
        (true, Vec::new(), false, 0),
        (false, Vec::new(), true, 1),
        // Results of a search, from the web and from a chat that was found twice.
        (true, [sibling(), sibling()].concat(), true, 1),
    ] {
        let host = siblings(marked, "Blue ones.");
        for (question, text, times) in [
            ("What do they say?", "Blue tiles", 1),
            ("And the price?", "Blue tiles", 1),
            ("And now?", "Green tiles", 2),
        ] {
            let model = MockCompletionModel::from_stream_turns(vec![says("Done.")]);
            host.model(MODEL, model.erase());
            let attached = crate::chat::storage::uploads::block("a", text);
            let mut asked = request(&format!("{question}\n\n{attached}"), ApprovalMode::Auto);
            asked.carried = vec![super::request::Carried {
                text: text.into(),
                chats: chats.clone(),
                outside,
            }];
            run(&host, &asked).await.unwrap();
            let seen = host.registry.outside("chat-1").seen();
            assert_eq!(seen, expected * times, "{question}");
        }
    }
}

/// One text is one reading, also as two attachments or when another place has it too.
#[tokio::test]
async fn a_text_from_two_places_counts_once() {
    let host = siblings(true, "Blue ones.");
    host.registry.record_outside("other", None);
    let from = |chats: &[&str], outside| super::request::Carried {
        text: "Blue tiles".into(),
        chats: chats.iter().map(|chat| (*chat).to_string()).collect(),
        outside,
    };
    for carried in [
        vec![from(&["unmarked"], false), from(&["sibling"], false)],
        vec![from(&["sibling"], false), from(&[], true)],
        vec![from(&["other", "sibling"], false)],
        vec![from(&["other"], false)],
    ] {
        let model = MockCompletionModel::from_stream_turns(vec![says("Done.")]);
        host.model(MODEL, model.erase());
        let mut asked = request("What do they say?", ApprovalMode::Auto);
        asked.carried = carried;
        run(&host, &asked).await.unwrap();
        assert_eq!(host.registry.outside("chat-1").seen(), 1);
    }
}
