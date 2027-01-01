//! The memories in turns (R5.10): a model elsewhere gets none that is confidential, and one on this
//! computer is told that there are some until it looks one up, which marks the chat.

use std::sync::Arc;

use cortex_artifacts::Classification::{self, Confidential, Internal};
use rig_core::test_utils::{MockCompletionModel, MockStreamEvent};
use serde_json::{json, Value};

use super::classification_tests::{project_chat, CLOUD, HERE, SECRET};
use super::runner::READ_CONFIDENTIAL;
use super::turn_tests::{calls, request, run, saved, says};
use super::*;
use crate::chat::host::testing::TestHost;
use crate::chat::kept_here;
use crate::chat::knowledge::{self, Page};
use crate::chat::memory::{self, Memories};

const TOLD: &str = "more saved facts";

/// Saves "The salary is SECRET" as `class`, and gives its id.
fn salary(host: &TestHost, class: Classification) -> String {
    let dir = host.dir.path();
    let fact = format!("The salary is {SECRET}");
    let add = |m: &mut Memories| memory::add(m, &fact, "user");
    let (_, saved) = kept_here::change(dir, add).unwrap();
    kept_here::classify::<Memories>(dir, &saved.id, class).unwrap();
    saved.id
}

/// Runs "What is the salary?" in chat-1, and gives each request the model got.
async fn asked(host: &Arc<TestHost>, on: &str, turns: Vec<Vec<MockStreamEvent>>) -> Vec<String> {
    let model = MockCompletionModel::from_stream_turns(turns);
    host.model(on, model.clone().erase());
    let mut turn = request("What is the salary?", ApprovalMode::Auto);
    turn.model = on.into();
    run(host, &turn).await.unwrap();
    let requests = model.requests();
    requests.iter().map(|r| format!("{r:?}")).collect()
}

fn recall() -> Vec<MockStreamEvent> {
    calls(builtins::RECALL, json!({ "query": "salary" }))
}

#[tokio::test]
async fn a_model_elsewhere_gets_no_confidential_memory() {
    for class in [Internal, Confidential] {
        let host = Arc::new(TestHost::new());
        let id = salary(&host, class);
        let all = asked(&host, CLOUD, vec![recall(), says("Done.")]).await;
        assert_eq!(all[0].contains(SECRET), class == Internal);
        assert_eq!(all[1].contains(SECRET), class == Internal);
        assert!(!all[1].contains(TOLD) && !all[1].contains(&id[..8]) || class == Internal);
        assert!(!saved(&host).confidential);
    }
}

#[tokio::test]
async fn a_model_elsewhere_does_not_change_one_it_may_not_read() {
    for (tool, args) in [
        (builtins::REMEMBER, json!({ "fact": "Nothing" })),
        (builtins::FORGET, json!({})),
    ] {
        let host = Arc::new(TestHost::new());
        let id = salary(&host, Confidential);
        let mut args: Value = args;
        args["id"] = id.clone().into();
        args["replaces"] = id.into();
        let all = asked(&host, CLOUD, vec![calls(tool, args), says("Done.")]).await;
        assert!(all[1].contains("No saved fact has that id."), "{tool}");
        let memories = memory::load(host.dir.path());
        assert!(memories.items[0].text.contains(SECRET), "{tool}");
    }
}

#[tokio::test]
async fn a_model_here_is_told_and_looking_one_up_marks_the_chat() {
    let host = Arc::new(TestHost::new());
    salary(&host, Confidential);
    let notices = |host: &TestHost| {
        let said = saved(host).notices.into_iter().map(|(_, text)| text);
        said.filter(|text| text == READ_CONFIDENTIAL).count()
    };
    let all = asked(&host, HERE, vec![says("Done.")]).await;
    assert!(all[0].contains(TOLD) && !all[0].contains(SECRET));
    assert!(!saved(&host).confidential && notices(&host) == 0);

    let all = asked(&host, HERE, vec![recall(), recall(), says("Done.")]).await;
    assert!(!all[0].contains(SECRET) && all[1].contains(SECRET));
    assert!(saved(&host).confidential);
    assert_eq!(notices(&host), 1);

    // The chat is confidential now, so they come by themselves and it is not said again.
    let all = asked(&host, HERE, vec![recall(), says("Done.")]).await;
    assert!(!all[0].contains(TOLD));
    assert_eq!(notices(&host), 1);
}

