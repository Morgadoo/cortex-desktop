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
