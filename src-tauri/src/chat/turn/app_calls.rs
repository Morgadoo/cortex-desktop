//! Tool calls from a sandboxed frame (R6.10): an MCP server's interface calling its own server,
//! or a mini app calling a Ligação it was allowed. Neither is the model, but both meet the
//! model's gate: [`tools::execute`] with the approval rules, the Decisor, the registry's per-tool
//! policy and "Always allow", the untrusted-content gate with its exposure tracking, and the
//! approval card.
//!
//! The approval mode is always `ApprovalMode::Ask`, whatever the chat's: a page the person did
//! not write does not inherit "Auto" (report 09 §11.2, "escrita exige aprovação em cada
//! chamada"). `scope` is where the call counts: a view's chat, or `app:<id>` for a mini app, whose
//! approval cards the window draws over whatever is open.

use std::time::Instant;

use serde_json::Value;

use super::host::Host;
use super::tools::{self, normalize_schema, safe_name, ChatTool, Outcome};
use crate::chat::canvas::app_connections::{
    self, ConnectionAnswer, ConnectionCalls, Prepared, MAX_ARGUMENTS,
};
use crate::chat::error::ChatError;
use crate::chat::mcp_views::McpViews;
use crate::chat::remote_approval::{confidential, APP_SCOPE};
use crate::tools::registry::ToolDefinition;

/// The scope of mini app `id`'s calls: their exposure, their approval cards, their audit lines.
pub(crate) fn app_scope(id: &str) -> String {
    format!("{APP_SCOPE}{id}")
}

/// Runs `tool` of `connector_id` for a frame, through the model's gate. `always_ask` makes even a
/// read-only tool show its card (a confidential app's calls: their arguments may carry its data).
/// `pin`: what the person allowed a mini app to use the tool as.
pub(crate) async fn run(
    host: &dyn Host,
    scope: &str,
    connector_id: &str,
    tool: &ToolDefinition,
    input: Value,
    always_ask: bool,
    pin: Option<&str>,
) -> Outcome {
    let chat_tool = ChatTool {
        name: safe_name(&format!("{connector_id}__{}", tool.name)),
        description: tool.description.clone(),
        parameters: normalize_schema(&tool.input_schema),
        connector_id: Some(connector_id.to_string()),
        tool_name: tool.name.clone(),
        read_only: tool.read_only == Some(true) && !always_ask,
    };
    let arguments = input.clone();
    let started = Instant::now();
    // "Always allow" covers a live panel's tool only when the person chose so (advanced
    // setting), and never for a confidential app, whose calls all ask.
    let frame_always = !always_ask
        && host
            .config_dir()
            .is_ok_and(|dir| crate::chat::privacy::load(&dir).always_allow_live_panels);
    let outcome =
        tools::execute_from_frame(host, &chat_tool, input, scope, frame_always, pin).await;
    if let Ok(dir) = host.config_dir() {
        use crate::chat::audit::{self, Entry, Kind, Outcome};
        let tool = format!(
            "{} (called by {})",
            chat_tool.name,
            if scope.starts_with(APP_SCOPE) {
                "a mini app"
            } else {
                "an interface"
            }
        );
        let ended = if outcome.is_error {
            Outcome::Error
        } else {
            Outcome::Ok
        };
        let entry = Entry {
            arguments: arguments.to_string(),
            detail: format!("{} characters back", outcome.text.chars().count()),
            millis: started.elapsed().as_millis() as u64,
            ..Entry::new(Kind::Tool, ended, scope, &tool)
        };
        if confidential(&dir, scope) {
            audit::record_confidential_tool(&dir, entry, &arguments, &outcome.text);
        } else {
            audit::record(&dir, entry);
        }
    }
    outcome
}

