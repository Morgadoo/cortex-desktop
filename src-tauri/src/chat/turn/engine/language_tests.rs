//! An agent with a machine is told the interface's language (change `agent-computer-ux`): it
//! narrated in English between screen actions to a person whose interface is in Portuguese.

use std::sync::Arc;

use rig_core::test_utils::MockCompletionModel;

use super::turn_tests::{request, run, says};
use super::*;
use crate::chat::host::testing::TestHost;

const MODEL: &str = "mock/main";

/// The system prompt agent `machine` (with a machine or not) gets for a message sent from `ui`.
async fn prompt_for(machine: bool, ui: Option<&str>) -> String {
    let host = Arc::new(TestHost::new());
    let model = MockCompletionModel::from_stream_turns(vec![says("Olá.")]);
    host.model(MODEL, model.clone().erase());
    let d = host.dir.path();
    let mut agent = crate::chat::agents::templates().remove(0);
    agent.id = "navegador".into();
    agent.machine = machine.then(Default::default);
    crate::chat::agents::save(d, agent).unwrap();
    if machine {
        let config = crate::chat::machines::MachineConfig::default();
        crate::chat::agents::machine::set_machine(d, "navegador", Some(config)).unwrap();
    }
    let mut chat = Conversation::new("chat-1".into(), None, Some(MODEL.into()));
    chat.agent_id = Some("navegador".into());
    store::save_conversation(d, &chat).unwrap();
    let mut asked = request("Abre a Wikipédia", ApprovalMode::Auto);
    asked.ui_language = ui.map(str::to_string);
    run(&host, &asked).await.unwrap();
    format!("{:?}", model.requests()[0])
}

#[tokio::test]
async fn an_agent_with_a_machine_is_told_the_interface_language() {
    let sent = prompt_for(true, Some("pt")).await;
    assert!(
        sent.contains("The app's interface is in European Portuguese"),
        "{sent}"
    );
    assert!(sent.contains("the short notes between your actions included"));
    // Ordinary chat gets context without the narration directive.
    let plain = prompt_for(false, Some("pt")).await;
    assert!(!plain.contains("The app's interface is in"));
    assert!(plain.contains("Cortex Desktop"));
    assert!(plain.to_lowercase().contains(std::env::consts::OS));
    assert!(plain.contains("interface: European Portuguese"));
    assert!(plain.contains("Dictation, voice and connections"));
}
