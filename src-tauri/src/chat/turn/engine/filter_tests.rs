//! The personal-data filter over what the app asks a model about a chat besides its replies: the
//! summary of the earlier turns, the title and the project card. A model elsewhere gets
//! placeholders, and what it writes is kept with the person's own data back in it.

use std::sync::Arc;

use rig_core::test_utils::{MockCompletionModel, MockTurn};

use super::classification_tests::{elsewhere, far_server, CLOUD, FAR, HERE};
use super::turn_tests::{request, run, says};
use super::*;
use crate::chat::host::testing::TestHost;

const MAIL: &str = "ana@example.org";

fn filter_on(host: &TestHost) {
    let mut settings = privacy::load(host.dir.path());
    settings.enabled = true;
    privacy::save(host.dir.path(), &settings).unwrap();
}

#[tokio::test]
async fn a_summary_elsewhere_is_written_from_placeholders() {
    for (reference, hidden) in [(CLOUD, true), (HERE, false)] {
        let host = Arc::new(TestHost::new());
        filter_on(&host);
        let dir = host.dir.path();
        let mut c = Conversation::new("chat-1".into(), None, Some(reference.into()));
        for i in 0..3 {
            let asked = format!("{i}: write to {MAIL}");
            c.messages.push(Message::user(asked));
            c.messages.push(Message::assistant(format!("answer {i}")));
        }
        c.usage.context_tokens = 5_000_000;
        let mut turn = request("And now?", ApprovalMode::Ask);
        turn.model = reference.into();
        let writer = MockCompletionModel::from_turns([MockTurn::text("They write to [EMAIL_1].")]);
        let model = writer.clone().erase();
        let model = (&model, reference);
        let done = compact_if_needed(host.as_ref(), model, &mut c, 128_000, dir, &turn, 0).await;
        assert_eq!(done, Compaction::Done, "{reference}");
        let asked = format!("{:?}", writer.requests());
        assert_eq!(asked.contains(MAIL), !hidden, "{reference}: {asked}");
        assert_eq!(asked.contains("[EMAIL_1]"), hidden, "{reference}");
        let summary = c.summary.unwrap().text;
        assert_eq!(summary.contains(MAIL), hidden, "{summary}");

        // The next request carries the summary, through the filter as before.
        let next = MockCompletionModel::from_stream_turns(vec![says("Done.")]);
        host.model(reference, next.clone().erase());
        run(&host, &turn).await.unwrap();
        let sent = format!("{:?}", next.requests());
        assert!(sent.contains("They write to"), "{sent}");
        assert_eq!(sent.contains(MAIL), !hidden, "{reference}");
    }
}

#[tokio::test]
async fn a_title_elsewhere_is_written_from_placeholders() {
    let host = Arc::new(TestHost::new());
    let (url, got) = elsewhere("Reply to [EMAIL_1]").await;
    far_server(&host, url);
    filter_on(&host);
    let mut chat = Conversation::new("chat-1".into(), None, Some(FAR.into()));
    chat.messages = vec![
        Message::user(format!("Write to {MAIL}")),
        Message::assistant(format!("Written to {MAIL}.")),
    ];
    assert!(titles::prepare_title(&mut chat));
    store::save_conversation(host.dir.path(), &chat).unwrap();
    name_conversation(host.clone(), FAR.into(), None, chat).await;
    let sent = got.lock().unwrap()[0].to_string();
    assert!(!sent.contains(MAIL) && sent.contains("[EMAIL_1]"), "{sent}");
    let saved = store::load_conversation(host.dir.path(), "chat-1").unwrap();
    assert_eq!(saved.title, format!("Reply to {MAIL}"));
}

#[tokio::test]
async fn a_card_or_a_notebook_elsewhere_is_written_from_placeholders() {
    let host = TestHost::new();
    filter_on(&host);
    let model = MockCompletionModel::from_turns([MockTurn::text("They write to [EMAIL_1].")]);
    host.model(CLOUD, model.clone().erase());
    let prompt = format!("Summarise: write to {MAIL}");
    let written = cards::ask_model(&host, CLOUD, prompt, 100, 5, "chat card").await;
    assert_eq!(written.unwrap(), format!("They write to {MAIL}."));
    let sent = format!("{:?}", model.requests());
    assert!(!sent.contains(MAIL) && sent.contains("[EMAIL_1]"), "{sent}");
}
