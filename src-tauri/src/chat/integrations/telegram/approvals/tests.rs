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
        press(&remote, &approvals, &s, &press_by(9, 9, &approve)),
        Reply::WrongChat
    );
    assert_eq!(
        press(&remote, &approvals, &s, &press_by(7, 9, &approve)),
        Reply::WrongChat
    );
    assert_eq!(
        press(&remote, &approvals, &s, &press_by(7, 7, &"f".repeat(32))),
        Reply::NotWaiting
    );
    assert!(rx.try_recv().is_err());

    assert_eq!(
        press(&remote, &approvals, &s, &press_by(7, 7, &approve)),
        Reply::Decided { approve: true }
    );
    assert_eq!(rx.try_recv().unwrap(), ApprovalDecision::Once);
    // A replay of the same press.
    assert_eq!(
        press(&remote, &approvals, &s, &press_by(7, 7, &approve)),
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
        press(&remote, &approvals, &s, &press_by(7, 7, &refuse)),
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
    deliver(&bot.api(), &remote, &sent, &allowed, &card, false, &english).await;
    let second = &bot.calls("sendMessage")[1];
    assert!(second.get("reply_markup").is_some());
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
