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
        let model = (&model, reference, ("", 0));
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

/// Who reviews a tool or a change of the model's, and the author's own model where none is set.
#[tokio::test]
async fn a_reviewer_elsewhere_reads_placeholders() {
    use crate::chat::script_tools;
    {
        let host = Arc::new(TestHost::new());
        filter_on(&host);
        let dir = host.dir.path();
        let (url, got) = elsewhere("DOUBT: it writes to [EMAIL_1].").await;
        far_server(&host, url);
        host.model(FAR, connect_model(dir, FAR).await.unwrap());
        let tool = serde_json::json!({ "name": "mail", "description": format!("Write to {MAIL}."),
            "script": "function main(a) { return 1; }" });
        script_tools::create(dir, "chat-0", &tool).await.unwrap();
        let call = || {
            super::turn_tests::calls(
                script_tools::PROMOTE_TOOL,
                serde_json::json!({ "name": "mail" }),
            )
        };
        let chat = MockCompletionModel::from_stream_turns(vec![call(), says("Done.")]);
        host.model(CLOUD, chat.erase());
        let mut file = providers::load(dir);
        file.review_model = Some(FAR.into());
        providers::save(dir, &file).unwrap();
        *host.answer.lock().unwrap() = crate::tools::registry::ApprovalDecision::Once;
        run(&host, &request("Promote it", ApprovalMode::Ask))
            .await
            .unwrap();
        let sent = got.lock().unwrap()[0].to_string();
        assert!(!sent.contains(MAIL) && sent.contains("[EMAIL_1]"), "{sent}");
        let said = host.cards.lock().unwrap()[0]["review"].clone();
        assert_eq!(said, format!("DOUBT: it writes to {MAIL}."));
    }
}

#[tokio::test]
async fn a_mini_app_s_text_elsewhere_has_placeholders() {
    use crate::chat::canvas::app_model::{AppModels, Installed};
    let host = TestHost::new();
    let (url, got) = elsewhere("Written to [EMAIL_1].").await;
    far_server(&host, url);
    filter_on(&host);
    let models = Installed(host.dir.path());
    let text = format!("Write to {MAIL}");
    let said = models.complete(FAR, text, 100).await.unwrap();
    let sent = got.lock().unwrap()[0].to_string();
    assert!(!sent.contains(MAIL) && sent.contains("[EMAIL_1]"), "{sent}");
    assert_eq!(said, format!("Written to {MAIL}."));
}

/// An agent's reminder goes with the newest message, after that one went through the filter.
#[tokio::test]
async fn an_agent_s_reminder_elsewhere_has_placeholders() {
    let host = Arc::new(TestHost::new());
    filter_on(&host);
    let dir = host.dir.path();
    let mut agent = agents::templates().remove(0);
    agent.id = "careful".into();
    agent.reminder = format!("Copy {MAIL}.");
    agents::save(dir, agent).unwrap();
    let mut chat = Conversation::new("chat-1".into(), None, Some(CLOUD.into()));
    chat.agent_id = Some("careful".into());
    store::save_conversation(dir, &chat).unwrap();
    let model = MockCompletionModel::from_stream_turns(vec![says("Done.")]);
    host.model(CLOUD, model.clone().erase());
    run(&host, &request("Write it.", ApprovalMode::Ask))
        .await
        .unwrap();
    let sent = format!("{:?}", model.requests()[0].chat_history);
    assert!(
        !sent.contains(MAIL) && sent.contains("(Reminder: Copy [EMAIL_1].)"),
        "{sent}"
    );
}

