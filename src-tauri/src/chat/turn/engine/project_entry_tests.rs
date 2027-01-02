//! What a chat wrote in its project while it was open, once the chat is confidential (R5.10): a model
//! elsewhere gets none of it by any way there is, and still gets what came from other chats; one on
//! this computer is told that there is some, and its chat is marked when it looks it up.

use std::sync::Arc;

use rig_core::test_utils::{MockCompletionModel, MockStreamEvent, MockTurn};
use serde_json::{json, Value};

use super::classification_tests::{classify, project, project_chat, CLOUD, FAR, HERE, PROJECT};
use super::notebook::{run_with, Mode};
use super::turn_tests::{calls, request, run, says};
use super::*;
use crate::chat::artifacts::ArtifactStore;
use crate::chat::chat_cards;
use crate::chat::decision_log::{self, Log, Status};
use crate::chat::host::testing::TestHost;
use crate::chat::project_notebook::stored as notebook;
use crate::chat::project_tasks::{self, stored as tasks, List};
use crate::tools::registry::ApprovalDecision;

/// In all that the secret chat wrote, and in nothing else.
const SECRET: &str = "ZIRCON";
/// In what the other chat wrote.
const OPEN: &str = "TOMATO";
const WRITER: &str = "secret";

fn store_of(host: &TestHost) -> ArtifactStore {
    ArtifactStore::local(host.dir.path())
}

fn log_of(host: &TestHost) -> Log {
    decision_log::stored::load(&store_of(host), PROJECT).unwrap()
}

fn list_of(host: &TestHost) -> List {
    tasks::load(&store_of(host), PROJECT).unwrap()
}

fn book_of(host: &TestHost) -> notebook::Head {
    notebook::load(&store_of(host), PROJECT).unwrap().unwrap()
}

fn versions(host: &TestHost) -> Vec<usize> {
    let all = store_of(host).list();
    let mut all: Vec<_> = all
        .iter()
        .map(|e| (e.id.to_string(), e.versions.len()))
        .collect();
    all.sort();
    all.into_iter().map(|(_, n)| n).collect()
}

/// One turn of `chat` on `model` that makes `call`, when there is one: what each request held.
async fn turn_of(
    host: &Arc<TestHost>,
    chat: &str,
    model: &str,
    call: Option<(&str, Value)>,
) -> Vec<String> {
    let mut script: Vec<Vec<MockStreamEvent>> = Vec::new();
    script.extend(call.map(|(name, arguments)| calls(name, arguments)));
    script.push(says("Done."));
    let mock = MockCompletionModel::from_stream_turns(script);
    host.model(model, mock.clone().erase());
    let mut turn = request("Go on with it", ApprovalMode::Auto);
    turn.conversation_id = chat.into();
    turn.project_id = Some(PROJECT.into());
    turn.model = model.into();
    run(host, &turn).await.unwrap();
    mock.requests().iter().map(|r| format!("{r:?}")).collect()
}

/// What the tool answered in the last request of [`turn_of`].
async fn answer(
    host: &Arc<TestHost>,
    chat: &str,
    model: &str,
    name: &str,
    arguments: Value,
) -> String {
    let all = turn_of(host, chat, model, Some((name, arguments))).await;
    assert_eq!(all.len(), 2, "{name}");
    // Without the tools on offer, which say the same in every request.
    let last = &all[1][all[1].rfind("content: [Text(Text { text: ").expect(name)..];
    last[..last.find("is_error").unwrap()].to_string()
}

