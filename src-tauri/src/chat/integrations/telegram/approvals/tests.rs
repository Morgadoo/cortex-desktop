//! Approving from Telegram against a fake Bot API: what the message says, who may press, the
//! first decision, and the edit once the card is settled.

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;

use super::*;
use crate::tools::registry::ApprovalDecision;

/// A fake Bot API: keeps every call (method, body) and answers each with a new message id.
struct FakeBot {
    base: String,
    calls: Arc<Mutex<Vec<(String, Value)>>>,
}

impl FakeBot {
    async fn start() -> FakeBot {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let next = Arc::new(AtomicI64::new(100));
        let kept = calls.clone();
        let app = axum::Router::new().route(
            "/{bot}/{method}",
            axum::routing::post(
                move |axum::extract::Path((bot, method)): axum::extract::Path<(String, String)>,
                      axum::Json(body): axum::Json<Value>| {
                    let (kept, next) = (kept.clone(), next.clone());
                    async move {
                        assert_eq!(bot, "botTEST-TOKEN");
                        kept.lock().unwrap().push((method, body));
                        let id = next.fetch_add(1, Ordering::SeqCst);
                        axum::Json(json!({ "ok": true, "result": { "message_id": id } }))
                    }
                },
            ),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        FakeBot { base, calls }
    }

    fn api(&self) -> Api {
        Api {
            base: self.base.clone(),
            token: "TEST-TOKEN".into(),
        }
    }

    fn calls(&self, method: &str) -> Vec<Value> {
        self.calls
            .lock()
            .unwrap()
            .iter()
            .filter(|(m, _)| m == method)
            .map(|(_, b)| b.clone())
            .collect()
    }
}

/// A courier that does nothing: the tests deliver by hand.
struct Quiet;
impl remote_approval::Courier for Quiet {
    fn offer(&self, _: Card) {}
    fn settle(&self, _: &str, _: Settled) {}
}

fn english(text: &str) -> String {
    text.to_string()
}

fn settings(paired: &[i64]) -> Settings {
    Settings {
        approvals: true,
        paired: paired.to_vec(),
        ..Settings::default()
    }
}

fn card(request_id: &str, irreversible: bool) -> Card {
    Card {
        request_id: request_id.into(),
        agent: Some("Researcher".into()),
        task: Some("Tidy the notes".into()),
        action: "write_file (files)".into(),
        confidential: false,
        computer: None,
        irreversible,
        reasons: Vec::new(),
        isolated: false,
        more_in_app: false,
        notes: Vec::new(),
        unsaid: false,
        asked: None,
    }
}

/// A waiting approval in chat `c1`, offered to the remote.
fn waiting(
    remote: &Remote,
    approvals: &PendingApprovals,
    irreversible: bool,
) -> (Card, tokio::sync::oneshot::Receiver<ApprovalDecision>) {
    remote.set_courier(Some(Arc::new(Quiet)));
    let (id, rx) = approvals.register(Some("c1"));
    let card = card(&id, irreversible);
    remote.offer(Some("c1"), || card.clone());
    (card, rx)
}

/// The two buttons' tokens of a sent message.
fn buttons(body: &Value) -> (String, String) {
    let row = &body["reply_markup"]["inline_keyboard"][0];
    (
        row[0]["callback_data"].as_str().unwrap().to_string(),
        row[1]["callback_data"].as_str().unwrap().to_string(),
    )
}

/// A press of `data` by user `from` in chat `chat`.
fn press_by(from: i64, chat: i64, data: &str) -> Value {
    json!({ "id": "cb1", "from": { "id": from }, "message": { "chat": { "id": chat } }, "data": data })
}

#[tokio::test]
async fn approve_from_the_phone_and_the_message_follows() {
    let bot = FakeBot::start().await;
    let (remote, approvals, sent) = (
        Remote::default(),
        PendingApprovals::default(),
        Sent::default(),
    );
    let (card, mut rx) = waiting(&remote, &approvals, false);
    let s = settings(&[7]);
    deliver(&bot.api(), &remote, &sent, &s, &card, false, &english).await;

    let messages = bot.calls("sendMessage");
    assert_eq!(messages.len(), 1);
    let text = messages[0]["text"].as_str().unwrap();
    assert!(text.contains("Researcher needs your approval."), "{text}");
    assert!(text.contains("write_file (files)") && text.contains("Tidy the notes"));
    assert_eq!(messages[0]["chat_id"], 7);
    let (approve, _) = buttons(&messages[0]);

    // A stranger, a forged token and another chat are all refused.
    assert_eq!(
        press(&remote, &approvals, &s, false, &press_by(9, 9, &approve)),
        Reply::WrongChat
    );
    assert_eq!(
        press(&remote, &approvals, &s, false, &press_by(7, 9, &approve)),
        Reply::WrongChat
    );
    assert_eq!(
        press(
            &remote,
            &approvals,
            &s,
            false,
            &press_by(7, 7, &"f".repeat(32))
        ),
        Reply::NotWaiting
    );
    assert!(rx.try_recv().is_err());

    assert_eq!(
        press(&remote, &approvals, &s, false, &press_by(7, 7, &approve)),
        Reply::Decided { approve: true }
    );
    assert_eq!(rx.try_recv().unwrap(), ApprovalDecision::Once);
    // A replay of the same press.
    assert_eq!(
        press(&remote, &approvals, &s, false, &press_by(7, 7, &approve)),
        Reply::NotWaiting
    );

    // The waiting side settles; the message is edited and its buttons removed.
    let who = remote.settle(&card.request_id, ApprovalDecision::Once, false);
    assert_eq!(who.unwrap().chat, "7");
    let messages = sent.settle(&card.request_id, Settled::ApprovedThere);
    edit(&bot.api(), &messages, Settled::ApprovedThere, &english).await;
    let edits = bot.calls("editMessageText");
    assert_eq!(edits.len(), 1);
    assert_eq!(edits[0]["message_id"], 100);
    assert!(edits[0]["text"]
        .as_str()
        .unwrap()
        .ends_with("✅ Approved here."));
    assert!(edits[0].get("reply_markup").is_none());
}

#[tokio::test]
async fn the_app_answers_first_and_the_message_says_so() {
    let bot = FakeBot::start().await;
    let (remote, approvals, sent) = (
        Remote::default(),
        PendingApprovals::default(),
        Sent::default(),
    );
    let (card, _rx) = waiting(&remote, &approvals, false);
    let s = settings(&[7]);
    deliver(&bot.api(), &remote, &sent, &s, &card, false, &english).await;
    let (_, refuse) = buttons(&bot.calls("sendMessage")[0]);

    approvals.respond(&card.request_id, Some("c1"), ApprovalDecision::Once);
    assert_eq!(
        press(&remote, &approvals, &s, false, &press_by(7, 7, &refuse)),
        Reply::NotWaiting
    );
    assert_eq!(
        remote.settle(&card.request_id, ApprovalDecision::Once, false),
        None
    );
    let messages = sent.settle(&card.request_id, Settled::ApprovedInApp);
    edit(&bot.api(), &messages, Settled::ApprovedInApp, &english).await;
    let edits = bot.calls("editMessageText");
    assert!(edits[0]["text"]
        .as_str()
        .unwrap()
        .ends_with("✅ Approved in the app."));
}

#[tokio::test]
async fn a_message_sent_after_its_card_settled_is_edited_at_once() {
    let bot = FakeBot::start().await;
    let (remote, approvals, sent) = (
        Remote::default(),
        PendingApprovals::default(),
        Sent::default(),
    );
    let (card, _rx) = waiting(&remote, &approvals, false);
    // Expired before the send began: no buttons can be issued, and the message is closed.
    remote.settle(&card.request_id, ApprovalDecision::Deny, true);
    sent.settle(&card.request_id, Settled::Expired);
    deliver(
        &bot.api(),
        &remote,
        &sent,
        &settings(&[7]),
        &card,
        false,
        &english,
    )
    .await;
    assert!(bot.calls("sendMessage")[0].get("reply_markup").is_none());
    let edits = bot.calls("editMessageText");
    assert!(edits[0]["text"]
        .as_str()
        .unwrap()
        .ends_with("⌛ Expired: nobody answered in time."));
}

#[tokio::test]
async fn irreversible_calls_get_no_buttons_unless_allowed() {
    let bot = FakeBot::start().await;
    let (remote, approvals, sent) = (
        Remote::default(),
        PendingApprovals::default(),
        Sent::default(),
    );
    let (card, _rx) = waiting(&remote, &approvals, true);
    deliver(
        &bot.api(),
        &remote,
        &sent,
        &settings(&[7]),
        &card,
        false,
        &english,
    )
    .await;
    let first = &bot.calls("sendMessage")[0];
    assert!(first.get("reply_markup").is_none());
    assert!(first["text"]
        .as_str()
        .unwrap()
        .contains("This cannot be undone: open the app to approve it."));

    let allowed = Settings {
        approve_irreversible: true,
        ..settings(&[7])
    };
    // The app's own card says nothing of what the call would do, so it stays in the app.
    deliver(&bot.api(), &remote, &sent, &allowed, &card, false, &english).await;
    let second = &bot.calls("sendMessage")[1];
    assert!(second.get("reply_markup").is_none());
    let shown = asked(&card.request_id, &json!({ "to": "ana@example.com" }));
    deliver(
        &bot.api(),
        &remote,
        &sent,
        &allowed,
        &shown,
        false,
        &english,
    )
    .await;
    let third = &bot.calls("sendMessage")[2];
    assert!(third.get("reply_markup").is_some());
}

#[tokio::test]
async fn a_command_on_the_computer_says_so_and_is_approved_in_the_app() {
    let bot = FakeBot::start().await;
    let (remote, approvals, sent) = (
        Remote::default(),
        PendingApprovals::default(),
        Sent::default(),
    );
    let undone = "\nThis cannot be undone: open the app to approve it.";
    let open = "\nOpen the app to approve it.";
    for (what, says, irreversible, ends) in [
        (OnComputer::Command, "runs on your computer", false, open),
        (OnComputer::Command, "runs on your computer", true, undone),
        (
            OnComputer::Chat,
            "change files and run commands",
            false,
            open,
        ),
        (
            OnComputer::AfterReading,
            "content from outside",
            false,
            open,
        ),
    ] {
        let (card, _rx) = waiting(&remote, &approvals, irreversible);
        let card = Card {
            computer: Some(what),
            ..card
        };
        let s = settings(&[7]);
        deliver(&bot.api(), &remote, &sent, &s, &card, false, &english).await;
        let calls = bot.calls("sendMessage");
        let message = calls.last().unwrap();
        assert!(message.get("reply_markup").is_none());
        let text = message["text"].as_str().unwrap();
        assert!(text.contains(says) && text.ends_with(ends), "{text}");
        // Nothing of the command itself in a chat that is confidential.
        let closed = super::message(
            &Card {
                confidential: true,
                ..card
            },
            false,
            false,
            &english,
        );
        assert!(!closed.contains("computer"), "{closed}");
    }
}

#[tokio::test]
async fn confidential_chats_and_privado_say_only_who_asks() {
    let bot = FakeBot::start().await;
    let (remote, approvals, sent) = (
        Remote::default(),
        PendingApprovals::default(),
        Sent::default(),
    );
    let (open, _rx) = waiting(&remote, &approvals, false);
    let secret = "sk-ant-api03-SECRETSECRETSECRET";
    // What a confidential card holds (see `Card::of`), and an open card under Privado.
    let closed = Card {
        task: None,
        action: String::new(),
        confidential: true,
        ..open.clone()
    };
    deliver(
        &bot.api(),
        &remote,
        &sent,
        &settings(&[7]),
        &closed,
        false,
        &english,
    )
    .await;
    deliver(
        &bot.api(),
        &remote,
        &sent,
        &settings(&[7]),
        &open,
        true,
        &english,
    )
    .await;
    for body in bot.calls("sendMessage") {
        assert_eq!(
            body["text"],
            "Researcher needs your approval. Open the app to see what it wants to do."
        );
        assert!(body.get("reply_markup").is_none());
        assert!(!body.to_string().contains(secret));
        assert!(!body.to_string().contains("Tidy the notes"));
    }
}

#[tokio::test]
async fn nothing_reaches_the_bot_without_a_paired_account() {
    let bot = FakeBot::start().await;
    let (remote, approvals, sent) = (
        Remote::default(),
        PendingApprovals::default(),
        Sent::default(),
    );
    let (card, _rx) = waiting(&remote, &approvals, false);
    deliver(
        &bot.api(),
        &remote,
        &sent,
        &settings(&[]),
        &card,
        false,
        &english,
    )
    .await;
    assert!(bot.calls("sendMessage").is_empty());
}

#[test]
fn every_settled_card_has_its_line() {
    for (settled, line) in [
        (Settled::ApprovedInApp, "✅ Approved in the app."),
        (Settled::RefusedInApp, "❌ Refused in the app."),
        (Settled::ApprovedThere, "✅ Approved here."),
        (Settled::RefusedThere, "❌ Refused here."),
        (Settled::Expired, "⌛ Expired: nobody answered in time."),
    ] {
        assert_eq!(settled_line(settled, &english), line);
    }
}

/// A card of a turn that a message from chat 7 started, for a call with `input`.
fn asked(request_id: &str, input: &Value) -> Card {
    let runs = crate::chat::scheduled_runs::ScheduledRuns::default();
    let message = crate::chat::scheduled_runs::Message {
        ask_in: Some("7".into()),
        ..Default::default()
    };
    runs.begin_message("c1", message);
    let why = crate::chat::approval::Why {
        reasons: vec!["it sends something to other people or services"],
        ..Default::default()
    };
    card(request_id, true).asked_in(&runs, Some("c1"), input, &why)
}

/// Who asked from the phone answers there, seeing all that would be sent. Another linked account
/// hears nothing of it.
#[tokio::test]
async fn a_step_asked_from_the_phone_is_shown_whole_in_that_chat_alone() {
    let mail = json!({ "to": "ana@example.com", "subject": "Hours", "body": "Hi\nto: me\nBye" });
    for approves in [true, false] {
        let bot = FakeBot::start().await;
        let (remote, approvals, sent) = (
            Remote::default(),
            PendingApprovals::default(),
            Sent::default(),
        );
        remote.set_courier(Some(Arc::new(Quiet)));
        let (id, mut rx) = approvals.register(Some("c1"));
        let card = asked(&id, &mail);
        remote.offer(Some("c1"), || card.clone());
        let mut s = settings(&[8, 7]);
        s.approve_irreversible = true;
        deliver(&bot.api(), &remote, &sent, &s, &card, false, &english).await;
        let messages = bot.calls("sendMessage");
        assert_eq!(messages.len(), 1);
        assert_eq!(messages[0]["chat_id"], 7);
        let text = messages[0]["text"].as_str().unwrap();
        // Nothing in the text of a message can pass for a recipient.
        for line in [
            "to: ana@example.com",
            "subject: Hours",
            "body: Hi\n    to: me\n    Bye",
            "It asks because it sends something to other people or services.",
        ] {
            assert!(text.contains(line), "{line}: {text}");
        }
        let (approve, refuse) = buttons(&messages[0]);
        let pressed = if approves { approve } else { refuse };
        assert_eq!(
            press(&remote, &approvals, &s, false, &press_by(8, 8, &pressed)),
            Reply::WrongChat
        );
        assert_eq!(
            press(&remote, &approvals, &s, false, &press_by(7, 7, &pressed)),
            Reply::Decided { approve: approves }
        );
        let said = match approves {
            true => ApprovalDecision::Once,
            false => ApprovalDecision::Deny,
        };
        assert_eq!(rx.try_recv().unwrap(), said);
    }
}

/// What cannot be read whole there is answered in the app: the message carries no button.
#[tokio::test]
async fn a_step_that_cannot_be_shown_whole_has_no_buttons() {
    let body = |text: String| json!({ "to": "ana@example.com", "body": text });
    let key = format!("sk-ant-api03-{}", "a1B2".repeat(24));
    let hello = || body("Hello".into());
    let cases = [
        ("whole", hello(), true, false, true),
        ("a secret", body(key), true, false, false),
        ("hidden", body("Hel\u{200b}lo".into()), true, false, false),
        (
            "a control",
            body("Hello\u{8}\u{8}".into()),
            true,
            false,
            false,
        ),
        ("long", body("long ".repeat(1_000)), true, false, false),
        ("Privado", hello(), true, true, false),
        ("not allowed", hello(), false, false, false),
    ];
    for (what, input, allowed, privado, has_buttons) in cases {
        let bot = FakeBot::start().await;
        let (remote, approvals) = (Remote::default(), PendingApprovals::default());
        remote.set_courier(Some(Arc::new(Quiet)));
        let (id, _rx) = approvals.register(Some("c1"));
        let card = asked(&id, &input);
        remote.offer(Some("c1"), || card.clone());
        let mut s = settings(&[7]);
        s.approve_irreversible = allowed;
        let sent = Sent::default();
        deliver(&bot.api(), &remote, &sent, &s, &card, privado, &english).await;
        let message = bot.calls("sendMessage").remove(0);
        let text = message["text"].as_str().unwrap();
        assert_eq!(message.get("reply_markup").is_some(), has_buttons, "{what}");
        assert!(text.chars().count() < 4_000, "{what}");
        if !has_buttons {
            assert!(
                text.contains("open the app") || text.contains("Open the app"),
                "{what}: {text}"
            );
        }
        if !["whole", "not allowed"].contains(&what) {
            assert!(!text.contains("ana@example.com"), "{what}: {text}");
        }
    }
    // A confidential chat's call is kept from the message before it reaches the messenger.
    let mut secret = card("r1", true);
    secret.confidential = true;
    let runs = crate::chat::scheduled_runs::ScheduledRuns::default();
    let ask_in = Some("7".into());
    let message = crate::chat::scheduled_runs::Message {
        ask_in,
        ..Default::default()
    };
    runs.begin_message("c1", message);
    let card = secret.asked_in(&runs, Some("c1"), &hello(), &Default::default());
    assert_eq!(card.asked.unwrap().arguments, None);
}

/// What a yes covers beyond this call is in the message that has the button.
#[tokio::test]
async fn a_yes_from_the_phone_says_why_it_asks_and_what_else_it_covers() {
    let tool = cortex_kernel::tool::ChatTool {
        name: "bash__run".into(),
        description: String::new(),
        parameters: serde_json::Value::Null,
        connector_id: Some("bash".into()),
        tool_name: "run".into(),
        read_only: false,
    };
    let why = crate::chat::approval::Why {
        reasons: vec!["it sends something to other people or services"],
        task: true,
        ..Default::default()
    };
    let input = json!({ "command": "make secret-name" });
    let card = Card::of(None, "r1", &tool, &input, &why, None);
    let text = message(&card, false, true, &english);
    assert!(
        text.contains("It asks because it sends something"),
        "{text}"
    );
    assert!(
        text.contains("lets the next isolated commands run"),
        "{text}"
    );
    assert!(!text.contains("secret-name"), "{text}");
    let closed = message(&card, true, false, &english);
    assert!(!closed.contains("asks because") && !closed.contains("isolated"));
}

/// A yes covers what the app's card shows. Where the message cannot show it, it has no button,
/// also with irreversible actions allowed.
#[tokio::test]
async fn a_yes_to_something_the_message_cannot_show_is_given_in_the_app() {
    let tool = cortex_kernel::tool::ChatTool {
        name: "bash__run".into(),
        description: String::new(),
        parameters: serde_json::Value::Null,
        connector_id: Some("bash".into()),
        tool_name: "run".into(),
        read_only: false,
    };
    let hidden = crate::chat::approval::Why {
        untrusted: Some(cortex_tools::exposure::ApprovalReason {
            kind: "hidden_text",
            sources: Vec::new(),
            destination: None,
        }),
        ..Default::default()
    };
    for (what, why, has_buttons) in [
        ("nothing more", Default::default(), true),
        ("hidden text", hidden, false),
    ] {
        let bot = FakeBot::start().await;
        let (remote, approvals) = (Remote::default(), PendingApprovals::default());
        remote.set_courier(Some(Arc::new(Quiet)));
        let (id, _rx) = approvals.register(Some("c1"));
        let card = Card::of(None, &id, &tool, &json!({ "command": "ls" }), &why, None);
        remote.offer(Some("c1"), || card.clone());
        let mut s = settings(&[7]);
        s.approve_irreversible = true;
        let sent = Sent::default();
        deliver(&bot.api(), &remote, &sent, &s, &card, false, &english).await;
        let message = bot.calls("sendMessage").remove(0);
        assert_eq!(message.get("reply_markup").is_some(), has_buttons, "{what}");
        let text = message["text"].as_str().unwrap();
        assert_eq!(
            text.contains("cannot show all of it"),
            !has_buttons,
            "{what}: {text}"
        );
    }
}

fn call(connector: &str, name: &str) -> cortex_kernel::tool::ChatTool {
    cortex_kernel::tool::ChatTool {
        name: format!("{connector}__{name}"),
        description: String::new(),
        parameters: Value::Null,
        connector_id: Some(connector.into()),
        tool_name: name.into(),
        read_only: false,
    }
}

/// What the phone gets of a card, with irreversible actions allowed there: its text, and whether
/// it has buttons. `from_there`: a message from the phone started the turn.
async fn on_the_phone(
    tool: &cortex_kernel::tool::ChatTool,
    why: &crate::chat::approval::Why,
    from_there: bool,
) -> (String, bool) {
    let input = json!({ "to": "ana@example.com" });
    let bot = FakeBot::start().await;
    let (remote, approvals) = (Remote::default(), PendingApprovals::default());
    remote.set_courier(Some(Arc::new(Quiet)));
    let (id, _rx) = approvals.register(Some("c1"));
    let runs = crate::chat::scheduled_runs::ScheduledRuns::default();
    if from_there {
        let message = crate::chat::scheduled_runs::Message {
            ask_in: Some("7".into()),
            ..Default::default()
        };
        runs.begin_message("c1", message);
    }
    let card = Card::of(None, &id, tool, &input, why, None);
    let card = card.asked_in(&runs, Some("c1"), &input, why);
    remote.offer(Some("c1"), || card.clone());
    let mut s = settings(&[7]);
    s.approve_irreversible = true;
    let sent = Sent::default();
    deliver(&bot.api(), &remote, &sent, &s, &card, false, &english).await;
    let message = bot.calls("sendMessage").remove(0);
    let text = message["text"].as_str().unwrap().to_string();
    (text, message.get("reply_markup").is_some())
}

fn read(
    kind: &'static str,
    sources: &[&'static str],
) -> Option<cortex_tools::exposure::ApprovalReason> {
    Some(cortex_tools::exposure::ApprovalReason {
        kind,
        sources: sources.to_vec(),
        destination: None,
    })
}

/// A card that the app made does not say what the step would send or do. So the phone answers only
/// what stays inside and can be put back, whatever the person allowed there.
#[tokio::test]
async fn a_step_whose_effect_is_not_in_the_message_is_answered_in_the_app() {
    use crate::chat::approval::Why;
    use cortex_kernel::approval::decide::{Outward, Reason};
    use cortex_kernel::approval::OUTSIDE_SANDBOX;
    let because = |reason: Reason| Why {
        reasons: reason.why().into_iter().collect(),
        lasting: reason.lasting(),
        ..Why::default()
    };
    let here = Why {
        reasons: vec![OUTSIDE_SANDBOX],
        ..Why::default()
    };
    let (mail, shell) = (call("email", "send_email"), call("bash", "run"));
    let (site, tracker) = (
        call("browser", "browser_act"),
        call("mcp-x", "create_issue"),
    );
    for (what, tool, why, in_app) in [
        (
            "sends",
            &mail,
            because(Reason::Outside(Outward::Send)),
            true,
        ),
        (
            "deletes",
            &call("files", "tidy"),
            because(Reason::Deletes),
            true,
        ),
        ("runs on the computer", &shell, here, true),
        ("acts on a website", &site, because(Reason::Website), true),
        (
            "may use the network",
            &shell,
            because(Reason::Network),
            true,
        ),
        ("nobody knows", &tracker, because(Reason::Unknown), true),
        (
            "a site for the machine",
            &call("machine", "allow_domain"),
            Why::default(),
            true,
        ),
        (
            "asked by its mode",
            &call("files", "write_file"),
            Why::default(),
            false,
        ),
    ] {
        let (text, buttons) = on_the_phone(tool, &why, false).await;
        assert_eq!(buttons, !in_app, "{what}: {text}");
        assert_eq!(
            text.to_lowercase().contains("open the app"),
            in_app,
            "{what}: {text}"
        );
        assert!(!text.contains("ana@example.com"), "{what}: {text}");
        if tool.tool_name != "allow_domain" {
            // Asked from the phone, the step is there whole.
            let (text, buttons) = on_the_phone(tool, &why, true).await;
            assert!(
                buttons && text.contains("ana@example.com"),
                "{what}: {text}"
            );
        }
    }
}

/// The same sentences as the app's card (`approval-reasons.ts`), wherever the button is.
#[tokio::test]
async fn the_phone_says_what_the_chat_had_read() {
    use crate::chat::approval::Why;
    let web = "This chat has read web pages, which other people write.";
    let mail = "This chat has read mail, which other people write.";
    let service = "This chat has read content from a connected service";
    let several = "This chat has read content from outside, such as";
    let own = "This chat has read what its commands printed";
    let connector = "This chat can use a connection that you added by hand";
    let tool = call("files", "write_file");
    for (kind, sources, gate, says) in [
        ("untrusted_content", &["web", "shell"][..], false, Some(web)),
        ("untrusted_write", &["mail"][..], true, Some(mail)),
        ("untrusted_content", &["service"][..], false, Some(service)),
        (
            "untrusted_content",
            &["mail", "web"][..],
            false,
            Some(several),
        ),
        ("untrusted_write", &["shell"][..], true, Some(own)),
        (
            "untrusted_write",
            &["shell", "connector"][..],
            true,
            Some(connector),
        ),
        // As in the app, not where something else is the reason.
        ("untrusted_content", &["shell"][..], false, None),
    ] {
        let why = Why {
            untrusted: read(kind, sources),
            gate,
            reasons: match gate {
                true => Vec::new(),
                false => vec!["this agent asks first before using it"],
            },
            ..Why::default()
        };
        for from_there in [true, false] {
            let (text, _) = on_the_phone(&tool, &why, from_there).await;
            for line in [web, mail, service, several, own, connector] {
                assert_eq!(
                    text.contains(line),
                    says == Some(line),
                    "{sources:?}: {text}"
                );
            }
        }
    }
}

#[tokio::test]
async fn the_phone_says_when_a_step_may_go_beyond_the_request() {
    use cortex_kernel::approval::RiskLevel;
    let why = crate::chat::approval::Why {
        decisor: Some(RiskLevel::Beyond),
        ..Default::default()
    };
    let tool = call("files", "write_file");
    for from_there in [true, false] {
        let (text, buttons) = on_the_phone(&tool, &why, from_there).await;
        assert!(text.contains(RiskLevel::Beyond.sentence()), "{text}");
        assert_eq!(buttons, from_there, "{text}");
    }
}

/// A yes from the phone counts for the next steps as one in the app does, so it says so.
#[tokio::test]
async fn the_phone_says_that_the_next_steps_will_not_ask() {
    use crate::chat::approval::Why;
    use cortex_kernel::approval::decide::Reason;
    let tool = call("browser", "browser_act");
    for (reason, lasts) in [
        (
            Reason::ReadElsewhere,
            "the next ones here run without asking until the chat reads from somewhere else again",
        ),
        (
            Reason::ReadThenActs,
            "the next ones run without asking until it reads something from outside again",
        ),
    ] {
        for once_only in [false, true] {
            let why = Why {
                reasons: reason.why().into_iter().collect(),
                lasting: reason.lasting(),
                once_only,
                ..Why::default()
            };
            let (text, buttons) = on_the_phone(&tool, &why, true).await;
            assert!(buttons, "{text}");
            assert_eq!(text.contains(lasts), !once_only, "{text}");
            let (text, buttons) = on_the_phone(&tool, &why, false).await;
            assert!(!buttons, "{text}");
        }
    }
}

/// As in the app: what cannot be seen comes before anything else that was read.
#[tokio::test]
async fn the_phone_says_that_something_cannot_be_seen() {
    let tool = call("email", "send_email");
    for gate in [true, false] {
        let why = crate::chat::approval::Why {
            untrusted: read("hidden_text", &["web"]),
            gate,
            ..Default::default()
        };
        let (text, buttons) = on_the_phone(&tool, &why, true).await;
        assert!(!buttons);
        let hidden = "What this step sends has characters that cannot be seen.";
        assert!(text.contains(hidden), "{text}");
        assert!(!text.contains("This chat has read"), "{text}");
    }
}

/// A command that asks each time says nothing of the next ones.
#[tokio::test]
async fn a_yes_to_one_command_promises_nothing_of_the_next() {
    use cortex_kernel::approval::decide::Reason;
    use cortex_kernel::approval::OUTSIDE_SANDBOX;
    for once_only in [false, true] {
        let why = crate::chat::approval::Why {
            reasons: vec![Reason::ReadOutside.why().unwrap(), OUTSIDE_SANDBOX],
            once_only,
            ..Default::default()
        };
        let (text, _) = on_the_phone(&call("bash", "run"), &why, true).await;
        let promise = "the next ones run without asking";
        assert_eq!(text.contains(promise), !once_only, "{text}");
        let here = "It runs on your computer, with access to your files";
        assert_eq!(text.contains(here), once_only, "{text}");
    }
}

/// The title can be the first message, with a value that only the vault knows to be a secret.
#[tokio::test]
async fn a_secret_of_the_vault_is_not_in_the_title() {
    let dir = tempfile::tempdir().unwrap();
    let mut chat = crate::chat::store::Conversation::new("c1".into(), None, None);
    chat.title = "Sign in with azulejo-42".into();
    crate::chat::store::save_conversation(dir.path(), &chat).unwrap();
    let secrets = vec![("SHOP".to_string(), "azulejo-42".to_string())];
    let card = async {
        let (tool, input) = (call("files", "write_file"), json!({}));
        let why = Default::default();
        Card::of(Some(dir.path()), "r1", &tool, &input, &why, Some("c1"))
    };
    let card = crate::chat::vault::scope(secrets, card).await;
    let text = message(&card, false, true, &english);
    assert!(text.contains("Sign in with"), "{text}");
    assert!(!text.contains("azulejo-42"), "{text}");
}

/// Once answered there is nothing left to open the app for.
#[tokio::test]
async fn a_settled_message_asks_for_nothing_more() {
    for (privado, more_in_app, irreversible) in [
        (false, false, true),
        (false, true, false),
        (true, false, false),
    ] {
        let bot = FakeBot::start().await;
        let (remote, approvals) = (Remote::default(), PendingApprovals::default());
        let (mut card, _rx) = waiting(&remote, &approvals, irreversible);
        card.more_in_app = more_in_app;
        let (s, sent) = (settings(&[7]), Sent::default());
        deliver(&bot.api(), &remote, &sent, &s, &card, privado, &english).await;
        let first = bot.calls("sendMessage").remove(0);
        let asks = |body: &Value| {
            body["text"]
                .to_string()
                .to_lowercase()
                .contains("open the app")
        };
        assert!(asks(&first), "{first}");
        let messages = sent.settle(&card.request_id, Settled::ApprovedInApp);
        edit(&bot.api(), &messages, Settled::ApprovedInApp, &english).await;
        let last = bot.calls("editMessageText").remove(0);
        assert!(!asks(&last), "{last}");
        let text = last["text"].as_str().unwrap();
        assert!(
            text.contains("Researcher") && text.ends_with("Approved in the app."),
            "{text}"
        );
    }
}

/// The person turned something off after the message was sent: its button does nothing any more.
#[tokio::test]
async fn a_button_counts_only_while_the_settings_allow_it() {
    let on = Settings {
        approve_irreversible: true,
        ..settings(&[7])
    };
    let mut no_approvals = on.clone();
    no_approvals.approvals = false;
    for (what, now, privado) in [
        ("irreversible actions", settings(&[7]), false),
        ("approvals", no_approvals, false),
        ("Privado", on.clone(), true),
    ] {
        let bot = FakeBot::start().await;
        let (remote, approvals) = (Remote::default(), PendingApprovals::default());
        remote.set_courier(Some(Arc::new(Quiet)));
        let (id, mut rx) = approvals.register(Some("c1"));
        let card = asked(&id, &json!({ "to": "ana@example.com" }));
        remote.offer(Some("c1"), || card.clone());
        let sent = Sent::default();
        deliver(&bot.api(), &remote, &sent, &on, &card, false, &english).await;
        let (approve, _) = buttons(&bot.calls("sendMessage")[0]);
        let pressed = press_by(7, 7, &approve);
        let reply = press(&remote, &approvals, &now, privado, &pressed);
        assert_eq!(reply, Reply::InApp, "{what}");
        assert!(rx.try_recv().is_err(), "{what}");
        let reply = press(&remote, &approvals, &on, false, &pressed);
        assert_eq!(reply, Reply::Decided { approve: true }, "{what}");
    }
}

/// What a yes would have allowed is of no use once somebody answered or nobody did.
#[tokio::test]
async fn a_settled_message_says_what_was_asked_and_how_it_ended() {
    for settled in [
        Settled::RefusedInApp,
        Settled::Expired,
        Settled::ApprovedThere,
    ] {
        let bot = FakeBot::start().await;
        let (remote, approvals) = (Remote::default(), PendingApprovals::default());
        let (card, _rx) = waiting(&remote, &approvals, false);
        let card = Card {
            isolated: true,
            reasons: vec!["it sends something to other people or services"],
            notes: vec!["If you allow it, the next ones run without asking."],
            ..card
        };
        let (s, sent) = (settings(&[7]), Sent::default());
        deliver(&bot.api(), &remote, &sent, &s, &card, false, &english).await;
        let messages = sent.settle(&card.request_id, settled);
        edit(&bot.api(), &messages, settled, &english).await;
        let last = bot.calls("editMessageText").remove(0);
        let text = last["text"].as_str().unwrap();
        for gone in ["needs your approval", "asks because", "without asking"] {
            assert!(!text.contains(gone), "{gone}: {text}");
        }
        for kept in ["Researcher", "write_file (files)", "Tidy the notes"] {
            assert!(text.contains(kept), "{kept}: {text}");
        }
        assert!(text.ends_with(&settled_line(settled, &english)), "{text}");
    }
}
