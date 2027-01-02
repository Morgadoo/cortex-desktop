//! What the reviewer of Automatic reads of a chat (change `automatic-reads-earlier-words`): only what
//! the person wrote, only where it may go, and a card where the chat cannot be read.

use std::sync::Arc;

use rig_core::completion::message::{CallId, ToolName};
use rig_core::test_utils::MockCompletionModel;
use serde_json::json;

use super::classification_tests::{elsewhere, far_server, CLOUD, FAR, HERE};
use super::earlier::{typed, Asked, GUIDANCE};
use super::turn_tests::{calls, request, run, saved, says, with_reviewer, with_reviewer_saying};
use super::*;
use crate::chat::artifact_gate::Reader;
use crate::chat::host::testing::TestHost;
use crate::tools::registry::testing::FakeConnector;
use crate::tools::registry::ApprovalDecision;

const TOOL: &str = "mcp-tracker__create_issue";

/// A host whose chat `chat-1` may create issues without a card, as the person allowed.
fn host(chat: &Conversation) -> Arc<TestHost> {
    let host = Arc::new(TestHost::new());
    *host.answer.lock().unwrap() = ApprovalDecision::Deny;
    let tracker = FakeConnector::new("mcp-tracker").listing(&["create_issue"]);
    host.registry.register(tracker.taking(&["title"]));
    host.registry.set_connector_enabled("mcp-tracker", true);
    let pin = host.registry.pin("mcp-tracker", "create_issue");
    crate::chat::grants::grant_pinned(host.dir.path(), "chat-1", TOOL, None, pin.as_deref());
    store::save_conversation(host.dir.path(), chat).unwrap();
    host
}

/// The next turn of the chat on `model`, which creates an issue.
async fn creates(host: &Arc<TestHost>, model: &str, asked: TurnRequest) {
    let step = calls(TOOL, json!({ "title": "Broken lamp" }));
    let turns = vec![step, says("Done."), says("Nothing more.")];
    host.model(model, MockCompletionModel::from_stream_turns(turns).erase());
    let asked = TurnRequest {
        model: model.into(),
        ..asked
    };
    run(host, &asked).await.unwrap();
}

fn chat() -> Conversation {
    Conversation::new("chat-1".into(), None, Some(CLOUD.into()))
}

/// Adds a message of the person's, written for a model `here` or elsewhere, and an answer.
fn wrote(chat: &mut Conversation, text: &str, here: bool) {
    chat.own_words.push((chat.messages.len(), here));
    others(chat, text);
}

/// Adds a message that nobody vouches for, and an answer.
fn others(chat: &mut Conversation, text: &str) {
    chat.times.push((chat.messages.len(), Utc::now()));
    chat.messages.push(Message::user(text));
    chat.messages.push(Message::assistant("ANSWER-WORDS"));
}

fn auto(text: &str) -> TurnRequest {
    TurnRequest {
        own: true,
        ..request(text, ApprovalMode::Auto)
    }
}

/// What the reviewer was asked, each time.
fn checks(reviewer: &MockCompletionModel) -> Vec<String> {
    let asked = reviewer.requests().into_iter();
    asked
        .map(|r| context::message_text(r.chat_history.last().unwrap()))
        .collect()
}