#[tokio::test]
async fn a_confidential_chat_gets_them_with_the_prompt() {
    let host = Arc::new(TestHost::new());
    salary(&host, Confidential);
    let mut chat = project_chat(&host, "chat-1", HERE, &[]);
    chat.confidential = true;
    store::save_conversation(host.dir.path(), &chat).unwrap();
    let all = asked(&host, HERE, vec![says("Done.")]).await;
    assert!(all[0].contains(SECRET) && !all[0].contains(TOLD));
}

/// The chat it came from is asked at each message, whatever the cache holds.
#[tokio::test]
async fn a_memory_follows_its_chat_between_two_messages() {
    let host = Arc::new(TestHost::new());
    let dir = host.dir.path().to_path_buf();
    let mut from = from_other(&host);
    let all = asked(&host, CLOUD, vec![says("Done.")]).await;
    assert!(all[0].contains(SECRET));
    from.confidential = true;
    store::save_conversation(&dir, &from).unwrap();
    let all = asked(&host, CLOUD, vec![recall(), says("Done.")]).await;
    assert!(!all.concat().contains(SECRET));
}

/// Saves "The salary is SECRET", which came from the chat "other", and gives that chat.
fn from_other(host: &TestHost) -> Conversation {
    let chat = project_chat(host, "other", CLOUD, &["Hello", "Hi"]);
    let filing = memory::Filing {
        conversation: Some("other".into()),
        ..Default::default()
    };
    let fact = format!("The salary is {SECRET}");
    let add = |m: &mut Memories| memory::add_filed(m, &fact, "assistant", filing);
    kept_here::change(host.dir.path(), add).unwrap();
    chat
}

/// With more facts than all of them fit, the search is over those that the model may read, also
/// when one in the middle of the list is left out.
#[tokio::test]
async fn leaving_one_out_does_not_mix_up_the_others() {
    let host = Arc::new(TestHost::new());
    let dir = host.dir.path().to_path_buf();
    let mut other = from_other(&host);
    let add = |m: &mut Memories| {
        for k in 0..30 {
            let fact = match k {
                20 => "What the salary buys: a ZEBRA".to_string(),
                _ => format!("Plant number {k} needs water"),
            };
            memory::add(m, &fact, "user")?;
        }
        Ok(())
    };
    kept_here::change(&dir, add).unwrap();
    other.confidential = true;
    store::save_conversation(&dir, &other).unwrap();
    let all = asked(&host, CLOUD, vec![says("Done.")]).await;
    assert!(all[0].contains("ZEBRA") && !all[0].contains(SECRET));
}

/// What a tool gave counts for the chat that read it, by the chat it came from.
#[tokio::test]
async fn a_chat_stays_for_a_memory_whose_chat_became_confidential() {
    let host = Arc::new(TestHost::new());
    let dir = host.dir.path();
    let mut other = from_other(&host);
    asked(&host, CLOUD, vec![recall(), says("Done.")]).await;
    let stays = || text_stays(&host.state, dir, Some("chat-1"), "").stays();
    assert!(!stays());
    other.confidential = true;
    store::save_conversation(dir, &other).unwrap();
    assert!(stays());
}

/// A copy of the data to try something in has no chats, so it is settled first.
#[test]
fn a_trial_copy_opens_nothing() {
    let host = TestHost::new();
    let dir = host.dir.path();
    let mut from = from_other(&host);
    from.confidential = true;
    store::save_conversation(dir, &from).unwrap();
    let trial = crate::chat::evals::trial_folder(dir).unwrap();
    assert!(!format!("{:?}", memory::load(&trial.dir)).contains(SECRET));
}

