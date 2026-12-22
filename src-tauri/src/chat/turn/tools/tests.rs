//! Tests of the connector tools' approval: modes, grants and what asks in every mode.

use super::*;

fn tool(connector: Option<&str>, read_only: bool) -> ChatTool {
    ChatTool {
        name: "x".into(),
        description: String::new(),
        parameters: json!({}),
        connector_id: connector.map(Into::into),
        tool_name: "x".into(),
        read_only,
    }
}

#[test]
fn names_are_made_safe_for_providers() {
    assert_eq!(
        safe_name("mcp-github__search.code"),
        "mcp-github__search_code"
    );
    assert_eq!(safe_name(&"a".repeat(80)).len(), 64);
}

#[test]
fn schemas_become_objects_with_properties() {
    let schema = normalize_schema(&json!({"$schema": "x"}));
    assert_eq!(schema, json!({"type": "object", "properties": {}}));
    let kept = normalize_schema(&json!({"type": "object", "properties": {"a": {}}}));
    assert_eq!(kept["properties"], json!({"a": {}}));
}

#[test]
fn approval_follows_the_mode() {
    let none = json!({});
    let write = tool(Some("filesystem"), false);
    let shell = tool(Some("bash"), false);
    let read = tool(Some("filesystem"), true);
    assert!(needs_approval(&write, &none, ApprovalMode::Ask));
    // Auto's check: clear yes, a reason to ask, and unclear answers ask.
    assert_eq!(auto_check_verdict("ALLOW"), None);
    assert_eq!(auto_check_verdict("allow - fine"), None);
    assert_eq!(
        auto_check_verdict("ASK: it emails your whole team.").as_deref(),
        Some("it emails your whole team")
    );
    assert!(auto_check_verdict("Hmm, not sure").is_some());
    assert!(auto_check_prompt(
        "fix the typo",
        "filesystem__fs_write",
        &json!({"path": "a.md"})
    )
    .contains("fix the typo"));
    // Smart-approve: risky calls ask even in full auto.
    let rm = json!({"command": "cd build &&  rm   -rf  ./out"});
    assert_eq!(risk(&shell, &rm), Some("it deletes files recursively"));
    assert!(needs_approval(&shell, &rm, ApprovalMode::Auto));
    assert!(needs_approval(
        &shell,
        &json!({"args": ["git", "push --force"]}),
        ApprovalMode::AcceptEdits
    ));
    assert!(risk(&shell, &json!({"command": "ls -la && cargo test"})).is_none());
    assert!(!needs_approval(
        &shell,
        &json!({"command": "ls"}),
        ApprovalMode::Auto
    ));
    assert!(
        needs_approval(&write, &none, ApprovalMode::Plan),
        "plan mode refuses what would ask"
    );
    assert!(
        !needs_approval(&write, &none, ApprovalMode::Auto),
        "full auto asks for nothing"
    );
    assert!(!needs_approval(&write, &none, ApprovalMode::AcceptEdits));
    assert!(needs_approval(&shell, &none, ApprovalMode::AcceptEdits));
    assert!(!needs_approval(&read, &none, ApprovalMode::Ask));
    assert!(!needs_approval(&ask_user_tool(), &none, ApprovalMode::Ask));
}

/// "Edits on its own" settles the registry's own policy for file changes, and the other modes do
/// not: there the person's answer on the card does.
#[tokio::test]
async fn edits_on_its_own_changes_files_without_the_registry_asking() {
    let Some(s) = isolation_tests::setup() else {
        return;
    };
    let write = isolation_tests::tool("filesystem", "fs_write", false);
    let sandbox = crate::tools::connectors::bash::sandbox_available();
    for (mode, cards) in [
        (ApprovalMode::AcceptEdits, 0),
        (ApprovalMode::Auto, 0),
        (ApprovalMode::Ask, 1),
        (ApprovalMode::Unattended, 0),
        (ApprovalMode::Plan, 0),
    ] {
        s.host.approvals.lock().unwrap().clear();
        let out = test_calls::execute_with(
            &s.host,
            std::sync::Arc::new(crate::chat::models::decisor::Decisor::new()),
            &write,
            json!({ "path": s.alpha.tree.join("new.txt"), "content": "x" }),
            mode,
            &s.alpha.chat,
            &s.alpha.scope,
            &Target::Host,
        )
        .await;
        let edits = matches!(mode, ApprovalMode::AcceptEdits | ApprovalMode::Auto);
        if edits && !sandbox {
            eprintln!("not checked here: no sandbox runs on this computer");
            continue;
        }
        assert_eq!(out.is_error, !edits, "{mode:?}: {}", out.text);
        assert_eq!(s.host.approvals.lock().unwrap().len(), cards, "{mode:?}");
    }
}

