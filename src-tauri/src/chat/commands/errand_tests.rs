//! What the window asks a model for besides the turns, called as the window calls it.

use std::sync::Arc;

use rig_core::completion::message::Message;
use serde_json::{json, Value};
use tauri::Manager;

use super::testing::{call, window};
use crate::chat::engine::classification_tests::{about_a_secret, elsewhere, far_server, FAR};
use crate::chat::host::testing::TestHost;
use crate::chat::store::{self, Conversation};
use crate::chat::ChatState;

/// What the app asks on the side goes by the same reading as the turn: what is typed, translated
/// or improved, and the next questions, in a chat that refers to confidential content.
#[tokio::test(flavor = "multi_thread")]
async fn no_errand_on_a_chat_that_refers_to_confidential_content_is_asked_elsewhere() {
    let host = Arc::new(TestHost::new());
    let dir = host.dir.path();
    let (url, got) = elsewhere("Something else entirely").await;
    far_server(&host, url);
    let secret = about_a_secret(&host);
    for (id, text) in [("open", "Plan the dinners"), ("closed", secret.as_str())] {
        let mut chat = Conversation::new(id.into(), None, Some(FAR.into()));
        chat.messages = vec![Message::user(text), Message::assistant("Done, here it is.")];
        store::save_conversation(dir, &chat).unwrap();
    }
    let (app, window) = window(
        dir,
        tauri::generate_handler![
            super::chat_complete_prompt,
            super::chat_follow_ups,
            super::chat_translate,
            super::chat_improve_text
        ],
    );
    app.manage(ChatState::default());
    let ask = |id: &str, text: &str| {
        let common = |more: Value| {
            let mut all = json!({ "model": FAR, "text": text, "id": id, "conversationId": id });
            all.as_object_mut()
                .unwrap()
                .extend(more.as_object().unwrap().clone());
            all
        };
        [
            ("chat_complete_prompt", common(json!({}))),
            ("chat_follow_ups", common(json!({}))),
            ("chat_translate", common(json!({ "language": "French" }))),
            ("chat_improve_text", common(json!({ "instruction": "" }))),
        ]
        .map(|(name, arguments)| {
            got.lock().unwrap().clear();
            let _ = call(&window, name, arguments);
            let asked = got.lock().unwrap().len();
            (name, asked)
        })
    };
    let plain = "a sentence to work on";
    assert!(
        ask("open", plain).iter().all(|(_, n)| *n > 0),
        "{:?}",
        ask("open", plain)
    );
    assert!(
        ask("closed", plain).iter().all(|(_, n)| *n == 0),
        "{:?}",
        ask("closed", plain)
    );
    // By what the text itself refers to, in a chat that refers to nothing.
    let typed = ask("open", &secret);
    assert!(
        typed
            .iter()
            .all(|(name, n)| *n == 0 || *name == "chat_follow_ups"),
        "{typed:?}"
    );
}

/// "Improve" on a knowledge page, whose text is asked with the page's id, in no chat.
#[tokio::test(flavor = "multi_thread")]
async fn a_confidential_page_is_not_improved_elsewhere() {
    use crate::chat::{kept_here, knowledge};
    let host = Arc::new(TestHost::new());
    let dir = host.dir.path();
    let (url, got) = elsewhere("Something else entirely").await;
    far_server(&host, url);
    let page = knowledge::write(dir, None, "Pay", "The salary", "user", &[]).unwrap();
    let (app, window) = window(dir, tauri::generate_handler![super::chat_improve_text]);
    app.manage(ChatState::default());
    let asked = || {
        got.lock().unwrap().clear();
        let asked =
            json!({ "model": FAR, "text": "The salary", "instruction": "", "artifactId": page.id });
        let _ = call(&window, "chat_improve_text", asked);
        let asked = got.lock().unwrap().len();
        asked
    };
    assert!(asked() > 0);
    let class = cortex_artifacts::Classification::Confidential;
    kept_here::classify::<Vec<knowledge::Page>>(dir, &page.id, class).unwrap();
    assert_eq!(asked(), 0);
}

