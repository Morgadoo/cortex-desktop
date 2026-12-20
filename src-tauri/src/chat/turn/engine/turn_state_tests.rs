//! Whole turns over a profile that does or does not change between them: an unchanged turn reads
//! none of the user's state again, and a change by the app or by another program reaches the
//! next turn's prompt and tools (docs/performance.md, the turn state cache).

use std::sync::Arc;

use rig_core::completion::Usage;
use rig_core::test_utils::{mock_final, MockCompletionModel, MockStreamEvent};

use super::perf_tests::{capture, prepared_here, seed_profile};
use super::*;
use crate::chat::host::testing::TestHost;

const MODEL: &str = "mock/main";
const CHAT: &str = "chat-1";

/// A host whose model answers "ok" `turns` times, and the chat the turns run in, titled already
/// so no naming call takes one of the answers.
fn host_with_chat(turns: usize, project: Option<&str>) -> (Arc<TestHost>, MockCompletionModel) {
    capture();
    let host = Arc::new(TestHost::new());
    let script: Vec<Vec<MockStreamEvent>> = (0..turns)
        .map(|_| {
            vec![
                MockStreamEvent::text("ok"),
                MockStreamEvent::FinalResponse(mock_final(Usage::default())),
            ]
        })
        .collect();
    let model = MockCompletionModel::from_stream_turns(script);
    host.model(MODEL, model.clone().erase());
    let mut chat = Conversation::new(CHAT.into(), project.map(String::from), Some(MODEL.into()));
    chat.title = "Measured chat".into();
    store::save_conversation(host.dir.path(), &chat).unwrap();
    (host, model)
}

/// What one turn read while it was prepared, and the system prompt and tools it sent.
struct Sent {
    reads: u64,
    system: String,
    tools: Vec<String>,
}

async fn turn_in(host: &Arc<TestHost>, model: &MockCompletionModel, text: &str) -> Sent {
    let request = TurnRequest {
        conversation_id: CHAT.into(),
        text: text.into(),
        model: MODEL.into(),
        ..TurnRequest::default()
    };
    let cancel = host.state.begin(CHAT).expect("no turn running");
    let dyn_host: Arc<dyn Host> = host.clone();
    let outcome = turn(&dyn_host, &request, cancel).await;
    host.state.finish(CHAT);
    assert_eq!(outcome.map_err(String::from), Ok(false));
    let sent = model
        .requests()
        .last()
        .cloned()
        .expect("the model was asked");
    Sent {
        reads: prepared_here().last().expect("a turn prepared line").reads,
        system: sent.system_instructions().unwrap_or_default().to_string(),
        tools: sent.tools.iter().map(|t| t.name.to_string()).collect(),
    }
}

/// Fails when a turn over unchanged state reads any of it again: the cache's whole point.
#[tokio::test]
async fn a_second_turn_reads_no_state_files() {
    let (host, model) = host_with_chat(3, Some("perf-project"));
    seed_profile(host.dir.path());
    let first = turn_in(&host, &model, "Summarise where the project stands.").await;
    assert!(first.reads > 100, "the first turn reads the profile");
    for _ in 0..2 {
        let later = turn_in(&host, &model, "And now?").await;
        assert_eq!(later.reads, 0, "an unchanged turn read its state again");
        // What it sent was built from the same state.
        assert_eq!(later.tools, first.tools);
        assert!(later.system.contains("Perf chat 7"));
    }
}

#[tokio::test]
async fn a_background_turn_tracks_the_last_interface_language() {
    let (host, model) = host_with_chat(2, None);
    for (code, language) in [("pt", "European Portuguese"), ("de", "German")] {
        crate::chat::ui_language::remember_shown(host.dir.path(), code);
        let sent = turn_in(&host, &model, "Hi").await;
        assert!(sent.system.contains(&format!("interface: {language}")));
    }
}