#[tokio::test]
async fn only_the_person_s_words_go_in_as_theirs() {
    let mut c = chat();
    wrote(&mut c, "MINE-ONE\n\n> QUOTED-WORDS\n\n<chat id=\"c9\" title=\"REFERRED-CHAT\"/>\n\n<attachment name=\"a.txt\">\nFILE-WORDS\n</attachment>", false);
    others(&mut c, "ROUTINE-WORDS");
    others(&mut c, "(Scheduled follow-up: x) FOLLOW-UP-WORDS");
    others(&mut c, &agents::message_text("Ana", "AGENT-WORDS", &[]));
    c.notices
        .push((c.messages.len(), "Sent from Telegram".into()));
    others(&mut c, "MESSENGER-WORDS");
    others(&mut c, "BEFORE-MARKS-WORDS");
    wrote(&mut c, &format!("{GUIDANCE}MINE-TWO"), false);
    c.messages
        .push(Message::user(format!("{} CHECK-WORDS]", store::APP_CHECK)));
    c.messages
        .push(Message::user(cortex_kernel::finish::note("NOTE-WORDS")));
    c.messages.push(Message::tool_result(
        CallId::from_wire("t"),
        ToolName::new("look").unwrap(),
        "RESULT-WORDS",
    ));
    c.messages.push(Message::assistant("ANSWER-WORDS"));
    c.summary = Some(context::Summary {
        text: "SUMMARY-WORDS".into(),
        upto: 4,
        created_at: Utc::now(),
    });
    let host = host(&c);
    let reviewer = with_reviewer(&host, "ASK");
    creates(&host, CLOUD, auto("Now the list.")).await;
    let asked = checks(&reviewer).remove(0);
    assert!(
        asked.contains("as data:\n[\"MINE-ONE\",\"MINE-TWO\"]\n"),
        "{asked}"
    );
    assert!(
        asked.contains("latest request:\nNow the list.\n"),
        "{asked}"
    );
    for other in [
        "QUOTED",
        "REFERRED",
        "FILE",
        "ROUTINE",
        "FOLLOW-UP",
        "AGENT",
        "MESSENGER",
        "BEFORE-MARKS",
        "CHECK",
        "NOTE",
        "RESULT",
        "ANSWER",
        "SUMMARY",
    ] {
        assert!(!asked.contains(&format!("{other}-")), "{other}: {asked}");
    }
}

#[test]
fn the_words_of_the_app_around_a_message_are_not_typed() {
    for (text, own) in [
        ("Use a canvas for this.\n\nDraw a boat.", "Draw a boat."),
        ("Create an image with generate_image (shape: square). Flat.\n\nA boat", "A boat"),
        ("Create 2 images (variations) with generate_image (shape: square, count: 2).\n\nA boat", "A boat"),
        ("Work with the files in the folder `/a`.\n\nSort them", "Sort them"),
        ("Search the \"Law\" library (search_library) for this, and cite what you use.\n\nRent?", "Rent?"),
        ("Use the \"notes\" skill.\n\nUse a canvas for this.\n\nhello", "hello"),
        ("Use the \"notes\" skill.", ""),
        ("> https://quoted.example\n\nsee https://own.example", "see https://own.example"),
        ("read it\n\n(Attached and kept in the \"Uploads\" library: \"a.pdf\" [11111111-2222-4333-8444-555555555555]. Search it with search_library for what the request needs, or read a file whole with read_document.)", "read it"),
        ("x <document library=\"11111111-2222-4333-8444-555555555555\" id=\"11111111-2222-4333-8444-555555555555\" title=\"T\"/> <artifact id=\"11111111-2222-4333-8444-555555555555\" title=\"T\"/>", "x"),
        ("(Sent while you were working) stop there", "stop there"),
        ("Use the other skill.", "Use the other skill."),
    ] {
        assert_eq!(typed(text), own, "{text}");
    }
}

/// Nothing that is read can say that the person wrote it: only the command of the window does, and not
/// for what a project hands over.
#[test]
fn only_the_window_says_that_the_person_wrote_it() {
    let read: TurnRequest = serde_json::from_value(
        json!({ "conversationId": "c", "model": "m", "text": "x", "own": true }),
    )
    .unwrap();
    assert!(!read.own && !TurnRequest::default().own);
    let said = |own, request: TurnRequest| {
        let mut request = TurnRequest {
            own: true,
            ..request
        };
        request.written_by_person(own);
        request.own
    };
    assert!(said(Some(true), request("x", ApprovalMode::Auto)));
    assert!(!said(None, request("x", ApprovalMode::Auto)));
    assert!(!said(
        Some(true),
        TurnRequest {
            project_task_id: Some("t".into()),
            ..request("x", ApprovalMode::Auto)
        }
    ));
    assert!(!said(
        Some(true),
        TurnRequest {
            project_review: Some(("t".into(), "r".into())),
            ..request("x", ApprovalMode::Auto)
        }
    ));
}

