//! One connector call through the gate and to the connector, as a chat's turn makes it.

use super::*;
use crate::chat::models::decisor::Decisor;

/// Saves `chat` and opens a folder to every chat, with the Shell on, as an account that lets the
/// assistant work in chats has it.
pub(in crate::chat::turn) fn open_folder(host: &crate::chat::host::testing::TestHost, chat: &str) {
    let dir = host.dir.path();
    let conversation = crate::chat::store::Conversation::new(chat.into(), None, None);
    crate::chat::store::save_conversation(dir, &conversation).unwrap();
    let open = dir.join("open");
    std::fs::create_dir_all(&open).unwrap();
    let file = dir.join("accounts/local/settings.json");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let account = json!({ "filesystem_allowed_roots": [open], "bash_enabled": true });
    std::fs::write(file, account.to_string()).unwrap();
}

/// [`execute`] with the Decisor a test scripts, no reviewer and nothing recorded.
#[allow(clippy::too_many_arguments)]
pub(in crate::chat::turn) async fn execute_with(
    host: &dyn Host,
    decisor: std::sync::Arc<Decisor>,
    tool: &ChatTool,
    input: Value,
    mode: ApprovalMode,
    chat: &str,
    scope: &SessionScope,
    target: &Target,
) -> Outcome {
    let dir = host.config_dir().expect("a data folder");
    let call = Call {
        host,
        dir: &dir,
        chat,
        tool,
        input: &input,
        mode,
        target,
        restore_point: false,
        unsaved: None,
        repository: false,
        isolated: false,
        quiet: false,
        confidential: false,
        pin: None,
    };
    let opinions = Opinions {
        notes: &Default::default(),
        decisor,
        review: None,
    };
    execute(&call, scope, opinions, None, false).await
}