const TITLE: &str = "Payroll-TITLE";

fn page(host: &TestHost, class: Classification) -> String {
    let dir = host.dir.path();
    let body = format!("The salary is {SECRET}.");
    let id = knowledge::write(dir, None, TITLE, &body, "user", &[])
        .unwrap()
        .id;
    kept_here::classify::<Vec<Page>>(dir, &id, class).unwrap();
    id
}

#[tokio::test]
async fn a_model_elsewhere_gets_no_word_of_a_confidential_page() {
    for class in [Internal, Confidential] {
        let host = Arc::new(TestHost::new());
        let id = page(&host, class);
        let open = class == Internal;
        let turns = vec![
            calls(builtins::KNOWLEDGE_SEARCH, json!({ "query": "salary" })),
            calls(builtins::KNOWLEDGE_READ, json!({ "page": id })),
            says("Done."),
        ];
        let all = asked(&host, CLOUD, turns).await;
        // An open one goes by its title, and its text once it is found or read.
        assert!(all.iter().all(|request| request.contains(TITLE) == open));
        let text: Vec<bool> = all.iter().map(|request| request.contains(SECRET)).collect();
        assert_eq!(text, [false, open, open]);
        // Nor does it write over it.
        let write = json!({ "title": "New", "content": "Nothing", "id": id });
        let turns = vec![calls(builtins::KNOWLEDGE_WRITE, write), says("Done.")];
        asked(&host, CLOUD, turns).await;
        let pages = knowledge::load(host.dir.path());
        assert_eq!(pages[0].body.contains(SECRET), !open);
    }
}

#[tokio::test]
async fn a_model_here_looks_a_page_up_and_the_chat_says_so() {
    for tool in [builtins::KNOWLEDGE_SEARCH, builtins::KNOWLEDGE_READ] {
        let host = Arc::new(TestHost::new());
        let args = json!({ "query": "salary", "page": page(&host, Confidential) });
        let all = asked(&host, HERE, vec![calls(tool, args), says("Done.")]).await;
        assert!(all[0].contains(TOLD) && !all[0].contains(SECRET) && !all[0].contains(TITLE));
        assert!(all[1].contains(SECRET), "{tool}");
        let chat = saved(&host);
        assert!(chat.confidential);
        assert!(chat
            .notices
            .iter()
            .any(|(_, said)| said == READ_CONFIDENTIAL));
    }
}

/// A page the assistant writes names its chat, in a way that an earlier Cortex keeps, and follows it.
#[tokio::test]
async fn a_page_follows_the_chat_that_wrote_it() {
    let host = Arc::new(TestHost::new());
    let dir = host.dir.path().to_path_buf();
    let write = json!({ "title": TITLE, "content": SECRET, "sources": ["A letter"] });
    asked(
        &host,
        CLOUD,
        vec![calls(builtins::KNOWLEDGE_WRITE, write), says("Done.")],
    )
    .await;
    let written = knowledge::load(&dir).remove(0);
    assert_eq!(written.named_sources(), ["A letter"]);
    assert_eq!(written.class.now(), Internal);
    let mut chat = saved(&host);
    chat.confidential = true;
    store::save_conversation(&dir, &chat).unwrap();
    assert_eq!(knowledge::load(&dir)[0].class.now(), Confidential);
    kept_here::settle(&dir).unwrap();
    let open = crate::chat::at_rest::read_to_string(dir.join("chat/knowledge.json")).unwrap();
    assert!(!open.contains(SECRET));
}