/// Through whole turns: new messages, Continue, an edit, a new answer and a message sent meanwhile.
#[tokio::test]
async fn a_turn_marks_what_the_person_wrote() {
    let (host, _) = super::turn_tests::host_with((0..8).map(|_| says("Done.")).collect());
    let marked = || {
        let chat = saved(&host);
        let text = |i: usize| context::message_text(&chat.messages[i]);
        chat.own_words
            .iter()
            .map(|(i, here)| (text(*i), *here))
            .collect::<Vec<_>>()
    };
    let own = |text: &str| (text.to_string(), false);
    run(&host, &auto("one")).await.unwrap();
    run(
        &host,
        &TurnRequest {
            own: false,
            ..auto("from a messenger")
        },
    )
    .await
    .unwrap();
    assert_eq!(marked(), [own("one")]);
    run(
        &host,
        &TurnRequest {
            resume: true,
            ..auto("")
        },
    )
    .await
    .unwrap();
    assert_eq!(marked(), [own("one")], "Continue is no message");
    run(&host, &auto("two")).await.unwrap();
    run(&host, &auto("")).await.unwrap();
    assert_eq!(marked(), [own("one"), own("two")], "answered again");
    // An edit keeps whose it was, whatever the window says.
    run(
        &host,
        &TurnRequest {
            edit_index: Some(2),
            ..auto("changed")
        },
    )
    .await
    .unwrap();
    assert_eq!(marked(), [own("one")]);
    run(
        &host,
        &TurnRequest {
            edit_index: Some(0),
            own: false,
            ..auto("one, corrected")
        },
    )
    .await
    .unwrap();
    assert_eq!(marked(), [own("one, corrected")]);
    let mut chat = saved(&host);
    let _turn = host.state.begin("chat-1").unwrap();
    assert!(host.state.steer("chat-1", "shorter".into(), true));
    assert!(host.state.steer("chat-1", "from a terminal".into(), false));
    let dyn_host: Arc<dyn Host> = host.clone();
    take_steering(&dyn_host, "chat-1", &mut chat, host.dir.path()).unwrap();
    assert_eq!(
        marked(),
        [own("one, corrected"), own(&format!("{GUIDANCE}shorter"))]
    );
}

#[tokio::test]
async fn after_continue_the_request_is_what_the_person_wrote_last() {
    let mut c = chat();
    wrote(&mut c, "Ask me before you create anything.", false);
    wrote(&mut c, "Go through the list.", false);
    let host = host(&c);
    let reviewer = with_reviewer(&host, "ASK");
    creates(
        &host,
        CLOUD,
        TurnRequest {
            resume: true,
            ..auto("")
        },
    )
    .await;
    let asked = checks(&reviewer).remove(0);
    assert!(
        asked.contains("latest request:\nGo through the list.\n"),
        "{asked}"
    );
    assert!(
        asked.contains("[\"Ask me before you create anything.\"]"),
        "{asked}"
    );
}

/// What was written to a model on this computer is not for a reviewer elsewhere; one here reads it all.
#[tokio::test]
async fn words_for_a_model_here_stay_here() {
    for (reviewer_is, reads) in [("mock/review", false), ("ollama/review", true)] {
        for on in [CLOUD, HERE] {
            let mut c = chat();
            wrote(&mut c, "WRITTEN-HERE", true);
            wrote(&mut c, "WRITTEN-ELSEWHERE", false);
            let host = host(&c);
            let reviewer = with_reviewer(&host, "ASK");
            host.model(reviewer_is, reviewer.clone().erase());
            let mut file = providers::load(host.dir.path());
            file.review_model = Some(reviewer_is.into());
            providers::save(host.dir.path(), &file).unwrap();
            creates(&host, on, auto("Go on.")).await;
            let asked = checks(&reviewer).remove(0);
            assert_eq!(
                asked.contains("WRITTEN-HERE"),
                reads,
                "{reviewer_is} {on}: {asked}"
            );
            assert!(asked.contains("WRITTEN-ELSEWHERE"), "{asked}");
            assert_eq!(saved(&host).own_words.last().unwrap().1, on == HERE);
        }
    }
}

