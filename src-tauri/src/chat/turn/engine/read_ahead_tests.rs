//! What is read ahead of a message is what the turn then sends, to the byte, and leaves no trace.

use std::collections::BTreeMap;
use std::sync::Arc;

use rig_core::test_utils::MockCompletionModel;

use super::read_ahead::opening;
use super::turn_tests::{request, run, says};
use super::*;
use crate::chat::host::testing::TestHost;

/// Where no `llama-server` is, as in the tests, a built-in model gets short instructions and no
/// tools. With one it gets all of them, as this other model does.
const HERE: &str = "local/qwen3.5-9b";
const WITH_ALL: &str = "test/scripted";

fn asks(model: &str, text: &str) -> TurnRequest {
    TurnRequest {
        model: model.into(),
        ..request(text, ApprovalMode::Ask)
    }
}

/// What is read ahead of a message in the chat of [`asks`]: the page does not send its words.
fn ahead(host: &Arc<TestHost>, model: &str) -> Option<CompletionRequest> {
    let host: Arc<dyn Host> = host.clone();
    opening(&host, &asks(model, "")).unwrap()
}

/// The first request of the turn that answers `text`.
async fn sent(host: &Arc<TestHost>, model: &str, text: &str) -> CompletionRequest {
    let mock = MockCompletionModel::from_stream_turns(vec![says("Done.")]);
    host.model(model, mock.clone().erase());
    run(host, &asks(model, text)).await.unwrap();
    mock.requests().remove(0)
}

/// Everything before the last message, as it goes to the server: the instructions, the tools
/// and the earlier messages.
fn beginning(mut call: CompletionRequest) -> String {
    let last = call.chat_history.pop().unwrap();
    assert!(matches!(&*last, Message::User { .. }));
    call.max_tokens = None;
    // Written by the client that sends it, the same for both.
    call.model = None;
    serde_json::to_string(&call).unwrap()
}

fn instructions(call: &CompletionRequest) -> String {
    match &**call.chat_history.first().unwrap() {
        Message::System { content } => content.clone(),
        other => panic!("the instructions come first: {other:?}"),
    }
}

fn chat(host: &TestHost, change: impl FnOnce(&mut Conversation)) {
    let mut c = Conversation::new("chat-1".into(), None, Some(HERE.into()));
    for i in 0..2 {
        c.messages.push(Message::user(format!("question {i}")));
        c.messages.push(Message::assistant(format!("answer {i}")));
    }
    change(&mut c);
    store::save_conversation(host.dir.path(), &c).unwrap();
}

/// Every file under the profile, with what it holds.
fn files(dir: &std::path::Path) -> BTreeMap<std::path::PathBuf, Vec<u8>> {
    let mut found = BTreeMap::new();
    for entry in std::fs::read_dir(dir).unwrap().map(Result::unwrap) {
        let path = entry.path();
        if path.is_dir() {
            found.extend(files(&path));
        } else {
            found.insert(path.clone(), std::fs::read(&path).unwrap());
        }
    }
    found
}

#[tokio::test]
async fn a_new_chat_starts_with_the_same_bytes() {
    for (model, tools) in [(WITH_ALL, true), (HERE, false)] {
        let host = Arc::new(TestHost::new());
        let read = ahead(&host, model).unwrap();
        assert_eq!(!read.tools.is_empty(), tools);
        assert!(!instructions(&read).is_empty());
        let turn = sent(&host, model, "What is the difference between IRS and IVA?").await;
        assert_eq!(beginning(read), beginning(turn));
    }
}

#[tokio::test]
async fn a_chat_with_history_a_project_and_a_summary_starts_with_the_same_bytes() {
    let host = Arc::new(TestHost::new());
    let project = Project {
        id: "garden".into(),
        name: "Garden".into(),
        instructions: "Metric units.".into(),
        tone: String::new(),
        icon: String::new(),
        library_id: None,
        repo_ids: vec![],
        agent_ids: vec![],
        share_mode: store::ShareMode::Cards,
        sources: Vec::new(),
    };
    store::save_projects(host.dir.path(), &[project]).unwrap();
    chat(&host, |c| {
        c.project_id = Some("garden".into());
        c.params.instructions = "Answer in one line.".into();
        c.params.temperature = Some(0.2);
        c.summary = Some(context::Summary {
            text: "They planned the beds.".into(),
            upto: 2,
            created_at: Utc::now(),
        });
    });
    let read = ahead(&host, WITH_ALL).unwrap();
    let said = instructions(&read);
    for part in ["Metric units.", "Answer in one line.", "They planned"] {
        assert!(said.contains(part), "{part}");
    }
    assert_eq!(
        read.chat_history.len(),
        4,
        "the instructions, the kept turn and the new message"
    );
    let turn = sent(&host, WITH_ALL, "And the tomatoes?").await;
    assert_eq!(beginning(read), beginning(turn));
}

