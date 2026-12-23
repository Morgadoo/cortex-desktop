//! What a turn does differently on a built-in model, whose thinking takes the place of a short
//! answer.

use serde_json::json;

use super::*;

const HERE: &str = "local/qwen3.5-9b";
const CLOUD: &str = "mock/main";

#[test]
fn an_errand_on_a_built_in_model_goes_without_thinking() {
    let errand = |reference: &str| {
        let mut request = CompletionRequest::new(Message::user("A title, please."));
        request.additional_params = Some(json!({ "seed": 1 }));
        crate::chat::connect::as_errand(reference, request).additional_params
    };
    assert_eq!(
        errand(HERE),
        Some(json!({ "seed": 1, "chat_template_kwargs": { "enable_thinking": false } }))
    );
    for elsewhere in [CLOUD, "llamacpp/qwen3.5-9b", "localai/x"] {
        assert_eq!(errand(elsewhere), Some(json!({ "seed": 1 })), "{elsewhere}");
    }
}
