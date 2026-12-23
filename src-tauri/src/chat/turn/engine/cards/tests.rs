//! A chat's card after a turn, with a fake model: written from the new messages only, not
//! written for a chat that does not share, made by the extract with no model; and the cards of a
//! project's other chats in a turn's prompt, never in another project's.

use std::sync::Arc;

use rig_core::completion::Usage;
use rig_core::test_utils::{mock_final, MockCompletionModel, MockStreamEvent, MockTurn};

use super::*;
use crate::chat::host::testing::TestHost;
use crate::chat::store::CardSource;

const SUMMARISER: &str = "mock/cards";

fn project(host: &TestHost, id: &str, share_mode: store::ShareMode) {
    let mut projects = store::load_projects(host.dir.path());
    projects.push(Project {
        id: id.into(),
        name: format!("Project {id}"),
        instructions: String::new(),
        tone: String::new(),
        icon: String::new(),
        library_id: None,
        repo_ids: vec![],
        agent_ids: vec![],
        share_mode,
        sources: Vec::new(),
    });
    store::save_projects(host.dir.path(), &projects).unwrap();
}

/// A saved chat of `project` where the user and the assistant said `said`, in turn.
fn chat(
    host: &TestHost,
    id: &str,
    project: Option<&str>,
    title: &str,
    said: &[&str],
) -> Conversation {
    let mut c = Conversation::new(
        id.into(),
        project.map(String::from),
        Some("mock/main".into()),
    );
    c.title = title.into();
    for (k, text) in said.iter().enumerate() {
        c.messages.push(if k % 2 == 0 {
            Message::user(*text)
        } else {
            Message::assistant(*text)
        });
    }
    store::save_conversation(host.dir.path(), &c).unwrap();
    c
}

fn saved(host: &TestHost, id: &str) -> Conversation {
    store::load_conversation(host.dir.path(), id).unwrap()
}

/// What the fake summariser was asked, one string per request.
fn asked(model: &MockCompletionModel) -> Vec<String> {
    model.requests().iter().map(|r| format!("{r:?}")).collect()
}

#[tokio::test]
async fn the_card_is_written_from_the_new_messages_only() {
    let host = TestHost::new();
    project(&host, "trip", store::ShareMode::Cards);
    let summariser = MockCompletionModel::from_turns([
        MockTurn::text(
            r#"{"topic": "Lisboa", "found": [{"text": "Ficamos em Alfama.", "messages": [0, 1]}]}"#,
        ),
        MockTurn::text(
            r#"{"topic": "Lisboa", "found": [{"text": "Ficamos em Alfama.", "messages": [0, 1]}, {"text": "Voo a 12 de março.", "messages": [3]}]}"#,
        ),
    ]);
    host.model(SUMMARISER, summariser.clone().erase());
    let dir = host.dir.path().to_path_buf();
    let c = chat(
        &host,
        "a",
        Some("trip"),
        "Viagem",
        &["Ficamos em Alfama.", "Combinado: Alfama."],
    );
    refresh_with(&host, &dir, &c, Some(SUMMARISER.into())).await;
    let first = saved(&host, "a").card.expect("a card");
    assert_eq!((first.covers_upto, first.by), (2, CardSource::Model));

    let mut c = saved(&host, "a");
    c.messages.push(Message::user("Quando voamos?"));
    c.messages.push(Message::assistant("A 12 de março."));
    store::save_conversation(&dir, &c).unwrap();
    refresh_with(&host, &dir, &c, Some(SUMMARISER.into())).await;
    let second = saved(&host, "a").card.unwrap();
    assert_eq!(second.covers_upto, 4);
    assert_eq!(second.found[1].text, "Voo a 12 de março.");
    let prompts = asked(&summariser);
    assert!(prompts[1].contains("[2] User: Quando voamos?"));
    assert!(!prompts[1].contains("[0] User") && !prompts[1].contains("[1] Assistant"));
    // Nothing but the card changed.
    assert_eq!(saved(&host, "a").messages.len(), 4);
}

#[tokio::test]
async fn a_chat_that_stops_sharing_while_its_card_is_written_gets_none() {
    let host = TestHost::new();
    project(&host, "trip", store::ShareMode::Cards);
    let summariser = MockCompletionModel::from_turns([MockTurn::text(
        r#"{"topic": "Lisboa", "found": [{"text": "Ficamos em Alfama.", "messages": [0]}]}"#,
    )]);
    host.model(SUMMARISER, summariser.erase());
    let dir = host.dir.path().to_path_buf();
    let asked_with = chat(&host, "a", Some("trip"), "Viagem", &["Alfama.", "Sim."]);
    let mut now = saved(&host, "a");
    now.share_with_project = false;
    store::save_conversation(&dir, &now).unwrap();
    assert!(!refresh_with(&host, &dir, &asked_with, Some(SUMMARISER.into())).await);
    let after = saved(&host, "a");
    assert!(after.card.is_none() && !after.share_with_project);
}

