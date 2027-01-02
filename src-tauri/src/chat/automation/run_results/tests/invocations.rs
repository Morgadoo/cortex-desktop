//! Repeated calls and follow-ups share a chat, not their execution evidence.

use super::*;
use crate::chat::{automation::activity_days, store};
use history::{lookup, RoutineResults};

#[test]
fn failed_unanswered_or_mismatched_edits_never_collect_an_existing_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("existing.md");
    std::fs::write(&path, "pre-existing").unwrap();
    let call = AssistantContent::tool_call(
        "call-1",
        WRITE_TOOLS[1].try_into().unwrap(),
        json!({"path":path}),
    );
    let AssistantContent::ToolCall(c) = &call else {
        unreachable!()
    };
    let result = c.result(vec![ToolResultContent::text("denied")]);
    let request = Message::Assistant(AssistantMessage::new(vec![call]));
    assert!(written_files(std::slice::from_ref(&request)).is_empty());
    let mut refused = result.clone();
    refused.is_error = true;
    let mut wrong_tool = result.clone();
    wrong_tool.name = WRITE_TOOLS[0].try_into().unwrap();
    let mut wrong_id = result.clone();
    wrong_id.call = rig_core::completion::message::CallId::from_wire("other");
    for rejected in [
        vec![refused],
        vec![wrong_tool],
        vec![wrong_id],
        vec![result.clone(), result],
    ] {
        let mut messages = vec![request.clone(), Message::tool_results(rejected)];
        messages.extend(turn(
            WRITE_TOOLS[1],
            json!({"path":"relative"}),
            "{}",
            "later",
        ));
        assert!(written_files(&messages).is_empty());
    }
    assert!(readable(dir.path()).is_none());
}

#[test]
fn a_private_identical_rerun_is_excluded_from_the_calendar_and_remote_models() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let (agent, task) = (agent(false), task("t1"));
    let chat = store::Conversation::new(CHAT.into(), None, None);
    let messages = [Message::assistant("unchanged")];
    for private in [false, true, false] {
        let mut run = run_with(&agent, &task, &messages, RunTrigger::Schedule);
        activity_days::started(dir, &chat, &run.id, Some(&agent), Some(&task.id));
        run.confidential = private;
        assert_eq!(record(dir, &run), Some(run.id));
    }
    let report = reports(dir).remove(0);
    assert_eq!(report.versions.len(), 1);
    assert_eq!(report.classification, Classification::Confidential);
    assert!(!Gate::new(Reader::Cloud).admits(report.classification));
    assert!(!Gate::new(Reader::Cloud).admits(Classification::Restricted));
    let bindings = report.provenance.run_outputs.unwrap();
    assert_eq!(bindings.len(), 3);
    cortex_store::activity_days::change(dir, |h| {
        assert_eq!(h.events.len(), 1);
        assert_eq!(
            h.events[0].target,
            bindings[0].invocation.agent_run.run_id.as_str()
        );
        ((), false)
    })
    .unwrap();
}

#[test]
fn failed_private_publication_drops_only_its_pending_calendar_entry() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let (agent, task) = (agent(false), task("t1"));
    let chat = store::Conversation::new(CHAT.into(), None, None);
    let mut run = run_with(&agent, &task, &[], RunTrigger::Schedule);
    let start = |id: &str| activity_days::started(dir, &chat, id, Some(&agent), Some(&task.id));
    start(&run.id);
    assert!(record(dir, &run).is_some());
    let original = run.id.clone();
    run.start.model = "local/conflict".into();
    assert!(record(dir, &run).is_none());

    run.id = "another".into();
    start(&run.id);
    run.confidential = true;
    // Validation fails before the report can be published.
    run.start.model.clear();
    assert!(record(dir, &run).is_none());
    cortex_store::activity_days::change(dir, |h| {
        assert_eq!(h.events.len(), 1);
        assert_eq!(h.events[0].target, original);
        ((), false)
    })
    .unwrap();
    assert!(matches!(
        lookup(dir, &agent.id, &task.id, &run.id, None),
        RoutineResults::Unavailable
    ));
}

fn writes(dir: &Path, text: &str) -> Vec<Message> {
    let mut messages = vec![];
    for name in ["one/notes.md", "two/notes.md", "three.md", "four.md"] {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, format!("{text} {name}")).unwrap();
        messages.extend(turn(
            WRITE_TOOLS[0],
            json!({"path":name}),
            &json!({"path":path}).to_string(),
            text,
        ));
    }
    messages
}

