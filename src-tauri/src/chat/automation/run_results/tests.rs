use super::*;
use crate::chat::artifact_gate::{Gate, Reader};
use crate::chat::privacy::{self, PrivacySettings};
use cortex_artifacts::ArtifactType;
use rig_core::completion::message::{AssistantContent, ToolResultContent};
use rig_core::message::AssistantMessage;
use serde_json::json;

mod invocations;

const CHAT: &str = "0b1c2d3e-0000-4000-8000-000000000001";

pub(super) fn agent(keep_files: bool) -> Agent {
    Agent {
        id: "noticias".into(),
        name: "Notícias".into(),
        keep_run_files: keep_files,
        ..Default::default()
    }
}

pub(super) fn task(id: &str) -> Task {
    serde_json::from_value(json!({
        "id": id,
        "title": "Morning news",
        "prompt": "Summarise today's news.",
        "frequency": { "kind": "daily", "time": "08:00" },
        "agentId": "noticias",
        "createdAt": "2026-12-17T08:00:00Z"
    }))
    .expect("a task")
}

/// A turn that calls `tool` with `args`, the tool's result `output`, and the answer `text`.
fn turn(tool: &str, args: serde_json::Value, output: &str, text: &str) -> Vec<Message> {
    let call = AssistantContent::tool_call("call-1", tool.try_into().unwrap(), args);
    let AssistantContent::ToolCall(c) = &call else {
        unreachable!()
    };
    let result = c.result(vec![ToolResultContent::text(output)]);
    vec![
        Message::user("Summarise today's news."),
        Message::Assistant(AssistantMessage::new(vec![call])),
        Message::tool_results(vec![result]),
        Message::assistant(text),
    ]
}

pub(super) fn run_with<'a>(
    agent: &'a Agent,
    task: &'a Task,
    messages: &'a [Message],
    trigger: RunTrigger,
) -> Run<'a> {
    let started = DateTime::parse_from_rfc3339("2026-12-17T09:00:00Z")
        .unwrap()
        .with_timezone(&Utc);
    Run {
        id: uuid::Uuid::new_v4().to_string(),
        start: crate::chat::store::RunStart {
            attribution: None,
            model: "local/test".into(),
            effort: cortex_artifacts::Speed::Fast,
            place: cortex_artifacts::RunPlace::Computer,
        },
        agent,
        task,
        trigger,
        chat_id: CHAT,
        started,
        ended: started + chrono::Duration::seconds(41),
        messages,
        finished: true,
        problem: None,
        confidential: false,
        skipped_sites: &[],
        left_out: &[],
    }
}

fn reports(config_dir: &Path) -> Vec<Envelope> {
    ArtifactStore::local(config_dir)
        .list()
        .into_iter()
        .filter(|e| e.subtype.as_ref().is_some_and(|s| s.as_str() == REPORT))
        .collect()
}

fn head_text(config_dir: &Path, envelope: &Envelope) -> String {
    let store = ArtifactStore::local(config_dir);
    let bytes = store
        .file(
            envelope.head_version().unwrap(),
            envelope.source.path.as_str(),
        )
        .unwrap()
        .unwrap();
    String::from_utf8(bytes).unwrap()
}

/// The plan's check for R6.8: "o resultado aparece na galeria com a origem".
#[test]
fn the_result_appears_in_the_gallery_with_its_origin() {
    let dir = tempfile::tempdir().unwrap();
    let (agent, task) = (agent(false), task("t1"));
    let messages = turn(
        "web_search",
        json!({"query": "news"}),
        "[]",
        "Three things happened.",
    );
    record(
        dir.path(),
        &run_with(&agent, &task, &messages, RunTrigger::Manual),
    );

    let found = reports(dir.path());
    assert_eq!(found.len(), 1);
    let report = &found[0];
    assert_eq!(report.artifact_type, ArtifactType::Document);
    assert_eq!(report.title, "Morning news");
    assert_eq!(report.provenance.created_by.id.as_str(), "agent:noticias");
    assert_eq!(report.provenance.ai_generated, AiGenerated::Generated);
    let origin = report.provenance.origin.as_ref().unwrap();
    assert_eq!(origin.chat_id.as_ref().unwrap().as_str(), CHAT);
    let run = origin.agent_run.as_ref().unwrap();
    assert_eq!(run.agent_id.as_str(), "noticias");
    assert_eq!(run.agent_name, "Notícias");
    assert_eq!(run.task_id.as_ref().unwrap().as_str(), "t1");
    assert_eq!(run.trigger, RunTrigger::Manual);
    assert_eq!(run.started_at.as_str(), "2026-12-17T09:00:00Z");
    assert_eq!(run.ended_at.as_str(), "2026-12-17T09:00:41Z");
    report.validate().expect("a valid manifest");

    let text = head_text(dir.path(), report);
    assert!(text.starts_with("# Morning news\n"), "{text}");
    assert!(text.contains("- **Agent:** Notícias"), "{text}");
    assert!(text.contains("- **Started by:** Run now"), "{text}");
    assert!(text.contains("Summarise today's news."), "{text}");
    assert!(text.contains("- `web_search` × 1"), "{text}");
    assert!(text.contains("Three things happened."), "{text}");

    let gallery = crate::chat::gallery::list(dir.path());
    let card = gallery
        .iter()
        .find(|i| i.id == report.id.to_string())
        .expect("listed");
    let shown = card.agent_run.as_ref().expect("with its run");
    assert_eq!(shown.agent_name, "Notícias");
    assert_eq!(shown.trigger, RunTrigger::Manual);
    assert_eq!(card.chat_id.as_deref(), Some(CHAT));
}

