//! Both surfaces must settle a request exactly once, with no lasting grant.
use super::*;
use crate::chat::audit;
use crate::chat::live_runs::{read_run, terminal_recorder, Kind};

fn tool() -> ChatTool {
    ChatTool {
        name: "files__edit".into(),
        tool_name: "edit".into(),
        connector_id: Some("files".into()),
        description: String::new(),
        parameters: Value::Null,
        read_only: false,
    }
}

#[tokio::test]
async fn simultaneous_terminal_and_window_answers_have_one_winner() {
    let (_stop, cancel) = watch::channel(false);
    let q = Questions::new(None, "chat", None, Duration::from_secs(5), cancel);
    let (tx, rx) = oneshot::channel();
    *q.pending.lock().unwrap() = Some(Pending {
        id: "one".into(),
        tx,
        deadline: Instant::now() + q.wait,
    });
    assert!(!q.answer("unknown", true, false));
    let start = std::sync::Barrier::new(2);
    let (app, terminal) = std::thread::scope(|scope| {
        let app = scope.spawn(|| {
            start.wait();
            q.answer("one", true, false)
        });
        start.wait();
        let terminal = q.deliver(
            "one",
            Answer {
                who: Who::Terminal,
                yes: false,
                always: false,
            },
        );
        (app.join().unwrap(), terminal)
    });
    assert_ne!(app, terminal);
    assert_eq!(rx.await.unwrap().yes, app);
    assert!(!q.answer("one", true, false));
}

#[tokio::test]
async fn terminal_settlement_is_audited_once_and_a_late_app_answer_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let rec = terminal_recorder(dir.path(), Kind::Code, String::new(), "test", "chat").unwrap();
    let (_stop, cancel) = watch::channel(false);
    let q = Questions::new(
        Some(dir.path().into()),
        "chat",
        Some(rec.clone()),
        Duration::from_secs(5),
        cancel,
    );
    let tool = tool();
    let why = Why::default();
    let terminal = async {
        tokio::task::yield_now().await;
        let card = read_run(rec.dir()).unwrap().waiting.unwrap();
        let id = card["requestId"].as_str().unwrap();
        assert!(q.deliver(
            id,
            Answer {
                who: Who::Terminal,
                yes: false,
                always: false
            }
        ));
        assert!(!q.answer(id, true, true));
    };
    let (decision, ()) = tokio::join!(biased; q.ask(&tool,&Value::Null,&why),terminal);
    assert_eq!(decision, ApprovalDecision::Deny);
    let run = read_run(rec.dir()).unwrap();
    assert!(run.waiting.is_none());
    assert_eq!(run.decided_by, Some(DecisionSource::Terminal));
    let entries = audit::entries(dir.path(), None);
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].channel, Some(audit::Channel::Terminal));
    assert_eq!(entries[0].outcome, audit::Outcome::Denied);
}

#[tokio::test]
async fn confidential_terminal_denials_keep_only_digests_even_before_the_chat_is_saved() {
    use crate::chat::live_runs::{read_events, EVENTS_FILE};

    for saved in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let mut chat = crate::chat::store::Conversation::new("chat".into(), None, None);
        chat.confidential = saved;
        crate::chat::store::save_conversation(dir.path(), &chat).unwrap();
        let rec = terminal_recorder(dir.path(), Kind::Chat, String::new(), "test", "chat").unwrap();
        let (_stop, cancel) = watch::channel(false);
        let q = Questions::new(
            Some(dir.path().into()),
            "chat",
            Some(rec.clone()),
            Duration::from_secs(5),
            cancel,
        );
        let why = Why {
            confidential: !saved,
            reasons: vec!["private explanation"],
            ..Why::default()
        };
        let tool = ChatTool {
            name: "memory_search".into(),
            tool_name: "memory_search".into(),
            ..tool()
        };
        let input = json!({"query": "private query"});
        let ask = q.ask_with_prompt(
            &tool,
            &input,
            &why,
            Some(|_, arguments, reason| {
                assert!(arguments.contains("private query"));
                assert_eq!(reason, "private explanation");
            }),
        );
        let deny = async {
            let id = q.pending.lock().unwrap().as_ref().unwrap().id.clone();
            assert!(read_run(rec.dir()).unwrap().waiting.is_none());
            assert!(q.deliver(
                &id,
                Answer {
                    who: Who::Terminal,
                    yes: false,
                    always: false
                }
            ));
        };
        let (decision, ()) = tokio::join!(biased; ask, deny);
        assert_eq!(decision, ApprovalDecision::Deny);
        let entries = audit::entries(dir.path(), None);
        assert_eq!(entries.len(), 1);
        let entry = &entries[0];
        assert_eq!(entry.kind, audit::Kind::Approval);
        assert_eq!(entry.outcome, audit::Outcome::Denied);
        assert_eq!(entry.channel, Some(audit::Channel::Terminal));
        assert!(entry.arguments.contains(&audit::sha256(input.to_string())));
        assert!(entry.detail.contains(&audit::sha256("private explanation")));
        assert!(!audit::to_jsonl(dir.path(), None).contains("private"));
        let (events, _) = read_events(&rec.dir().join(EVENTS_FILE), 0);
        assert!(events
            .iter()
            .all(|line| line.event["type"] != "approval_requested"));
    }
}