#[test]
fn five_outputs_survive_a_rerun_rename_and_expired_activity_without_guessing() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let (mut agent, task) = (agent(true), task("t1"));
    let first = run_with(&agent, &task, &[], RunTrigger::Manual).id;
    let chat = store::Conversation::new(CHAT.into(), None, None);
    store::save_conversation(dir, &chat).unwrap();
    let mut ids = Vec::new();
    for text in ["first", "second"] {
        let messages = writes(dir, text);
        let mut run = run_with(&agent, &task, &messages, RunTrigger::Manual);
        if text == "first" {
            run.id = first.clone();
        } else {
            run.start.model = "local/second".into();
            run.start.effort = cortex_artifacts::Speed::Deep;
            run.start.place = cortex_artifacts::RunPlace::Machine;
        }
        activity_days::started(dir, &chat, &run.id, Some(&agent), Some(&task.id));
        ids.push(record(dir, &run).unwrap());
        assert_eq!(record(dir, &run).as_ref(), ids.last());
        agent.name = "Renamed".into();
        agent.model = Some("local/fallback".into());
    }
    // Task history keeps only the latest run per chat. Expiring the first invocation from
    // that history must not expire its independent artifact provenance.
    crate::chat::automation::tasks::save(dir, task.clone()).unwrap();
    crate::chat::automation::tasks::record_invocation_end(dir, &task.id, CHAT, Some(&first), None);
    crate::chat::automation::tasks::record_invocation_end(dir, &task.id, CHAT, Some(&ids[1]), None);
    let recent = crate::chat::automation::tasks::load(dir).remove(0).runs;
    assert_eq!(recent.len(), 1);
    assert_eq!(recent[0].run_id.as_deref(), Some(ids[1].as_str()));
    cortex_store::activity_days::change(dir, |h| {
        h.events.clear();
        ((), true)
    })
    .unwrap();
    let store = ArtifactStore::local(dir);
    let visible = || history::for_chats(dir, &agent.id, &[CHAT.into()]);
    assert_eq!(visible().len(), 2);
    assert!(history::for_chats(dir, "other", &[CHAT.into()]).is_empty());
    assert!(history::for_chats(dir, &agent.id, &["other".into()]).is_empty());
    assert!(history::for_chats(dir, &agent.id, &vec![CHAT.into(); 13]).is_empty());
    let get = |id: &str, expected| lookup(dir, &agent.id, &task.id, id, expected);
    let RoutineResults::Recorded {
        invocation,
        outputs,
    } = get(&first, None)
    else {
        panic!("missing first result")
    };
    assert_eq!(invocation.model, "local/test");
    assert_eq!(invocation.agent_run.agent_name, "Notícias");
    assert_eq!(invocation.place, cortex_artifacts::RunPlace::Computer);
    assert_eq!(invocation.effort, cortex_artifacts::Speed::Fast);
    assert_eq!(outputs.len(), 5);
    assert!(outputs[0].report && outputs[1..].iter().all(|o| !o.report));
    let mut names = vec![];
    for output in &outputs {
        let artifact = store.load(&output.artifact_id).unwrap();
        let version = artifact.version(&output.version_id).unwrap();
        let bytes = store.files(version).unwrap();
        assert!(String::from_utf8_lossy(&bytes[0].1).contains("first"));
        names.push(artifact.title);
    }
    assert_eq!(names.iter().filter(|n| n.as_str() == "notes.md").count(), 2);
    let RoutineResults::Recorded {
        invocation,
        outputs: later,
    } = get(&ids[1], None)
    else {
        panic!("missing rerun")
    };
    assert_eq!(invocation.model, "local/second");
    assert_eq!(invocation.agent_run.agent_name, "Renamed");
    assert_eq!(invocation.place, cortex_artifacts::RunPlace::Machine);
    assert_eq!(invocation.effort, cortex_artifacts::Speed::Deep);
    assert_eq!(later.len(), 5);
    assert_eq!(later[0].artifact_id, outputs[0].artifact_id);
    assert_ne!(later[0].version_id, outputs[0].version_id);
    assert!(matches!(
        get(&first, Some((later[0].artifact_id, later[0].version_id))),
        RoutineResults::Unavailable
    ));
    let pair = (outputs[4].artifact_id, outputs[4].version_id);
    assert!(matches!(
        get(&first, Some(pair)),
        RoutineResults::Recorded { .. }
    ));
    store.delete(&pair.0).unwrap();
    assert!(matches!(
        get(&first, Some(pair)),
        RoutineResults::Unavailable
    ));
    assert!(matches!(get("unknown", None), RoutineResults::Unavailable));
    store.delete(&outputs[0].artifact_id).unwrap();
    assert!(matches!(get(&first, None), RoutineResults::Unavailable));
    assert!(visible().is_empty());
}

