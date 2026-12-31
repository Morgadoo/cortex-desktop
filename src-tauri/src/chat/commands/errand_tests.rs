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