#[test]
fn reading_the_web_needs_no_approval_but_posting_does() {
    let mut fetch = tool(Some("browser"), false);
    fetch.tool_name = "fetch".into();
    assert!(!needs_approval(
        &fetch,
        &json!({"url": "https://x"}),
        ApprovalMode::Ask
    ));
    assert!(!needs_approval(
        &fetch,
        &json!({"method": "get"}),
        ApprovalMode::Ask
    ));
    assert!(needs_approval(
        &fetch,
        &json!({"method": "POST"}),
        ApprovalMode::Ask
    ));
    let mut navigate = tool(Some("browser"), false);
    navigate.tool_name = "navigate".into();
    assert!(!needs_approval(&navigate, &json!({}), ApprovalMode::Ask));
}

#[test]
fn the_registry_offers_ask_user_even_without_connectors() {
    let registry = ToolRegistry::new();
    let tools = available(&registry, None, &SessionScope::global());
    assert_eq!(tools.len(), 1);
    assert_eq!(tools[0].name, ASK_USER);
    assert!(tools[0].definition().is_some());
}

#[test]
fn a_tool_kept_for_its_server_s_interface_is_not_offered() {
    use crate::tools::registry::testing::FakeConnector;
    use crate::tools::registry::ToolUi;
    let registry = ToolRegistry::new();
    let app_only = ToolUi {
        resource_uri: None,
        model: false,
        app: true,
    };
    let shown = ToolUi {
        resource_uri: Some("ui://news/panel".into()),
        model: true,
        app: true,
    };
    registry.register(
        FakeConnector::new("mcp-news")
            .listing(&["refresh", "headlines"])
            .with_ui("refresh", app_only, "")
            .with_ui("headlines", shown, "<p>"),
    );
    let names: Vec<String> = available(&registry, None, &SessionScope::global())
        .into_iter()
        .map(|t| t.name)
        .collect();
    assert!(
        names.contains(&"mcp-news__headlines".to_string()),
        "{names:?}"
    );
    assert!(
        !names.contains(&"mcp-news__refresh".to_string()),
        "{names:?}"
    );
}

#[tokio::test]
async fn an_interface_is_read_only_from_an_enabled_connector() {
    use crate::tools::registry::testing::FakeConnector;
    use crate::tools::registry::ToolUi;
    let registry = ToolRegistry::new();
    let shown = ToolUi {
        resource_uri: Some("ui://news/panel".into()),
        model: true,
        app: true,
    };
    registry.register(
        FakeConnector::new("mcp-news")
            .listing(&["headlines"])
            .with_ui("headlines", shown, "<p>news</p>"),
    );
    assert_eq!(
        registry
            .ui_resource("mcp-news", "ui://news/panel")
            .await
            .unwrap(),
        "<p>news</p>"
    );
    assert!(registry
        .ui_resource("mcp-other", "ui://news/panel")
        .await
        .is_err());
    registry.set_connector_enabled("mcp-news", false);
    assert!(registry
        .ui_resource("mcp-news", "ui://news/panel")
        .await
        .is_err());
}

#[test]
fn a_command_naming_the_app_s_data_always_asks() {
    let shell = tool(Some("bash"), false);
    let dir = std::path::Path::new("/data/cortex");
    let write = json!({ "command": "echo '{}' > /data/cortex/evals/trips/cases/a.json" });
    assert_eq!(
        risk_here(Some(dir), &shell, &write),
        Some(cortex_kernel::approval::PROTECTED)
    );
    assert!(risk_here(Some(dir), &shell, &json!({ "command": "cargo test" })).is_none());
    assert!(risk_here(None, &shell, &write).is_none());
}