#[test]
fn shared_run_ids_stay_separate_by_agent_and_task() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let routine_agent = agent(true);
    let routine_task = task("t1");
    let other_task = task("t2");
    let mut other_agent = agent(false);
    other_agent.id = "other-agent".into();
    other_agent.name = "Other".into();
    store::save_conversation(dir, &store::Conversation::new(CHAT.into(), None, None)).unwrap();

    let mut first = run_with(&routine_agent, &routine_task, &[], RunTrigger::Manual);
    first.id = "shared-run".into();
    assert!(record(dir, &first).is_some());
    let mut other = run_with(&other_agent, &routine_task, &[], RunTrigger::Manual);
    other.id = first.id.clone();
    assert!(record(dir, &other).is_some());
    let mut another_task = run_with(&routine_agent, &other_task, &[], RunTrigger::Manual);
    another_task.id = first.id.clone();
    assert!(record(dir, &another_task).is_some());

    let rows = |id: &str| history::for_chats(dir, id, &[CHAT.into()]);
    let own = rows(&routine_agent.id);
    assert_eq!(own.len(), 2, "one invocation per agent/task pair");
    assert!(own.iter().all(|row| matches!(row, RoutineResults::Recorded { invocation, .. } if invocation.agent_run.agent_id.as_str() == routine_agent.id.as_str() && invocation.agent_run.run_id.as_str() == first.id.as_str())));
    let other_rows = rows(&other_agent.id);
    assert_eq!(other_rows.len(), 1);
    assert!(
        matches!(&other_rows[0], RoutineResults::Recorded { invocation, .. } if invocation.agent_run.agent_id.as_str() == other_agent.id.as_str())
    );

    // Single-run lookup and the writer's replay check use the same full identity. A shared run
    // ID belonging to another agent or task must not make the valid invocation unavailable.
    assert!(matches!(
        lookup(dir, &routine_agent.id, &routine_task.id, &first.id, None),
        RoutineResults::Recorded { .. }
    ));
    assert!(matches!(
        lookup(
            dir,
            &routine_agent.id,
            &other_task.id,
            &another_task.id,
            None
        ),
        RoutineResults::Recorded { .. }
    ));
    assert!(matches!(
        lookup(dir, &other_agent.id, &routine_task.id, &other.id, None),
        RoutineResults::Recorded { .. }
    ));
    assert!(
        record(dir, &first).is_some(),
        "a shared ID must not poison a valid retry"
    );
}

#[test]
fn summary_rechecks_the_chat_and_classification_before_exposing_any_labels() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let (agent, task) = (agent(true), task("journal"));
    let messages = writes(dir, "not a preview");
    let run = run_with(&agent, &task, &messages, RunTrigger::Schedule);
    record(dir, &run).unwrap();
    let visible = || history::for_chats(dir, &agent.id, &[CHAT.into()]);
    let get = |pair| lookup(dir, &agent.id, &task.id, &run.id, pair);
    // A private result says only that it is private: no agent, title or count.
    let private = || {
        assert!(visible().is_empty());
        let json = serde_json::to_string(&get(None)).unwrap();
        assert_eq!(json, r#"{"kind":"private"}"#);
    };
    // Without its chat there is nowhere to open it, so nothing is claimed about it.
    assert!(visible().is_empty());
    assert!(matches!(get(None), RoutineResults::Unavailable));
    let mut chat = store::Conversation::new(CHAT.into(), None, None);
    store::save_conversation(dir, &chat).unwrap();
    let RoutineResults::Recorded { outputs, .. } = get(None) else {
        panic!("report missing")
    };
    let store = ArtifactStore::local(dir);
    let file = outputs.iter().find(|o| o.title == "four.md").unwrap();
    assert_eq!(file.artifact_type, ArtifactType::Document);
    store
        .set_classification(&file.artifact_id, Classification::Restricted)
        .unwrap();
    let json = serde_json::to_string(&visible()).unwrap();
    assert!(json.contains("three.md"));
    assert!(!json.contains("four.md") && !json.contains("not a preview"));
    assert!(matches!(
        get(Some((file.artifact_id, file.version_id))),
        RoutineResults::Unavailable
    ));
    chat.confidential = true;
    store::save_conversation(dir, &chat).unwrap();
    private();
    chat.confidential = false;
    chat.temporary = true;
    store::save_conversation(dir, &chat).unwrap();
    private();
    chat.temporary = false;
    store::save_conversation(dir, &chat).unwrap();
    assert_eq!(visible().len(), 1);
    store
        .set_classification(&outputs[0].artifact_id, Classification::Confidential)
        .unwrap();
    private();
    assert!(record(dir, &run).is_some());
}