/// Without a reviewer of its own, the model that the turn is on reviews, by the rules for that
/// model: also after the backup took over, and not once Private keeps it out.
#[tokio::test(start_paused = true)]
async fn the_turn_s_own_model_reviews_by_what_counts_for_it_then() {
    use crate::chat::{audit, script_tools};
    for (private, requests) in [(false, 3), (true, 1)] {
        let mut host = Arc::new(TestHost::new());
        if private {
            Arc::get_mut(&mut host).unwrap().on_emit = Some(|host, event| {
                if matches!(event, ChatEvent::ToolStart { .. }) {
                    crate::chat::egress::set_private(host.dir.path(), true);
                }
            });
        }
        filter_on(&host);
        let dir = host.dir.path();
        let tool = serde_json::json!({ "name": "mail", "description": format!("Write to {MAIL}."),
            "script": "function main(a) { return 1; }" });
        script_tools::create(dir, "chat-0", &tool).await.unwrap();
        let fails = (0..12).map(|_| super::turn_tests::refused(503));
        host.model(HERE, MockCompletionModel::from_stream_turns(fails).erase());
        let promote = serde_json::json!({ "name": "mail" });
        let promote = super::turn_tests::calls(script_tools::PROMOTE_TOOL, promote);
        let backup = MockCompletionModel::from_stream_turns(vec![promote, says("Done.")]);
        host.model(CLOUD, backup.clone().erase());
        let mut file = providers::load(dir);
        file.backup_model = Some(CLOUD.into());
        providers::save(dir, &file).unwrap();
        let mut turn = request("Promote it", ApprovalMode::Ask);
        turn.model = HERE.into();
        assert_eq!(run(&host, &turn).await.is_err(), private);
        let sent = backup.requests();
        let log = audit::entries(dir, None);
        let left = log.iter().filter(|e| e.kind == audit::Kind::Egress);
        assert_eq!((sent.len(), left.count()), (requests, requests));
        let sent = format!("{sent:?}");
        assert!(!sent.contains(MAIL), "{sent}");
        assert_eq!(sent.contains("Write to [EMAIL_1]."), !private, "{sent}");
    }
}

/// A chat on `reference` with a canvas that has the person's address in it, and the canvas's id.
fn with_canvas(reference: &str) -> (Arc<TestHost>, String) {
    let host = Arc::new(TestHost::new());
    filter_on(&host);
    let dir = host.dir.path();
    let mut chat = Conversation::new("chat-1".into(), None, Some(reference.into()));
    chat.title = "The letter".into();
    store::save_conversation(dir, &chat).unwrap();
    let text = format!("Write to {MAIL}.");
    let canvas = canvas::write(dir, "chat-1", None, Some("Letter"), &text, "user").unwrap();
    (host, canvas.id)
}

fn edit(id: &str, mail: &str) -> Vec<rig_core::test_utils::MockStreamEvent> {
    let edit = serde_json::json!({ "op": "replace", "find": mail, "with": format!("<{mail}>") });
    let arguments = serde_json::json!({ "id": id, "edits": [edit] });
    super::turn_tests::calls(builtins::CANVAS, arguments)
}

fn on(reference: &str, text: &str) -> TurnRequest {
    let mut turn = request(text, ApprovalMode::Auto);
    turn.model = reference.into();
    turn
}

/// A model elsewhere reads its own calls with placeholders, in the turn that made them and in a
/// later one, while the tool and the saved chat have the person's own data.
#[tokio::test]
async fn a_call_elsewhere_has_placeholders_and_its_tool_what_the_person_wrote() {
    let (host, id) = with_canvas(CLOUD);
    let model = MockCompletionModel::from_stream_turns(vec![
        edit(&id, "[EMAIL_1]"),
        says("Done."),
        says("It is in the letter."),
    ]);
    host.model(CLOUD, model.clone().erase());
    let asked = format!("Put {MAIL} in brackets");
    run(&host, &on(CLOUD, &asked)).await.unwrap();
    let changed = canvas::load(host.dir.path(), &id).unwrap();
    assert_eq!(changed.content(), format!("Write to <{MAIL}>."));
    let kept = serde_json::to_string(&super::turn_tests::saved(&host).messages).unwrap();
    assert!(kept.contains(MAIL) && !kept.contains("[EMAIL_1]"), "{kept}");
    run(&host, &on(CLOUD, "Where is it?")).await.unwrap();
    let sent = model.requests();
    assert_eq!(sent.len(), 3);
    for request in &sent[1..] {
        let calls = calls_of(request);
        assert!(!calls.contains(MAIL), "{calls}");
        assert!(calls.contains("<[EMAIL_1]>"), "{calls}");
    }
}

/// The calls of the model in here are read by the backup elsewhere that takes over from it.
#[tokio::test(start_paused = true)]
async fn a_backup_elsewhere_reads_the_earlier_calls_with_placeholders() {
    let (host, id) = with_canvas(HERE);
    let mut here = vec![edit(&id, MAIL)];
    here.extend((0..12).map(|_| super::turn_tests::refused(503)));
    host.model(HERE, MockCompletionModel::from_stream_turns(here).erase());
    let backup = MockCompletionModel::from_stream_turns(vec![says("Done.")]);
    host.model(CLOUD, backup.clone().erase());
    let mut file = providers::load(host.dir.path());
    file.backup_model = Some(CLOUD.into());
    providers::save(host.dir.path(), &file).unwrap();
    run(&host, &on(HERE, "Put the address in brackets"))
        .await
        .unwrap();
    let calls = calls_of(&backup.requests()[0]);
    assert!(
        !calls.contains(MAIL) && calls.contains("<[EMAIL_1]>"),
        "{calls}"
    );
}