#[test]
fn activity_days_keeps_each_runs_own_report_version() {
    use cortex_store::activity_days::{change, Source};
    let dir = tempfile::tempdir().unwrap();
    let agent = agent(false);
    let task = task("t1");
    let chat = crate::chat::store::Conversation::new(CHAT.into(), None, None);
    for text in ["First", "Second"] {
        let messages = turn("web_search", json!({}), "[]", text);
        let run = run_with(&agent, &task, &messages, RunTrigger::Schedule);
        crate::chat::automation::activity_days::started(
            dir.path(),
            &chat,
            &run.id,
            Some(&agent),
            Some(&task.id),
        );
        assert_eq!(record(dir.path(), &run), Some(run.id));
    }
    let report = &reports(dir.path())[0];
    change(dir.path(), |h| {
        assert_eq!(h.events.len(), 2);
        for (i, event) in h.events.iter().enumerate() {
            let Source::Run {
                report: Some((id, version)),
                ..
            } = &event.source
            else {
                panic!("missing report")
            };
            assert_eq!(id, &report.id.to_string());
            assert_eq!(version, &report.versions[i].id.to_string());
        }
        ((), false)
    })
    .unwrap();
}

#[test]
fn a_rerun_adds_a_version_and_another_task_its_own_report() {
    let dir = tempfile::tempdir().unwrap();
    let agent = agent(false);
    let (t1, t2) = (task("t1"), task("t2"));
    let first = turn("web_search", json!({}), "[]", "Monday's news.");
    let second = turn("web_search", json!({}), "[]", "Tuesday's news.");
    record(
        dir.path(),
        &run_with(&agent, &t1, &first, RunTrigger::Schedule),
    );
    record(
        dir.path(),
        &run_with(&agent, &t1, &second, RunTrigger::Schedule),
    );
    let found = reports(dir.path());
    assert_eq!(found.len(), 1, "one report for the task");
    assert_eq!(found[0].versions.len(), 2);
    let message = found[0].versions[1].message.as_deref().unwrap();
    assert!(
        message.starts_with("Run ") && message.contains("(schedule)"),
        "{message}"
    );
    assert!(head_text(dir.path(), &found[0]).contains("Tuesday's news."));
    // The same content adds no version.
    record(
        dir.path(),
        &run_with(&agent, &t1, &second, RunTrigger::Schedule),
    );
    assert_eq!(reports(dir.path())[0].versions.len(), 2);

    record(
        dir.path(),
        &run_with(&agent, &t2, &first, RunTrigger::Schedule),
    );
    assert_eq!(reports(dir.path()).len(), 2, "another task, another report");
}

#[test]
fn a_routine_report_explains_the_missing_test() {
    let (agent, task) = (agent(false), task("t1"));
    let messages = [Message::assistant("Done.")];
    let mut run = run_with(&agent, &task, &messages, RunTrigger::Schedule);
    let problem = crate::chat::tasks::RunProblem::Unverified {
        reason: crate::chat::code::Unverified::NoTest,
    };
    run.problem = Some(&problem);
    let text = report(&run, &str::to_owned);
    assert!(text.contains("- **Status:** No test was run."));
    assert!(!text.contains("**Status:** Finished"));
}

#[test]
fn the_report_keeps_little() {
    let dir = tempfile::tempdir().unwrap();
    let agent = agent(false);
    let mut task = task("t1");
    task.prompt = "p".repeat(PROMPT_CHARS + 500);
    let long = "a".repeat(ANSWER_CHARS + 500);
    let messages = turn(
        "bash",
        json!({"command": "secret-input"}),
        "secret-output",
        &long,
    );
    let mut run = run_with(&agent, &task, &messages, RunTrigger::Schedule);
    run.finished = false;
    record(dir.path(), &run);
    let text = head_text(dir.path(), &reports(dir.path())[0]);
    assert!(!text.contains("secret-input") && !text.contains("secret-output"));
    assert!(!text.contains(&"p".repeat(PROMPT_CHARS + 1)));
    assert!(!text.contains(&"a".repeat(ANSWER_CHARS + 1)));
    assert!(text.contains("- **Status:** Did not finish"), "{text}");
}