/// A run says it ended only once all it kept is there: whoever sees the end asks for the results
/// and keeps what it got (Today's "More results" does not ask again).
#[test]
fn a_run_is_not_said_to_have_ended_while_its_files_are_still_being_kept() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let (agent, task) = (agent(true), task("t1"));
    let chat = store::Conversation::new(CHAT.into(), None, None);
    store::save_conversation(dir, &chat).unwrap();
    crate::chat::automation::tasks::save(dir, task.clone()).unwrap();
    let messages = writes(dir, "first");
    record(dir, &run_with(&agent, &task, &messages, RunTrigger::Manual)).unwrap();

    // Hold the second run at a file the first one kept, after its report is written.
    let store = ArtifactStore::local(dir);
    let held = store
        .manifests()
        .into_iter()
        .find(|m| store.envelope_at(m).unwrap().title == "three.md")
        .unwrap();
    let held = cortex_store::file_lock::hold(&held);
    let messages = writes(dir, "second");
    let run = run_with(&agent, &task, &messages, RunTrigger::Manual);
    let ended = || {
        let tasks = crate::chat::automation::tasks::load(dir);
        tasks[0]
            .runs
            .iter()
            .any(|r| r.run_id.as_deref() == Some(run.id.as_str()))
    };
    let outputs = || match lookup(dir, &agent.id, &task.id, &run.id, None) {
        RoutineResults::Recorded { outputs, .. } => outputs.len(),
        _ => 0,
    };
    std::thread::scope(|scope| {
        let ending = scope.spawn(|| {
            publish_and_end(dir, &task.id, CHAT, &run.id, None, Some(&run));
        });
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        while outputs() == 0 {
            assert!(std::time::Instant::now() < deadline, "no report");
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        // What the lock holds back is not there, and so neither is the end. Both are read before
        // the lock goes, so a failure does not leave the other thread waiting.
        let (kept, said) = (outputs(), ended());
        drop(held);
        ending.join().unwrap();
        assert!(kept < 5, "the run was not held: {kept}");
        assert!(!said, "the run ended with {kept} of its 5 results kept");
    });
    assert!(ended());
    assert_eq!(outputs(), 5);
}

/// A run that did without a step nobody could approve ends with that as its reason, after its
/// report: failed where it was to reach something outside this computer.
#[test]
fn a_run_that_left_a_step_out_ends_with_its_report_and_says_so() {
    use crate::chat::scheduled_runs::StepLeftOut;
    use crate::chat::tasks::{with_left_out, RunProblem};
    for (step, status) in [
        (StepLeftOut::Publish, TaskStatus::Failed),
        (StepLeftOut::Isolation, TaskStatus::Ok),
    ] {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let (agent, task) = (agent(false), task("t1"));
        let chat = store::Conversation::new(CHAT.into(), None, None);
        store::save_conversation(dir, &chat).unwrap();
        crate::chat::automation::tasks::save(dir, task.clone()).unwrap();
        let messages = turn("bash__run", json!({"command": "ls"}), "ok", "Done.");
        let problem = with_left_out(None, &[step], &[]);
        let run = Run {
            left_out: &[step],
            problem: problem.as_ref(),
            ..run_with(&agent, &task, &messages, RunTrigger::Schedule)
        };
        let ended = publish_and_end(dir, &task.id, CHAT, &run.id, run.problem, Some(&run));
        assert_eq!(ended.0, status, "{step:?}");
        let failed = status == TaskStatus::Failed;
        let kept = crate::chat::automation::tasks::load(dir)[0].runs[0].clone();
        assert_eq!(kept.status, status, "{step:?}");
        assert_eq!(kept.problem, Some(RunProblem::LeftOut { step, failed }));
        let text = head_text(dir, &reports(dir)[0]);
        assert!(text.contains("## What it did not do"), "{step:?}: {text}");
    }
}