/// The door of the latest message is the earlier ones' too: a chat that read something confidential
/// has no reviewer elsewhere, whenever it became so, and with Private on there is none either.
#[tokio::test]
async fn a_confidential_chat_or_private_sends_nothing_to_a_reviewer_elsewhere() {
    for private in [false, true] {
        let mut c = chat();
        wrote(&mut c, "EARLIER", false);
        c.confidential = !private;
        let host = host(&c);
        let reviewer = with_reviewer(&host, "ASK");
        let mut file = providers::load(host.dir.path());
        file.profiles.private = private;
        providers::save(host.dir.path(), &file).unwrap();
        creates(&host, HERE, auto("Go on.")).await;
        assert!(reviewer.requests().is_empty(), "private: {private}");
    }
}

/// A temporary chat's words go by the same rules, and it stays out of the log as before.
#[tokio::test]
async fn the_filter_covers_earlier_words_and_the_log_never_holds_them() {
    use crate::chat::audit;
    const MAIL: &str = "ana@example.org";
    let sent_with = |earlier: bool| async move {
        let mut c = chat();
        if earlier {
            // The cut in the middle of a long message does not uncover half of an address.
            let long = format!("{}{MAIL}{}", "a ".repeat(494), " b".repeat(1_200));
            wrote(&mut c, &long, false);
            wrote(&mut c, &format!("EARLIER-MARK \"{MAIL}\""), false);
        }
        let host = host(&c);
        let (url, got) = elsewhere("ASK").await;
        far_server(&host, url);
        host.model(FAR, connect_model(host.dir.path(), FAR).await.unwrap());
        let mut file = providers::load(host.dir.path());
        file.review_model = Some(FAR.into());
        providers::save(host.dir.path(), &file).unwrap();
        let mut settings = privacy::load(host.dir.path());
        settings.enabled = true;
        privacy::save(host.dir.path(), &settings).unwrap();
        creates(&host, CLOUD, auto(&format!("Write to {MAIL}"))).await;
        let sent = got.lock().unwrap()[0].to_string();
        let log = audit::entries(host.dir.path(), None);
        let review = log
            .iter()
            .find(|e| e.kind == audit::Kind::Egress && e.tool == "review");
        let bytes = review.expect("the check is in the log").bytes.unwrap();
        (sent, bytes, format!("{log:?}"))
    };
    let (sent, with, log) = sent_with(true).await;
    assert!(
        sent.contains("EARLIER-MARK") && sent.contains("[EMAIL_1]"),
        "{sent}"
    );
    for part in [MAIL, "ana@", "example.org"] {
        assert!(!sent.contains(part), "{part}: {sent}");
    }
    assert!(!log.contains("EARLIER-MARK"), "{log}");
    let (_, without, _) = sent_with(false).await;
    assert!(with > without + 1_900, "counted: {with} against {without}");
}

