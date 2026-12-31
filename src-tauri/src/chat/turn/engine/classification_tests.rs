//! "Artefacto confidencial não chega a um modelo na cloud" (R5.10): over every path by which
//! artifact content becomes model input, a confidential artifact never reaches a fake cloud
//! model, does reach a fake model on this computer, and a public one is unchanged.

use std::sync::Arc;

use cortex_artifacts::Classification;
use rig_core::test_utils::MockCompletionModel;
use serde_json::json;

use super::turn_tests::{calls, request, run, says};
use super::*;
use crate::chat::artifact_gate::{self, Ask, Gate, Reader};
use crate::chat::artifacts::ArtifactStore;
use crate::chat::host::testing::TestHost;
use crate::chat::project_notebook::stored as notebook;
use crate::chat::store::ShareMode;

pub(super) const SECRET: &str = "SALARY-TABLE-4711";
pub(super) const CLOUD: &str = "mock/main";
/// A local server's model: it runs on this computer, and gets tools like a cloud one.
pub(super) const HERE: &str = "ollama/fake";
const PROJECT: &str = "p";

/// The paths a turn has from an artifact (or a chat that read one) to its model.
#[derive(Debug, Clone, Copy)]
enum Path {
    /// A canvas of the chat, in the system prompt.
    ChatCanvas,
    /// A `#` mention, filled in at each request.
    Mention,
    /// The project's notebook, in a project chat's prompt.
    Notebook,
    /// `search_project`'s excerpts of the notebook.
    SearchProject,
    /// `search_chats` over a chat that read confidential content.
    SearchChats,
    /// `read_chat` of that chat.
    ReadChat,
    /// That chat added to the message by reference (`#` in the composer).
    ChatMention,
}

const PATHS: [Path; 7] = [
    Path::ChatCanvas,
    Path::Mention,
    Path::Notebook,
    Path::SearchProject,
    Path::SearchChats,
    Path::ReadChat,
    Path::ChatMention,
];

fn id(s: &str) -> cortex_artifacts::Uuid7 {
    s.parse().unwrap()
}

pub(super) fn classify(host: &TestHost, artifact: &str, class: Classification) {
    ArtifactStore::local(host.dir.path())
        .set_classification(&id(artifact), class)
        .unwrap();
}

fn project(host: &TestHost) -> Project {
    let project = Project {
        id: PROJECT.into(),
        name: "Payroll".into(),
        instructions: String::new(),
        tone: String::new(),
        icon: String::new(),
        library_id: None,
        repo_ids: vec![],
        agent_ids: vec![],
        share_mode: ShareMode::Cards,
        sources: Vec::new(),
    };
    store::save_projects(host.dir.path(), std::slice::from_ref(&project)).unwrap();
    project
}