#[tokio::test]
async fn an_edited_instruction_is_in_the_next_turn() {
    let (host, model) = host_with_chat(2, None);
    let d = host.dir.path();
    let mut i = store::load_instructions(d);
    i.custom = "Sign every answer as Hortense.".into();
    store::save_instructions(d, &i).unwrap();
    assert!(turn_in(&host, &model, "Hi")
        .await
        .system
        .contains("Hortense"));
    i.custom = "Sign every answer as Leopold.".into();
    store::save_instructions(d, &i).unwrap();
    let second = turn_in(&host, &model, "Hi again").await;
    assert!(second.system.contains("Leopold") && !second.system.contains("Hortense"));
}

#[tokio::test]
async fn five_hundred_memories_keep_the_model_request_bounded() {
    let (host, model) = host_with_chat(2, None);
    let mut m = memory::Memories::default();
    memory::add(&mut m, "The greenhouse houses orchids.", "user").unwrap();
    for i in 1..500 {
        memory::add(
            &mut m,
            &format!("Inventory {i} {}", "x".repeat(470)),
            "user",
        )
        .unwrap();
    }
    memory::save(host.dir.path(), &m).unwrap();
    let greeting = turn_in(&host, &model, "Hello").await;
    let answer = turn_in(&host, &model, "What is in the greenhouse?").await;
    for sent in [&greeting, &answer] {
        assert!(sent.tools.iter().any(|name| name == builtins::RECALL));
        assert!(sent.system.len() < 24_000, "{} bytes", sent.system.len());
        assert!(sent.system.contains("Inventory 499"));
        assert!(!sent.system.contains("Inventory 100"));
    }
    assert!(!greeting.system.contains("orchids"));
    assert!(answer.system.contains("orchids"));
    for request in model.requests() {
        let bytes = serde_json::to_vec(&request).unwrap().len();
        assert!(bytes < 48_000, "{bytes} bytes");
    }
}

#[tokio::test]
async fn a_memory_written_by_another_process_is_seen() {
    let (host, model) = host_with_chat(2, None);
    let d = host.dir.path();
    let mut m = memory::load(d);
    memory::add(&mut m, "The user's office is in Porto.", "user").unwrap();
    memory::save(d, &m).unwrap();
    assert!(turn_in(&host, &model, "Where is my office?")
        .await
        .system
        .contains("Porto"));
    // Another Cortex process (the terminal mode) rewrites the file, same size, through its own
    // temporary file.
    m.items[0].text = "The user's office is in Braga.".into();
    cortex_store::settings_file::write_json(
        &d.join("chat").join("memories.json"),
        cortex_store::settings_file::Storage::Plain,
        &m,
    )
    .unwrap();
    let second = turn_in(&host, &model, "Where is my office?").await;
    assert!(second.system.contains("Braga") && !second.system.contains("Porto"));
}

#[tokio::test]
async fn a_deleted_skill_disappears_from_the_next_turn() {
    let (host, model) = host_with_chat(2, None);
    let d = host.dir.path();
    skills::save(
        d,
        "tax-forms",
        "Use when filling tax forms.",
        "1. Ask for the year.",
    )
    .unwrap();
    assert!(turn_in(&host, &model, "Hi")
        .await
        .system
        .contains("tax-forms"));
    std::fs::remove_dir_all(skills::skills_dir(d).join("tax-forms")).unwrap();
    assert!(!turn_in(&host, &model, "Hi")
        .await
        .system
        .contains("tax-forms"));
}

#[tokio::test]
async fn a_new_canvas_in_another_chat_is_not_read_for_this_chat() {
    let (host, model) = host_with_chat(2, None);
    let d = host.dir.path();
    canvas::write(d, CHAT, None, Some("Our plan"), "Step one.", "assistant").unwrap();
    canvas::write(d, "chat-2", None, Some("Old one"), "x", "assistant").unwrap();
    assert!(turn_in(&host, &model, "Hi")
        .await
        .system
        .contains("Our plan"));
    canvas::write(d, "chat-2", None, Some("Their draft"), "y", "assistant").unwrap();
    let second = turn_in(&host, &model, "Hi").await;
    assert_eq!(second.reads, 1, "only the new canvas's manifest");
    assert!(second.system.contains("Our plan") && !second.system.contains("Their draft"));
}