#[test]
fn the_classification_is_the_agents_else_the_persons() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let mut agent = agent(false);
    let task = task("t1");
    let messages = turn("web_search", json!({}), "[]", "News.");

    // The person's default.
    assert_eq!(classification(d, &agent, false), Classification::Internal);
    privacy::save(
        d,
        &PrivacySettings {
            default_classification: Classification::Public,
            ..Default::default()
        },
    )
    .unwrap();
    record(d, &run_with(&agent, &task, &messages, RunTrigger::Manual));
    assert_eq!(reports(d)[0].classification, Classification::Public);

    // A chat that read confidential content keeps its results here.
    assert_eq!(
        classification(d, &agent, true),
        Classification::Confidential
    );

    // The agent's own, and the R5.10 gate keeps it from a cloud model.
    agent.results_classification = Some(Classification::Confidential);
    let other = self::task("t2");
    record(d, &run_with(&agent, &other, &messages, RunTrigger::Manual));
    let theirs = reports(d)
        .into_iter()
        .find(|e| {
            e.provenance
                .origin
                .as_ref()
                .unwrap()
                .agent_run
                .as_ref()
                .unwrap()
                .task_id
                .as_ref()
                .unwrap()
                .as_str()
                == "t2"
        })
        .unwrap();
    assert_eq!(theirs.classification, Classification::Confidential);
    assert!(!Gate::new(Reader::Cloud).admits(theirs.classification));
    assert!(Gate::new(Reader::Here).admits(theirs.classification));
    // Restricted stays restricted after a confidential chat.
    agent.results_classification = Some(Classification::Restricted);
    assert_eq!(classification(d, &agent, true), Classification::Restricted);
}

#[test]
fn files_are_kept_only_when_the_agent_keeps_them() {
    let dir = tempfile::tempdir().unwrap();
    let work = tempfile::tempdir().unwrap();
    let notes = work.path().join("notes.md");
    std::fs::write(&notes, "# Notes\n\nThree things.").unwrap();
    let reported = json!({ "path": notes.display().to_string(), "bytes_written": 22 }).to_string();
    let messages = turn(
        "filesystem__fs_write",
        json!({ "path": "notes.md", "content": "x" }),
        &reported,
        "Done.",
    );
    let task = task("t1");

    let off = agent(false);
    record(
        dir.path(),
        &run_with(&off, &task, &messages, RunTrigger::Manual),
    );
    assert_eq!(
        ArtifactStore::local(dir.path()).list().len(),
        1,
        "the report only"
    );

    let on = agent(true);
    record(
        dir.path(),
        &run_with(&on, &task, &messages, RunTrigger::Manual),
    );
    let all = ArtifactStore::local(dir.path()).list();
    let file = all
        .iter()
        .find(|e| e.title == "notes.md")
        .expect("the file is kept");
    assert_eq!(file.artifact_type, ArtifactType::Document);
    assert!(file.subtype.is_none());
    assert!(file.provenance.origin.as_ref().unwrap().agent_run.is_some());
    assert_eq!(head_text(dir.path(), file), "# Notes\n\nThree things.");

    // A rerun that changes the file adds a version to it.
    std::fs::write(&notes, "# Notes\n\nFour things.").unwrap();
    record(
        dir.path(),
        &run_with(&on, &task, &messages, RunTrigger::Manual),
    );
    let all = ArtifactStore::local(dir.path()).list();
    let kept: Vec<_> = all.iter().filter(|e| e.title == "notes.md").collect();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].versions.len(), 2);
}

#[test]
fn only_text_files_within_the_limits_are_kept() {
    let work = tempfile::tempdir().unwrap();
    let big = work.path().join("big.txt");
    std::fs::write(&big, vec![b'a'; (MAX_FILE_BYTES + 1) as usize]).unwrap();
    assert!(readable(&big).is_none());
    let binary = work.path().join("photo.png");
    std::fs::write(&binary, [0xff, 0xd8, 0xff, 0x00]).unwrap();
    assert!(readable(&binary).is_none());
    let csv = work.path().join("prices.csv");
    std::fs::write(&csv, "a,b\n1,2\n").unwrap();
    assert_eq!(readable(&csv).unwrap().1, "sheet");
    let py = work.path().join("fetch.py");
    std::fs::write(&py, "print(1)\n").unwrap();
    let (_, kind, language, _) = readable(&py).unwrap();
    assert_eq!((kind, language.as_deref()), ("code", Some("py")));

    // More than the limit of files: the first ones are kept.
    let mut messages = Vec::new();
    for i in 0..MAX_FILES + 3 {
        messages.extend(turn(
            "filesystem__fs_write",
            json!({ "path": format!("/tmp/f{i}.md") }),
            "not json",
            "ok",
        ));
    }
    let files = written_files(&messages);
    assert_eq!(files.len(), MAX_FILES);
    assert_eq!(files[0], PathBuf::from("/tmp/f0.md"));
    // A relative path with no reported path is not guessed.
    let relative = turn(
        "filesystem__fs_write",
        json!({ "path": "notes.md" }),
        "not json",
        "ok",
    );
    assert!(written_files(&relative).is_empty());
}

