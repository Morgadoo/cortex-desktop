//! A project's notebook consolidated from its chats' cards with a fake model: what the model is
//! sent (never a chat that does not share), an edit the person makes while the model writes,
//! the extract when no model is set up, one consolidation for a burst of turns, and the notebook
//! in a project chat's prompt.

use std::sync::Arc;

use rig_core::completion::Usage;
use rig_core::test_utils::{mock_final, MockCompletionModel, MockStreamEvent, MockTurn};

use super::*;
use crate::chat::chat_cards;
use crate::chat::host::testing::TestHost;

const WRITER: &str = "mock/notebook";

fn project(host: &TestHost, id: &str, share_mode: ShareMode) -> Project {
    let mut projects = store::load_projects(host.dir.path());
    let project = Project {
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
    };
    projects.push(project.clone());
    store::save_projects(host.dir.path(), &projects).unwrap();
    project
}

/// A saved chat of `project` where the user and the assistant said `said`, with the card the
/// extract makes of it.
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
    c.card = chat_cards::extract(&c);
    store::save_conversation(host.dir.path(), &c).unwrap();
    c
}

fn asked(model: &MockCompletionModel) -> Vec<String> {
    model.requests().iter().map(|r| format!("{r:?}")).collect()
}

fn head(host: &TestHost, project: &str) -> Option<stored::Head> {
    stored::load(&ArtifactStore::local(host.dir.path()), project).unwrap()
}

/// Consolidates `project` with the fake writer.
async fn consolidate(host: &TestHost, project: &str, mode: Mode) -> Option<stored::Head> {
    let dir = host.dir.path().to_path_buf();
    run_with(host, &dir, project, mode, Some("a"), |_| async {
        Some(WRITER.to_string())
    })
    .await
    .unwrap()
}

fn writer(replies: &[&str]) -> MockCompletionModel {
    MockCompletionModel::from_turns(replies.iter().map(|r| MockTurn::text(*r)))
}

