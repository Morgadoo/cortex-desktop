//! The task tools in turns (R4.9): adding, completing and proposing never ask and can be
//! undone; deleting follows the approval mode; the model cannot reach another project's list;
//! and with Privado on, a task with a reminder is added and fires with nothing leaving the
//! computer.

use std::sync::Arc;

use rig_core::test_utils::MockCompletionModel;
use serde_json::{json, Value};

use super::turn_tests::{calls, request, run, says};
use super::*;
use crate::chat::artifacts::ArtifactStore;
use crate::chat::host::testing::TestHost;
use crate::chat::project_tasks::stored::{self, Author, Owner};
use crate::chat::project_tasks::{AddedBy, Details, List, Status};
use crate::chat::store::ShareMode;
use crate::tools::registry::ApprovalDecision;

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

fn list_of(host: &TestHost, owner: &str) -> List {
    stored::load(&ArtifactStore::local(host.dir.path()), owner).unwrap()
}

/// What the person does on the page: one change to a list.
fn by_hand<T>(host: &TestHost, owner: Owner, change: impl FnOnce(&mut List) -> T) -> T {
    let artifacts = ArtifactStore::local(host.dir.path());
    stored::update(&artifacts, owner, Author::Person, "Test", |list| {
        Ok(change(list))
    })
    .unwrap()
    .0
}

/// One turn in a chat of `project` (none for a chat outside projects) in which the model makes
/// `call`: the tool's output, as JSON when it is, and whether it failed.
async fn turn_with(
    host: &Arc<TestHost>,
    project: Option<&str>,
    mode: ApprovalMode,
    call: (&str, Value),
) -> (Value, bool) {
    let model = MockCompletionModel::from_stream_turns(vec![calls(call.0, call.1), says("Done.")]);
    host.model("mock/main", model.erase());
    host.events.lock().unwrap().clear();
    let mut turn = request("Trata disto", mode);
    turn.project_id = project.map(str::to_string);
    // A chat belongs to one project for good: each list gets its own chat.
    turn.conversation_id = format!("chat-{}", project.unwrap_or("own"));
    assert_eq!(run(host, &turn).await, Ok(false));
    host.events()
        .into_iter()
        .find_map(|e| match e {
            ChatEvent::ToolEnd {
                output, is_error, ..
            } => Some((
                serde_json::from_str(&output).unwrap_or(Value::String(output)),
                is_error,
            )),
            _ => None,
        })
        .expect("the tool ran")
}