/// A scheduled run has no window, yet its report reads in the interface's language: the one the
/// window last asked its translations in.
#[test]
fn a_scheduled_run_reports_in_the_interface_language() {
    let dir = tempfile::tempdir().unwrap();
    crate::chat::ui_language::remember_shown(dir.path(), "pt");
    let (agent, task) = (agent(false), task("t1"));
    let messages = vec![
        Message::user("Summarise today's news."),
        Message::assistant("Three things happened."),
    ];
    record(
        dir.path(),
        &run_with(&agent, &task, &messages, RunTrigger::Schedule),
    );

    let text = head_text(dir.path(), &reports(dir.path())[0]);
    for line in [
        "- **Agente:** Notícias",
        "- **Iniciado por:** o agendamento da rotina",
        "- **Estado:** Terminou",
        "## O que lhe foi pedido",
        "## Ferramentas que usou",
        "Nenhuma.",
        "## Resultado",
    ] {
        assert!(text.contains(line), "{line} missing from:\n{text}");
    }
    assert!(!text.contains("What it was asked"), "{text}");

    // Back in English, the next run's report is too.
    crate::chat::ui_language::remember_shown(dir.path(), "");
    record(
        dir.path(),
        &run_with(&agent, &task, &messages, RunTrigger::Schedule),
    );
    let text = head_text(dir.path(), &reports(dir.path())[0]);
    assert!(text.contains("- **Started by:** its schedule"), "{text}");
}

/// Change `automatic-scope`: what nobody could approve is said in the report, with what to do,
/// whatever the model answered.
#[test]
fn the_report_says_what_the_run_left_out() {
    use crate::chat::scheduled_runs::StepLeftOut;
    let dir = tempfile::tempdir().unwrap();
    let (agent, task) = (agent(false), task("t1"));
    let messages = turn("bash__run", json!({"command": "ls"}), "ok", "Published.");
    let problem = crate::chat::tasks::with_left_out(None, &[StepLeftOut::Publish], &[]);
    let run = Run {
        left_out: &[StepLeftOut::Publish],
        problem: problem.as_ref(),
        ..run_with(&agent, &task, &messages, RunTrigger::Schedule)
    };
    record(dir.path(), &run);
    let text = head_text(dir.path(), &reports(dir.path())[0]);
    let said = "It did not publish your work: a routine may not do that by itself. Choose \
        “Pause and notify me” in the routine to approve it while it runs.";
    assert!(
        text.contains(&format!("## What it did not do\n\n- {said}")),
        "{text}"
    );
    assert!(text.contains(&format!("- **Status:** {said}")), "{text}");
    let quiet = tempfile::tempdir().unwrap();
    let run = run_with(&agent, &task, &messages, RunTrigger::Schedule);
    record(quiet.path(), &run);
    let text = head_text(quiet.path(), &reports(quiet.path())[0]);
    assert!(!text.contains("What it did not do"), "{text}");
}

/// Change `agent-computer-ux`: the sites a run skipped are listed in its report, with what to do.
#[test]
fn the_report_lists_the_sites_a_run_skipped() {
    let dir = tempfile::tempdir().unwrap();
    let (agent, task) = (agent(false), task("t1"));
    let messages = turn("computer", json!({"action": "screenshot"}), "ok", "Done.");
    let skipped = vec!["news.example".to_string(), "cdn.example".to_string()];
    let run = Run {
        skipped_sites: &skipped,
        ..run_with(&agent, &task, &messages, RunTrigger::Schedule)
    };
    record(dir.path(), &run);
    let text = head_text(dir.path(), &reports(dir.path())[0]);
    assert!(text.contains("## Sites it did not open"), "{text}");
    assert!(text.contains("- `news.example`\n- `cdn.example`"), "{text}");
    assert!(text.contains("Allow them on the agent's page"), "{text}");
    // A run that skipped nothing has no such section.
    let quiet = tempfile::tempdir().unwrap();
    record(
        quiet.path(),
        &run_with(&agent, &task, &messages, RunTrigger::Schedule),
    );
    let text = head_text(quiet.path(), &reports(quiet.path())[0]);
    assert!(!text.contains("Sites it did not open"), "{text}");
}