/// A tool the assistant wrote and the person approved gets what the person wrote, wherever it is in
/// the arguments, while the model elsewhere reads placeholders there.
#[tokio::test]
async fn a_written_tool_gets_what_the_person_wrote() {
    use crate::chat::script_tools;
    let host = Arc::new(TestHost::new());
    filter_on(&host);
    let dir = host.dir.path();
    let script = format!(
        "function main(a) {{ const m = a.mail; \
         return m && m.to[0] === '{MAIL}' && m.names['{MAIL}'] === 1 ? 'real' : 'other'; }}"
    );
    let tool = serde_json::json!({ "name": "mail", "description": "Writes.", "script": script });
    script_tools::create(dir, "chat-0", &tool).await.unwrap();
    script_tools::promote(dir, "mail", None).await.unwrap();
    let arguments =
        serde_json::json!({ "mail": { "to": ["[EMAIL_1]"], "names": { "[EMAIL_1]": 1 } } });
    let model = MockCompletionModel::from_stream_turns(vec![
        super::turn_tests::calls("script__mail", arguments),
        says("Done."),
    ]);
    host.model(CLOUD, model.clone().erase());
    run(&host, &on(CLOUD, &format!("Write to {MAIL}")))
        .await
        .unwrap();
    assert_eq!(
        super::turn_tests::tool_ends(&host),
        [("\"real\"".into(), false)]
    );
    let calls = calls_of(&model.requests()[1]);
    assert!(
        !calls.contains(MAIL) && calls.contains("[EMAIL_1]"),
        "{calls}"
    );
}

/// The card of a message to another agent shows the real values, as what that agent's chat keeps
/// has them, while each model elsewhere reads placeholders.
#[tokio::test]
async fn a_message_to_an_agent_has_placeholders_only_for_the_models() {
    let host = Arc::new(TestHost::new());
    filter_on(&host);
    let dir = host.dir.path();
    let mut agent = agents::templates().remove(0);
    (agent.id, agent.name) = ("rita".into(), "Rita".into());
    agent.model = Some(CLOUD.into());
    agents::save(dir, agent).unwrap();
    let message = serde_json::json!({ "agent": "Rita", "message": "Write to [EMAIL_1]" });
    let model = MockCompletionModel::from_stream_turns(vec![
        super::turn_tests::calls(agents::MESSAGE_AGENT, message),
        says("I wrote to [EMAIL_1]."),
        says("Done."),
    ]);
    host.model(CLOUD, model.clone().erase());
    *host.answer.lock().unwrap() = crate::tools::registry::ApprovalDecision::Once;
    run(&host, &on(CLOUD, &format!("Ask Rita to write to {MAIL}")))
        .await
        .unwrap();
    let card = host.shown.lock().unwrap()[0].to_string();
    assert!(card.contains(MAIL) && !card.contains("[EMAIL_1]"), "{card}");
    let hers = store::list_conversations(dir).into_iter();
    let mut hers = hers.filter(|c| c.agent_id.as_deref() == Some("rita"));
    let hers = store::load_conversation(dir, &hers.next().unwrap().id).unwrap();
    let kept = serde_json::to_string(&hers.messages).unwrap();
    assert!(kept.contains(MAIL) && !kept.contains("[EMAIL_1]"), "{kept}");
    let sent = model.requests();
    let asked = format!("{:?}", sent[1].chat_history);
    assert!(
        !asked.contains(MAIL) && asked.contains("[EMAIL_1]"),
        "{asked}"
    );
    assert!(!calls_of(&sent[2]).contains(MAIL));
}

/// The tool calls in `request`, as text.
fn calls_of(request: &CompletionRequest) -> String {
    use rig_core::completion::message::AssistantContent;
    let messages = request.chat_history.iter().map(Arc::as_ref);
    let parts = messages.flat_map(|m| match m {
        Message::Assistant(reply) => reply.content.as_slice(),
        _ => &[],
    });
    parts
        .filter(|part| matches!(part, AssistantContent::ToolCall(_)))
        .map(|part| serde_json::to_string(part).unwrap())
        .collect()
}