/// A saved chat `chat_id` of the project, on `model`.
pub(super) fn project_chat(
    host: &TestHost,
    chat_id: &str,
    model: &str,
    said: &[&str],
) -> Conversation {
    let mut c = Conversation::new(chat_id.into(), Some(PROJECT.into()), Some(model.into()));
    c.title = format!("Chat {chat_id}");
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

pub(super) fn notebook_with_secret(host: &TestHost, class: Classification) {
    let project = project(host);
    let artifacts = ArtifactStore::local(host.dir.path());
    let markdown = format!("# Payroll\n\n## Salaries\n\nThe salary table is {SECRET}.\n");
    let saved = notebook::save(
        &artifacts,
        &project,
        &markdown,
        &Default::default(),
        notebook::Author::Person,
        "test",
    )
    .unwrap()
    .unwrap();
    artifacts.set_classification(&saved.id, class).unwrap();
}

/// Sets up `path` with `class` and runs one turn on `model`; whether the secret was in any
/// request the model got.
async fn reaches(path: Path, model: &str, class: Classification) -> bool {
    let host = Arc::new(TestHost::new());
    let dir = host.dir.path().to_path_buf();
    let mut turn = request("What does it say?", ApprovalMode::Auto);
    turn.model = model.into();
    let script = match path {
        Path::ChatCanvas => {
            let c = canvas::write(&dir, "chat-1", None, Some("Salaries"), SECRET, "user").unwrap();
            classify(&host, &c.id, class);
            vec![says("ok")]
        }
        Path::Mention => {
            let c = canvas::write(&dir, "other", None, Some("Salaries"), SECRET, "user").unwrap();
            classify(&host, &c.id, class);
            turn.text = format!("Sum up <artifact id=\"{}\" title=\"Salaries\"/>", c.id);
            vec![says("ok")]
        }
        Path::Notebook => {
            notebook_with_secret(&host, class);
            project_chat(&host, "chat-1", model, &[]);
            vec![says("ok")]
        }
        Path::SearchProject => {
            notebook_with_secret(&host, class);
            project_chat(&host, "chat-1", model, &[]);
            vec![
                calls(builtins::SEARCH_PROJECT, json!({ "query": "salary table" })),
                says("ok"),
            ]
        }
        Path::SearchChats | Path::ReadChat | Path::ChatMention => {
            let mut other = project_chat(
                &host,
                "other",
                HERE,
                &["What is the salary table?", &format!("It is {SECRET}.")],
            );
            other.confidential = class.stays_here();
            store::save_conversation(&dir, &other).unwrap();
            let call = match path {
                Path::SearchChats => calls(
                    builtins::SEARCH_CHATS,
                    json!({ "query": "salary table", "everywhere": true }),
                ),
                Path::ChatMention => {
                    turn.text = "Go on from <chat id=\"other\" title=\"Chat other\"/>".into();
                    says("ok")
                }
                _ => calls(builtins::READ_CHAT, json!({ "id": "other" })),
            };
            vec![call, says("ok")]
        }
    };
    let mock = MockCompletionModel::from_stream_turns(script);
    host.model(model, mock.clone().erase());
    run(&host, &turn)
        .await
        .unwrap_or_else(|e| panic!("{path:?}: {e}"));
    mock.requests()
        .iter()
        .any(|r| format!("{r:?}").contains(SECRET))
}

#[tokio::test]
async fn artefacto_confidencial_nao_chega_a_um_modelo_na_cloud() {
    for path in PATHS {
        assert!(
            !reaches(path, CLOUD, Classification::Confidential).await,
            "{path:?}: a confidential artifact reached the cloud model"
        );
        assert!(
            !reaches(path, CLOUD, Classification::Restricted).await,
            "{path:?}: a restricted artifact reached the cloud model"
        );
        assert!(
            reaches(path, HERE, Classification::Confidential).await,
            "{path:?}: a model on this computer should read it"
        );
        assert!(
            reaches(path, CLOUD, Classification::Public).await,
            "{path:?}: a public artifact goes to the cloud as before"
        );
        assert!(
            reaches(path, CLOUD, Classification::Internal).await,
            "{path:?}: an internal artifact goes to the cloud as before"
        );
    }
}

/// The mention stays a reference in the stored chat, and a confidential read marks the chat.
#[tokio::test]
async fn a_mention_is_stored_by_reference_and_marks_the_chat() {
    let host = Arc::new(TestHost::new());
    let dir = host.dir.path().to_path_buf();
    let c = canvas::write(&dir, "other", None, Some("Salaries"), SECRET, "user").unwrap();
    classify(&host, &c.id, Classification::Confidential);
    let mut turn = request(
        &format!("Sum up <artifact id=\"{}\" title=\"Salaries\"/>", c.id),
        ApprovalMode::Auto,
    );
    turn.model = HERE.into();
    host.model(
        HERE,
        MockCompletionModel::from_stream_turns(vec![says("ok")]).erase(),
    );
    run(&host, &turn).await.unwrap();
    let saved = store::load_conversation(&dir, "chat-1").unwrap();
    assert!(!format!("{:?}", saved.messages).contains(SECRET));
    assert!(saved.confidential);

    // The same chat on a cloud model stops: its history may quote the artifact.
    let mut next = request("And now?", ApprovalMode::Auto);
    next.model = CLOUD.into();
    let cloud = MockCompletionModel::from_stream_turns(vec![says("ok")]);
    host.model(CLOUD, cloud.clone().erase());
    let err = run(&host, &next).await.unwrap_err();
    assert!(err.contains("Not sent"), "{err}");
    assert!(cloud.requests().is_empty());
}

/// The backup model takes over only when it may read what the turn read.
#[tokio::test]
async fn no_cloud_backup_after_a_confidential_read_here() {
    use rig_core::test_utils::{MockError, MockStreamEvent};
    let host = Arc::new(TestHost::new());
    let dir = host.dir.path().to_path_buf();
    let c = canvas::write(&dir, "chat-1", None, Some("Salaries"), SECRET, "user").unwrap();
    classify(&host, &c.id, Classification::Confidential);
    host.model(
        HERE,
        MockCompletionModel::from_stream_turns(vec![vec![MockStreamEvent::Error(
            MockError::provider("down"),
        )]])
        .erase(),
    );
    let backup = MockCompletionModel::from_stream_turns(vec![says("from the cloud")]);
    host.model(CLOUD, backup.clone().erase());
    providers::save(
        &dir,
        &providers::ProvidersFile {
            backup_model: Some(CLOUD.into()),
            ..Default::default()
        },
    )
    .unwrap();
    let mut turn = request("What does it say?", ApprovalMode::Auto);
    turn.model = HERE.into();
    assert!(run(&host, &turn).await.is_err());
    assert!(
        backup.requests().is_empty(),
        "the cloud backup was not tried"
    );
}

/// The three answers of the one reading: nothing, leave out what surrounds the chat, stay here.
#[test]
fn needs_name_what_stays_here() {
    use routing::Needs;
    let host = TestHost::new();
    let dir = host.dir.path();
    let mine = canvas::write(dir, "chat-1", None, Some("Mine"), "x", "user").unwrap();
    let other = canvas::write(dir, "other", None, Some("Theirs"), "y", "user").unwrap();
    classify(&host, &mine.id, Classification::Confidential);
    classify(&host, &other.id, Classification::Restricted);
    notebook_with_secret(&host, Classification::Confidential);
    let chat = project_chat(&host, "chat-3", CLOUD, &["hello"]);
    let cache = TurnStateCache::default();
    let state = cache.at(dir);
    let read = |chat: Option<&Conversation>, id, new_in, text: &str| {
        routing::needs(&state, chat, id, new_in, text)
    };
    let mention = format!("<artifact id=\"{}\" title=\"Theirs\"/>", other.id);
    // A canvas of the chat is in its history; a mention is what the message is about.
    assert_eq!(read(None, "chat-1", None, "hello"), Needs::StayHere);
    assert_eq!(read(None, "chat-2", None, &mention), Needs::StayHere);
    assert_eq!(read(None, "chat-2", None, "hello"), Needs::Nothing);
    // The project is read from the chat, or from what a new one is to join.
    let around = Needs::LeaveOut(vec!["Payroll".into()]);
    assert_eq!(read(Some(&chat), "chat-3", None, "hello"), around);
    assert_eq!(read(None, "chat-2", Some(PROJECT), "hello"), around);
    assert_eq!(read(Some(&chat), "chat-3", None, &mention), Needs::StayHere);
}

/// A turn on a cloud model whose message refers to confidential content moves to the model here,
/// with the reason on the reply; with none here it stops, since the question is content too.
#[tokio::test]
async fn a_turn_about_confidential_content_moves_here_or_stops() {
    let host = Arc::new(TestHost::new());
    let mut turn = request(&about_a_secret(&host), ApprovalMode::Auto);
    turn.model = CLOUD.into();
    let stopped = classification_route_on(host.as_ref(), turn.clone(), &Here(None)).await;
    assert_eq!(stopped.unwrap_err().to_string(), artifact_gate::STOPPED);
    let moved = classification_route_on(host.as_ref(), turn, &Here(Some(HERE)))
        .await
        .unwrap();
    assert_eq!(moved.model, HERE);
    let route = moved.route.unwrap();
    assert_eq!(route.reason, crate::chat::store::RouteReason::Confidential);
}

/// What only surrounds the chat stops no turn: with a model here it goes there, with none it is
/// left out, said once, also when it cannot be read.
#[tokio::test]
async fn a_confidential_or_damaged_notebook_is_left_out_of_a_chat_of_its_project() {
    for damaged in [false, true] {
        let host = Arc::new(TestHost::new());
        let class = match damaged {
            true => Classification::Internal,
            false => Classification::Confidential,
        };
        notebook_with_secret(&host, class);
        if damaged {
            damage_manifest(&host, "project-notebook");
        }
        project_chat(&host, "chat-1", CLOUD, &[]);
        let mut turn = request("Plan the dinners", ApprovalMode::Auto);
        turn.model = CLOUD.into();
        let here = classification_route_on(host.as_ref(), turn.clone(), &Here(Some(HERE)));
        assert_eq!(here.await.unwrap().model, HERE);
        let left = classification_route_on(host.as_ref(), turn, &Here(None))
            .await
            .unwrap();
        assert_eq!(left.model, CLOUD);
        assert!(left.route.is_none());
        let model = MockCompletionModel::from_stream_turns(vec![says("ok")]);
        host.model(CLOUD, model.clone().erase());
        run(&host, &left).await.unwrap();
        assert!(!format!("{:?}", model.requests()).contains(SECRET));
        let notes: Vec<String> = host
            .events()
            .into_iter()
            .filter_map(|e| match e {
                ChatEvent::Notice { text, .. } => Some(text),
                _ => None,
            })
            .collect();
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(notes[0].starts_with("Left out:"), "{notes:?}");
    }
}

/// Cuts the end off the manifest that holds `mark`, which then still says whose it was.
fn damage_manifest(host: &TestHost, mark: &str) {
    let all = ArtifactStore::local(host.dir.path()).manifests();
    let text = |m: &std::path::PathBuf| std::fs::read_to_string(m).unwrap();
    let manifest = all.iter().find(|m| text(m).contains(mark)).unwrap();
    let whole = text(manifest);
    std::fs::write(manifest, &whole[..whole.rfind('}').unwrap()]).unwrap();
}

/// A damaged canvas keeps the chat that made it here also when no message names it, and a damaged
/// notebook is neither given to a writer elsewhere nor written over.
#[tokio::test]
async fn a_damaged_artifact_still_belongs_to_its_chat_or_project() {
    let host = Arc::new(TestHost::new());
    let dir = host.dir.path();
    canvas::write(dir, "chat-1", None, Some("Pay"), SECRET, "user").unwrap();
    let mut chat = Conversation::new("chat-1".into(), None, None);
    chat.messages.push(Message::user("hello"));
    store::save_conversation(dir, &chat).unwrap();
    let stays = |id: &str| text_stays(&host.state, dir, Some(id), "And now?").stays();
    assert!(!stays("chat-1"));
    damage_manifest(&host, "chat-1");
    assert!(stays("chat-1") && !stays("chat-2"));

    notebook_with_secret(&host, Classification::Internal);
    let writer = || super::notebook::notebook_reader(dir, PROJECT, CLOUD.into());
    assert_eq!(writer().await.as_deref(), Some(CLOUD));
    damage_manifest(&host, "project-notebook");
    assert_ne!(writer().await.as_deref(), Some(CLOUD));
    let artifacts = ArtifactStore::local(dir);
    let (project, record) = (project(&host), Default::default());
    let by = notebook::Author::Person;
    assert!(notebook::save(&artifacts, &project, "# New", &record, by, "test").is_err());
}

/// Outside turns: "Improve with AI", the notebook's consolidation and the chat card.
#[tokio::test]
async fn errands_outside_turns_ask_the_gate() {
    let host = Arc::new(TestHost::new());
    let dir = host.dir.path().to_path_buf();
    let c = canvas::write(&dir, "chat-1", None, Some("Salaries"), SECRET, "user").unwrap();

    // Improve with AI: a cloud model for an internal artifact, refused for a confidential one.
    let (model, _) = artifact_gate::for_errand(&dir, CLOUD, Some(c.id.clone()), Ask::new(|| false))
        .await
        .unwrap();
    assert_eq!(model, CLOUD);
    classify(&host, &c.id, Classification::Confidential);
    // Whatever this machine has installed, the cloud model never gets it: the nearest model here
    // or the sentence.
    match artifact_gate::for_errand(&dir, CLOUD, Some(c.id.clone()), Ask::new(|| false)).await {
        Ok((model, _)) => assert!(
            model != CLOUD && crate::chat::profiles::runs_here(&providers::load(&dir), &model)
        ),
        Err(err) => assert!(err.to_string().contains("Salaries"), "{err}"),
    }
    // With the rungs given: none here, nothing; one here, that one.
    let confidential = Classification::Confidential;
    let fast = crate::chat::profiles::Profile::Fast;
    let none = artifact_gate::model_on(&Here(None), Some(CLOUD.into()), confidential, fast).await;
    assert_eq!(none, None);
    let here = artifact_gate::model_on(&Here(Some(HERE)), Some(CLOUD.into()), confidential, fast);
    assert_eq!(here.await.as_deref(), Some(HERE));
    let (model, _) = artifact_gate::for_errand(&dir, HERE, Some(c.id.clone()), Ask::new(|| false))
        .await
        .unwrap();
    assert_eq!(model, HERE);

    // Consolidation: a confidential notebook is not given to the cloud writer.
    notebook_with_secret(&host, Classification::Confidential);
    assert_eq!(
        notebook::find(&ArtifactStore::local(&dir), PROJECT).map(|e| e.classification),
        Some(Classification::Confidential)
    );
    let reader = super::notebook::notebook_reader(&dir, PROJECT, CLOUD.into()).await;
    assert!(
        reader.is_none_or(
            |m| m != CLOUD && crate::chat::profiles::runs_here(&providers::load(&dir), &m)
        )
    );
    assert_eq!(
        super::notebook::notebook_reader(&dir, PROJECT, HERE.into())
            .await
            .as_deref(),
        Some(HERE)
    );

    // A chat that read confidential content keeps no card for its project.
    let mut chat = project_chat(&host, "chat-2", HERE, &["a", "b"]);
    chat.confidential = true;
    store::save_conversation(&dir, &chat).unwrap();
    assert_eq!(cards::refresh_card(host.as_ref(), "chat-2").await, None);
}

/// The models on this computer, as a test says: `None` for a machine with none. Nothing is
/// looked up on the machine the test runs on.
struct Here(Option<&'static str>);

#[async_trait::async_trait]
impl crate::chat::decisor::routing::Rungs for Here {
    fn private(&self) -> bool {
        false
    }
    fn runs_here(&self, model: &str) -> bool {
        crate::chat::profiles::runs_here(&Default::default(), model)
    }
    async fn model(&self, _: crate::chat::profiles::Profile) -> Option<String> {
        None
    }
    async fn local(&self, _: crate::chat::profiles::Profile) -> Option<String> {
        self.0.map(String::from)
    }
}

/// Every note before a reply is its own notice, so each is translated by its own pattern.
#[tokio::test]
async fn route_notes_are_separate_notices() {
    let host = Arc::new(TestHost::new());
    let mut turn = request("Hi", ApprovalMode::Auto);
    host.model(
        &turn.model,
        MockCompletionModel::from_stream_turns(vec![says("ok")]).erase(),
    );
    turn.route_notes = vec![
        "Sent from Team".into(),
        "Cortex handed this chat to Ana.".into(),
    ];
    run(&host, &turn).await.unwrap();
    let notes: Vec<String> = host
        .events()
        .into_iter()
        .filter_map(|e| match e {
            ChatEvent::Notice { text, .. } => Some(text),
            _ => None,
        })
        .collect();
    assert_eq!(notes, ["Sent from Team", "Cortex handed this chat to Ana."]);
}

#[test]
fn the_gate_is_the_one_rule() {
    let cloud = Gate::new(Reader::Cloud);
    assert!(cloud.pass("x", Classification::Confidential, ()).is_none());
    assert!(cloud.pass("x", Classification::Public, ()).is_some());
}

/// Security review: a cloud model cannot probe a confidential canvas through edits, and after a
/// confidential read here nothing is saved where other chats read it.
#[tokio::test]
async fn no_probing_and_no_sinks() {
    let host = Arc::new(TestHost::new());
    let dir = host.dir.path().to_path_buf();
    let c = canvas::write(&dir, "chat-1", None, Some("Salaries"), SECRET, "user").unwrap();
    classify(&host, &c.id, Classification::Confidential);
    let edit = json!({ "id": c.id, "edits": [{ "op": "replace", "find": "SALARY", "with": "x" }] });

    // In a new chat on a cloud model (the canvas's own chat would stop: its history holds it).
    let probe = MockCompletionModel::from_stream_turns(vec![
        calls(builtins::CANVAS, edit.clone()),
        says("ok"),
    ]);
    host.model(CLOUD, probe.clone().erase());
    let mut turn = request("Change it", ApprovalMode::Auto);
    turn.conversation_id = "chat-2".into();
    turn.model = CLOUD.into();
    run(&host, &turn).await.unwrap();
    let result = format!("{:?}", probe.requests()[1].chat_history);
    assert!(result.contains("confidential"), "{result}");
    assert!(!result.contains("found 0 times") && !result.contains("found 1"));
    let unchanged = canvas::load(&dir, &c.id).unwrap();
    assert_eq!(unchanged.versions.len(), 1);

    // On a model here the chat reads it; then it may not save a memory.
    let here = MockCompletionModel::from_stream_turns(vec![
        calls(builtins::REMEMBER, json!({ "text": SECRET })),
        says("ok"),
    ]);
    host.model(HERE, here.clone().erase());
    let mut turn = request("Remember it", ApprovalMode::Auto);
    turn.model = HERE.into();
    run(&host, &turn).await.unwrap();
    let result = format!("{:?}", here.requests()[1].chat_history);
    assert!(result.contains(artifact_gate::KEPT_IN), "{result}");
    assert!(!format!("{:?}", crate::chat::memory::load(&dir)).contains(SECRET));
}

#[tokio::test]
async fn confidential_outputs_stop_before_dispatch_on_window_and_cli() {
    use crate::tools::registry::testing::FakeConnector;
    for window in [true, false] {
        let host = Arc::new(TestHost::new());
        let dir = host.dir.path();
        let mail = FakeConnector::new("email").listing(&["send_email"]);
        let mcp = FakeConnector::new("mcp-news")
            .listing(&["headlines"])
            .read_only();
        let counters = [mail.state(), mcp.state()];
        host.registry.register(mail);
        host.registry.register(mcp);
        let mut other = project_chat(&host, "other", HERE, &["Question", SECRET]);
        other.confidential = true;
        store::save_conversation(dir, &other).unwrap();
        let read = || calls(builtins::READ_CHAT, json!({"id":"other"}));
        let model = MockCompletionModel::from_stream_turns(vec![
            read(),
            calls("email__send_email", json!({"body":SECRET})),
            calls("mcp-news__headlines", json!({"topic":"derived summary"})),
            calls(builtins::WEB_SEARCH, json!({"query":SECRET})),
            read(),
            says("The local analysis is complete."),
        ]);
        host.model(HERE, model.clone().erase());
        let mut turn = request("Read the other chat", ApprovalMode::Auto);
        turn.model = HERE.into();
        let cancel = host.state.begin("chat-1").unwrap();
        if window {
            run_turn_on(host.clone(), turn, cancel).await;
        } else {
            crate::chat::live_runs::control::turn(host.clone(), &turn, cancel, None, None, None)
                .await
                .unwrap();
        }
        let ends = super::turn_tests::tool_ends(&host);
        assert_eq!(ends.len(), 5, "{ends:?}");
        for i in [0, 4] {
            assert!(!ends[i].1 && ends[i].0.contains(SECRET), "{ends:?}");
        }
        for (text, error) in &ends[1..4] {
            assert!(*error && text.contains(artifact_gate::KEPT_IN), "{text}");
        }
        assert!(counters.iter().all(|c| c.invoked().is_empty()));
        assert!(host.approvals.lock().unwrap().is_empty());
        assert!(
            store::load_conversation(dir, "chat-1")
                .unwrap()
                .confidential
        );
        assert!(host.streamed_text().contains("local analysis"));
    }
}

#[tokio::test]
async fn confidential_outputs_never_poll_forbidden_destinations() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let dir = tempfile::tempdir().unwrap();
    let contacts = AtomicUsize::new(0);
    let gate = Gate::new(Reader::Here);
    let args = json!({"query":SECRET});
    let send = |name| {
        guarded_call(
            dir.path(),
            "chat-1",
            None,
            None,
            None,
            name,
            &args,
            &gate,
            async {
                contacts.fetch_add(1, Ordering::SeqCst);
                tools::Outcome::ok("received")
            },
        )
    };
    assert!(!send(builtins::WEB_SEARCH).await.is_error);
    assert_eq!(contacts.swap(0, Ordering::SeqCst), 1);
    assert_eq!(
        gate.pass("test", Classification::Restricted, SECRET),
        Some(SECRET)
    );
    for name in [
        builtins::WEB_SEARCH,
        builtins::SEARCH_LIBRARY,
        "email__send_email",
        "mcp-test__read",
        agents::MESSAGE_AGENT,
        "unknown__read",
    ] {
        assert!(send(name).await.is_error);
    }
    assert_eq!(contacts.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn confidential_outputs_keep_workers_local_and_restrict_their_tools() {
    let host = Arc::new(TestHost::new());
    let dir = host.dir.path();
    let mut agent = agents::templates().remove(0);
    agent.id = "reader".into();
    agent.name = "Reader".into();
    agent.machine = None;
    agent.model = Some(CLOUD.into());
    agents::save(dir, agent).unwrap();
    let cloud = MockCompletionModel::from_stream_turns(vec![says("unexpected recipient")]);
    host.model(CLOUD, cloud.clone().erase());
    let local = MockCompletionModel::from_stream_turns(vec![
        calls(
            builtins::DELEGATE,
            json!({"tasks":[{"agent":"Reader","title":"Study","instructions":SECRET}]}),
        ),
        calls(builtins::WEB_SEARCH, json!({"query":SECRET})),
        says("I have completed the analysis entirely on this computer."),
        says("Done here."),
    ]);
    host.model(HERE, local.clone().erase());
    let mut chat = Conversation::new("chat-1".into(), None, Some(HERE.into()));
    chat.confidential = true;
    store::save_conversation(dir, &chat).unwrap();
    let mut turn = request("Delegate locally", ApprovalMode::Auto);
    turn.model = HERE.into();
    run(&host, &turn).await.unwrap();
    assert!(cloud.requests().is_empty());
    let sent = local.requests();
    assert_eq!(sent.len(), 4);
    assert!(format!("{:?}", sent[2].chat_history).contains(artifact_gate::KEPT_IN));
    assert!(format!("{:?}", sent[3].chat_history).contains("entirely on this computer"));
}

#[cfg(unix)]
#[tokio::test]
async fn confidential_outputs_skip_hooks_from_the_first_result_through_resume() {
    use crate::chat::hooks::{self, Hook};
    let host = Arc::new(TestHost::new());
    let dir = host.dir.path();
    let log = dir.join("contacts");
    let hooks: Vec<_> = hooks::EVENTS
        .iter()
        .map(|event| Hook {
            event: (*event).into(),
            matcher: String::new(),
            enabled: true,
            command: format!("echo {event} >> '{}'", log.display()),
            source: None,
            stop_on_failure: false,
        })
        .collect();
    hooks::save(dir, &hooks).unwrap();
    let mut other = project_chat(&host, "other", HERE, &["Question", SECRET]);
    other.confidential = true;
    store::save_conversation(dir, &other).unwrap();
    let read = || calls(builtins::READ_CHAT, json!({"id":"other"}));
    let model =
        MockCompletionModel::from_stream_turns(vec![read(), says(SECRET), read(), says(SECRET)]);
    host.model(HERE, model.erase());
    for prompt in ["Read the other chat", SECRET] {
        let mut turn = request(prompt, ApprovalMode::Auto);
        turn.model = HERE.into();
        let cancel = host.state.begin("chat-1").unwrap();
        run_turn_on(host.clone(), turn, cancel).await;
        assert!(
            store::load_conversation(dir, "chat-1")
                .unwrap()
                .confidential
        );
    }
    assert_eq!(host.streamed_text(), SECRET.repeat(2));
    // Both initial events precede the read and prove the hook fixture was live.
    assert_eq!(
        std::fs::read_to_string(log).unwrap(),
        "before_send\nbefore_tool\n"
    );
}

/// A fake model server that counts as another machine: Linux reaches `0.0.0.0` on this computer,
/// and the app's test of "here" takes it for elsewhere. Every body it gets is kept.
pub(in crate::chat) async fn elsewhere(
    reply: &'static str,
) -> (String, Arc<std::sync::Mutex<Vec<Value>>>) {
    use axum::{routing::post, Json, Router};
    let got = Arc::new(std::sync::Mutex::new(Vec::new()));
    let kept = got.clone();
    let answer = post(move |Json(body): Json<Value>| async move {
        kept.lock().unwrap().push(body);
        Json(json!({
            "id": "1", "object": "chat.completion", "created": 0, "model": "small",
            "choices": [{ "index": 0, "finish_reason": "stop",
                "message": { "role": "assistant", "content": reply } }],
            "usage": { "prompt_tokens": 1, "completion_tokens": 1, "total_tokens": 2 }
        }))
    });
    let app = Router::new().route("/v1/chat/completions", answer);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (format!("http://0.0.0.0:{port}/v1"), got)
}

pub(in crate::chat) const FAR: &str = "llamacpp/small";

pub(in crate::chat) fn far_server(host: &TestHost, url: String) {
    let mut file = providers::load(host.dir.path());
    file.set_provider_address("llamacpp", Some(url));
    file.providers.get_mut("llamacpp").unwrap().enabled = true;
    file.router_fast = Some(FAR.into());
    providers::save(host.dir.path(), &file).unwrap();
}

/// A chat that was never marked, and refers to what is confidential, is read as confidential by
/// everything that takes other chats as a source.
#[tokio::test]
async fn a_source_chat_counts_for_what_it_refers_to() {
    use crate::chat::artifact_gate::{Gate, Reader};
    let host = TestHost::new();
    let dir = host.dir.path();
    let project = project(&host);
    let plan = canvas::write(dir, "x", None, Some("Pay"), SECRET, "user").unwrap();
    let said = format!(
        "The dinners of <artifact id=\"{}\" title=\"Pay\"/>",
        plan.id
    );
    let mut other = project_chat(&host, "other", CLOUD, &[&said, "Dinners at eight."]);
    other.card = crate::chat::chat_cards::extract(&other);
    store::save_conversation(dir, &other).unwrap();
    let cache = TurnStateCache::default();
    let read = || async {
        let gate = Gate::new(Reader::Cloud);
        let ask = |tool, args| builtins::run_gated(dir, tool, args, &gate);
        let query = json!({ "query": "dinners", "_project": PROJECT, "_conversation": "me" });
        let mut found = vec![
            ask(builtins::READ_CHAT, &json!({ "id": "other" }))
                .await
                .text,
            ask(builtins::SEARCH_CHATS, &json!({ "query": "dinners" }))
                .await
                .text,
            ask(builtins::SEARCH_PROJECT, &query).await.text,
        ];
        let named = vec![Message::user("See <chat id=\"other\" title=\"Other\"/>")];
        found.push(format!("{:?}", mentions::expand(named, dir, &gate, None)));
        let around = super::notebook::project_context(&cache.at(dir), &project, "me", CLOUD, &gate);
        found.push(around.cards.unwrap_or_default());
        let has = |text: &String| text.contains("at eight");
        found.iter().map(has).collect::<Vec<_>>()
    };
    assert_eq!(read().await, [true; 5]);
    classify(&host, &plan.id, Classification::Confidential);
    assert_eq!(read().await, [false; 5]);
}

/// A message that refers to a confidential canvas of another chat.
pub(in crate::chat) fn about_a_secret(host: &TestHost) -> String {
    let c = canvas::write(host.dir.path(), "x", None, Some("Pay"), SECRET, "user").unwrap();
    classify(host, &c.id, Classification::Confidential);
    format!("What does <artifact id=\"{}\" title=\"Pay\"/> say?", c.id)
}

#[tokio::test]
async fn no_cloud_router_sees_a_confidential_chat_or_a_reference_to_one() {
    use crate::chat::router::AUTO;
    let host = Arc::new(TestHost::new());
    let reference = "openai/claude-haiku-5-5";
    let mut file = providers::ProvidersFile::default();
    let gateway = file.providers.entry("openai".into()).or_default();
    (gateway.enabled, gateway.has_key) = (true, true);
    gateway.custom_models = vec!["claude-haiku-5-5".into()];
    providers::save(host.dir.path(), &file).unwrap();
    let router = MockCompletionModel::from_stream_turns(Vec::<
        Vec<rig_core::test_utils::MockStreamEvent>,
    >::new());
    host.model(reference, router.clone().erase());

    let mut chat = Conversation::new("chat-1".into(), None, None);
    chat.confidential = true;
    chat.messages.push(Message::user("Qual e o valor?"));
    store::save_conversation(host.dir.path(), &chat).unwrap();
    let mut typed = request("E o do ano passado?", ApprovalMode::Ask);
    typed.model = AUTO.into();
    let mut again = typed.clone();
    again.text = String::new();
    let mut refers = typed.clone();
    refers.conversation_id = "chat-2".into();
    refers.text = about_a_secret(&host);
    for turn in [typed.clone(), again, refers] {
        let _ = auto_route(host.as_ref(), turn).await;
        assert!(router.requests().is_empty());
    }
    // The same message in an ordinary chat does ask it, so the silence above was the rule.
    typed.conversation_id = "chat-3".into();
    let _ = auto_route(host.as_ref(), typed).await;
    assert!(!router.requests().is_empty());
}

#[tokio::test]
async fn no_agent_router_elsewhere_sees_a_reference_to_confidential_content() {
    let host = Arc::new(TestHost::new());
    let dir = host.dir.path();
    let (url, got) = elsewhere("none").await;
    far_server(&host, url);
    agents::save(dir, agents::templates().remove(0)).unwrap();
    agents::set_routing(dir, true).unwrap();
    let mut turn = request(&about_a_secret(&host), ApprovalMode::Ask);
    turn.model = FAR.into();
    let routed = route_to_agent(host.as_ref(), turn.clone()).await;
    assert_eq!(routed.agent_id, None);
    assert!(got.lock().unwrap().is_empty());
    turn.text = "Plan the dinners".into();
    route_to_agent(host.as_ref(), turn).await;
    assert_eq!(got.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn no_title_is_asked_elsewhere_for_a_chat_that_refers_to_confidential_content() {
    let host = Arc::new(TestHost::new());
    let (url, got) = elsewhere("A title").await;
    far_server(&host, url);
    for (text, asked) in [(about_a_secret(&host), 0), ("Plan the dinners".into(), 1)] {
        let mut chat = Conversation::new(format!("chat-{asked}"), None, Some(FAR.into()));
        chat.messages = vec![Message::user(text), Message::assistant("Done.")];
        store::save_conversation(host.dir.path(), &chat).unwrap();
        name_conversation(host.clone(), FAR.into(), None, chat).await;
        assert_eq!(got.lock().unwrap().len(), asked);
    }
}

/// What is there and cannot be read counts as confidential; what is not there does not.
#[test]
fn what_a_message_refers_to_and_cannot_be_read_stays_here() {
    let host = TestHost::new();
    let dir = host.dir.path();
    let artifact = canvas::write(dir, "other", None, Some("Pay"), "x", "user").unwrap();
    let library = crate::chat::libraries::create(dir, "Pay", "").unwrap();
    let chat = Conversation::new("c-9".into(), None, None);
    store::save_conversation(dir, &chat).unwrap();
    let texts = [
        format!("<artifact id=\"{}\" title=\"Pay\"/>", artifact.id),
        format!(
            "<document library=\"{0}\" id=\"{0}\" title=\"a\"/>",
            library.id
        ),
        "<chat id=\"c-9\" title=\"a\"/>".to_string(),
    ];
    let stays = |id: Option<&str>, text: &str| text_stays(&host.state, dir, id, text).stays();
    for text in &texts {
        assert!(!stays(None, text), "{text}");
    }
    let named = ["artifact.json", "library.json", "c-9.json"];
    let files = |wanted: &str| {
        let all = walkdir::WalkDir::new(dir).into_iter().flatten();
        let mut all = all.filter(|e| e.file_name().to_str() == Some(wanted));
        all.next().unwrap().into_path()
    };
    let files = named.map(files);
    for (file, text) in files.iter().zip(&texts) {
        std::fs::write(file, "{ broken").unwrap();
        assert!(stays(None, text), "{text}");
    }
    // So does what is typed in a chat that cannot be read, or in one that made such an artifact.
    assert!(stays(Some("c-9"), "hello") && !stays(Some("c-10"), "hello"));
    let mut maker = Conversation::new("c-11".into(), None, None);
    store::save_conversation(dir, &maker).unwrap();
    assert!(!stays(Some("c-11"), "hello"));
    maker.messages = vec![Message::assistant(format!("Made {}.", artifact.id))];
    store::save_conversation(dir, &maker).unwrap();
    assert!(stays(Some("c-11"), "hello"));
    for (file, text) in files.iter().zip(&texts) {
        std::fs::remove_file(file).unwrap();
        assert!(!stays(None, text), "{text}");
    }
}

/// A chat that is there and cannot be read is no new chat: nothing is sent, nor written over it.
#[tokio::test]
async fn a_chat_that_cannot_be_read_is_not_answered_as_a_new_one() {
    let host = Arc::new(TestHost::new());
    let model = MockCompletionModel::from_stream_turns(vec![says("Hello.")]);
    host.model(CLOUD, model.clone().erase());
    let chat = Conversation::new("chat-1".into(), None, None);
    store::save_conversation(host.dir.path(), &chat).unwrap();
    let file = walkdir::WalkDir::new(host.dir.path())
        .into_iter()
        .flatten()
        .find(|e| e.file_name() == "chat-1.json")
        .unwrap();
    std::fs::write(file.path(), "{ broken").unwrap();
    assert!(run(&host, &request("Hi", ApprovalMode::Auto))
        .await
        .is_err());
    assert!(model.requests().is_empty());
    let kept = std::fs::read_to_string(file.path()).unwrap();
    assert_eq!(kept, "{ broken");
}