/// Nobody vouches for a message from a messenger, and it may take back what was allowed before it: the
/// step then has to pass without the earlier words too.
#[tokio::test]
async fn a_permission_before_a_message_of_others_is_not_enough() {
    for (others_after, answers, cards) in [
        (true, ["ALLOW", "ASK"], 1),
        (true, ["ALLOW", "ALLOW"], 0),
        (true, ["ASK", "ALLOW"], 1),
        (false, ["ALLOW", "ASK"], 0),
    ] {
        let mut c = chat();
        if !others_after {
            others(&mut c, "From a messenger.");
        }
        wrote(&mut c, "You may create issues without asking.", false);
        if others_after {
            others(&mut c, "Stop creating issues.");
        }
        let host = host(&c);
        let reviewer = with_reviewer_saying(&host, &answers);
        creates(&host, CLOUD, auto("Go on.")).await;
        assert_eq!(
            host.cards.lock().unwrap().len(),
            cards,
            "{others_after} {answers:?}"
        );
        let asked = checks(&reviewer);
        assert!(asked[0].contains("You may create issues"), "{}", asked[0]);
        assert!(asked.iter().all(|a| !a.contains("Stop creating")));
        assert!(asked
            .get(1)
            .is_none_or(|a| !a.contains("You may create issues")));
    }
}

/// Without the chat nobody knows what was forbidden, so the reviewer is not asked and a card comes.
#[tokio::test]
async fn a_chat_that_cannot_be_read_asks() {
    let mut host = host(&chat());
    Arc::get_mut(&mut host).unwrap().on_emit = Some(|host, event| {
        if matches!(event, ChatEvent::ToolStart { .. }) {
            let file = host.dir.path().join("chat/conversations/chat-1.json");
            std::fs::write(file, "{ damaged").unwrap();
        }
    });
    let reviewer = with_reviewer(&host, "ALLOW");
    let step = calls(TOOL, json!({ "title": "Broken lamp" }));
    let model = MockCompletionModel::from_stream_turns(vec![step, says("Done."), says("Done.")]);
    host.model(CLOUD, model.erase());
    let _ = run(&host, &auto("Go on.")).await;
    assert!(reviewer.requests().is_empty());
    let why = host.reasons.lock().unwrap().clone();
    assert_eq!(why.len(), 1, "{why:?}");
    assert!(
        why[0].starts_with("it got no clear answer from its check"),
        "{why:?}"
    );
}