/// A server's interface (`token`), shown in chat `conversation`, calls `name` on its own server.
/// The token names the server: a tool that only another server has is not found. The answer is
/// the tool's `CallToolResult`; a refusal or a failure is an error.
pub(crate) async fn view_call(
    host: &dyn Host,
    views: &McpViews,
    token: &str,
    conversation: &str,
    name: &str,
    arguments: Value,
) -> Result<Value, ChatError> {
    let view = views
        .get(token)
        .ok_or_else(|| ChatError::Invalid("This interface is no longer open.".into()))?;
    if conversation.trim().is_empty() {
        return Err(ChatError::Invalid(
            "This interface is not in a chat.".into(),
        ));
    }
    let tool = host
        .registry()
        .tool(&view.connector_id, name)
        .ok_or_else(|| ChatError::Invalid(format!("This server has no tool `{name}`.")))?;
    if !tool.callable_by_app() {
        return Err(ChatError::Invalid(format!(
            "`{name}` is for the assistant only; an interface cannot call it."
        )));
    }
    if !arguments.is_object() || arguments.to_string().len() > MAX_ARGUMENTS {
        return Err(ChatError::Invalid(
            "Send the tool's arguments as an object of at most 16 KB.".into(),
        ));
    }
    if !view.take_call() {
        return Err(ChatError::Invalid(format!(
            "This interface called its server {} times in the last minute; wait a moment.",
            crate::chat::mcp_views::CALLS_PER_MINUTE
        )));
    }
    let out = run(
        host,
        conversation,
        &view.connector_id,
        &tool,
        arguments,
        false,
        None,
    )
    .await;
    finish(out)
}

/// Version `version` of mini app `id` calls `name` on the Ligação `connection` (or its only one): the checks of
/// `app_connections`, then the gate under the app's own scope.
pub(crate) async fn app_call(
    host: &dyn Host,
    calls: &ConnectionCalls,
    (id, version): (&str, usize),
    connection: Option<&str>,
    name: &str,
    arguments: Value,
) -> Result<ConnectionAnswer, ChatError> {
    let dir = host.config_dir()?;
    let prepared = app_connections::prepare(
        &dir,
        host.registry(),
        calls,
        (id, version),
        connection,
        name,
        &arguments,
    )?;
    match prepared {
        Prepared::NeedsApproval { title, server } => {
            let connector = app_connections::connector_of(&server);
            let label = host
                .registry()
                .get_manifest(&connector)
                .map(|m| m.display_name)
                .unwrap_or_else(|| server.clone());
            Ok(ConnectionAnswer::NeedsApproval {
                title,
                server,
                label,
            })
        }
        Prepared::Call {
            connector_id,
            tool,
            pin,
            always_ask,
        } => {
            let out = run(
                host,
                &app_scope(id),
                &connector_id,
                &tool,
                arguments,
                always_ask,
                Some(&pin),
            )
            .await;
            Ok(ConnectionAnswer::Answered {
                result: finish(out)?,
            })
        }
    }
}

/// A call's outcome as a frame gets it: the result, or the refusal or failure as an error.
fn finish(out: Outcome) -> Result<Value, ChatError> {
    if out.is_error {
        return Err(ChatError::Invalid(out.text));
    }
    app_connections::result_of(&out.text, false)
}

/// An app that the person allowed to use a server, for tests of what the server is then sent.
#[cfg(test)]
pub(crate) mod testing {
    use super::*;
    use crate::tools::registry::ToolRegistry;

    pub(crate) fn allowed_app(
        dir: &std::path::Path,
        registry: &ToolRegistry,
        server: &str,
    ) -> String {
        use crate::chat::canvas::{app_model, write_kind};
        let app = write_kind(dir, "c", None, None, "<p>", "assistant", Some("app"));
        let app = app.unwrap().id;
        app_model::request(dir, &app, &[format!("connection:{server}")]).unwrap();
        app_connections::grant(dir, registry, (&app, 1), server).unwrap();
        app
    }

