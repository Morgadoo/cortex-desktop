//! The decision log in turns (R4.4): a proposal from `propose_decision` waits and reaches no
//! prompt; accepted, it reaches the project's other chats (the Alfama case); only active
//! decisions are in the prompt; and retraction, after a chat's sharing is turned off and after a
//! decision is withdrawn, takes what came from it out of the other chats' prompts and the
//! notebook.

use std::sync::Arc;

use rig_core::completion::Usage;
use rig_core::test_utils::{mock_final, MockCompletionModel, MockStreamEvent};
use serde_json::json;

use super::notebook::{run_with, Mode};
use super::*;
use crate::chat::artifacts::ArtifactStore;
use crate::chat::decision_log::{stored, Log, Source};
use crate::chat::host::testing::TestHost;
use crate::chat::project_notebook::stored as notebook;
use crate::chat::store::ShareMode;

const A: &str = "aaaaaaaa-1111";
const B: &str = "bbbbbbbb-2222";
const C: &str = "cccccccc-3333";

fn project(host: &TestHost, id: &str) -> Project {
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
        share_mode: ShareMode::Cards,
        sources: Vec::new(),
    };
    projects.push(project.clone());
    store::save_projects(host.dir.path(), &projects).unwrap();
    project
}

/// A saved chat of `project` with the card the extract makes of what was said, its lines
/// traced to what they cite.
fn chat(host: &TestHost, id: &str, project: &str, title: &str, said: &[&str]) {
    let mut c = Conversation::new(id.into(), Some(project.into()), Some("mock/main".into()));
    c.title = title.into();
    for (k, text) in said.iter().enumerate() {
        c.messages.push(if k % 2 == 0 {
            Message::user(*text)
        } else {
            Message::assistant(*text)
        });
    }
    c.card = crate::chat::chat_cards::extract(&c).map(|mut card| {
        crate::chat::chat_cards::trace(&mut card, &c);
        card
    });
    store::save_conversation(host.dir.path(), &c).unwrap();
}

