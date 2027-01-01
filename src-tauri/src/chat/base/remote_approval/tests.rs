//! Tokens, the first decision, what a card may tell, and what stays in the app.

use super::*;
use crate::chat::audit::Channel;
use serde_json::json;

/// A courier that keeps what it was told.
#[derive(Default)]
struct Recording {
    offered: Mutex<Vec<Card>>,
    settled: Mutex<Vec<(String, Settled)>>,
}

impl Courier for Recording {
    fn offer(&self, card: Card) {
        self.offered.lock().unwrap().push(card);
    }
    fn settle(&self, request_id: &str, settled: Settled) {
        self.settled
            .lock()
            .unwrap()
            .push((request_id.to_string(), settled));
    }
}

fn tool(name: &str) -> ChatTool {
    ChatTool {
        name: format!("files__{name}"),
        description: String::new(),
        parameters: Value::Null,
        connector_id: Some("files".into()),
        tool_name: name.into(),
        read_only: false,
    }
}

fn card(request_id: &str) -> Card {
    Card {
        request_id: request_id.into(),
        agent: Some("Researcher".into()),
        task: None,
        action: "write_file (files)".into(),
        confidential: false,
        computer: None,
        irreversible: false,
        reasons: Vec::new(),
        isolated: false,
        more_in_app: false,
        notes: Vec::new(),
        pushes: None,
        unsaid: false,
        asked: None,
    }
}

/// A remote with a recording courier, an approval waiting in chat `c1` and offered.
fn waiting() -> (
    Remote,
    Arc<Recording>,
    PendingApprovals,
    String,
    tokio::sync::oneshot::Receiver<ApprovalDecision>,
) {
    let remote = Remote::default();
    let courier = Arc::new(Recording::default());
    remote.set_courier(Some(courier.clone()));
    let approvals = PendingApprovals::default();
    let (id, rx) = approvals.register(Some("c1"));
    remote.offer(Some("c1"), || card(&id));
    (remote, courier, approvals, id, rx)
}

#[test]
fn nothing_is_offered_without_a_messenger() {
    let remote = Remote::default();
    let mut built = false;
    remote.offer(None, || {
        built = true;
        card("approval-1")
    });
    assert!(!built, "the card is not even built");
    assert_eq!(remote.issue("approval-1", "7"), None);
}

#[test]
fn a_press_decides_once_and_a_replay_is_refused() {
    let (remote, courier, approvals, id, mut rx) = waiting();
    assert_eq!(courier.offered.lock().unwrap().len(), 1);
    let (approve, refuse) = remote.issue(&id, "7").unwrap();
    assert_eq!(approve.len(), 32);
    assert_ne!(approve, refuse);

    assert_eq!(
        remote.answer(&approvals, &approve, "7", Channel::Telegram),
        Reply::Decided { approve: true }
    );
    assert_eq!(rx.try_recv().unwrap(), ApprovalDecision::Once);
    // The same press again, and the other button: both spent.
    assert_eq!(
        remote.answer(&approvals, &approve, "7", Channel::Telegram),
        Reply::NotWaiting
    );
    assert_eq!(
        remote.answer(&approvals, &refuse, "7", Channel::Telegram),
        Reply::NotWaiting
    );
    let who = remote.settle(&id, ApprovalDecision::Once, false);
    assert_eq!(
        who,
        Some(Messenger {
            channel: Channel::Telegram,
            chat: "7".into()
        })
    );
    assert_eq!(
        courier.settled.lock().unwrap().as_slice(),
        [(id, Settled::ApprovedThere)]
    );
}

#[test]
fn a_forged_or_foreign_token_changes_nothing() {
    let (remote, _courier, approvals, id, mut rx) = waiting();
    let (approve, _) = remote.issue(&id, "7").unwrap();
    let forged = "0".repeat(32);
    assert_eq!(
        remote.answer(&approvals, &forged, "7", Channel::Telegram),
        Reply::NotWaiting
    );
    // Another chat holding the real token: refused, and the token still works for its own chat.
    assert_eq!(
        remote.answer(&approvals, &approve, "8", Channel::Telegram),
        Reply::WrongChat
    );
    assert!(rx.try_recv().is_err(), "still waiting");
    assert_eq!(
        remote.answer(&approvals, &approve, "7", Channel::Telegram),
        Reply::Decided { approve: true }
    );
}

#[test]
fn the_first_decision_wins_from_the_app() {
    let (remote, courier, approvals, id, mut rx) = waiting();
    let (_, refuse) = remote.issue(&id, "7").unwrap();
    // The person approves on the app's card first.
    assert_eq!(
        approvals.respond(&id, Some("c1"), ApprovalDecision::Once),
        Answer::Delivered
    );
    assert_eq!(
        remote.answer(&approvals, &refuse, "7", Channel::Telegram),
        Reply::NotWaiting
    );
    assert_eq!(rx.try_recv().unwrap(), ApprovalDecision::Once);
    assert_eq!(remote.settle(&id, ApprovalDecision::Once, false), None);
    assert_eq!(
        courier.settled.lock().unwrap().as_slice(),
        [(id.clone(), Settled::ApprovedInApp)]
    );
    // Settled: no more tokens for it.
    assert_eq!(remote.issue(&id, "7"), None);
}

#[test]
fn the_first_decision_wins_from_the_messenger() {
    let (remote, _courier, approvals, id, mut rx) = waiting();
    let (_, refuse) = remote.issue(&id, "7").unwrap();
    assert_eq!(
        remote.answer(&approvals, &refuse, "7", Channel::Telegram),
        Reply::Decided { approve: false }
    );
    // The app's card pressed after: nothing waits for it any more.
    assert_eq!(
        approvals.respond(&id, Some("c1"), ApprovalDecision::Once),
        Answer::Unknown
    );
    assert_eq!(rx.try_recv().unwrap(), ApprovalDecision::Deny);
}

