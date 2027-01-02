//! What a chat read, by the tools that really read it: a search and pages served on this computer, a
//! calendar file, a library and the registry's own card, which counts who is asked.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use rig_core::test_utils::MockStreamEvent;

use super::*;
use crate::chat::scheduled_runs::{ScheduledRun, ScheduledRuns, StepLeftOut};
use crate::chat::tasks::{problem_of, with_left_out, RunProblem};
use crate::tools::connector_state::ToolPolicy;
use crate::tools::connectors::browser::BrowserConnector;
use crate::tools::connectors::FilesystemConnector;
use crate::tools::registry::testing::FakeConnector;
use crate::tools::registry::ApprovalGate;
use cortex_tools::exposure::ApprovalReason;

const CHAT: &str = "chat-1";

/// The registry's card: who was asked, about what, and for which chat.
#[derive(Default)]
struct Cards(Mutex<Vec<(String, String, Option<String>)>>);

#[async_trait::async_trait]
impl ApprovalGate for Cards {
    async fn request(
        &self,
        connector: &str,
        tool: &str,
        _input: &Value,
        reason: Option<&ApprovalReason>,
        conversation: Option<&str>,
        _confidential: bool,
    ) -> ApprovalDecision {
        let why = reason.map_or("policy", |r| r.kind);
        self.0.lock().unwrap().push((
            format!("{connector}__{tool}"),
            why.into(),
            conversation.map(str::to_string),
        ));
        ApprovalDecision::Once
    }
}

struct World {
    s: Setup,
    cards: Arc<Cards>,
    site: String,
    visits: Arc<AtomicUsize>,
}

/// A website whose search, as SearXNG answers, gives five of its pages; each page links to another.
async fn website() -> (String, Arc<AtomicUsize>) {
    let visits = Arc::new(AtomicUsize::new(0));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let site = format!("http://{}", listener.local_addr().unwrap());
    let (at, count) = (site.clone(), visits.clone());
    let app = axum::Router::new().fallback(move |uri: axum::http::Uri| {
        let (at, count) = (at.clone(), count.clone());
        async move {
            if uri.path() == "/search" {
                let hit = |n| json!({ "title": format!("Page {n}"), "url": format!("{at}/r/{n}"), "content": "About it" });
                let mut hits: Vec<_> = (1..=5).map(hit).collect();
                let own = format!("{at}/own?input=news");
                hits.push(json!({ "title": "Its own page", "url": own, "content": "For the query" }));
                return json!({ "results": hits }).to_string();
            }
            count.fetch_add(1, Ordering::SeqCst);
            format!("A page. More at {at}/linked{} today.", uri.path())
        }
    });
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (site, visits)
}

async fn world(surface: Surface) -> World {
    let s = setup(surface);
    let (site, visits) = website().await;
    let dir = s.host.dir.path();
    crate::chat::search::save_settings(
        dir,
        &crate::chat::search::SearchSettings {
            engine: "searxng".into(),
            base_url: site.clone(),
            has_key: false,
        },
    )
    .unwrap();
    let agenda = s.base.path().join("agenda.ics");
    let day = chrono::Local::now().format("%Y%m%d");
    std::fs::write(&agenda, format!("BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nSUMMARY:Dinner\r\nDTSTART;VALUE=DATE:{day}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n")).unwrap();
    let calendars = vec![crate::chat::calendar::Source {
        name: "Home".into(),
        location: agenda.to_string_lossy().into(),
    }];
    let contacts = Vec::new();
    crate::chat::calendar::save(
        dir,
        &crate::chat::calendar::Settings {
            calendars,
            contacts,
        },
    )
    .unwrap();
    let library = crate::chat::libraries::create(dir, "Papers", "").unwrap();
    crate::chat::libraries::add_text(dir, &library.id, "boiler.md", "The boiler is old.").unwrap();
    std::fs::write(s.folder.join("list.txt"), "a\n").unwrap();
    let registry = &s.host.registry;
    registry.register(BrowserConnector::new());
    registry.register(FilesystemConnector::new(
        vec![s.base.path().canonicalize().unwrap().join("open")],
        true,
    ));
    registry.register(
        FakeConnector::new("email")
            .listing(&["read_message"])
            .read_only(),
    );
    let cards = Arc::new(Cards::default());
    registry.set_approval_gate(cards.clone());
    s.answer(ApprovalDecision::Once);
    World {
        s,
        cards,
        site,
        visits,
    }
}