/// The chats [`WRITER`] and "garden" wrote a section, a decision and a task each, as a turn does; the
/// person accepted both decisions.
async fn written() -> Arc<TestHost> {
    let host = Arc::new(TestHost::new());
    *host.answer.lock().unwrap() = ApprovalDecision::Once;
    project(&host);
    for (chat, word) in [(WRITER, SECRET), ("garden", OPEN)] {
        let said = [
            format!("What about {word}?"),
            format!("The {word} plan starts in March."),
        ];
        let mut c = project_chat(&host, chat, CLOUD, &[&said[0], &said[1]]);
        // Not the word: a search names the confidential chats that it leaves out, as before.
        c.title = format!("Chat of {chat}");
        c.card = chat_cards::extract(&c);
        store::save_conversation(host.dir.path(), &c).unwrap();
        let text = json!({ "text": format!("We buy {word}") });
        answer(&host, chat, CLOUD, builtins::PROPOSE_DECISION, text).await;
        let title = json!({ "title": format!("Order {word}") });
        answer(&host, chat, CLOUD, builtins::ADD_TODO, title).await;
    }
    let project = store::load_projects(host.dir.path()).remove(0);
    let accept = |log: &mut Log| {
        let ids: Vec<String> = log.decisions.iter().map(|d| d.id.clone()).collect();
        ids.iter()
            .try_for_each(|id| log.accept(id, None, Utc::now()))
    };
    let person = decision_log::stored::Author::Person;
    decision_log::stored::update(&store_of(&host), &project, person, "Accepted", accept).unwrap();
    update_notebook(&host, None).await;
    project_chat(&host, "asks", CLOUD, &[]);
    assert!(book_of(&host).markdown.contains(SECRET) && book_of(&host).markdown.contains(OPEN));
    assert_eq!(
        (log_of(&host).active().len(), list_of(&host).tasks.len()),
        (2, 2)
    );
    host
}

/// Updates the notebook from every chat, with a model that gives `reply`; what that model got.
async fn update_notebook(host: &Arc<TestHost>, reply: Option<&str>) -> String {
    let dir = host.dir.path().to_path_buf();
    let model = MockCompletionModel::from_turns(reply.map(MockTurn::text));
    host.model(CLOUD, model.clone().erase());
    let on = reply.map(|_| CLOUD.to_string());
    let run = run_with(host.as_ref(), &dir, PROJECT, Mode::All, None, |_| async {
        on
    });
    run.await.unwrap();
    format!("{:?}", model.requests())
}

fn set_confidential(host: &TestHost, chat: &str, confidential: bool) {
    let mut c = store::load_conversation(host.dir.path(), chat).unwrap();
    c.confidential = confidential;
    store::save_conversation(host.dir.path(), &c).unwrap();
}

fn task(host: &TestHost, word: &str) -> String {
    let list = list_of(host);
    let of = |t: &&project_tasks::Task| t.title.contains(word);
    list.tasks.iter().find(of).unwrap().id.clone()
}

/// A new chat of the project: one that read something while it was open holds its words.
fn asking(host: &TestHost, model: &str) -> String {
    let id = uuid::Uuid::new_v4().to_string();
    project_chat(host, &id, model, &[]);
    id
}

/// Every way a model elsewhere has to the three, apart from the folder of the notes tools.
async fn by_every_way(host: &Arc<TestHost>) -> Vec<(String, String)> {
    let mut got = Vec::new();
    let prompt = turn_of(host, &asking(host, CLOUD), CLOUD, None).await;
    got.push(("prompt".to_string(), prompt.join("")));
    for (name, arguments) in [
        (builtins::SEARCH_PROJECT, json!({ "query": "We buy" })),
        (builtins::LIST_TODOS, json!({ "include_done": true })),
        // Saying that it knows does not help.
        (builtins::LIST_TODOS, json!({ "confidential": true })),
    ] {
        let told = answer(host, &asking(host, CLOUD), CLOUD, name, arguments.clone()).await;
        got.push((format!("{name} {arguments}"), told));
    }
    let reply = r###"{"sections": [{"heading": "News", "body": "None.", "chats": [1]}]}"###;
    got.push(("update".into(), update_notebook(host, Some(reply)).await));
    got
}

/// Written while the chat was open; it becomes confidential; a model elsewhere asks by every way.
#[tokio::test]
async fn what_a_chat_wrote_follows_it_in_every_way_there_is() {
    let host = written().await;
    for (way, got) in by_every_way(&host).await {
        assert!(
            got.contains(SECRET) && got.contains(OPEN),
            "open, {way}: {got}"
        );
    }
    set_confidential(&host, WRITER, true);
    for (way, got) in by_every_way(&host).await {
        assert!(!got.contains(SECRET), "{way}: {got}");
        assert!(got.contains(OPEN), "the rest still goes, {way}: {got}");
        assert!(
            !got.contains("more decisions or notebook sections"),
            "{way}"
        );
        assert!(!got.contains("confidential_not_shown"), "{way}");
    }
    assert!(
        book_of(&host).markdown.contains(SECRET),
        "nothing of it is lost"
    );
    // In the trash, and gone for good.
    let dir = host.dir.path();
    crate::chat::kept_here::delete_chat(dir, WRITER).unwrap();
    for _ in 0..2 {
        for (way, got) in by_every_way(&host).await {
            assert!(
                !got.contains(SECRET) && got.contains(OPEN),
                "deleted, {way}: {got}"
            );
        }
        crate::chat::kept_here::delete_chats_forever(dir, None).unwrap();
    }
    // An earlier version of the notebook, put back, brings no earlier class.
    let project = store::load_projects(dir).remove(0);
    notebook::restore(&store_of(&host), &project, 1).unwrap();
    assert!(book_of(&host).markdown.contains(SECRET));
    for (way, got) in by_every_way(&host).await {
        assert!(
            !got.contains(SECRET) && got.contains(OPEN),
            "restored, {way}: {got}"
        );
    }
}