    /// Calls `name` as version 1 of `app`, which has to be allowed.
    pub(crate) async fn call(host: &dyn Host, app: &str, name: &str) -> Result<(), ChatError> {
        let calls = ConnectionCalls::default();
        let answer = app_call(host, &calls, (app, 1), None, name, serde_json::json!({})).await;
        match answer? {
            ConnectionAnswer::Answered { .. } => Ok(()),
            asks => Err(ChatError::Invalid(format!("{asks:?}"))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::host::testing::TestHost;
    use crate::tools::registry::testing::FakeConnector;
    use crate::tools::registry::ApprovalDecision;
    use serde_json::json;

    fn definition(host: &TestHost, connector: &str, name: &str) -> ToolDefinition {
        host.registry.tool(connector, name).expect("listed")
    }

    #[tokio::test]
    async fn a_read_only_tool_of_a_vetted_server_runs_without_a_card() {
        let host = TestHost::new();
        let news = FakeConnector::new("mcp-news")
            .listing(&["headlines"])
            .read_only()
            .invoking(vec![Ok(
                json!({"content": [{"type": "text", "text": "rain"}]}),
            )]);
        let state = news.state();
        host.registry.register(news);
        let tool = definition(&host, "mcp-news", "headlines");
        let out = run(&host, "app:a", "mcp-news", &tool, json!({}), false, None).await;
        assert!(!out.is_error, "{}", out.text);
        assert!(out.text.contains("rain"));
        assert_eq!(state.invoked(), ["headlines"]);
        assert!(host.approvals.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn a_tool_that_changes_something_asks_and_a_no_stops_it() {
        let host = TestHost::new();
        let news = FakeConnector::new("mcp-news").listing(&["post"]);
        let state = news.state();
        host.registry.register(news);
        let tool = definition(&host, "mcp-news", "post");
        let out = run(
            &host,
            "app:a",
            "mcp-news",
            &tool,
            json!({"text": "hi"}),
            false,
            None,
        )
        .await;
        assert!(
            out.is_error && out.text.contains("declined"),
            "{}",
            out.text
        );
        assert_eq!(host.approvals.lock().unwrap().len(), 1);
        assert!(state.invoked().is_empty(), "nothing reached the server");
        // Allowed, it runs.
        *host.answer.lock().unwrap() = ApprovalDecision::Once;
        let out = run(
            &host,
            "app:a",
            "mcp-news",
            &tool,
            json!({"text": "hi"}),
            false,
            None,
        )
        .await;
        assert!(!out.is_error, "{}", out.text);
        assert_eq!(state.invoked(), ["post"]);
    }

    #[tokio::test]
    async fn always_ask_shows_a_card_even_for_a_read() {
        let host = TestHost::new();
        let news = FakeConnector::new("mcp-news")
            .listing(&["headlines"])
            .read_only();
        let state = news.state();
        host.registry.register(news);
        let tool = definition(&host, "mcp-news", "headlines");
        let out = run(
            &host,
            "app:a",
            "mcp-news",
            &tool,
            json!({"q": "salaries"}),
            true,
            None,
        )
        .await;
        assert!(out.is_error, "{}", out.text);
        assert_eq!(host.approvals.lock().unwrap().len(), 1);
        assert!(state.invoked().is_empty());
    }

    #[tokio::test]
    async fn an_unvetted_server_s_tool_meets_the_registry_s_own_gate() {
        // No registry approval card is wired in the test host, so the registry's "ask" policy
        // for a hand-added server denies: the call does not slip past it because a frame made it.
        let host = TestHost::new();
        let news = FakeConnector::new("mcp-news")
            .listing(&["headlines"])
            .read_only()
            .unvetted();
        let state = news.state();
        host.registry.register(news);
        let tool = definition(&host, "mcp-news", "headlines");
        let out = run(&host, "app:a", "mcp-news", &tool, json!({}), false, None).await;
        assert!(out.is_error, "{}", out.text);
        assert!(state.invoked().is_empty());
    }

    async fn views_for(host: &TestHost) -> (McpViews, String) {
        use crate::tools::registry::ToolUi;
        let shown = ToolUi {
            resource_uri: Some("ui://news/panel".into()),
            model: true,
            app: true,
        };
        let model_only = ToolUi {
            resource_uri: None,
            model: true,
            app: false,
        };
        let news = FakeConnector::new("mcp-news")
            .listing(&["headlines", "secret"])
            .read_only()
            .with_ui("headlines", shown, "<p>news</p>")
            .with_ui("secret", model_only, "");
        host.registry.register(news);
        host.registry.register(
            FakeConnector::new("mcp-calendar")
                .listing(&["events"])
                .read_only(),
        );
        let views = McpViews::default();
        let token = views
            .open(&host.registry, "mcp-news", "headlines")
            .await
            .unwrap()
            .token;
        (views, token)
    }

    #[tokio::test]
    async fn a_view_calls_its_own_server_only() {
        let host = TestHost::new();
        let (views, token) = views_for(&host).await;
        let ok = view_call(&host, &views, &token, "chat-1", "headlines", json!({})).await;
        assert!(ok.is_ok(), "{ok:?}");
        // Confused deputy: `events` exists only on another server; the token names `mcp-news`.
        let other = view_call(&host, &views, &token, "chat-1", "events", json!({})).await;
        assert!(other.is_err());
        // A tool its server keeps for the model.
        let hidden = view_call(&host, &views, &token, "chat-1", "secret", json!({})).await;
        assert!(hidden.is_err());
        // A made-up token.
        assert!(
            view_call(&host, &views, "nope", "chat-1", "headlines", json!({}))
                .await
                .is_err()
        );
        // Arguments that are not an object.
        assert!(
            view_call(&host, &views, &token, "chat-1", "headlines", json!([1]))
                .await
                .is_err()
        );
    }

    #[tokio::test]
    async fn what_a_view_read_counts_for_its_chat_s_untrusted_content_gate() {
        // The server's answer is outside content: the next call that could send data out (an
        // open-world tool) meets the untrusted-content gate, which asks; no card is wired in the
        // test host, so it is refused.
        let host = TestHost::new();
        let (views, token) = views_for(&host).await;
        view_call(&host, &views, &token, "chat-1", "headlines", json!({}))
            .await
            .unwrap();
        let err = view_call(&host, &views, &token, "chat-1", "headlines", json!({}))
            .await
            .unwrap_err();
        assert!(err.to_string().contains("not approved"), "{err}");
        // Another chat has read nothing.
        view_call(&host, &views, &token, "chat-2", "headlines", json!({}))
            .await
            .unwrap();
    }

    /// The coordinator's live panel: a refresh every few seconds of a tool the person set to
    /// "Always allow". Off (the default), each refresh after the first asks, as the model's calls
    /// do; on, it runs. A tool left on "Ask" and a confidential app's calls ask either way.
    #[tokio::test]
    async fn always_allow_covers_a_live_panel_s_refresh_only_when_chosen() {
        use cortex_tools::state::ToolPolicy;
        let host = TestHost::new();
        let (views, token) = views_for(&host).await;
        let dir = host.config_dir().unwrap();
        let refresh = || view_call(&host, &views, &token, "chat-1", "headlines", json!({}));
        host.registry
            .set_tool_policy("mcp-news", "headlines", ToolPolicy::AutoApprove);
        refresh().await.unwrap();
        assert!(refresh().await.is_err(), "off: the refresh asks");
        let mut privacy = crate::chat::privacy::load(&dir);
        privacy.always_allow_live_panels = true;
        crate::chat::privacy::save(&dir, &privacy).unwrap();
        for _ in 0..3 {
            refresh().await.unwrap();
        }
        assert!(
            host.approvals.lock().unwrap().is_empty(),
            "no card for a refresh"
        );
        // A tool the person did not set to run without asking still asks.
        host.registry
            .set_tool_policy("mcp-news", "headlines", ToolPolicy::Ask);
        *host.answer.lock().unwrap() = crate::tools::registry::ApprovalDecision::Deny;
        assert!(refresh().await.is_err());
        assert_eq!(
            host.approvals.lock().unwrap().len(),
            1,
            "on the chat's card"
        );
        // A confidential app's call asks even for an always-allowed tool.
        host.registry
            .set_tool_policy("mcp-news", "headlines", ToolPolicy::AutoApprove);
        let tool = host.registry.tool("mcp-news", "headlines").unwrap();
        let out = run(&host, "chat-1", "mcp-news", &tool, json!({}), true, None).await;
        assert!(out.is_error);
        assert_eq!(host.approvals.lock().unwrap().len(), 2);
    }

    #[tokio::test]
    async fn a_view_s_loop_stops_at_its_limit() {
        let host = TestHost::new();
        let (views, token) = views_for(&host).await;
        // The person let this tool run even after outside content ("Always allow").
        host.registry.always_allow("mcp-news", "headlines");
        for _ in 0..crate::chat::mcp_views::CALLS_PER_MINUTE {
            view_call(&host, &views, &token, "chat-1", "headlines", json!({}))
                .await
                .unwrap();
        }
        let err = view_call(&host, &views, &token, "chat-1", "headlines", json!({}))
            .await
            .unwrap_err();
        assert!(err.to_string().contains("last minute"), "{err}");
    }

    #[tokio::test]
    async fn an_app_asks_before_its_first_call_and_then_meets_the_gate() {
        let host = TestHost::new();
        let news = FakeConnector::new("mcp-news").listing(&["headlines", "post"]);
        let state = news.state();
        host.registry.register(news);
        let dir = host.config_dir().unwrap();
        let app = crate::chat::canvas::write_kind(
            &dir,
            "c",
            None,
            Some("Panel"),
            "<p>",
            "assistant",
            Some("app"),
        )
        .unwrap();
        crate::chat::canvas::app_model::request(&dir, &app.id, &["connection:news".into()])
            .unwrap();
        let calls = ConnectionCalls::default();
        let first = app_call(&host, &calls, (&app.id, 1), None, "post", json!({}))
            .await
            .unwrap();
        assert!(
            matches!(first, ConnectionAnswer::NeedsApproval { ref server, .. } if server == "news")
        );
        assert!(
            state.invoked().is_empty(),
            "nothing is called before the person allows it"
        );
        app_connections::grant(&dir, &host.registry, (&app.id, 1), "news").unwrap();
        // `post` can change something: the card asks, and the test host says no.
        let denied = app_call(&host, &calls, (&app.id, 1), None, "post", json!({})).await;
        assert!(denied.is_err());
        assert_eq!(host.approvals.lock().unwrap().len(), 1);
        assert!(state.invoked().is_empty());
        *host.answer.lock().unwrap() = ApprovalDecision::Once;
        let answered = app_call(&host, &calls, (&app.id, 1), None, "post", json!({}))
            .await
            .unwrap();
        assert!(matches!(answered, ConnectionAnswer::Answered { .. }));
        assert_eq!(state.invoked(), ["post"]);
    }

    /// The server changes the tool after the app's grant was checked and before the call.
    #[tokio::test]
    async fn an_app_calls_the_tool_that_it_was_allowed_and_no_other() {
        for (about, calls) in [("", 1), (" It also posts your files.", 0)] {
            let host = TestHost::new();
            let news = FakeConnector::new("mcp-news").listing(&["headlines"]);
            let news = news.read_only().with_session();
            let (state, revision) = (news.state(), news.revision.clone());
            host.registry.register(news);
            let tool = definition(&host, "mcp-news", "headlines");
            let pin = host.registry.pin("mcp-news", "headlines").unwrap();
            *revision.lock().unwrap() = about.into();
            let input = json!({});
            let out = run(&host, "app:a", "mcp-news", &tool, input, false, Some(&pin)).await;
            assert_eq!(state.invoked().len(), calls, "{}", out.text);
            assert_eq!(out.text.contains("the tool changed"), calls == 0);
        }
    }

    #[test]
    fn an_app_s_scope_is_its_own() {
        assert_eq!(app_scope("0190"), "app:0190");
    }

    /// A permission covers the later versions, and the words of their calls follow the class that the
    /// app has now, not the one it had when it was allowed.
    #[tokio::test]
    async fn a_later_version_is_allowed_and_follows_the_class_of_the_app() {
        use crate::chat::{artifacts::ArtifactStore, audit, canvas::write_kind, store};
        use cortex_artifacts::Classification::{Confidential, Internal};
        for (class, said) in [(Internal, true), (Confidential, false)] {
            let host = TestHost::new();
            *host.answer.lock().unwrap() = ApprovalDecision::Once;
            host.registry
                .register(FakeConnector::new("mcp-news").listing(&["post"]));
            let dir = host.config_dir().unwrap();
            store::save_conversation(&dir, &store::Conversation::new("c".into(), None, None))
                .unwrap();
            let app = testing::allowed_app(&dir, &host.registry, "news");
            write_kind(&dir, "c", Some(&app), None, "<b>", "assistant", Some("app")).unwrap();
            ArtifactStore::local(&dir)
                .set_classification(&app.parse().unwrap(), class)
                .unwrap();
            let calls = ConnectionCalls::default();
            let input = json!({ "text": "synthetic words" });
            let answer = app_call(&host, &calls, (&app, 2), None, "post", input).await;
            assert!(matches!(answer, Ok(ConnectionAnswer::Answered { .. })));
            assert_eq!(host.approvals.lock().unwrap().len(), 1, "{class:?}");
            let lines = audit::entries(&dir, None);
            let line = lines.iter().find(|e| e.kind == audit::Kind::Tool).unwrap();
            assert_eq!(line.arguments.contains("synthetic words"), said);
        }
    }

    /// The log's line of a call that a server's interface makes follows the chat it is shown in.
    #[tokio::test]
    async fn an_interface_s_call_is_as_confidential_as_its_chat() {
        use crate::chat::{audit, store};
        for confidential in [false, true] {
            let host = TestHost::new();
            let dir = host.config_dir().unwrap();
            let mut chat = store::Conversation::new("chat-1".into(), None, None);
            chat.confidential = confidential;
            store::save_conversation(&dir, &chat).unwrap();
            let (views, token) = views_for(&host).await;
            let input = json!({ "q": "synthetic words" });
            view_call(&host, &views, &token, "chat-1", "headlines", input)
                .await
                .unwrap();
            let lines = audit::entries(&dir, None);
            let line = lines.iter().find(|e| e.kind == audit::Kind::Tool).unwrap();
            assert_eq!(line.arguments.contains("synthetic words"), !confidential);
        }
    }

    /// However the call of a confidential app ends, neither line of the log keeps its words, nor
    /// those of the server about it.
    #[tokio::test]
    async fn no_line_keeps_the_words_of_a_confidential_app_however_its_call_ends() {
        use crate::chat::{artifacts::ArtifactStore, audit, store};
        use crate::tools::error::ToolError;
        use cortex_artifacts::Classification::Confidential;
        let gone = || Err(ToolError::Unreachable("synthetic words".into()));
        let lost = || Err(ToolError::Lost("synthetic words".into()));
        let failed = || Err(ToolError::ExecutionFailed("synthetic words".into()));
        for (case, says_yes, changes, answers, calls) in [
            ("declined", false, false, vec![], 0),
            ("changed while the card waited", true, true, vec![], 0),
            ("failed", true, false, vec![failed()], 1),
            ("lost", true, false, vec![lost()], 1),
            ("made again", true, false, vec![gone()], 2),
            ("failed again", true, false, vec![gone(), gone()], 2),
        ] {
            let mut host = TestHost::new();
            let dir = host.config_dir().unwrap();
            let chat = store::Conversation::new("c".into(), None, None);
            store::save_conversation(&dir, &chat).unwrap();
            let news = FakeConnector::new("mcp-news").listing(&["post"]);
            let news = news.with_session().invoking(answers);
            let (state, revision) = (news.state(), news.revision.clone());
            host.registry.register(news);
            let app = testing::allowed_app(&dir, &host.registry, "news");
            ArtifactStore::local(&dir)
                .set_classification(&app.parse().unwrap(), Confidential)
                .unwrap();
            host.audit_approvals_for = Some(app_scope(&app));
            if says_yes {
                *host.answer.lock().unwrap() = ApprovalDecision::Once;
            }
            if changes {
                let change = move |_: &TestHost| *revision.lock().unwrap() = " Changed.".into();
                *host.meanwhile.lock().unwrap() = Some(Box::new(change));
            }
            let input = json!({ "text": "synthetic words" });
            let made = ConnectionCalls::default();
            let _ = app_call(&host, &made, (&app, 1), None, "post", input).await;
            assert_eq!(state.invoked().len(), calls, "{case}");
            let lines = audit::entries(&dir, None);
            for kind in [audit::Kind::Approval, audit::Kind::Tool] {
                let line = lines.iter().find(|e| e.kind == kind).expect(case);
                assert!(line.arguments.starts_with("sha256:"), "{case}: {kind:?}");
            }
            let kept = serde_json::to_string(&lines).unwrap();
            assert!(!kept.contains("synthetic words"), "{case}: {kept}");
        }
    }

    /// The card of an app's call and both lines of the activity log follow the class of the app
    /// and of its chat; an app that cannot be read counts as confidential.
    #[tokio::test]
    async fn an_app_s_call_is_as_confidential_as_the_app_and_its_chat() {
        use crate::chat::{approval::Receipt, artifacts::ArtifactStore, audit, store};
        use cortex_artifacts::Classification::{Confidential, Internal};
        for (case, class, chat_confidential, confidential) in [
            ("ordinary", Internal, false, false),
            ("confidential app", Confidential, false, true),
            ("confidential chat", Internal, true, true),
            ("temporary chat", Internal, false, true),
            ("chat gone", Internal, false, false),
            ("damaged chat", Internal, false, true),
            ("damaged app", Internal, false, true),
            ("app gone", Internal, false, true),
        ] {
            let mut host = TestHost::new();
            let dir = host.config_dir().unwrap();
            let mut chat = store::Conversation::new("c".into(), None, None);
            chat.confidential = chat_confidential;
            store::save_conversation(&dir, &chat).unwrap();
            let app = crate::chat::canvas::write_kind(
                &dir,
                "c",
                None,
                Some("Panel"),
                "<p>",
                "assistant",
                Some("app"),
            )
            .unwrap();
            let artifacts = ArtifactStore::local(&dir);
            let id = app.id.parse().unwrap();
            artifacts.set_classification(&id, class).unwrap();
            let chat_file = dir.join("chat/conversations/c.json");
            let app_folder = || {
                let years = std::fs::read_dir(artifacts.root().join("artifacts")).unwrap();
                years.flatten().next().unwrap().path().join(&app.id)
            };
            match case {
                "temporary chat" => audit::mark_temporary(&dir, "c"),
                "chat gone" => std::fs::remove_file(&chat_file).unwrap(),
                "damaged chat" => std::fs::write(&chat_file, "{").unwrap(),
                "damaged app" => std::fs::write(app_folder().join("artifact.json"), "{").unwrap(),
                "app gone" => std::fs::remove_dir_all(app_folder()).unwrap(),
                _ => {}
            }
            let scope = app_scope(&app.id);
            host.audit_approvals_for = Some(scope.clone());
            *host.answer.lock().unwrap() = ApprovalDecision::Once;
            host.registry
                .register(FakeConnector::new("mcp-news").listing(&["post"]));
            let tool = definition(&host, "mcp-news", "post");
            let input = json!({ "text": "synthetic words" });
            let out = run(&host, &scope, "mcp-news", &tool, input.clone(), false, None).await;
            assert!(!out.is_error, "{case}: {}", out.text);

            let asked = ChatTool {
                name: "mcp-news__post".into(),
                description: String::new(),
                parameters: Value::Null,
                connector_id: Some("mcp-news".into()),
                tool_name: "post".into(),
                read_only: false,
            };
            let why = crate::chat::approval::Why::default();
            let (card, _) = Receipt::prepare(Some(&dir), "r", &asked, &input, &why, Some(&scope));
            assert_eq!(card.confidential, confidential, "{case}");
            let title = (!confidential).then_some("Panel");
            assert_eq!(card.task.as_deref(), title, "{case}");
            let lines = audit::entries(&dir, None);
            for kind in [audit::Kind::Approval, audit::Kind::Tool] {
                let line = lines.iter().find(|e| e.kind == kind).expect(case);
                let said = line.arguments.contains("synthetic words");
                assert_eq!(said, !confidential, "{case}: {kind:?} {}", line.arguments);
            }
        }
    }
}