/// With more pages than are recalled, the search is over those that the model may read, also when
/// one in the middle of the list is left out.
#[tokio::test]
async fn leaving_a_page_out_does_not_mix_up_the_others() {
    let host = Arc::new(TestHost::new());
    let dir = host.dir.path();
    let mut other = project_chat(&host, "other", CLOUD, &["Hello", "Hi"]);
    for (title, body, from) in [
        (TITLE, SECRET, vec!["<chat id=\"other\"/>".to_string()]),
        ("Garden", "Tomatoes in April.", vec![]),
        ("Bonus", "On top of the salary, a ZEBRA.", vec![]),
        ("Boat", "Paint it in May.", vec![]),
    ] {
        knowledge::write(dir, None, title, body, "user", &from).unwrap();
    }
    other.confidential = true;
    store::save_conversation(dir, &other).unwrap();
    let all = asked(&host, CLOUD, vec![says("Done.")]).await;
    assert!(all[0].contains("ZEBRA") && !all[0].contains(SECRET) && !all[0].contains(TITLE));
}

/// What a tool reads brings both marks of the chat it came from: its class, and that it had read
/// content from outside. What is in every prompt brings none.
#[tokio::test]
async fn an_entry_read_by_a_tool_keeps_both_marks() {
    let from = ["<chat id=\"other\"/>".to_string()];
    for (tool, args) in [
        (builtins::RECALL, json!({ "query": "salary" })),
        (builtins::KNOWLEDGE_SEARCH, json!({ "query": "salary" })),
        (builtins::KNOWLEDGE_READ, json!({ "page": TITLE })),
    ] {
        for outside in [true, false] {
            let host = Arc::new(TestHost::new());
            let mut other = from_other(&host);
            let dir = host.dir.path();
            let body = format!("The salary is {SECRET}.");
            knowledge::write(dir, None, TITLE, &body, "assistant", &from).unwrap();
            other.confidential = true;
            store::save_conversation(dir, &other).unwrap();
            if outside {
                host.registry.record_outside("other", None);
            }
            let seen = || host.registry.outside("chat-1").seen();
            asked(&host, HERE, vec![says("Done.")]).await;
            assert_eq!(seen(), 0, "the prompt alone");
            for turn in 0..2 {
                let read = calls(tool, args.clone());
                let all = asked(&host, HERE, vec![read, says("Done.")]).await;
                assert!(all[1].contains(SECRET), "{tool}");
                assert_eq!(seen(), u32::from(outside), "{tool} {turn}");
            }
            assert!(saved(&host).confidential, "{tool}");
        }
    }
}

/// Nothing that lasts is changed in Plan, or by a run that may not change anything: neither list, and
/// not by replacing or forgetting a confidential one either.
#[tokio::test]
async fn what_may_not_be_saved_changes_neither_list() {
    for (tool, args) in [
        (builtins::REMEMBER, json!({ "fact": "Nothing" })),
        (
            builtins::REMEMBER,
            json!({ "fact": "Nothing", "replaces": "" }),
        ),
        (builtins::FORGET, json!({ "id": "" })),
        (
            builtins::KNOWLEDGE_WRITE,
            json!({ "title": TITLE, "content": "Nothing" }),
        ),
    ] {
        for (mode, changes) in [
            (ApprovalMode::Auto, true),
            (ApprovalMode::Plan, false),
            (ApprovalMode::Unattended, false),
        ] {
            let host = Arc::new(TestHost::new());
            let dir = host.dir.path().to_path_buf();
            let fact = salary(&host, Confidential);
            page(&host, Confidential);
            let mut args = args.clone();
            for key in ["replaces", "id"] {
                if args[key].is_string() {
                    args[key] = fact.clone().into();
                }
            }
            let files = || {
                let lists = ["memories", "knowledge"];
                let open = lists.map(|l| std::fs::read(dir.join(format!("chat/{l}.json"))).ok());
                let kept = lists.map(|l| {
                    std::fs::read(dir.join(format!("chat/canvases/confidential-{l}.json"))).ok()
                });
                (open, kept)
            };
            let before = files();
            let model = MockCompletionModel::from_stream_turns(vec![
                calls(tool, args.clone()),
                says("Done."),
                says("Done."),
            ]);
            host.model(HERE, model.erase());
            let mut turn = request("Note it", mode);
            turn.model = HERE.into();
            run(&host, &turn).await.unwrap();
            assert_eq!(files() != before, changes, "{tool} {args} in {mode:?}");
        }
    }
}