#[test]
fn a_card_nobody_answered_expires() {
    let (remote, courier, _approvals, id, _rx) = waiting();
    let (approve, _) = remote.issue(&id, "7").unwrap();
    assert_eq!(remote.settle(&id, ApprovalDecision::Deny, true), None);
    assert_eq!(
        courier.settled.lock().unwrap().as_slice(),
        [(id, Settled::Expired)]
    );
    assert_eq!(
        remote.answer(
            &PendingApprovals::default(),
            &approve,
            "7",
            Channel::Telegram
        ),
        Reply::NotWaiting
    );
}

#[test]
fn irreversible_and_always_asking_calls_stay_in_the_app() {
    let why = Why::default();
    assert!(!irreversible(
        &tool("write_file"),
        &json!({ "path": "a.txt" }),
        &why
    ));
    assert!(irreversible(&tool("delete_file"), &json!({}), &why));
    assert!(irreversible(&tool("send_email"), &json!({}), &why));
    assert!(irreversible(&tool("pay_invoice"), &json!({}), &why));
    assert!(irreversible(
        &tool("run"),
        &json!({ "command": "git push --force" }),
        &why
    ));
    // R6.4: a screen action marked irreversible inside the agent's machine.
    assert!(irreversible(
        &tool("computer"),
        &json!({ "action": "click", "intent": "submit the form", "irreversible": true }),
        &why
    ));
    let always = Why {
        reasons: vec![cortex_kernel::approval::PROTECTED],
        lasting: true,
        ..Why::default()
    };
    assert!(irreversible(&tool("write_file"), &json!({}), &always));
    // What runs on the person's computer is read in the app, though it can be undone.
    let here = Why {
        lasting: false,
        reasons: vec![cortex_kernel::approval::OUTSIDE_SANDBOX],
        ..always.clone()
    };
    assert!(irreversible(&tool("run"), &json!({}), &here));
    let chat = Why {
        chat: true,
        ..Why::default()
    };
    assert!(irreversible(&tool("write_file"), &json!({}), &chat));
    // Any other reason can be answered from anywhere.
    let elsewhere = Why {
        lasting: false,
        ..always
    };
    assert!(!irreversible(&tool("write_file"), &json!({}), &elsewhere));
    let decisor = |level| Why {
        decisor: Some(level),
        ..Why::default()
    };
    assert!(irreversible(
        &tool("write_file"),
        &json!({}),
        &decisor(RiskLevel::Destructive)
    ));
    assert!(!irreversible(
        &tool("write_file"),
        &json!({}),
        &decisor(RiskLevel::Beyond)
    ));
}

#[test]
fn a_card_never_holds_the_arguments_and_a_confidential_chat_holds_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let mut chat = crate::chat::store::Conversation::new("c1".into(), None, None);
    chat.title = "Quarterly salaries".into();
    crate::chat::store::save_conversation(dir.path(), &chat).unwrap();
    let input = json!({ "path": "notes.txt", "content": "sk-ant-api03-SECRETSECRETSECRET" });
    let why = Why {
        agent: Some("Researcher".into()),
        ..Why::default()
    };
    let open = Card::of(
        Some(dir.path()),
        "approval-1",
        &tool("write_file"),
        &input,
        &why,
        Some("c1"),
    );
    assert_eq!(open.task.as_deref(), Some("Quarterly salaries"));
    assert_eq!(open.action, "write_file (files)");
    assert!(open.computer.is_none() && !open.irreversible);
    let here = cortex_kernel::approval::OUTSIDE_SANDBOX;
    let again = cortex_kernel::approval::decide::Reason::ReadOutside
        .why()
        .unwrap();
    for (reasons, chat, says) in [
        (vec![here], false, OnComputer::Command),
        (vec![again, here], false, OnComputer::AfterReading),
        (vec![here], true, OnComputer::Chat),
        (vec![], true, OnComputer::Chat),
    ] {
        let here = Why {
            reasons,
            chat,
            ..why.clone()
        };
        let (dir_of, call) = (Some(dir.path()), tool("run"));
        let here = Card::of(dir_of, "approval-1", &call, &input, &here, Some("c1"));
        assert!(here.computer == Some(says) && !here.irreversible);
    }
    assert!(!format!("{open:?}").contains("SECRET"));
    assert!(!format!("{open:?}").contains("notes.txt"));

    // A key pasted into the first message, which titles the chat until a title is made.
    chat.title = "Use sk-ant-api03-SECRETSECRETSECRET to call it".into();
    crate::chat::store::save_conversation(dir.path(), &chat).unwrap();
    let pasted = Card::of(
        Some(dir.path()),
        "approval-1",
        &tool("write_file"),
        &input,
        &why,
        Some("c1"),
    );
    assert!(!pasted.task.unwrap().contains("SECRET"));

    chat.confidential = true;
    crate::chat::store::save_conversation(dir.path(), &chat).unwrap();
    let closed = Card::of(
        Some(dir.path()),
        "approval-1",
        &tool("write_file"),
        &input,
        &why,
        Some("c1"),
    );
    assert!(closed.confidential);
    assert_eq!((closed.task, closed.action.as_str()), (None, ""));
    // Nor whether it pushes, and where.
    for to in [vec!["https://h.invalid/x.git".to_string()], Vec::new()] {
        let why = Why {
            pushes: Some(to),
            ..why.clone()
        };
        let (dir_of, call) = (Some(dir.path()), tool("run"));
        let card = Card::of(dir_of, "approval-1", &call, &input, &why, Some("c1"));
        assert_eq!(card.pushes, None);
    }
    assert_eq!(closed.agent.as_deref(), Some("Researcher"));
}