#[tokio::test]
async fn confidential_arguments_never_reach_the_registry() {
    let dir = tempfile::tempdir().unwrap();
    let mut chat = crate::chat::store::Conversation::new("chat".into(), None, None);
    chat.confidential = true;
    crate::chat::store::save_conversation(dir.path(), &chat).unwrap();
    let rec = terminal_recorder(dir.path(), Kind::Chat, String::new(), "test", "chat").unwrap();
    let (_stop, cancel) = watch::channel(false);
    let q = Questions::new(
        Some(dir.path().into()),
        "chat",
        Some(rec.clone()),
        Duration::from_millis(5),
        cancel,
    );
    assert_eq!(
        q.ask(&tool(), &json!({"text":"private draft"}), &Why::default())
            .await,
        ApprovalDecision::Deny
    );
    for file in [super::super::RUN_FILE, super::super::EVENTS_FILE] {
        assert!(!std::fs::read_to_string(rec.dir().join(file))
            .unwrap()
            .contains("private draft"));
    }
}

#[tokio::test]
async fn always_is_local_and_never_skips_a_mandatory_card() {
    let dir = tempfile::tempdir().unwrap();
    let rec = terminal_recorder(dir.path(), Kind::Chat, String::new(), "test", "chat").unwrap();
    let (_stop, cancel) = watch::channel(false);
    let q = Questions::new(
        None,
        "chat",
        Some(rec.clone()),
        Duration::from_secs(5),
        cancel.clone(),
    );
    let tool = tool();
    let why = Why::default();
    let answer = async {
        tokio::task::yield_now().await;
        let run = read_run(rec.dir()).unwrap();
        let card = run.waiting.unwrap();
        let id = card["requestId"].as_str().unwrap();
        assert_eq!(id.len(), 32);
        assert!(q.answer(id, true, true));
    };
    let (decision, ()) = tokio::join!(biased; q.ask(&tool,&Value::Null,&why),answer);
    assert_eq!(decision, ApprovalDecision::Once);
    assert_eq!(
        read_run(rec.dir()).unwrap().decided_by,
        Some(DecisionSource::App)
    );
    assert_eq!(
        q.ask(&tool, &Value::Null, &why).await,
        ApprovalDecision::Once
    );
    let mandatory = Why {
        reasons: vec!["always ask"],
        lasting: true,
        ..Why::default()
    };
    let decline = async {
        tokio::task::yield_now().await;
        let card = read_run(rec.dir()).unwrap().waiting.unwrap();
        assert_eq!(card["repeatable"], false);
        assert!(q.answer(card["requestId"].as_str().unwrap(), false, false));
    };
    let (decision, ()) = tokio::join!(biased; q.ask(&tool,&Value::Null,&mandatory),decline);
    assert_eq!(decision, ApprovalDecision::Deny);
    let next = Questions::new(
        None,
        "chat",
        Some(rec.clone()),
        Duration::from_millis(5),
        cancel,
    );
    assert_eq!(
        next.ask(&tool, &Value::Null, &why).await,
        ApprovalDecision::Deny
    );
    let run = read_run(rec.dir()).unwrap();
    assert!(run.waiting.is_none());
    assert_eq!(run.decided_by, Some(DecisionSource::Clock));
}