/// What becomes of the messages of a chat leaves the class of what was saved from it as it was, also
/// when what a message referred to becomes confidential only afterwards.
#[test]
fn a_change_of_its_chat_leaves_the_class_of_an_entry() {
    let from = ["<chat id=\"other\"/>".to_string()];
    for way in ["delete", "rewrite", "edit", "another version", "branch"] {
        for before in [true, false] {
            let host = TestHost::new();
            let dir = host.dir.path();
            from_other(&host);
            knowledge::write(dir, None, TITLE, SECRET, "assistant", &from).unwrap();
            let plan = crate::chat::canvas::write(dir, "x", None, Some("Pay"), "x", "user");
            let plan = plan.unwrap().id;
            let said = format!("About <artifact id=\"{plan}\" title=\"Pay\"/>");
            project_chat(&host, "other", CLOUD, &[&said, "Noted.", "And?", "Yes."]);
            let classes = || {
                let facts = memory::load(dir).items.into_iter().map(|m| m.class.now());
                let pages = knowledge::load(dir).into_iter().map(|p| p.class.now());
                facts.chain(pages).collect::<Vec<_>>()
            };
            let class = |class| super::classification_tests::classify(&host, &plan, class);
            if before {
                class(Confidential);
                kept_here::settle(dir).unwrap();
                assert_eq!(classes(), [Confidential; 2]);
            }
            let mut chat = store::load_conversation(dir, "other").unwrap();
            let edit = TurnRequest {
                edit_index: Some(0),
                ..TurnRequest::default()
            };
            match way {
                "delete" => store::delete_exchange(&mut chat, 0).unwrap(),
                "rewrite" => store::rewrite_message(&mut chat, 0, "Hello").unwrap(),
                "edit" => apply_request(&mut chat, &edit, "Hello").unwrap(),
                "another version" => {
                    // The one that refers to it is the second, and the first is shown again.
                    chat.messages[0] = Message::user("Hello");
                    apply_request(&mut chat, &edit, &said).unwrap();
                    store::select_version(&mut chat, 0, 0).unwrap();
                }
                _ => {
                    store::branch_copy(&mut chat, Some(1), false).unwrap();
                    chat.id = "copy".into();
                }
            }
            store::save_conversation(dir, &chat).unwrap();
            class(Confidential);
            assert_eq!(classes(), [Confidential; 2], "{way}, before: {before}");
            kept_here::settle(dir).unwrap();
            for list in ["memories", "knowledge"] {
                let open = dir.join(format!("chat/{list}.json"));
                let open = crate::chat::at_rest::read_to_string(open).unwrap();
                assert!(!open.contains(SECRET), "{way} {list}");
            }
            // The chat itself counts for what its messages say now.
            let stays = crate::chat::references::saved_chat_stays(dir, "other");
            assert_eq!(stays, way == "branch", "{way}");
            // And it is open again with what it followed, also from the trash.
            store::delete_conversation(dir, "other").unwrap();
            assert_eq!(classes(), [Confidential; 2], "{way}");
            class(Internal);
            assert_eq!(classes(), [Internal; 2], "{way}");
        }
    }
}

/// A model elsewhere that saves the very text of a confidential fact is not told that there is one.
#[tokio::test]
async fn saving_what_is_confidential_already_tells_nothing() {
    let mut said = Vec::new();
    for known in [true, false] {
        let host = Arc::new(TestHost::new());
        if known {
            salary(&host, Confidential);
        }
        let fact = json!({ "fact": format!("The salary is {SECRET}") });
        let turns = vec![calls(builtins::REMEMBER, fact), says("Done.")];
        asked(&host, CLOUD, turns).await;
        let items = memory::load(host.dir.path()).items;
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].class.now() == Confidential, known);
        let chat = serde_json::to_string(&saved(&host).messages).unwrap();
        assert!(!chat.contains(&items[0].id[..8]), "{known}");
        said.push(chat.contains("Saved."));
    }
    assert_eq!(said, [true; 2]);
}