#[tokio::test]
async fn a_chat_that_does_not_share_gets_no_card() {
    let host = TestHost::new();
    project(&host, "trip", store::ShareMode::Cards);
    project(&host, "closed", store::ShareMode::Off);
    let mut private = chat(
        &host,
        "private",
        Some("trip"),
        "Private",
        &["Secret plan.", "Kept."],
    );
    private.share_with_project = false;
    store::save_conversation(host.dir.path(), &private).unwrap();
    chat(
        &host,
        "closed-chat",
        Some("closed"),
        "Closed",
        &["Plan.", "Ok."],
    );
    chat(&host, "loose", None, "Loose", &["Plan.", "Ok."]);
    for id in ["private", "closed-chat", "loose"] {
        refresh_card(&host, id).await;
        assert!(saved(&host, id).card.is_none(), "{id} got a card");
    }
}

#[tokio::test]
async fn with_no_model_set_up_the_extract_writes_the_card() {
    // No provider is set up: Rápido resolves to nothing and nothing is asked.
    let host = TestHost::new();
    project(&host, "trip", store::ShareMode::Cards);
    chat(
        &host,
        "a",
        Some("trip"),
        "Viagem",
        &["Decidimos: ficamos em Alfama.", "Ótimo, Alfama."],
    );
    assert!(card_model(host.dir.path(), &saved(&host, "a"))
        .await
        .is_none());
    refresh_card(&host, "a").await;
    let card = saved(&host, "a").card.expect("a card");
    assert_eq!(card.by, CardSource::Extract);
    assert!(card.found[0].text.contains("ficamos em Alfama"));
    assert_eq!(card.found[0].messages, vec![0, 1]);
}

#[tokio::test]
async fn a_chat_on_a_local_model_keeps_its_card_local() {
    let host = TestHost::new();
    let mut c = chat(&host, "a", Some("trip"), "Viagem", &["Hi", "Hello"]);
    c.model = Some("ollama/qwen3:4b".into());
    assert_eq!(
        card_model(host.dir.path(), &c).await.as_deref(),
        Some("ollama/qwen3:4b")
    );
}

/// Runs one turn in `id` and returns the system prompt the model got.
async fn prompt_of(host: &Arc<TestHost>, id: &str) -> String {
    let model = MockCompletionModel::from_stream_turns(vec![vec![
        MockStreamEvent::text("ok"),
        MockStreamEvent::FinalResponse(mock_final(Usage::default())),
    ]]);
    host.model("mock/main", model.clone().erase());
    let request = TurnRequest {
        conversation_id: id.into(),
        text: "Onde ficamos?".into(),
        model: "mock/main".into(),
        ..TurnRequest::default()
    };
    let cancel = host.state.begin(id).expect("no turn running");
    let dyn_host: Arc<dyn Host> = host.clone();
    let outcome = turn(&dyn_host, &request, cancel).await;
    host.state.finish(id);
    assert_eq!(outcome.map_err(String::from), Ok(false));
    model.requests()[0]
        .system_instructions()
        .unwrap_or_default()
        .to_string()
}

#[tokio::test]
async fn sibling_cards_reach_the_project_s_chats_only() {
    let host = Arc::new(TestHost::new());
    project(&host, "trip", store::ShareMode::Cards);
    project(&host, "work", store::ShareMode::Cards);
    let mut a = chat(
        &host,
        "a",
        Some("trip"),
        "Alojamento",
        &["Ficamos em Alfama.", "Combinado."],
    );
    a.card = chat_cards::extract(&a);
    store::save_conversation(host.dir.path(), &a).unwrap();
    chat(&host, "b", Some("trip"), "Chat B", &[]);
    chat(&host, "elsewhere", Some("work"), "Other project", &[]);
    chat(&host, "loose", None, "No project", &[]);

    let b = prompt_of(&host, "b").await;
    assert!(b.contains("Chat \"Alojamento\"") && b.contains("Ficamos em Alfama."));
    assert!(b.contains("say which chat it came from"));
    for outside in ["elsewhere", "loose"] {
        let prompt = prompt_of(&host, outside).await;
        assert!(!prompt.contains("Alfama"), "{outside} saw the card");
    }

    // A off: B no longer gets it.
    let mut a = saved(&host, "a");
    a.share_with_project = false;
    store::save_conversation(host.dir.path(), &a).unwrap();
    assert!(!prompt_of(&host, "b").await.contains("Alfama"));

    // The project off: neither.
    a.share_with_project = true;
    store::save_conversation(host.dir.path(), &a).unwrap();
    assert!(prompt_of(&host, "b").await.contains("Alfama"));
    let mut projects = store::load_projects(host.dir.path());
    projects[0].share_mode = store::ShareMode::Off;
    store::save_projects(host.dir.path(), &projects).unwrap();
    assert!(!prompt_of(&host, "b").await.contains("Alfama"));
}