/// It was confidential for what it refers to, and the person opened that: its entries open again.
#[tokio::test]
async fn a_chat_that_is_open_again_opens_what_it_wrote() {
    use cortex_artifacts::Classification::{Confidential, Internal};
    let host = written().await;
    let dir = host.dir.path();
    let plan = canvas::write(dir, "x", None, Some("Plan"), "x", "user").unwrap();
    let mut c = store::load_conversation(dir, WRITER).unwrap();
    let about = format!(r#"See <artifact id="{}" title="Plan"/>"#, plan.id);
    c.messages.push(Message::user(about));
    store::save_conversation(dir, &c).unwrap();
    for (class, open) in [(Internal, true), (Confidential, false), (Internal, true)] {
        classify(&host, &plan.id, class);
        for (way, got) in by_every_way(&host).await {
            assert_eq!(got.contains(SECRET), open, "{class:?}, {way}: {got}");
        }
    }
}

/// The id of a confidential task gets the words of an id that never was, and makes no version.
#[tokio::test]
async fn the_id_of_a_confidential_task_is_as_one_that_never_was() {
    let host = written().await;
    let (secret, open) = (task(&host, SECRET), task(&host, OPEN));
    set_confidential(&host, WRITER, true);
    let (before, count) = (list_of(&host), versions(&host));
    for (name, more) in [
        (builtins::COMPLETE_TODO, json!({})),
        (builtins::COMPLETE_TODO, json!({ "done": false })),
        (builtins::UPDATE_TODO, json!({ "title": "x" })),
        (builtins::UPDATE_TODO, json!({ "next_step": true })),
        (builtins::DELETE_TODO, json!({})),
    ] {
        let mut told = Vec::new();
        for id in [secret.as_str(), "t0000000"] {
            let mut arguments = more.clone();
            arguments["id"] = id.into();
            let got = answer(&host, &asking(&host, CLOUD), CLOUD, name, arguments).await;
            assert!(got.contains("[task:no-such-task]"), "{name}: {got}");
            assert!(
                !got.contains(SECRET) && !got.contains(&secret),
                "{name}: {got}"
            );
            // Not what differs in every request.
            told.push(got[..got.find("[task:").unwrap()].to_string());
        }
        assert_eq!(told[0], told[1], "{name} {more}");
    }
    assert_eq!(list_of(&host), before);
    assert_eq!(versions(&host), count);
    // One that it may read is changed as before.
    let done = json!({ "id": open });
    let got = answer(
        &host,
        &asking(&host, CLOUD),
        CLOUD,
        builtins::COMPLETE_TODO,
        done,
    )
    .await;
    assert!(got.contains(OPEN), "{got}");
    let list = list_of(&host);
    assert_eq!(list.get(&open).unwrap().status, project_tasks::Status::Done);
    assert_eq!(list.get(&secret), before.get(&secret));
}

/// The same decision or task is proposed a second time, and no number counts the confidential ones.
#[tokio::test]
async fn proposing_says_nothing_of_what_is_confidential() {
    let host = written().await;
    // Proposals of the secret chat that still wait, as many as there may be.
    for n in 0..2 {
        let waiting = (0..15).map(|k| json!({ "title": format!("{SECRET} {n} {k}") }));
        let waiting = json!({ "tasks": waiting.collect::<Vec<_>>() });
        answer(&host, WRITER, CLOUD, builtins::PROPOSE_TODOS, waiting).await;
    }
    let full = answer(
        &host,
        &asking(&host, CLOUD),
        CLOUD,
        builtins::LIST_TODOS,
        json!({}),
    )
    .await;
    assert!(
        full.contains("proposals_waiting_for_the_user") && full.contains(": 30"),
        "{full}"
    );
    set_confidential(&host, WRITER, true);
    let list = answer(
        &host,
        &asking(&host, CLOUD),
        CLOUD,
        builtins::LIST_TODOS,
        json!({}),
    )
    .await;
    assert!(!list.contains(": 30"), "{list}");
    let again = json!({ "tasks": [{ "title": format!("{SECRET} 0 1") }] });
    let got = answer(
        &host,
        &asking(&host, CLOUD),
        CLOUD,
        builtins::PROPOSE_TODOS,
        again.clone(),
    )
    .await;
    assert!(
        got.contains("Proposed."),
        "neither known nor over the limit: {got}"
    );
    let got = answer(
        &host,
        &asking(&host, CLOUD),
        CLOUD,
        builtins::PROPOSE_TODOS,
        again,
    )
    .await;
    assert!(got.contains("Nothing proposed"), "this one it wrote: {got}");

    let same = json!({ "text": format!("We buy {SECRET}") });
    let got = answer(
        &host,
        &asking(&host, CLOUD),
        CLOUD,
        builtins::PROPOSE_DECISION,
        same,
    )
    .await;
    assert!(got.contains("not decided yet"), "{got}");
    let log = log_of(&host);
    let twice: Vec<Status> = (log.decisions.iter())
        .filter(|d| d.text.contains(SECRET))
        .map(|d| d.status)
        .collect();
    assert_eq!(twice, [Status::Active, Status::Proposed]);
}

/// A model here is told how many there are, in no words; looking them up marks the chat, and a chat
/// that is confidential already gets them as the rest.
#[tokio::test]
async fn a_model_here_looks_them_up_and_its_chat_is_marked() {
    let host = written().await;
    set_confidential(&host, WRITER, true);
    let is_marked = |chat: &str| {
        let chat = store::load_conversation(host.dir.path(), chat).unwrap();
        chat.confidential
    };
    let told = turn_of(&host, "asks", HERE, None).await.join("");
    assert!(
        told.contains("(2 more decisions or notebook sections"),
        "{told}"
    );
    let around = |word: &str| {
        told.find(word)
            .map(|i| told[i.saturating_sub(200)..i].to_string())
    };
    assert_eq!(around(SECRET), None);
    assert!(told.contains(OPEN));
    let list = answer(&host, "asks", HERE, builtins::LIST_TODOS, json!({})).await;
    assert!(
        list.contains("1 more tasks are confidential") && !list.contains(SECRET),
        "{list}"
    );
    assert!(!is_marked("asks"), "it was given none");
    for (name, arguments) in [
        (builtins::SEARCH_PROJECT, json!({ "query": "We buy" })),
        (builtins::LIST_TODOS, json!({ "confidential": true })),
        (
            builtins::UPDATE_TODO,
            json!({ "id": task(&host, SECRET), "note": "soon" }),
        ),
        (builtins::DELETE_TODO, json!({ "id": task(&host, SECRET) })),
    ] {
        let chat = format!("asks-{name}");
        project_chat(&host, &chat, HERE, &[]);
        let got = answer(&host, &chat, HERE, name, arguments).await;
        assert!(got.contains(SECRET), "{name}: {got}");
        assert!(is_marked(&chat), "{name}");
    }
    let marked = format!("asks-{}", builtins::SEARCH_PROJECT);
    let along = turn_of(&host, &marked, HERE, None).await.join("");
    assert!(along.contains(&format!("We buy {SECRET}")), "{along}");
    assert!(!along.contains("more decisions or notebook sections"));
}

/// What a model was given while it was open is asked about again before the next request.
#[tokio::test]
async fn what_a_model_was_given_stops_the_next_request_once_it_is_confidential() {
    for (name, arguments) in [
        (builtins::SEARCH_PROJECT, json!({ "query": "We buy" })),
        (builtins::LIST_TODOS, json!({})),
    ] {
        let host = written().await;
        let chat = asking(&host, CLOUD);
        let got = answer(&host, &chat, CLOUD, name, arguments).await;
        assert!(got.contains(SECRET), "{name}");
        let stays = || crate::chat::references::saved_chat_stays(host.dir.path(), &chat);
        assert!(!stays());
        set_confidential(&host, WRITER, true);
        assert!(stays(), "{name}: the chat holds its words");
    }
}

/// A chat that changes a task is one that the task came from, and so is the chat of the decision that a
/// task was made from.
#[tokio::test]
async fn a_task_follows_the_chats_that_changed_it() {
    let host = written().await;
    let id = task(&host, OPEN);
    let note = json!({ "id": id, "note": format!("with {SECRET}") });
    answer(&host, WRITER, CLOUD, builtins::UPDATE_TODO, note).await;
    set_confidential(&host, WRITER, true);
    let got = answer(
        &host,
        &asking(&host, CLOUD),
        CLOUD,
        builtins::LIST_TODOS,
        json!({}),
    )
    .await;
    assert!(!got.contains(SECRET) && !got.contains(OPEN), "{got}");
    // It was given the other chat's task by that, so what it wrote follows that chat too.
    set_confidential(&host, WRITER, false);
    set_confidential(&host, "garden", true);
    let asked = asking(&host, CLOUD);
    let got = answer(&host, &asked, CLOUD, builtins::LIST_TODOS, json!({})).await;
    assert!(!got.contains(SECRET) && !got.contains(OPEN), "{got}");
    // The person makes one from the decision of a chat that becomes confidential.
    let log = log_of(&host);
    let from = |d: &&decision_log::Decision| d.chat() == Some("garden");
    let decision = log.decisions.iter().find(from);
    let add = |list: &mut List| {
        let by = project_tasks::AddedBy::Person;
        let id = list.add("Plant them", Default::default(), by, Utc::now())?;
        list.made_from(&id, decision);
        Ok(())
    };
    let clients = store::load_projects(host.dir.path()).remove(0);
    let owner = tasks::Owner::Project(&clients);
    tasks::update(&store_of(&host), owner, tasks::Author::Person, "Added", add).unwrap();
    assert!(list_of(&host).tasks.iter().any(|t| t.decision_id.is_some()));
    for open in [false, true] {
        set_confidential(&host, "garden", !open);
        let asked = asking(&host, CLOUD);
        let got = answer(&host, &asked, CLOUD, builtins::LIST_TODOS, json!({})).await;
        assert_eq!(got.contains("Plant them"), open, "{got}");
    }
}

/// An update while the confidential section has the heading that the model chose: neither is written
/// over, and the decision the person withdrew is not named.
#[tokio::test]
async fn an_update_writes_beside_a_confidential_section() {
    let host = written().await;
    let heading = format!("Chat of {WRITER}");
    set_confidential(&host, WRITER, true);
    let project = store::load_projects(host.dir.path()).remove(0);
    let withdraw = |log: &mut Log| {
        let of = |d: &&decision_log::Decision| d.text.contains(SECRET);
        let id = log.decisions.iter().find(of).unwrap().id.clone();
        log.withdraw(&id, Utc::now())
    };
    let person = decision_log::stored::Author::Person;
    decision_log::stored::update(&store_of(&host), &project, person, "Withdrawn", withdraw)
        .unwrap();
    let reply =
        json!({ "sections": [{ "heading": heading, "body": "Of the garden.", "chats": [1] }] });
    let got = update_notebook(&host, Some(&reply.to_string())).await;
    assert!(got.contains(OPEN) && !got.contains(SECRET), "{got}");
    let book = book_of(&host).markdown;
    assert!(book.contains(&format!("## {heading}\n\n")), "{book}");
    assert!(
        book.contains(&format!("## {heading} (2)\n\nOf the garden.")),
        "{book}"
    );
    assert!(book.contains(&format!("The {SECRET} plan")), "{book}");
}

/// A chat deleted while it answers: what it still writes names it.
#[tokio::test]
async fn what_a_deleted_chat_still_writes_follows_it() {
    let host = written().await;
    let dir = host.dir.path();
    set_confidential(&host, "garden", true);
    crate::chat::kept_here::delete_chat(dir, "garden").unwrap();
    let of = |more: Value| {
        let mut all = json!({ "_project": PROJECT, "_conversation": "garden", "_message": 0 });
        let more = more.as_object().unwrap().clone();
        all.as_object_mut().unwrap().extend(more);
        all
    };
    for (name, arguments) in [
        (builtins::ADD_TODO, json!({ "title": "Late QUARTZ" })),
        (builtins::PROPOSE_DECISION, json!({ "text": "Late QUARTZ" })),
    ] {
        let done = builtins::run(dir, name, &of(arguments)).await;
        assert!(!done.is_error, "{}", done.text);
    }
    let log = log_of(&host);
    let late = log.decisions.iter().find(|d| d.text == "Late QUARTZ");
    assert_eq!(late.unwrap().chat(), Some("garden"));
    crate::chat::kept_here::delete_chats_forever(dir, None).unwrap();
    let list = answer(
        &host,
        &asking(&host, CLOUD),
        CLOUD,
        builtins::LIST_TODOS,
        json!({}),
    )
    .await;
    assert!(!list.contains("QUARTZ") && list.contains(SECRET), "{list}");
}

/// A summary of an open chat that finds the same decision proposes it too, as if the other were not
/// there, and its limit does not count the confidential ones.
#[tokio::test]
async fn a_summary_proposes_beside_what_is_confidential() {
    let host = written().await;
    set_confidential(&host, WRITER, true);
    let reply = json!({ "topic": "Tiles", "found": [], "open": [],
        "decisions": [{ "text": format!("We buy {SECRET}"), "messages": [0] }] });
    let model = MockCompletionModel::from_turns([MockTurn::text(reply.to_string())]);
    host.model(CLOUD, model.erase());
    let dir = host.dir.path().to_path_buf();
    let chat = store::load_conversation(&dir, "garden").unwrap();
    super::cards::refresh_with(host.as_ref(), &dir, &chat, Some(CLOUD.into())).await;
    let log = log_of(&host);
    let same = log.decisions.iter().filter(|d| d.text.contains(SECRET));
    let from: Vec<_> = same.map(|d| d.chat().unwrap()).collect();
    assert_eq!(from, [WRITER, "garden"]);
}

/// What came with the prompt is asked about before each request: here only the decision and the section
/// came from the chat, whose card is not there any more.
#[tokio::test]
async fn the_prompt_is_not_sent_again_once_its_entries_are_confidential() {
    for becomes in [false, true] {
        let host = written().await;
        let mut c = store::load_conversation(host.dir.path(), WRITER).unwrap();
        c.card = None;
        store::save_conversation(host.dir.path(), &c).unwrap();
        let other = host.clone();
        let between = Box::new(move || set_confidential(&other, WRITER, becomes));
        let got = super::between_tries_tests::failing_once(&host, between).await;
        let mut turn = request("Go on with it", ApprovalMode::Auto);
        turn.conversation_id = asking(&host, FAR);
        turn.project_id = Some(PROJECT.into());
        turn.model = FAR.into();
        let why = run(&host, &turn).await.unwrap_err();
        let got = got.lock().unwrap();
        assert!(got[0].contains(&format!("We buy {SECRET}")), "{got:?}");
        assert_eq!(got.len(), if becomes { 1 } else { 2 }, "{why}");
        assert_eq!(why == crate::chat::egress::send::CONTENT_STAYS, becomes);
    }
}

/// The update names the sections there are: one whose chat is not among those it reads from is asked
/// about too, until the request goes.
#[tokio::test]
async fn an_update_is_not_asked_for_once_a_section_is_confidential() {
    for becomes in [false, true] {
        let host = written().await;
        let dir = host.dir.path().to_path_buf();
        let garden = store::load_conversation(&dir, "garden").unwrap();
        let mut card = garden.card.clone().unwrap();
        card.updated_at = Some(Utc::now() + chrono::Duration::seconds(5));
        let garden = Conversation {
            card: Some(card),
            ..garden
        };
        store::save_conversation(&dir, &garden).unwrap();
        let got = super::between_tries_tests::failing_once(&host, Box::new(|| ())).await;
        let choose = |_| {
            if becomes {
                set_confidential(&host, WRITER, true);
            }
            std::future::ready(Some(FAR.to_string()))
        };
        let run = run_with(host.as_ref(), &dir, PROJECT, Mode::Changed, None, choose).await;
        run.unwrap();
        let got = got.lock().unwrap();
        assert_eq!(got.is_empty(), becomes, "{got:?}");
        assert!(becomes || got[0].contains(SECRET), "{got:?}");
    }
}