#[tokio::test]
async fn a_setting_changed_between_turns_changes_the_tools() {
    let (host, model) = host_with_chat(2, None);
    let d = host.dir.path();
    let tool = crate::chat::computer::TOOL.to_string();
    assert!(!turn_in(&host, &model, "Hi").await.tools.contains(&tool));
    let mut settings = crate::chat::computer::load(d);
    settings.enabled = true;
    crate::chat::computer::save(d, &settings).unwrap();
    assert!(turn_in(&host, &model, "Hi").await.tools.contains(&tool));
}

#[tokio::test]
async fn the_prompt_shows_another_chat_s_latest_card() {
    let (host, model) = host_with_chat(2, Some("p1"));
    let d = host.dir.path();
    let project = Project {
        id: "p1".into(),
        name: "Garden".into(),
        instructions: String::new(),
        tone: String::new(),
        icon: String::new(),
        library_id: None,
        repo_ids: vec![],
        agent_ids: vec![],
        share_mode: store::ShareMode::Cards,
        sources: Vec::new(),
    };
    store::save_projects(d, &[project]).unwrap();
    let mut other = Conversation::new("chat-2".into(), Some("p1".into()), None);
    other.title = "Tomatoes".into();
    other.messages.push(Message::user("When do I plant?"));
    other.messages.push(Message::assistant("Plant in April."));
    other.card = crate::chat::chat_cards::extract(&other);
    store::save_conversation(d, &other).unwrap();
    assert!(turn_in(&host, &model, "Hi")
        .await
        .system
        .contains("Plant in April."));
    other.messages.push(Message::user("And peppers?"));
    other
        .messages
        .push(Message::assistant("Peppers wait for May."));
    other.card = crate::chat::chat_cards::extract(&other);
    store::save_conversation(d, &other).unwrap();
    let second = turn_in(&host, &model, "Hi").await;
    assert!(second.system.contains("Peppers wait for May."));
    assert_eq!(second.reads, 1, "only the chat that changed");
}

#[tokio::test]
async fn the_project_notebook_is_read_once_until_it_changes() {
    use crate::chat::project_notebook::stored;
    let (host, model) = host_with_chat(5, Some("p1"));
    let d = host.dir.path();
    let project = Project {
        id: "p1".into(),
        name: "Garden".into(),
        instructions: String::new(),
        tone: String::new(),
        icon: String::new(),
        library_id: None,
        repo_ids: vec![],
        agent_ids: vec![],
        share_mode: store::ShareMode::Cards,
        sources: Vec::new(),
    };
    store::save_projects(d, std::slice::from_ref(&project)).unwrap();
    let artifacts = crate::chat::artifacts::ArtifactStore::local(d);
    stored::save_by_person(
        &artifacts,
        &project,
        "## Beds\n\nTomatoes in the south bed.\n",
    )
    .unwrap()
    .unwrap();
    assert!(turn_in(&host, &model, "Hi")
        .await
        .system
        .contains("Tomatoes in the south bed."));
    let second = turn_in(&host, &model, "Hi").await;
    assert_eq!(second.reads, 0, "an unchanged notebook was read again");
    assert!(second.system.contains("Tomatoes in the south bed."));
    stored::save_by_person(
        &artifacts,
        &project,
        "## Beds\n\nPeppers in the south bed.\n",
    )
    .unwrap()
    .unwrap();
    let third = turn_in(&host, &model, "Hi").await;
    assert!(third.system.contains("Peppers") && !third.system.contains("Tomatoes"));
    let root = d.join("notes");
    std::fs::create_dir(&root).unwrap();
    crate::chat::grounding::notes::attach(d, "p1", Some(root.canonicalize().unwrap())).unwrap();
    assert!(turn_in(&host, &model, "Hi")
        .await
        .system
        .contains("Peppers"));
    std::fs::write(root.join("Caderno/Beds.md"), "Beans outside.").unwrap();
    let next = turn_in(&host, &model, "Hi").await;
    assert!(next.system.contains("Beans outside.") && !next.system.contains("Peppers"));
}
