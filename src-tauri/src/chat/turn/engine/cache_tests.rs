//! A cacheable request (change `dogfood-fixes-1`): tools loaded by `find_tools` go after the ones
//! already sent, so the prefix the provider cached stays the same, and Anthropic's own API is
//! asked to cache while other providers' requests are left as they were.

use rig_core::completion::{CacheRetention, CompletionRequest};
use serde_json::json;

use super::turn_parts::{prompt_cache, sent_tools};
use crate::chat::turn::deferred::Deferral;
use cortex_kernel::tool::ChatTool;

fn tool(name: &str, connector: Option<&str>) -> ChatTool {
    ChatTool {
        name: name.into(),
        description: format!("{name} does things"),
        parameters: json!({ "type": "object" }),
        connector_id: connector.map(Into::into),
        tool_name: name.into(),
        read_only: true,
    }
}

#[test]
fn loaded_tools_join_at_the_end_in_the_order_they_were_found() {
    // Two deferred tools sit between the always-sent ones in the offered list.
    let offered = [
        tool("bash__run", Some("bash")),
        tool(crate::chat::sandbox::RUN_CODE, None),
        tool("fs__read", Some("filesystem")),
        tool(crate::chat::script_tools::RUN_SCRIPT, None),
        tool("web_search", None),
    ];
    let defer = Deferral {
        connectors: false,
        occasional: true,
        asks_to_change: false,
    };
    let names = |loaded: &[String]| -> Vec<String> {
        sent_tools(&offered, defer, loaded)
            .into_iter()
            .map(|d| d.name.to_string())
            .collect()
    };
    let before = names(&[]);
    assert_eq!(before, ["bash__run", "fs__read", "web_search"]);
    let loaded = [
        crate::chat::script_tools::RUN_SCRIPT.to_string(),
        crate::chat::sandbox::RUN_CODE.to_string(),
    ];
    let after = names(&loaded);
    assert_eq!(
        after[..3],
        before[..],
        "the tools already sent stay a prefix"
    );
    assert_eq!(after[3..], loaded[..], "found tools follow, as found");
}

#[test]
fn only_anthropic_s_own_api_is_asked_to_cache() {
    let call = || CompletionRequest::new(rig_core::completion::Message::user("hi"));
    assert_eq!(
        prompt_cache(call(), "anthropic/claude-haiku-5-5")
            .options
            .cache,
        Some(CacheRetention::Short)
    );
    for other in [
        "openai/claude-haiku-5-5",
        "openrouter/anthropic/claude-haiku-5-5",
        "llamacpp/x",
    ] {
        assert_eq!(prompt_cache(call(), other).options.cache, None, "{other}");
    }
}
