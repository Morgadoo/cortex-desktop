//! A stopped machine still owns the turn after a restart. No container or network needed.

use super::turn_tests::{calls, request, run, says};
use super::*;
use crate::chat::{host::testing::TestHost, machines};
use crate::tools::connectors::{browser::BrowserConnector, filesystem::FilesystemConnector};
use cortex_machines::{allowlist, egress};
use rig_core::test_utils::MockCompletionModel;
use serde_json::json;

fn desktop(dir: tempfile::TempDir, folder: &std::path::Path) -> TestHost {
    let host = TestHost {
        dir,
        ..TestHost::new()
    };
    host.registry
        .register(FilesystemConnector::new(vec![folder.into()], true));
    host.registry.register(BrowserConnector::new());
    host.registry.set_connector_enabled("browser", true);
    host.registry.set_connector_enabled("filesystem", true);
    host
}

#[tokio::test]
async fn desktop_tools_cannot_bypass_a_saved_machine_before_or_after_restart() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("host-only.txt");
    std::fs::write(&file, "host-only-marker").unwrap();
    let mut dir = tempfile::tempdir().unwrap();
    let mut agent = agents::templates().remove(0);
    agent.id = "isolated".into();
    agent.tools.clear(); // Every tool allowed by the agent, including future connector actions.
    agents::save(dir.path(), agent).unwrap();
    let mut chat = Conversation::new("chat-1".into(), None, None);
    // Avoid a background title writer retaining the old host during restart.
    chat.title = "Boundary".into();
    chat.agent_id = Some("isolated".into());
    store::save_conversation(dir.path(), &chat).unwrap();

    // Positive control: the desktop really does have access to this file and browser.
    let host = Arc::new(desktop(dir, folder.path()));
    let read = || calls("filesystem__fs_read", json!({"path": file}));
    let model = MockCompletionModel::from_stream_turns(vec![read(), says("Done.")]);
    host.model("mock/main", model.clone().erase());
    let req = request("Check access", ApprovalMode::Auto);
    run(&host, &req).await.unwrap();
    assert!(host.events().iter().any(|e| matches!(
        e, ChatEvent::ToolEnd { output, is_error: false, .. } if output.contains("host-only-marker")
    )));
    for name in ["browser__fetch", "filesystem__fs_read", "web_search"] {
        assert!(
            model.requests()[0].tools.iter().any(|t| t.name == name),
            "{name}"
        );
    }
    // Start the machine chat with no earlier host output in its history.
    store::save_conversation(host.dir.path(), &chat).unwrap();
    agents::machine::set_machine(
        host.dir.path(),
        "isolated",
        Some(machines::MachineConfig {
            domains: vec!["allowed.example".into()],
            ..Default::default()
        }),
    )
    .unwrap();
    dir = Arc::into_inner(host).unwrap().dir;
    for _ in 0..2 {
        let host = Arc::new(desktop(dir, folder.path()));
        let config = agents::find(host.dir.path(), "isolated")
            .unwrap()
            .machine
            .unwrap();
        let head = egress::parse(
            b"CONNECT refused.example:443 HTTP/1.1\r\nHost: refused.example:443\r\n\r\n",
        )
        .unwrap();
        assert_eq!(
            egress::check(&head, config.network, |h| allowlist::listed(
                &config.domains,
                h
            )),
            Err(egress::Refusal::NotListed)
        );
        let model = MockCompletionModel::from_stream_turns(vec![
            read(),
            calls("browser__fetch", json!({"url":"https://refused.example/"})),
            calls("web_search", json!({"query":"refused.example"})),
            says("Done."),
        ]);
        host.model("mock/main", model.clone().erase());
        run(&host, &req).await.unwrap();
        let sent = model.requests();
        assert!(sent[0].tools.iter().any(|t| t.name == "computer"));
        for tool in &sent[0].tools {
            assert!(!tool.name.starts_with("filesystem__"));
            assert!(!tool.name.starts_with("browser__"));
            assert!(!matches!(
                tool.name.as_str(),
                "web_search" | "browser_view" | "browser_act" | "read_document"
            ));
        }
        assert!(!serde_json::to_string(&sent.last().unwrap().chat_history)
            .unwrap()
            .contains("host-only-marker"));
        let refusals = host.events().into_iter().filter(|e| matches!(
            e, ChatEvent::ToolEnd { output, is_error: true, .. } if output == machines::HOST_TOOLS_UNAVAILABLE
        )).count();
        assert_eq!(refusals, 3);
        assert!(host.approvals.lock().unwrap().is_empty());
        dir = Arc::into_inner(host).unwrap().dir;
    }
}