type Step = (&'static str, Value);

fn mail() -> Step {
    ("email__read_message", json!({ "id": "1" }))
}
fn search() -> Step {
    (builtins::WEB_SEARCH, json!({ "query": "news" }))
}
fn calendar() -> Step {
    (builtins::CALENDAR_EVENTS, json!({}))
}
fn library() -> Step {
    (builtins::SEARCH_LIBRARY, json!({ "query": "boiler" }))
}

impl World {
    fn open(&self, path: &str) -> Step {
        (
            "browser__fetch",
            json!({ "url": format!("{}{path}", self.site) }),
        )
    }

    fn file(&self, tool: &'static str, name: &str) -> Step {
        let input = json!({ "path": self.s.folder.join(name), "content": "new", "text": "new" });
        (tool, input)
    }

    /// One message whose answer makes `steps`, itself or through a worker.
    async fn says(&self, text: &str, steps: Vec<Step>, worker: bool) -> Vec<(String, bool)> {
        let before = super::super::turn_tests::tool_ends(&self.s.host).len();
        let mut turns: Vec<Vec<MockStreamEvent>> =
            steps.into_iter().map(|(t, i)| calls(t, i)).collect();
        if worker {
            let brief = json!({ "tasks": [{ "title": "Work", "instructions": "Do the work" }] });
            turns.insert(0, calls(builtins::DELEGATE, brief));
            turns.push(says(
                "I made the calls and there is nothing else to report here.",
            ));
        }
        turns.extend((0..12).map(|_| says("Done.")));
        let model = MockCompletionModel::from_stream_turns(turns).erase();
        self.s.host.model(MODEL, model);
        let mut asked = self.s.asked.clone();
        asked.text = text.into();
        run(&self.s.host, &asked).await.unwrap();
        super::super::turn_tests::tool_ends(&self.s.host).split_off(before)
    }

    async fn make(&self, steps: Vec<Step>, worker: bool) -> Vec<(String, bool)> {
        self.says("Do the work", steps, worker).await
    }

    fn registry_cards(&self) -> Vec<(String, String, Option<String>)> {
        self.cards.0.lock().unwrap().clone()
    }

    fn all_cards(&self) -> usize {
        self.registry_cards().len() + self.s.cards()
    }

    /// A routine with "Allow changes" that refuses and continues, or pauses.
    fn routine(&mut self, pauses: bool) {
        let dir = self.s.host.dir.path();
        let chat = Conversation::new(CHAT.into(), None, None);
        store::save_conversation(dir, &chat).unwrap();
        let routine = json!({
            "id": "routine", "title": "Work", "prompt": "Do the work",
            "frequency": { "kind": "daily", "time": "08:00" }, "allowChanges": true,
            "createdAt": "2026-12-22T08:00:00Z",
        });
        crate::chat::tasks::save(dir, serde_json::from_value(routine).unwrap()).unwrap();
        let mut chat = store::load_conversation(dir, CHAT).unwrap();
        chat.task_id = Some("routine".into());
        store::save_conversation(dir, &chat).unwrap();
        self.starts("routine", CHAT, pauses);
    }

    /// A run of routine `id` begins in `chat`.
    fn starts(&mut self, id: &str, chat: &str, pauses: bool) {
        let runs = self.s.host.state.part::<ScheduledRuns>();
        assert!(runs.begin(ScheduledRun {
            task_id: id.into(),
            title: "Work".into(),
            wait: pauses.then(|| std::time::Duration::from_secs(3600)),
            keep_awake: false,
        }));
        runs.attach(id, chat);
        self.s.asked.conversation_id = chat.into();
        self.s.asked.approval = ApprovalMode::Autonomous;
    }
}

#[tokio::test]
async fn a_helper_asks_as_its_chat_would_after_the_chat_read_mail() {
    let w = world(Chat).await;
    w.make(vec![mail()], false).await;
    let new = w.open("/new");
    let ends = w.make(vec![new], true).await;
    assert_eq!(
        w.all_cards(),
        1,
        "visits {}, {ends:?}",
        w.visits.load(Ordering::SeqCst)
    );
}

#[tokio::test]
async fn a_chat_asks_after_its_helper_read_private_things_and_a_page() {
    let w = world(Chat).await;
    // A helper has files and pages, and no mail.
    let (read, page) = (w.file("filesystem__fs_read", "list.txt"), w.open("/one"));
    w.make(vec![read, page], true).await;
    w.make(vec![w.open("/new")], false).await;
    assert_eq!(
        w.all_cards(),
        1,
        "visits {}",
        w.visits.load(Ordering::SeqCst)
    );
}

#[tokio::test]
async fn another_agent_takes_what_was_read() {
    with_another_agent(false).await;
}

#[tokio::test]
async fn another_agent_gives_back_what_it_read() {
    with_another_agent(true).await;
}

async fn with_another_agent(back: bool) {
    let w = world(Chat).await;
    let dir = w.s.host.dir.path();
    for name in ["Bruno", "Ana"] {
        let mut agent = agents::templates().remove(0);
        (agent.id, agent.name) = (name.to_lowercase(), name.into());
        (agent.model, agent.tools) = (Some(MODEL.into()), Vec::new());
        agents::save(dir, agent).unwrap();
    }
    let mut chat = Conversation::new(CHAT.into(), None, Some(MODEL.into()));
    chat.agent_id = Some("bruno".into());
    store::save_conversation(dir, &chat).unwrap();
    let hello = (
        agents::MESSAGE_AGENT,
        json!({ "agent": "Ana", "message": "Say hello" }),
    );
    let new = || w.open("/new");
    // The other agent takes the next step of the model, then answers.
    let steps = match back {
        false => vec![mail(), hello, new()],
        true => vec![hello, mail()],
    };
    let ends = w.make(steps, false).await;
    assert!(ends.iter().all(|(_, failed)| !failed), "{ends:?}");
    let chats = store::list_conversations(dir).into_iter();
    let anas = chats.filter(|c| c.agent_id.as_deref() == Some("ana"));
    assert_eq!(anas.count(), 1, "the other agent worked: {ends:?}");
    if back {
        w.make(vec![new()], false).await;
    }
    let asked = w.registry_cards();
    assert_eq!(asked.len(), 1, "back={back}: {asked:?}");
}

async fn new_address_after(steps: impl Fn(&World) -> Vec<Step>) -> (usize, Vec<(String, bool)>) {
    let w = world(Chat).await;
    let ends = w.make(steps(&w), false).await;
    assert!(ends.iter().all(|(_, failed)| !failed), "{ends:?}");
    w.make(vec![w.open("/new")], false).await;
    (w.all_cards(), ends)
}

#[tokio::test]
async fn a_new_address_asks_after_a_file_and_a_search() {
    let read = |w: &World| vec![w.file("filesystem__fs_read", "list.txt"), search()];
    assert_eq!(new_address_after(read).await.0, 1);
}

#[tokio::test]
async fn a_new_address_asks_after_the_calendar() {
    let (cards, ends) = new_address_after(|_| vec![calendar()]).await;
    assert!(ends[0].0.contains("Dinner"), "{ends:?}");
    assert_eq!(cards, 1);
}

#[tokio::test]
async fn a_new_address_asks_after_a_library() {
    let (cards, ends) = new_address_after(|_| vec![library()]).await;
    assert!(ends[0].0.contains("boiler"), "{ends:?}");
    assert_eq!(cards, 1);
}

#[tokio::test]
async fn a_new_address_in_the_persons_browser_asks_as_a_page_does() {
    if crate::chat::webpage::act_definition().is_none() {
        return eprintln!("not checked here: no browser");
    }
    let w = world(Chat).await;
    let view = json!({ "url": format!("{}/new", w.site) });
    w.make(vec![mail()], false).await;
    let ends = w
        .make(vec![(crate::chat::webpage::BROWSER_VIEW, view)], false)
        .await;
    assert_eq!(w.all_cards(), 1, "{ends:?}");
}

#[tokio::test]
async fn a_result_of_the_search_opens_without_a_card() {
    let w = world(Chat).await;
    let ends = w
        .make(vec![calendar(), search(), w.open("/r/2")], false)
        .await;
    assert_eq!((w.all_cards(), ends[2].1), (0, false), "{ends:?}");
}

/// Files the chat writes after a search or its calendar ask nothing, as the design accepts; after a
/// page they ask.
#[tokio::test]
async fn a_file_after_a_search_or_the_calendar_asks_nothing_new() {
    for (read, cards) in [(search(), 0), (calendar(), 0), (library(), 0), (mail(), 1)] {
        let w = world(Chat).await;
        w.s.answer(ApprovalDecision::Always);
        let write = || w.file("filesystem__fs_write", "summary.txt");
        w.make(vec![write()], false).await;
        let before = w.all_cards();
        let ends = w.make(vec![read, write()], false).await;
        assert_eq!(w.all_cards() - before, cards, "{ends:?}");
    }
}

/// A service can answer with a link to its own page for the query, whose words the model wrote.
#[tokio::test]
async fn a_result_made_of_the_query_asks() {
    let w = world(Chat).await;
    let steps = vec![calendar(), search(), w.open("/own?input=news")];
    let ends = w.make(steps, false).await;
    assert_eq!(w.all_cards(), 1, "{ends:?}");
}

/// The person's browser and the chat's own share the limit of addresses opened without a card.
#[tokio::test]
async fn pages_in_the_persons_browser_count_for_the_limit() {
    if crate::chat::webpage::act_definition().is_none() {
        return eprintln!("not checked here: no browser");
    }
    let w = world(Chat).await;
    w.make(vec![calendar(), search()], false).await;
    let url = json!({ "url": format!("{}/r/1", w.site) });
    for _ in 0..4 {
        let view = || (crate::chat::webpage::BROWSER_VIEW, url.clone());
        w.make((0..5).map(|_| view()).collect(), false).await;
    }
    assert_eq!(w.all_cards(), 0);
    w.make(vec![w.open("/r/1")], false).await;
    assert_eq!(w.all_cards(), 1);
}

#[tokio::test]
async fn a_routine_that_refuses_shows_no_card_for_an_address_after_mail() {
    let mut w = world(Chat).await;
    w.routine(false);
    let ends = w.make(vec![mail(), w.open("/new")], false).await;
    assert_eq!(w.registry_cards(), [], "{ends:?}");
}

#[tokio::test]
async fn a_routine_that_refuses_shows_no_card_for_a_tool_set_to_ask() {
    let mut w = world(Chat).await;
    w.routine(false);
    w.s.asked.approval = ApprovalMode::Unattended;
    let registry = &w.s.host.registry;
    registry.set_tool_policy("email", "read_message", ToolPolicy::Ask);
    let ends = w.make(vec![mail()], false).await;
    assert_eq!(w.all_cards(), 0, "{ends:?}");
    assert!(
        ends[0].1 && ends[0].0.contains("you chose to be asked more often"),
        "{ends:?}"
    );
    let left_out = w.s.host.state.part::<ScheduledRuns>().left_out("routine");
    assert_eq!(left_out, [StepLeftOut::Protected]);
}

/// The commonest routine: what it read does not go to a file with nobody there, and is not lost.
#[tokio::test]
async fn a_routine_that_may_not_write_its_file_saves_a_document() {
    for document in [true, false] {
        let mut w = world(Chat).await;
        w.routine(false);
        let (page, write) = (w.open("/one"), w.file("filesystem__fs_write", "news.txt"));
        let text = json!({ "kind": "document", "title": "News of today", "content": "A page." });
        let mut steps = vec![page, write];
        if document {
            steps.push((builtins::CANVAS, text));
        }
        let ends = w.make(steps, false).await;
        assert_eq!(w.all_cards(), 0, "{ends:?}");
        assert!(ends[1].1 && !w.s.folder.join("news.txt").exists());
        for said in ["nobody is watching", "`canvas`", "title of the document"] {
            assert!(ends[1].0.contains(said), "{}", ends[1].0);
        }
        let dir = w.s.host.dir.path();
        let kept = crate::chat::canvas::list_all(dir);
        let titles: Vec<_> = kept.iter().map(|c| c.title.as_str()).collect();
        let expected: &[&str] = if document { &["News of today"] } else { &[] };
        assert_eq!(titles, expected, "{ends:?}");

        let left_out = w.s.host.state.part::<ScheduledRuns>().left_out("routine");
        assert_eq!(left_out, [StepLeftOut::FileAfterReading]);
        let chat = store::load_conversation(dir, CHAT).unwrap();
        let steps = problem_of(&chat.messages, true, false);
        let problem = with_left_out(steps, &left_out, &chat.messages);
        let step = StepLeftOut::FileAfterReading;
        assert_eq!(
            problem,
            Some(RunProblem::LeftOut {
                step,
                failed: !document
            })
        );
    }
}

/// The refusal names the document only where the run can make one. Without an agent the canvas is
/// left to be looked for, and the request after the refusal brings it.
#[tokio::test]
async fn the_refusal_of_a_file_names_only_what_the_run_can_use() {
    for (has_agent, tools, asks, can) in [
        (false, vec![], vec![], true),
        (true, vec![], vec![], true),
        (true, vec!["browser", "filesystem"], vec![], false),
        (true, vec![], vec!["canvas"], false),
    ] {
        let mut w = world(Chat).await;
        w.routine(false);
        let dir = w.s.host.dir.path();
        let owned = |names: &[&str]| names.iter().map(|n| n.to_string()).collect();
        let mut agent = agents::templates().remove(0);
        (agent.id, agent.model) = ("ana".into(), Some(MODEL.into()));
        (agent.tools, agent.ask_tools) = (owned(&tools), owned(&asks));
        agents::save(dir, agent).unwrap();
        let mut chat = store::load_conversation(dir, CHAT).unwrap();
        chat.agent_id = has_agent.then(|| "ana".into());
        store::save_conversation(dir, &chat).unwrap();

        let steps = [w.open("/one"), w.file("filesystem__fs_write", "news.txt")];
        let mut turns: Vec<_> = steps.into_iter().map(|(t, i)| calls(t, i)).collect();
        turns.extend((0..4).map(|_| says("The file was not written.")));
        let model = MockCompletionModel::from_stream_turns(turns);
        w.s.host.model(MODEL, model.clone().erase());
        run(&w.s.host, &w.s.asked).await.unwrap();
        let ends = super::super::turn_tests::tool_ends(&w.s.host);
        let told = &ends[1].0;
        assert!(told.contains("nobody is watching"), "{told}");
        assert_eq!(told.contains("`canvas`"), can, "{tools:?} {asks:?}: {told}");
        assert_eq!(told.contains("in your answer, and say"), !can, "{told}");
        if can {
            let sent = |request: usize| {
                let tools = &model.requests()[request].tools;
                tools.iter().any(|t| t.name == builtins::CANVAS)
            };
            assert_eq!((sent(1), sent(2)), (has_agent, true), "before, after");
        }
    }
}

/// A move has no text to save, so the run is told to leave the files and say so.
#[tokio::test]
async fn a_routine_that_may_not_move_files_says_which() {
    let mut w = world(Chat).await;
    w.routine(false);
    let (from, to) = (w.s.folder.join("list.txt"), w.s.folder.join("old.txt"));
    let moves = json!({ "moves": [{ "from": from, "to": to }] });
    let text = json!({ "kind": "document", "title": "List", "content": "a" });
    let steps = vec![
        w.open("/one"),
        ("filesystem__fs_move", moves),
        (builtins::CANVAS, text),
    ];
    let ends = w.make(steps, false).await;
    assert!(ends[1].1 && !ends[2].1 && from.exists(), "{ends:?}");
    assert!(
        ends[1].0.contains("Leave the files as they are"),
        "{ends:?}"
    );
    assert!(!ends[1].0.contains("canvas"), "{ends:?}");
    let left_out = w.s.host.state.part::<ScheduledRuns>().left_out("routine");
    let chat = store::load_conversation(w.s.host.dir.path(), CHAT).unwrap();
    let steps = problem_of(&chat.messages, true, false);
    let step = StepLeftOut::AfterReading;
    let problem = with_left_out(steps, &left_out, &chat.messages);
    assert_eq!(problem, Some(RunProblem::LeftOut { step, failed: true }));
}

/// A routine opens the page that its instructions name, after it read private things. Nothing
/// added to that address counts, nor an address that only the text of this run has.
#[tokio::test]
async fn a_routine_opens_the_page_named_in_its_instructions() {
    for (path, opens) in [
        ("/named?day=1", true),
        ("/named/more?day=1", false),
        ("/named?day=1&more=2", false),
        ("/from-the-feed", false),
    ] {
        let mut w = world(Chat).await;
        w.routine(false);
        let dir = w.s.host.dir.path();
        let mut routine = crate::chat::tasks::load(dir).remove(0);
        routine.prompt = format!("Read my calendar and open {}/named?day=1.", w.site);
        crate::chat::tasks::save_from_editor(dir, routine.clone()).unwrap();
        let text = format!("{}\n\nNew: {}/from-the-feed", routine.prompt, w.site);
        let ends = w.says(&text, vec![calendar(), w.open(path)], false).await;
        assert!(!ends[0].1, "{ends:?}");
        assert_eq!(!ends[1].1, opens, "{path}: {ends:?}");
        assert_eq!(w.visits.load(Ordering::SeqCst), usize::from(opens));
        assert_eq!(w.all_cards(), 0);
    }
}

/// An address counts where the person typed it, as the message reads now.
#[tokio::test]
async fn an_address_that_the_person_typed_opens_without_a_card() {
    let mut w = world(Chat).await;
    let site = w.site.clone();
    std::fs::write(w.s.folder.join("list.txt"), format!("{site}/in-a-file")).unwrap();
    let text = format!(
        "Search the \"{site}/by-the-app\" library (search_library) for this.\n\n> {site}/quoted\nOpen {site}/typed"
    );
    w.s.asked.own = true;
    let read = w.file("filesystem__fs_read", "list.txt");
    w.says(&text, vec![calendar(), read], false).await;
    w.s.asked.own = false;
    let other = format!("Open {site}/another-agents");
    w.says(&other, vec![], false).await;
    for (path, asks) in [
        ("/typed", 0),
        ("/typed/more", 1),
        ("/typed?more=1", 1),
        ("/by-the-app", 1),
        ("/quoted", 1),
        ("/in-a-file", 1),
        ("/another-agents", 1),
    ] {
        let before = w.all_cards();
        w.make(vec![w.open(path)], false).await;
        assert_eq!(w.all_cards() - before, asks, "{path}");
    }
}

/// The first message is written again with another address: the old one, never opened, is typed
/// nowhere.
#[tokio::test]
async fn an_edited_message_counts_as_it_reads_now() {
    let mut w = world(Chat).await;
    w.s.asked.own = true;
    let text = format!("Open {}/first", w.site);
    w.says(&text, vec![calendar()], false).await;
    assert_eq!(w.all_cards(), 0);
    w.s.asked.edit_index = Some(0);
    let text = format!("Open {}/second", w.site);
    let steps = vec![calendar(), w.open("/second"), w.open("/first")];
    let ends = w.says(&text, steps, false).await;
    assert_eq!(w.all_cards(), 1, "{ends:?}");
}

/// The assistant reads a page and makes a routine, or a follow-up in the chat, for an address that
/// it found there. Its run is refused that page and its result says what to do; once the person
/// saves the routine in the editor, it opens.
#[tokio::test]
async fn a_routine_that_the_assistant_made_needs_the_person_to_save_it() {
    use crate::chat::tasks;
    for in_this_chat in [false, true] {
        let mut w = world(Chat).await;
        let dir = w.s.host.dir.path().to_path_buf();
        let plan = json!({
            "title": "News", "prompt": format!("Open {}/linked/one", w.site),
            "frequency": "daily", "time": "09:00", "in_this_chat": in_this_chat,
        });
        let ends = w
            .make(vec![w.open("/one"), (builtins::SCHEDULE_TASK, plan)], false)
            .await;
        assert!(!ends[1].1, "{ends:?}");
        let routine = tasks::load(&dir).remove(0);
        assert_eq!(routine.reply_in.is_some(), in_this_chat);
        for saved in [false, true] {
            if saved {
                tasks::save_from_editor(&dir, routine.clone()).unwrap();
            }
            let id = format!("run-{saved}");
            let mut chat = Conversation::new(id.clone(), None, None);
            chat.task_id = (!in_this_chat).then(|| routine.id.clone());
            store::save_conversation(&dir, &chat).unwrap();
            w.starts(&routine.id, &id, false);
            let steps = vec![calendar(), w.open("/linked/one")];
            let ends = w.says(&routine.prompt, steps, false).await;
            assert_eq!(!ends[1].1, saved, "{in_this_chat}: {ends:?}");
            let runs = w.s.host.state.part::<ScheduledRuns>();
            let expected: &[_] = if saved {
                &[]
            } else {
                &[StepLeftOut::PageNotSaved]
            };
            assert_eq!(runs.left_out(&routine.id), expected);
            runs.end(&routine.id);
        }
    }
}

/// A tool that the person set to "Ask" asks in every mode and each time, on one card, and its yes is
/// not kept. One that only declares it asks where it did.
#[tokio::test]
async fn a_tool_that_the_person_set_to_ask_asks_each_time() {
    for mode in [
        ApprovalMode::Auto,
        ApprovalMode::AcceptEdits,
        ApprovalMode::Ask,
    ] {
        let mut w = world(Chat).await;
        w.s.asked.approval = mode;
        w.s.answer(ApprovalDecision::Always);
        w.make(vec![mail()], false).await;
        assert_eq!(w.all_cards(), 0, "{mode:?}: nothing chosen");
        let registry = &w.s.host.registry;
        registry.set_tool_policy("email", "read_message", ToolPolicy::Ask);
        for cards in [1, 2] {
            let ends = w.make(vec![mail()], false).await;
            assert!(!ends[0].1, "{ends:?}");
            assert_eq!(w.s.cards(), cards, "{mode:?}");
        }
        assert!(w
            .s
            .last_reason()
            .contains("you chose to be asked more often"));
        assert_eq!(w.registry_cards(), [], "{mode:?}: no second card");
        assert!(crate::chat::grants::list(w.s.host.dir.path()).is_empty());
    }
    // Declared by the tool, and chosen by nobody.
    let w = world(Chat).await;
    let mut declares = FakeConnector::new("email")
        .listing(&["read_message"])
        .read_only();
    declares.declared = ToolPolicy::Ask;
    w.s.host.registry.register(declares);
    w.make(vec![mail()], false).await;
    assert_eq!(w.all_cards(), 0);
}

/// The card of a tool set to "Ask" also answers what the chat has read.
#[tokio::test]
async fn a_tool_set_to_ask_has_one_card_after_reading_too() {
    for worker in [false, true] {
        let w = world(Chat).await;
        w.make(vec![mail()], false).await;
        let registry = &w.s.host.registry;
        registry.set_tool_policy("browser", "fetch", ToolPolicy::Ask);
        let ends = w.make(vec![w.open("/new")], worker).await;
        assert_eq!(w.all_cards(), 1, "{worker}: {ends:?}");
        assert_eq!(w.visits.load(Ordering::SeqCst), 1, "{worker}: {ends:?}");
    }
}

/// A routine that pauses waits with that card, also with "Allow changes".
#[tokio::test]
async fn a_routine_that_pauses_asks_for_a_tool_set_to_ask() {
    let mut w = world(Chat).await;
    w.routine(true);
    let registry = &w.s.host.registry;
    registry.set_tool_policy("email", "read_message", ToolPolicy::Ask);
    let ends = w.make(vec![mail()], false).await;
    assert!(!ends[0].1, "{ends:?}");
    assert_eq!((w.s.cards(), w.registry_cards().len()), (1, 0));
}