#[tokio::test]
async fn facts_and_pages_chosen_for_the_message_come_after_all_that_was_read() {
    let host = Arc::new(TestHost::new());
    let dir = host.dir.path();
    let mut memories = memory::load(dir);
    memories.enabled = true;
    // The newest ones are always there; an older one only when it fits.
    memory::add(&mut memories, "The tomatoes grow by the south wall", "user").unwrap();
    for i in 0..memory::CORE + 4 {
        memory::add(&mut memories, &format!("Fact {i} about paint"), "user").unwrap();
    }
    memory::save(dir, &memories).unwrap();
    for (title, body) in [
        ("Tomatoes", "Sow tomatoes in March."),
        ("Invoices", "Sent on the last day of the month."),
        ("Car", "The inspection is due in October."),
        ("House", "The keys are with the neighbour."),
    ] {
        knowledge::write(dir, None, title, body, "user", &[]).unwrap();
    }

    let read = ahead(&host, WITH_ALL).unwrap();
    let turn = sent(&host, WITH_ALL, "When do I sow the tomatoes?").await;
    assert_eq!(
        serde_json::to_string(&read.tools).unwrap(),
        serde_json::to_string(&turn.tools).unwrap()
    );
    let (read, turn) = (instructions(&read), instructions(&turn));
    let of_message = ["\n\nRelated facts", "\n\nKnowledge pages:"]
        .iter()
        .filter_map(|title| turn.find(title))
        .min()
        .expect("the message brings facts or pages");
    let (same, chosen) = turn.split_at(of_message);
    assert!(chosen.contains("south wall"), "{chosen}");
    assert!(chosen.contains("Sow tomatoes in March."), "{chosen}");
    assert!(
        same.contains("You run inside Cortex Desktop"),
        "the rest of the instructions comes first"
    );
    assert_eq!(read.get(..of_message), Some(same));
}

/// Every service that keeps the beginning of a request reads it only once: what two messages of
/// one chat bring of their own comes after all that they share. The sizes are printed.
#[tokio::test]
async fn two_messages_in_a_row_start_with_the_same_instructions() {
    let host = Arc::new(TestHost::new());
    let dir = host.dir.path();
    let mut memories = memory::load(dir);
    memories.enabled = true;
    memory::add(&mut memories, "The tomatoes grow by the south wall", "user").unwrap();
    memory::add(&mut memories, "The car is parked in the garage", "user").unwrap();
    for i in 0..memory::CORE + 4 {
        memory::add(&mut memories, &format!("Fact {i} about paint"), "user").unwrap();
    }
    memory::save(dir, &memories).unwrap();
    let first = sent(&host, WITH_ALL, "When do I water the tomatoes?").await;
    let second = sent(&host, WITH_ALL, "And where is the car?").await;
    let tools = serde_json::to_string(&first.tools).unwrap();
    assert_eq!(tools, serde_json::to_string(&second.tools).unwrap());
    let (first, second) = (instructions(&first), instructions(&second));
    let same = first
        .bytes()
        .zip(second.bytes())
        .take_while(|(a, b)| a == b);
    let same = same.count();
    println!(
        "two messages share {same} of {} and {} bytes of instructions, after {} of tools",
        first.len(),
        second.len(),
        tools.len()
    );
    let (one, two) = (&first[same..], &second[same..]);
    assert!(one.contains("south wall") && two.contains("garage"));
    let own = "\n\nRelated facts";
    assert!(first[..same].contains(own), "only the facts differ: {one}");
    assert!(!one.contains("\n\n") && !two.contains("\n\n"));
}

#[tokio::test]
async fn reading_ahead_leaves_no_trace() {
    let host = Arc::new(TestHost::new());
    ahead(&host, WITH_ALL).unwrap();
    assert!(store::load_conversation(host.dir.path(), "chat-1").is_err());
    chat(&host, |_| {});
    // What the first use of a profile makes is made by now.
    ahead(&host, WITH_ALL).unwrap();
    let before = files(host.dir.path());
    let events = host.events().len();
    ahead(&host, WITH_ALL).unwrap();
    assert_eq!(files(host.dir.path()), before);
    assert_eq!((events, host.events().len()), (0, 0));
}

#[tokio::test]
async fn nothing_is_read_for_a_turn_that_would_start_differently() {
    let host = Arc::new(TestHost::new());
    chat(&host, |_| {});
    assert!(ahead(&host, HERE).is_some());
    // The chat is answering.
    let _cancel = host.state.begin("chat-1").unwrap();
    assert!(ahead(&host, HERE).is_none());
    host.state.finish("chat-1");
    // The rest of an answer that a restart cut joins the chat first.
    crate::chat::partials::save(host.dir.path(), "chat-1", "Half an").unwrap();
    assert!(ahead(&host, HERE).is_none());
    crate::chat::partials::clear(host.dir.path(), "chat-1");
    // The chat is about to be summarised.
    chat(&host, |c| {
        c.messages.push(Message::user("question 2"));
        c.messages.push(Message::assistant("answer 2"));
        c.usage.context_tokens = 30_000;
    });
    assert!(ahead(&host, HERE).is_none());
    // The first message of a chat in a folder may make its task.
    let fresh = TurnRequest {
        conversation_id: "chat-2".into(),
        workdir: Some(host.dir.path().display().to_string()),
        ..asks(HERE, "")
    };
    let host: Arc<dyn Host> = host;
    assert!(opening(&host, &fresh).unwrap().is_none());
}