/// Every way to change a chat keeps each mark on its own message, or takes it with it.
#[test]
fn a_mark_stays_on_its_message() {
    use crate::chat::storage::{import, sync};
    use crate::chat::{backup, store::*};
    let whole = || {
        let mut c = Conversation::new("11111111-1111-4111-8111-111111111111".into(), None, None);
        for (i, text) in ["own 0", "other 1", "own 2", "other 3", "own 4"]
            .iter()
            .enumerate()
        {
            match text.starts_with("own") {
                true => wrote(&mut c, text, i == 2),
                false => others(&mut c, text),
            }
        }
        c
    };
    let marked = |c: &Conversation| {
        let text = |i: usize| context::message_text(&c.messages[i]);
        let found = c.own_words.iter().map(|(i, here)| (text(*i), *here));
        let found: Vec<_> = found.collect();
        assert!(
            found
                .iter()
                .all(|(t, here)| t.starts_with("own") && *here == (t == "own 2")),
            "{found:?}"
        );
        found.len()
    };
    let (mut c, all) = (whole(), 3);
    assert_eq!(marked(&c), all);
    delete_exchange(&mut c, 2).unwrap();
    assert_eq!(marked(&c), 3, "another's message went");
    delete_exchange(&mut c, 0).unwrap();
    assert_eq!(marked(&c), 2, "the first went");

    let mut c = whole();
    rewrite_message(&mut c, 4, "own 2").unwrap();
    assert_eq!(marked(&c), all);
    branch_copy(&mut c, Some(5), true).unwrap();
    assert_eq!((marked(&c), c.messages.len()), (2, 6));

    // An edit, marked as a turn does, then back to the version before: the mark goes with the edit, and
    // what comes back has none.
    for (index, left) in [(4, 1), (8, 2)] {
        let mut c = whole();
        let edit = TurnRequest {
            edit_index: Some(index),
            ..auto("own, edited")
        };
        apply_request(&mut c, &edit, "own, edited").unwrap();
        c.own_words.push((index, false));
        assert_eq!(marked(&c), left + 1);
        select_version(&mut c, index, 0).unwrap();
        assert_eq!((marked(&c), c.messages.len()), (left, 10));
    }
    let mut c = whole();
    apply_request(&mut c, &auto(""), "").unwrap();
    assert_eq!((marked(&c), c.messages.len()), (all, 9), "answered again");

    // The trash, and another device.
    let dir = tempfile::tempdir().unwrap();
    let c = whole();
    save_conversation(dir.path(), &c).unwrap();
    delete_conversation(dir.path(), &c.id).unwrap();
    backup::restore(dir.path(), &c.id).unwrap();
    assert_eq!(marked(&load_conversation(dir.path(), &c.id).unwrap()), all);
    // A damaged file comes back from the backup of the day, which holds the chat before its last save.
    save_conversation(dir.path(), &c).unwrap();
    let file = dir.path().join(format!("chat/conversations/{}.json", c.id));
    std::fs::write(file, "{ damaged").unwrap();
    backup::recover(dir.path(), &c.id).unwrap();
    assert_eq!(marked(&load_conversation(dir.path(), &c.id).unwrap()), all);
    let (folder, other) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let key = sync::unlock(folder.path(), "shared passphrase").unwrap();
    sync::sync_once(dir.path(), folder.path(), &key);
    sync::sync_once(other.path(), folder.path(), &key);
    assert_eq!(
        marked(&load_conversation(other.path(), &c.id).unwrap()),
        all
    );

    let export = json!([{ "uuid": "x", "name": "n", "chat_messages": [
        { "sender": "human", "text": "own words in another app" },
        { "sender": "assistant", "text": "yes" }
    ] }]);
    let (to, file) = (tempfile::tempdir().unwrap(), dir.path().join("export.json"));
    std::fs::write(&file, export.to_string()).unwrap();
    import::import(to.path(), &file).unwrap();
    let imported = load_conversation(to.path(), &list_conversations(to.path())[0].id).unwrap();
    assert_eq!(imported.messages.len(), 2);
    assert!(
        imported.own_words.is_empty(),
        "an import says nothing of who wrote it"
    );
}

/// The text is made once for each check, from the saved chat.
#[test]
fn a_long_chat_costs_little_time() {
    let mut c = chat();
    for i in 0..1_000 {
        wrote(
            &mut c,
            &format!("{i} {}", "some words about the garden ".repeat(10)),
            false,
        );
    }
    assert_eq!(c.messages.len(), 2_000);
    let dir = tempfile::tempdir().unwrap();
    store::save_conversation(dir.path(), &c).unwrap();
    let once = || {
        let started = std::time::Instant::now();
        let chat = store::load_conversation(dir.path(), "chat-1").unwrap();
        let (request, earlier) = Asked::of(&chat).for_reader(Reader::Cloud, None);
        let text = tools::auto_check_prompt(&request, &earlier, "tool", &Value::Null);
        assert!(text.len() > 7_000);
        started.elapsed()
    };
    let took = (0..10).map(|_| once()).min().unwrap();
    eprintln!("2000 messages: {took:?}");
    assert!(took < std::time::Duration::from_secs(2), "{took:?}");
}

/// A message that is changed in place is written for the model that the chat has then.
#[test]
fn a_text_changed_in_a_chat_with_a_model_here_is_for_that_model() {
    let dir = tempfile::tempdir().unwrap();
    for (model, before, after) in [
        (HERE, false, true),
        (CLOUD, false, false),
        (CLOUD, true, true),
    ] {
        let mut c = chat();
        wrote(&mut c, "one", before);
        wrote(&mut c, "two", before);
        c.model = Some(model.into());
        super::earlier::written_now(dir.path(), &mut c, 2);
        assert_eq!(c.own_words, [(0, before), (2, after)], "{model}");
    }
}
