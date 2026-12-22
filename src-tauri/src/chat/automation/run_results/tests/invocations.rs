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
    cortex_store::activity_days::change(dir, |h| {
        h.events.clear();
        ((), true)
    })
    .unwrap();
    let store = ArtifactStore::local(dir);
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
}