#[tokio::test]
async fn the_notebook_is_written_from_the_shared_cards_only() {
    let host = TestHost::new();
    project(&host, "trip", ShareMode::Cards);
    let model =
        writer(&[r#"{"sections": [{"heading": "Alojamento", "body": "Ficamos em Alfama."}]}"#]);
    host.model(WRITER, model.clone().erase());
    chat(
        &host,
        "a",
        Some("trip"),
        "Viagem",
        &["Ficamos em Alfama?", "Sim, Alfama."],
    );
    let mut private = chat(
        &host,
        "p",
        Some("trip"),
        "Segredo",
        &["Prenda surpresa: relógio.", "Ok."],
    );
    private.share_with_project = false;
    store::save_conversation(host.dir.path(), &private).unwrap();
    chat(&host, "x", Some("work"), "Outro", &["Reunião às 9.", "Ok."]);

    let head = consolidate(&host, "trip", Mode::Changed)
        .await
        .expect("a notebook");
    assert!(head
        .markdown
        .contains("## Alojamento\n\nFicamos em Alfama."));
    let version = &head.envelope.versions[0];
    assert_eq!(
        version.author.model.as_ref().map(|m| m.as_str()),
        Some("model:mock/notebook")
    );
    let prompts = asked(&model);
    assert_eq!(prompts.len(), 1);
    assert!(prompts[0].contains("Viagem") && prompts[0].contains("Alfama"));
    assert!(
        !prompts[0].contains("relógio") && !prompts[0].contains("Segredo"),
        "{}",
        prompts[0]
    );
    assert!(!prompts[0].contains("Reunião"));
    assert!(host
        .events()
        .iter()
        .any(|e| matches!(e, ChatEvent::Notebook { project_id, .. } if project_id == "trip")));

    // Nothing new: the model is not asked again.
    assert!(consolidate(&host, "trip", Mode::Changed).await.is_some());
    assert_eq!(asked(&model).len(), 1);
}

#[tokio::test]
async fn a_project_that_does_not_share_gets_no_notebook() {
    let host = TestHost::new();
    project(&host, "closed", ShareMode::Off);
    let model = writer(&[r#"{"sections": [{"heading": "X", "body": "Y"}]}"#]);
    host.model(WRITER, model.clone().erase());
    chat(&host, "a", Some("closed"), "Viagem", &["Alfama.", "Sim."]);
    assert!(consolidate(&host, "closed", Mode::All).await.is_none());
    assert!(asked(&model).is_empty());
}

#[tokio::test]
async fn an_edit_made_while_the_model_writes_is_kept() {
    let host = TestHost::new();
    let trip = project(&host, "trip", ShareMode::Cards);
    host.model(
        WRITER,
        writer(&[r#"{"sections": [{"heading": "Alojamento", "body": "Ficamos em Alfama."}, {"heading": "Voos", "body": "A 12 de março."}]}"#])
            .erase(),
    );
    chat(&host, "a", Some("trip"), "Viagem", &["Alfama?", "Sim."]);
    let first = consolidate(&host, "trip", Mode::All).await.unwrap();
    let artifacts = ArtifactStore::local(host.dir.path());

    // The model was asked from this notebook; before its answer is saved, the person edits.
    let edited = first
        .markdown
        .replace("Ficamos em Alfama.", "Ficamos na Graça.");
    stored::save_by_person(&artifacts, &trip, &edited)
        .unwrap()
        .unwrap();
    let proposals = [
        project_notebook::Proposal {
            heading: "Alojamento".into(),
            body: "Ficamos em Alfama, dois quartos.".into(),
            ..Default::default()
        },
        project_notebook::Proposal {
            heading: "Voos".into(),
            body: "A 12 de março, às 9h.".into(),
            ..Default::default()
        },
    ];
    let after = save_merged(&host, &artifacts, &trip, &proposals, None, 1, None)
        .unwrap()
        .expect("a version");
    assert!(after.markdown.contains("Ficamos na Graça."));
    assert!(!after.markdown.contains("dois quartos"));
    assert!(after.markdown.contains("às 9h"));
    let by: Vec<bool> = stored::versions(&after.envelope)
        .iter()
        .map(|v| v.by_cortex)
        .collect();
    assert_eq!(by, [true, false, true]);
}

#[tokio::test]
async fn with_no_model_set_up_the_extract_writes_it() {
    // No provider is set up: Rápido resolves to nothing, and nothing is asked.
    let host = TestHost::new();
    project(&host, "trip", ShareMode::Cards);
    chat(
        &host,
        "a",
        Some("trip"),
        "Viagem",
        &["Decidimos: ficamos em Alfama.", "Ótimo, Alfama."],
    );
    let head = run(&host, "trip", Mode::Changed, None)
        .await
        .unwrap()
        .expect("a notebook");
    assert!(head.markdown.contains("## Viagem"));
    assert!(head.markdown.contains("ficamos em Alfama"));
    assert!(head.envelope.versions[0].author.model.is_none());
}

#[tokio::test]
async fn a_local_chat_keeps_the_notebook_local() {
    let host = TestHost::new();
    let mut a = chat(&host, "a", Some("trip"), "Viagem", &["Hi", "Hello"]);
    a.model = Some("ollama/qwen3:4b".into());
    store::save_conversation(host.dir.path(), &a).unwrap();
    let models = vec![
        "anthropic/claude-haiku-5-5".to_string(),
        "ollama/qwen3:4b".to_string(),
    ];
    assert_eq!(
        notebook_model(host.dir.path(), models).await.as_deref(),
        Some("ollama/qwen3:4b")
    );
}

#[tokio::test]
async fn a_burst_of_card_updates_consolidates_once() {
    let host: Arc<TestHost> = Arc::new(TestHost::new());
    project(&host, "trip", ShareMode::Cards);
    // Wide margins: on a loaded machine a 150 ms sleep can take far longer than asked.
    let quiet = Duration::from_millis(1500);
    // Three turns, each in another chat, 150 ms apart: closer than the quiet period, so only
    // the last schedule runs; each schedule alone would have made a version of its own.
    for (k, id) in ["a", "b", "c"].iter().enumerate() {
        chat(
            &host,
            id,
            Some("trip"),
            &format!("Chat {id}"),
            &[&format!("Decision {k}."), "Ok."],
        );
        schedule_after(host.clone(), "trip".into(), (*id).into(), quiet);
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
    tokio::time::sleep(Duration::from_millis(4000)).await;
    let head = head(&host, "trip").expect("a notebook");
    assert_eq!(head.envelope.versions.len(), 1);
    for id in ["a", "b", "c"] {
        assert!(head.markdown.contains(&format!("## Chat {id}")));
    }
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
async fn a_new_chat_of_the_project_gets_the_notebook() {
    let host = Arc::new(TestHost::new());
    let trip = project(&host, "trip", ShareMode::Cards);
    project(&host, "work", ShareMode::Cards);
    let artifacts = ArtifactStore::local(host.dir.path());
    stored::save_by_person(&artifacts, &trip, "## Alojamento\n\nFicamos em Alfama.\n")
        .unwrap()
        .unwrap();
    chat(&host, "b", Some("trip"), "Chat B", &[]);
    chat(&host, "other", Some("work"), "Other", &[]);
    chat(&host, "loose", None, "Loose", &[]);

    let b = prompt_of(&host, "b").await;
    assert!(b.contains("The project's notebook") && b.contains("Ficamos em Alfama."));
    let parts: Vec<String> = store::load_conversation(host.dir.path(), "b")
        .unwrap()
        .prompt_parts
        .iter()
        .map(|p| p.name.clone())
        .collect();
    assert!(parts.contains(&"project notebook".to_string()));
    for outside in ["other", "loose"] {
        assert!(
            !prompt_of(&host, outside).await.contains("Alfama"),
            "{outside} saw it"
        );
    }
}

/// The decisions that were withdrawn are named to the notebook's model: with a confidential log, or
/// one that cannot be read, only a model here is asked.
#[tokio::test]
async fn a_confidential_decision_log_keeps_the_notebook_here() {
    use cortex_artifacts::Classification;
    let host = TestHost::new();
    let dir = host.dir.path();
    let trip = project(&host, "trip", ShareMode::Cards);
    let store = ArtifactStore::local(dir);
    let picked = || notebook_reader(dir, "trip", "openai/gpt-test".into());
    let mut log = decision_log::Log::default();
    log.add("MARKER", None, Utc::now()).unwrap();
    let author = decision_log::stored::Author::Person;
    decision_log::stored::save(&store, &trip, &log, author, "added").unwrap();
    assert!(picked().await.is_some());
    let saved = decision_log::stored::find(&store, "trip").unwrap().unwrap();
    let class = Classification::Confidential;
    store.set_classification(&saved.id, class).unwrap();
    assert_eq!(picked().await, None);
}