fn tasks_events(host: &TestHost) -> Vec<String> {
    host.events()
        .into_iter()
        .filter_map(|e| match e {
            ChatEvent::Tasks { project_id, .. } => Some(project_id),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn the_model_is_offered_the_task_tools_and_told_what_a_reminder_is() {
    let host = Arc::new(TestHost::new());
    let model = MockCompletionModel::from_stream_turns(vec![says("ok")]);
    host.model("mock/main", model.clone().erase());
    assert_eq!(
        run(&host, &request("Olá", ApprovalMode::Ask)).await,
        Ok(false)
    );
    let sent = &model.requests()[0];
    for name in [
        builtins::LIST_TODOS,
        builtins::ADD_TODO,
        builtins::COMPLETE_TODO,
        builtins::UPDATE_TODO,
        builtins::PROPOSE_TODOS,
        builtins::DELETE_TODO,
    ] {
        assert!(sent.tools.iter().any(|t| t.name == name), "{name}");
    }
    let system = sent.system_instructions().unwrap_or_default().to_string();
    assert!(system.contains("it only notifies them"), "{system}");
    // The scheduled agent task no longer offers itself for a plain reminder (U1-08).
    let schedule = sent
        .tools
        .iter()
        .find(|t| t.name == builtins::SCHEDULE_TASK)
        .unwrap();
    assert!(schedule.description.contains("Not for a plain reminder"));
    assert!(!schedule.description.contains("tomorrow at 8 remind me"));
    // A temporary chat leaves nothing behind, so it gets none.
    let model = MockCompletionModel::from_stream_turns(vec![says("ok")]);
    host.model("mock/main", model.clone().erase());
    let mut turn = request("Olá", ApprovalMode::Ask);
    turn.conversation_id = "chat-temp".into();
    turn.temporary = true;
    assert_eq!(run(&host, &turn).await, Ok(false));
    assert!(!model.requests()[0]
        .tools
        .iter()
        .any(|t| t.name == builtins::ADD_TODO));
}

#[tokio::test]
async fn adding_and_completing_never_ask_and_are_undone_by_the_person() {
    let host = Arc::new(TestHost::new());
    let clients = project(&host, "clients");
    let (out, failed) = turn_with(
        &host,
        Some("clients"),
        ApprovalMode::Ask,
        (
            builtins::ADD_TODO,
            json!({ "title": "Enviar a proposta", "due": "2026-12-25", "note": "com o orçamento" }),
        ),
    )
    .await;
    assert!(!failed, "{out}");
    assert!(
        host.approvals.lock().unwrap().is_empty(),
        "no approval card"
    );
    assert_eq!(tasks_events(&host), ["clients"]);
    assert_eq!(out["list"], "clients");
    let id = out["task"]["id"].as_str().unwrap().to_string();
    let list = list_of(&host, "clients");
    let task = list.get(&id).unwrap();
    assert_eq!(
        (
            task.title.as_str(),
            task.status,
            task.due.map(|d| d.to_string())
        ),
        ("Enviar a proposta", Status::Open, Some("2026-12-25".into()))
    );
    assert_eq!(
        task.by,
        AddedBy::Cortex {
            model: Some("mock/main".into())
        }
    );
    let source = task.source.as_ref().expect("the chat it came from");
    assert_eq!(
        (source.chat.as_str(), source.message),
        ("chat-clients", Some(0))
    );
    assert!(
        list_of(&host, "").tasks.is_empty(),
        "not the person's own list"
    );
    // The model completes it: no card either.
    let (out, failed) = turn_with(
        &host,
        Some("clients"),
        ApprovalMode::Ask,
        (builtins::COMPLETE_TODO, json!({ "id": id })),
    )
    .await;
    assert!(!failed && out["task"]["done"] == true, "{out}");
    assert!(host.approvals.lock().unwrap().is_empty());
    assert_eq!(
        list_of(&host, "clients").get(&id).unwrap().status,
        Status::Done
    );
    // Undo, as the chat's line does it: open again, then the added task removed.
    by_hand(&host, Owner::Project(&clients), |list| {
        list.set_done(&id, false, chrono::Utc::now()).unwrap();
    });
    assert_eq!(
        list_of(&host, "clients").get(&id).unwrap().status,
        Status::Open
    );
    by_hand(&host, Owner::Project(&clients), |list| {
        list.remove(&id).unwrap();
    });
    assert!(list_of(&host, "clients").tasks.is_empty());
    // A bad day is refused with what to write, and adds nothing.
    let (out, failed) = turn_with(
        &host,
        Some("clients"),
        ApprovalMode::Ask,
        (builtins::ADD_TODO, json!({ "title": "X", "due": "sexta" })),
    )
    .await;
    assert!(
        failed && out.as_str().unwrap().contains("YYYY-MM-DD"),
        "{out}"
    );
    assert!(list_of(&host, "clients").tasks.is_empty());
}

#[tokio::test]
async fn proposals_from_a_chat_wait_for_the_person() {
    let host = Arc::new(TestHost::new());
    let clients = project(&host, "clients");
    let tasks = json!({ "tasks": [
        { "title": "Enviar a proposta" },
        { "title": "Marcar reunião", "due": "2026-12-22" },
        { "title": "Rever o contrato" },
    ] });
    let (out, failed) = turn_with(
        &host,
        Some("clients"),
        ApprovalMode::Ask,
        (builtins::PROPOSE_TODOS, tasks.clone()),
    )
    .await;
    assert!(!failed, "{out}");
    assert!(host.approvals.lock().unwrap().is_empty());
    let ids: Vec<String> = out["proposed"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect();
    assert_eq!(ids.len(), 3);
    let list = list_of(&host, "clients");
    assert_eq!(list.open().count(), 0, "nothing is in the list yet");
    assert!(ids
        .iter()
        .all(|id| list.get(id).unwrap().status == Status::Proposed));
    // The person adds two and leaves one out.
    by_hand(&host, Owner::Project(&clients), |list| {
        let now = chrono::Utc::now();
        list.accept(&ids[0], None, now).unwrap();
        list.accept(&ids[1], None, now).unwrap();
        list.decline(&ids[2], now).unwrap();
    });
    let list = list_of(&host, "clients");
    let open: Vec<&str> = list.open().map(|t| t.title.as_str()).collect();
    assert_eq!(open, ["Enviar a proposta", "Marcar reunião"]);
    // Proposed again, nothing comes back: two are in the list and one was declined.
    let (out, failed) = turn_with(
        &host,
        Some("clients"),
        ApprovalMode::Ask,
        (builtins::PROPOSE_TODOS, tasks),
    )
    .await;
    assert!(
        !failed && out["proposed"].as_array().unwrap().is_empty(),
        "{out}"
    );
    // A suggestion of the next step is never the next step.
    let (out, failed) = turn_with(
        &host,
        Some("clients"),
        ApprovalMode::Ask,
        (
            builtins::UPDATE_TODO,
            json!({ "id": ids[0], "next_step": true }),
        ),
    )
    .await;
    assert!(!failed && out["suggestedNext"] == true, "{out}");
    let list = list_of(&host, "clients");
    assert_eq!(
        (list.next.clone(), list.suggested_next.clone()),
        (None, Some(ids[0].clone()))
    );
}

#[tokio::test]
async fn deleting_follows_the_approval_mode() {
    let host = Arc::new(TestHost::new());
    let id = by_hand(&host, Owner::Person, |list| {
        list.add(
            "Ligar ao Rui",
            Details::default(),
            AddedBy::Person,
            chrono::Utc::now(),
        )
        .unwrap()
    });
    let delete = || (builtins::DELETE_TODO, json!({ "id": id }));
    // Ask, declined: the card showed and the task stays.
    let (out, failed) = turn_with(&host, None, ApprovalMode::Ask, delete()).await;
    assert!(
        failed && out.as_str().unwrap().contains("declined"),
        "{out}"
    );
    assert_eq!(
        host.approvals.lock().unwrap().clone(),
        [builtins::DELETE_TODO.to_string()]
    );
    assert!(list_of(&host, "").get(&id).is_some());
    // Plan: refused without a card.
    host.approvals.lock().unwrap().clear();
    let (out, failed) = turn_with(&host, None, ApprovalMode::Plan, delete()).await;
    assert!(
        failed && out.as_str().unwrap().contains("Plan mode"),
        "{out}"
    );
    assert!(host.approvals.lock().unwrap().is_empty());
    assert!(list_of(&host, "").get(&id).is_some());
    assert!(tasks_events(&host).is_empty(), "nothing changed");
    // Ask, approved: deleted.
    *host.answer.lock().unwrap() = ApprovalDecision::Once;
    let (out, failed) = turn_with(&host, None, ApprovalMode::Ask, delete()).await;
    assert!(
        !failed && out["deleted"]["title"] == "Ligar ao Rui",
        "{out}"
    );
    assert_eq!(host.approvals.lock().unwrap().len(), 1);
    assert!(list_of(&host, "").tasks.is_empty());
    assert_eq!(tasks_events(&host), [""]);
}

#[tokio::test]
async fn the_model_cannot_name_another_project_s_list() {
    let host = Arc::new(TestHost::new());
    project(&host, "clients");
    project(&host, "secret");
    let (out, failed) = turn_with(
        &host,
        Some("clients"),
        ApprovalMode::Ask,
        (
            builtins::ADD_TODO,
            json!({ "title": "Espreitar", "_project": "secret" }),
        ),
    )
    .await;
    assert!(!failed && out["list"] == "clients", "{out}");
    assert!(list_of(&host, "secret").tasks.is_empty());
    assert_eq!(list_of(&host, "clients").tasks.len(), 1);
    // Outside a project the hidden argument is dropped: the person's own list.
    let (out, _) = turn_with(
        &host,
        None,
        ApprovalMode::Ask,
        (builtins::LIST_TODOS, json!({ "_project": "secret" })),
    )
    .await;
    assert!(
        out["list_of"].as_str().unwrap().contains("own list"),
        "{out}"
    );
}

#[tokio::test]
async fn with_privado_on_a_reminder_is_added_and_fires_without_leaving_the_computer() {
    use crate::chat::audit::Kind;
    let host = Arc::new(TestHost::new());
    let mut file = providers::ProvidersFile::default();
    file.profiles.private = true;
    file.backup_model = Some("openai/gpt-5-nano".into());
    providers::save(host.dir.path(), &file).unwrap();
    // A cloud model is on hand and must get nothing.
    let cloud = MockCompletionModel::from_stream_turns(vec![says("never")]);
    host.model("openai/gpt-5-nano", cloud.clone().erase());
    let here = "ollama/qwen3.5-4b";
    let local = MockCompletionModel::from_stream_turns(vec![
        calls(
            builtins::ADD_TODO,
            json!({ "title": "Ligar ao Rui PAYROLL-4711", "remind_in_minutes": 1 }),
        ),
        says("Feito."),
    ]);
    host.model(here, local.clone().erase());
    let mut turn = request("Lembra-me daqui a 1 minuto", ApprovalMode::Ask);
    turn.model = here.into();
    assert_eq!(run(&host, &turn).await, Ok(false));
    let list = list_of(&host, "");
    let task = &list.tasks[0];
    let at = task.remind_at.expect("a reminder time");
    let ahead = (at - chrono::Utc::now()).num_seconds();
    assert!((30..=60).contains(&ahead), "{ahead}s ahead");
    // The reminder fires with no model and no host: a read and a write of the sealed store.
    let fired = stored::fire_reminders(host.dir.path(), at + chrono::Duration::seconds(5));
    assert_eq!(fired.len(), 1);
    assert_eq!(fired[0].reminder.title, "Ligar ao Rui PAYROLL-4711");
    assert!(stored::fire_reminders(host.dir.path(), at + chrono::Duration::hours(1)).is_empty());
    // Nothing went to a model elsewhere, and the activity log has no request that left.
    assert_eq!(cloud.requests().len(), 0);
    assert_eq!(local.requests().len(), 2);
    let entries = crate::chat::audit::entries(host.dir.path(), None);
    assert!(
        entries.iter().all(|e| e.kind != Kind::Egress),
        "{entries:?}"
    );
    // The call itself is in the activity log, which stays on this computer like the list.
    assert!(entries
        .iter()
        .any(|e| e.kind == Kind::Tool && e.tool == builtins::ADD_TODO));
}

const SECRET: &str = "Renegotiate the salary of 4711";

/// One turn of the chat `chat-clients` on `model` that makes `call`: what the model was sent, or why
/// the turn did not run.
async fn sent_to(host: &Arc<TestHost>, model: &str, call: (&str, Value)) -> Result<String, String> {
    let mock = MockCompletionModel::from_stream_turns(vec![calls(call.0, call.1), says("Done.")]);
    host.model(model, mock.clone().erase());
    let mut turn = request("Trata disto", ApprovalMode::Auto);
    turn.project_id = Some("clients".into());
    turn.conversation_id = "chat-clients".into();
    turn.model = model.into();
    run(host, &turn).await?;
    Ok(format!("{:?}", mock.requests()))
}

/// The list of `clients` with one task, and the task's id.
fn clients_list(host: &TestHost) -> (Project, String) {
    let clients = project(host, "clients");
    let id = by_hand(host, Owner::Project(&clients), |list| {
        list.add(
            SECRET,
            Details::default(),
            AddedBy::Person,
            chrono::Utc::now(),
        )
        .unwrap()
    });
    (clients, id)
}

fn list_envelope(host: &TestHost, owner: &str) -> cortex_artifacts::Envelope {
    let all = ArtifactStore::local(host.dir.path()).list();
    all.into_iter()
        .find(|e| stored::is_list_of(e, owner))
        .unwrap()
}

/// A confidential list is read and changed only for a model on this computer, whose chat then counts
/// as confidential. Any chat may still add to it: the answer says only what the model wrote.
#[tokio::test]
async fn a_confidential_list_goes_through_the_gate() {
    use super::classification_tests::{classify, CLOUD, HERE};
    use cortex_artifacts::Classification::{Confidential, Internal};
    for (model, class) in [
        (CLOUD, Internal),
        (CLOUD, Confidential),
        (HERE, Confidential),
    ] {
        for name in [
            builtins::LIST_TODOS,
            builtins::COMPLETE_TODO,
            builtins::UPDATE_TODO,
            builtins::DELETE_TODO,
            builtins::PROPOSE_TODOS,
            builtins::ADD_TODO,
        ] {
            let host = Arc::new(TestHost::new());
            *host.answer.lock().unwrap() = ApprovalDecision::Once;
            let (_, id) = clients_list(&host);
            let before = list_of(&host, "clients");
            classify(
                &host,
                &list_envelope(&host, "clients").id.to_string(),
                class,
            );
            let arguments = match name {
                builtins::ADD_TODO => json!({ "title": "Call Rui" }),
                builtins::PROPOSE_TODOS => json!({ "tasks": [{ "title": "Call Rui" }] }),
                _ => json!({ "id": id, "note": "soon" }),
            };
            let sent = sent_to(&host, model, (name, arguments)).await.unwrap();
            let withheld = model == CLOUD && class == Confidential && name != builtins::ADD_TODO;
            let case = format!("{name} on {model}, {class:?}");
            let answers = !matches!(name, builtins::ADD_TODO | builtins::PROPOSE_TODOS);
            assert_eq!(sent.contains(SECRET), answers && !withheld, "{case}");
            if name != builtins::LIST_TODOS {
                assert_eq!(list_of(&host, "clients") == before, withheld, "{case}");
            }
            let chat = store::load_conversation(host.dir.path(), "chat-clients").unwrap();
            let read = model == HERE && name != builtins::ADD_TODO;
            assert_eq!(chat.confidential, read, "{case}");
        }
    }
}

/// The next message of the chat `turn` was in, sent to [`CLOUD`](super::classification_tests::CLOUD)
/// as the app does, which chooses the model first: whether `model` got a request for it.
async fn next_is_sent(
    host: &Arc<TestHost>,
    turn: &TurnRequest,
    model: &MockCompletionModel,
) -> bool {
    let before = model.requests().len();
    let mut next = turn.clone();
    next.text = "And now?".into();
    let cancel = host.state.begin(&next.conversation_id).unwrap();
    run_turn_on(host.clone(), next, cancel).await;
    model.requests().len() > before
}

/// A chat that read the list counts as confidential while the list does.
#[tokio::test]
async fn a_chat_that_read_the_list_follows_its_class() {
    use super::classification_tests::{classify, CLOUD};
    use cortex_artifacts::Classification::{Confidential, Internal};
    let host = Arc::new(TestHost::new());
    clients_list(&host);
    let list = calls(builtins::LIST_TODOS, json!({}));
    let model = MockCompletionModel::from_stream_turns(vec![list, says("Two."), says("More.")]);
    host.model(CLOUD, model.clone().erase());
    let mut turn = request("What is there to do?", ApprovalMode::Auto);
    turn.project_id = Some("clients".into());
    turn.model = CLOUD.into();
    run(&host, &turn).await.unwrap();
    assert!(format!("{:?}", model.requests()).contains(SECRET));
    let list = list_envelope(&host, "clients").id.to_string();
    classify(&host, &list, Confidential);
    assert!(!next_is_sent(&host, &turn, &model).await);
    classify(&host, &list, Internal);
    assert!(next_is_sent(&host, &turn, &model).await);
}

/// A list that is there and cannot be read is neither empty nor replaced, the person's own included.
#[tokio::test]
async fn a_damaged_list_is_neither_read_nor_written_over() {
    for owner in ["clients", ""] {
        for contents in [false, true] {
            let host = Arc::new(TestHost::new());
            clients_list(&host);
            if owner.is_empty() {
                by_hand(&host, Owner::Person, |list| {
                    list.add(
                        SECRET,
                        Details::default(),
                        AddedBy::Person,
                        chrono::Utc::now(),
                    )
                    .unwrap()
                });
            }
            let artifacts = ArtifactStore::local(host.dir.path());
            let envelope = list_envelope(&host, owner);
            if contents {
                use crate::chat::artifacts::{ContentFile, Save};
                let damaged = ContentFile {
                    path: envelope.source.path.as_str().try_into().unwrap(),
                    media_type: envelope.source.media_type.clone(),
                    bytes: b"{\"tasks\": [".to_vec(),
                };
                let save = Save {
                    source: envelope.source.clone(),
                    files: vec![damaged],
                    author: cortex_artifacts::Actor::local_user(),
                    message: None,
                    title: None,
                };
                artifacts.save(&envelope.id, save).unwrap();
            } else {
                let manifests = artifacts.manifests();
                let id = envelope.id.to_string();
                let of = |m: &&std::path::PathBuf| m.display().to_string().contains(&id);
                let manifest = manifests.iter().find(of).unwrap();
                let whole = std::fs::read_to_string(manifest).unwrap();
                std::fs::write(manifest, &whole[..whole.rfind('}').unwrap()]).unwrap();
            }
            let files = artifacts.manifests().len();
            let of = Some(owner).filter(|o| !o.is_empty());
            for (name, arguments) in [
                (builtins::LIST_TODOS, json!({})),
                (builtins::ADD_TODO, json!({ "title": "Call Rui" })),
            ] {
                let (out, failed) =
                    turn_with(&host, of, ApprovalMode::Auto, (name, arguments)).await;
                assert!(failed, "{owner:?} {contents} {name}: {out}");
                assert!(out.as_str().unwrap().contains("[task:unread]"), "{out}");
            }
            assert_eq!(artifacts.manifests().len(), files, "no second list");
            assert!(stored::load(&artifacts, owner).is_err());
            let other = if owner.is_empty() { "clients" } else { "" };
            assert!(
                stored::load(&artifacts, other).is_ok(),
                "the other list is not it"
            );
        }
    }
}

/// The chat a task was delegated in holds the task, so it follows the list's class from then on.
#[tokio::test]
async fn a_chat_a_task_was_delegated_in_follows_the_list() {
    use super::classification_tests::{classify, CLOUD};
    use cortex_artifacts::Classification::{Confidential, Internal};
    let host = Arc::new(TestHost::new());
    let (_, task) = clients_list(&host);
    let clients = store::load_projects(host.dir.path()).remove(0);
    by_hand(&host, Owner::Project(&clients), |list| {
        list.came_from(&task, Some("wrote-it"))
    });
    let role = agents::templates().remove(0);
    let mut turn = request(SECRET, ApprovalMode::Ask);
    turn.model = CLOUD.into();
    turn.project_id = Some("clients".into());
    let origin = store::ProjectRun {
        revision: None,
        project_task_id: Some(task),
        project_id: "clients".into(),
        agent_id: role.id.clone(),
        repo_id: None,
        task_id: None,
        harness: "Cortex".into(),
    };
    turn.project_agent = Some((origin, role));
    let model =
        MockCompletionModel::from_stream_turns(vec![says("Done."), says("Again."), says("More.")]);
    host.model(CLOUD, model.clone().erase());
    run(&host, &turn).await.unwrap();
    assert_eq!(model.requests().len(), 1);
    let list = list_envelope(&host, "clients").id.to_string();
    classify(&host, &list, Confidential);
    assert!(!next_is_sent(&host, &turn, &model).await);
    classify(&host, &list, Internal);
    assert!(next_is_sent(&host, &turn, &model).await);
    // And the chat that the task came from.
    let mut wrote = Conversation::new("wrote-it".into(), Some("clients".into()), None);
    wrote.confidential = true;
    store::save_conversation(host.dir.path(), &wrote).unwrap();
    assert!(!next_is_sent(&host, &turn, &model).await);
}