fn decide<T>(host: &TestHost, project: &Project, change: impl FnOnce(&mut Log) -> T) -> T {
    let artifacts = ArtifactStore::local(host.dir.path());
    let (out, _) = stored::update(&artifacts, project, stored::Author::Person, "Test", |log| {
        Ok(change(log))
    })
    .unwrap();
    out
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

/// A consolidation with the extract (no model).
async fn consolidate(host: &TestHost, project: &str, mode: Mode) -> Option<notebook::Head> {
    let dir = host.dir.path().to_path_buf();
    run_with(host, &dir, project, mode, None, |_| async { None })
        .await
        .unwrap()
}

#[tokio::test]
async fn a_proposal_waits_and_once_accepted_reaches_the_other_chats() {
    let host = Arc::new(TestHost::new());
    let trip = project(&host, "trip");
    project(&host, "work");
    chat(
        &host,
        A,
        "trip",
        "Viagem",
        &["Decidimos: ficamos em Alfama.", "Ótimo."],
    );
    chat(&host, B, "trip", "Restaurantes", &[]);
    chat(&host, C, "work", "Outro", &[]);
    let dir = host.dir.path();
    let outcome = crate::chat::turn::builtins::run(
        dir,
        crate::chat::turn::builtins::PROPOSE_DECISION,
        &json!({ "text": "Ficamos em Alfama", "_project": "trip", "_conversation": A, "_message": 0 }),
    )
    .await;
    assert!(!outcome.is_error, "{}", outcome.text);
    assert!(outcome.text.contains("not decided yet"));
    let log = stored::load(&ArtifactStore::local(dir), "trip").unwrap();
    let proposal = &log.decisions[0];
    assert_eq!(proposal.status, crate::chat::decision_log::Status::Proposed);
    assert_eq!(
        proposal.source,
        Some(Source {
            chat: A.into(),
            title: "Viagem".into(),
            message: Some(0)
        })
    );
    // Proposed is not decided: no chat's prompt has it.
    assert!(!prompt_of(&host, B).await.contains("[decision: "));
    let id = proposal.id.clone();
    decide(&host, &trip, |log| {
        log.accept(&id, None, chrono::Utc::now()).unwrap()
    });
    let b = prompt_of(&host, B).await;
    assert!(
        b.contains(&format!("[decision: {id}] Ficamos em Alfama")),
        "{b}"
    );
    let parts: Vec<String> = store::load_conversation(dir, B)
        .unwrap()
        .prompt_parts
        .iter()
        .map(|p| p.name.clone())
        .collect();
    assert!(parts.contains(&"project decisions".to_string()));
    assert!(!prompt_of(&host, C).await.contains("Ficamos em Alfama"));
    let mut a = store::load_conversation(dir, A).unwrap();
    a.share_with_project = false;
    store::save_conversation(dir, &a).unwrap();
    assert!(!prompt_of(&host, B)
        .await
        .contains(&format!("[decision: {id}]")));
    // Outside a project the tool refuses.
    let outside = crate::chat::turn::builtins::run(
        dir,
        crate::chat::turn::builtins::PROPOSE_DECISION,
        &json!({ "text": "x", "_project": "" }),
    )
    .await;
    assert!(outside.is_error);
}

#[tokio::test]
async fn the_prompt_has_only_the_decisions_in_force() {
    let host = Arc::new(TestHost::new());
    let trip = project(&host, "trip");
    chat(&host, B, "trip", "Restaurantes", &[]);
    let now = chrono::Utc::now();
    decide(&host, &trip, |log| {
        log.add("Ficamos em Alfama", None, now).unwrap();
        log.propose("Vamos de comboio", None, None, now);
        let old = log.add("Jantar no Ramiro", None, now).unwrap();
        log.replace(&old, "Jantar na Taberna", now).unwrap();
        let gone = log.add("Orçamento de 3000 €", None, now).unwrap();
        log.withdraw(&gone, now).unwrap();
    });
    let b = prompt_of(&host, B).await;
    for kept in ["Ficamos em Alfama", "Jantar na Taberna"] {
        assert!(b.contains(kept), "{kept}");
    }
    for gone in ["comboio", "Ramiro", "3000"] {
        assert!(!b.contains(gone), "{gone} in the prompt");
    }
}

#[tokio::test]
async fn turning_sharing_off_retracts_what_the_chat_gave() {
    let host = Arc::new(TestHost::new());
    project(&host, "trip");
    chat(
        &host,
        A,
        "trip",
        "Viagem",
        &["Onde ficamos?", "Ficamos no Bairro Alto."],
    );
    // B repeated what A said, citing it.
    chat(
        &host,
        B,
        "trip",
        "Orçamento",
        &[
            "Quanto custa?",
            "O T2 no Bairro Alto [chat:aaaaaaaa#1] custa 900 €.",
            "E a reserva?",
            "A reserva é na Rua Nova [notebook: Viagem].",
        ],
    );
    chat(&host, C, "trip", "Novo", &[]);
    let head = consolidate(&host, "trip", Mode::All)
        .await
        .expect("a notebook");
    assert!(head.markdown.contains("## Viagem") && head.markdown.contains("900"));
    let c = prompt_of(&host, C).await;
    assert!(c.contains("Ficamos no Bairro Alto") && c.contains("900 €"));
    assert!(c.contains("Rua Nova"));

    let mut a = store::load_conversation(host.dir.path(), A).unwrap();
    a.share_with_project = false;
    store::save_conversation(host.dir.path(), &a).unwrap();
    let before_cleanup = prompt_of(&host, C).await;
    assert!(!before_cleanup.contains("Bairro Alto") && !before_cleanup.contains("900 €"));
    assert!(!before_cleanup.contains("Rua Nova"));
    let head = consolidate(&host, "trip", Mode::Retract)
        .await
        .expect("a notebook");
    assert!(!head.markdown.contains("## Viagem"), "{}", head.markdown);
    assert!(!head.markdown.contains("900"), "{}", head.markdown);
    assert!(!head.markdown.contains("Rua Nova"));
    let c = prompt_of(&host, C).await;
    assert!(!c.contains("Bairro Alto") && !c.contains("900 €"), "{c}");
}

#[tokio::test]
async fn withdrawing_a_decision_retracts_the_lines_that_came_from_it() {
    let host = Arc::new(TestHost::new());
    let trip = project(&host, "trip");
    chat(
        &host,
        A,
        "trip",
        "Viagem",
        &["Ficamos em Alfama?", "Sim, Alfama decidido."],
    );
    chat(
        &host,
        B,
        "trip",
        "Jantar",
        &[
            "Onde jantamos?",
            "Perto do alojamento [decision: d0000001], no Ramiro.",
        ],
    );
    chat(&host, C, "trip", "Novo", &[]);
    let now = chrono::Utc::now();
    let id = decide(&host, &trip, |log| {
        let source = Source {
            chat: A.into(),
            title: "Viagem".into(),
            message: Some(1),
        };
        let mut id = log.add("Ficamos em Alfama", Some(source), now).unwrap();
        // The tag B cites.
        log.decisions[0].id = "d0000001".into();
        id.replace_range(.., "d0000001");
        id
    });
    consolidate(&host, "trip", Mode::All)
        .await
        .expect("a notebook");
    let c = prompt_of(&host, C).await;
    assert!(c.contains("Sim, Alfama decidido") && c.contains("Ramiro"));
    decide(&host, &trip, |log| log.withdraw(&id, now).unwrap());
    let head = consolidate(&host, "trip", Mode::Retract)
        .await
        .expect("a notebook");
    assert!(
        !head.markdown.contains("Alfama decidido") && !head.markdown.contains("Ramiro"),
        "{}",
        head.markdown
    );
    let c = prompt_of(&host, C).await;
    assert!(
        !c.contains("Alfama decidido")
            && !c.contains("Ramiro")
            && !c.contains("[decision: d0000001]"),
        "{c}"
    );
}