/// The window says which results by id. What it adds to them is not read, a confidential one stays,
/// and a question that refers to one is asked of nobody elsewhere.
#[tokio::test(flavor = "multi_thread")]
async fn an_answer_from_results_takes_no_text_from_the_window() {
    use crate::chat::libraries;
    let host = Arc::new(TestHost::new());
    let dir = host.dir.path();
    let (url, got) = elsewhere("On Monday [1].").await;
    far_server(&host, url);
    let secret = about_a_secret(&host);
    for (name, text) in [
        ("Handbook", "The rota changes on Monday."),
        ("Pay", "Rota bonus"),
    ] {
        let library = libraries::create(dir, name, "").unwrap();
        libraries::add_text(dir, &library.id, "doc", text).unwrap();
        if name == "Pay" {
            let class = cortex_artifacts::Classification::Confidential;
            libraries::set_classification(dir, &library.id, class).unwrap();
        }
    }
    let (app, window) = window(
        dir,
        tauri::generate_handler![
            super::chat_search_everything,
            super::chat_answer_from_results
        ],
    );
    app.manage(ChatState::default());
    let search = |query: &str| {
        let asked = json!({ "query": query, "web": true });
        call(&window, "chat_search_everything", asked).unwrap()
    };
    // The engine is a server of this test, which answers: no real one is asked in its place.
    let asked = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let count = asked.clone();
    let engine = axum::Router::new().fallback(move || async move {
        count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let hit = json!({ "title": "A page", "url": "https://example.org/a", "content": "Text" });
        axum::Json(json!({ "results": [hit] }))
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base_url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, engine).await.unwrap() });
    let settings = crate::chat::search::SearchSettings {
        engine: "searxng".into(),
        base_url,
        has_key: false,
    };
    crate::chat::search::save_settings(dir, &settings).unwrap();
    let times = || asked.load(std::sync::atomic::Ordering::SeqCst);
    search("dinners");
    assert_eq!(times(), 1);
    let private = search(&secret);
    assert_eq!(times(), 1, "{private}");
    let note = private["notes"].to_string();
    assert!(note.contains("The web was not searched"), "{private}");
    let found = json!({ "query": "rota", "web": false });
    let found = call(&window, "chat_search_everything", found).unwrap();
    let mut cards = found["cards"].as_array().unwrap().clone();
    assert_eq!(cards.len(), 2, "{found}");
    for card in &mut cards {
        card["snippet"] = json!("FORGED");
    }
    let answer = |query: &str, cards: &[Value]| {
        let asked = json!({ "model": FAR, "query": query, "cards": cards });
        call(&window, "chat_answer_from_results", asked)
    };
    answer("When does the rota change?", &cards).unwrap();
    let sent = got.lock().unwrap()[0].to_string();
    assert!(sent.contains("Monday"), "{sent}");
    assert!(
        !sent.contains("bonus") && !sent.contains("FORGED"),
        "{sent}"
    );
    assert!(answer(&secret, &cards).is_err());
    assert_eq!(got.lock().unwrap().len(), 1);
}

/// The library page's test box and the search of everything ask with what was typed there.
#[tokio::test(flavor = "multi_thread")]
async fn no_search_that_refers_to_confidential_content_is_asked_elsewhere() {
    use crate::chat::embeddings::reach_tests::far_embeddings;
    let name = "no_search_that_refers_to_confidential_content_is_asked_elsewhere";
    if !crate::chat::audit::isolated(name) {
        return;
    }
    let host = Arc::new(TestHost::new());
    let given = far_embeddings(host.dir.path()).await;
    let secret = format!("acordo {}", about_a_secret(&host));
    let (app, window) = window(
        host.dir.path(),
        tauri::generate_handler![super::chat_search_libraries, super::chat_search_everything],
    );
    app.manage(ChatState::default());
    let ask = |query: &str| {
        given.lock().unwrap().clear();
        let one = call(&window, "chat_search_libraries", json!({ "query": query }));
        let first = given.lock().unwrap().len();
        let all = json!({ "query": query, "web": false });
        let all = call(&window, "chat_search_everything", all);
        assert!(one.unwrap().to_string().contains("denunciar"));
        assert!(all.unwrap().to_string().contains("denunciar"));
        (first, given.lock().unwrap().len() - first)
    };
    assert_eq!(ask(&secret), (0, 0));
    let (one, all) = ask("acordo");
    assert!(one > 0 && all > 0);
}
