//! The restore point of a code task's worktree that a turn makes before its first edit.

use super::steps::TurnSteps;
use super::*;

impl TurnSteps<'_> {
    /// Makes the turn's restore point before the first step that may change a file. Without it
    /// the turn goes on, and its deletes ask.
    pub(super) async fn checkpoint_before_writes(&mut self) {
        if self.restore_point.is_none()
            && self.conversation.code_task_id.is_some()
            && self.request.approval != ApprovalMode::Plan
            && self.calls.iter().any(|c| edits_files(c, &self.offered))
        {
            let failed = make_restore_point(&self.config_dir, &self.conversation).await;
            self.restore_point = Some(failed.is_none());
            if let Some(text) = failed {
                super::limits::note(self.host, self.id, &mut self.conversation, text);
            }
        }
    }
}

/// Whether a call may change the files of the chat's folder: a file tool that writes, a shell
/// command, code (which a task runs in its folder), or a background command.
pub(super) fn edits_files(call: &ToolCall, offered: &[ChatTool]) -> bool {
    let name = call.function.name.as_str();
    [crate::chat::terminal::START, sandbox::RUN_CODE].contains(&name)
        || offered.iter().find(|t| t.name == name).is_some_and(|tool| {
            match tool.connector_id.as_deref() {
                Some("filesystem") => !tool.read_only,
                Some("bash") => true,
                _ => false,
            }
        })
}

/// The turn's number in the conversation: its user messages that are not only tool results.
fn turn_number(conversation: &Conversation) -> u32 {
    use rig_core::completion::message::UserContent;
    conversation
        .messages
        .iter()
        .filter(|m| {
            matches!(m, Message::User { content }
                if content.iter().any(|c| !matches!(c, UserContent::ToolResult(_))))
        })
        .count() as u32
}

/// A restore point of the code task's worktree before this turn's first edit (report 08 §5.2).
/// A missing point must not stop the agent, so the turn goes on. Returns what the chat says when
/// it could not be made: the person would otherwise count on going back.
async fn make_restore_point(
    config_dir: &std::path::Path,
    conversation: &Conversation,
) -> Option<String> {
    let (config, id, turn) = (
        config_dir.to_path_buf(),
        conversation.id.clone(),
        turn_number(conversation),
    );
    let made = tokio::task::spawn_blocking(move || {
        crate::chat::code::make_point(&config, &id, Some(turn.max(1)))
    })
    .await;
    let failed = match made {
        Ok(Ok(_)) => return None,
        Ok(Err(e)) => String::from(e),
        Err(e) => e.to_string(),
    };
    warn!("no restore point before this turn: {failed}");
    let ui_text = crate::chat::ui_language::shown_text(config_dir);
    Some(match cortex_machines::task_shell::missing_filter(&failed) {
        Some(name) => ui_text("This turn has no restore point, so its changes cannot be undone from here: Cortex does not run the project’s filter “{0}”. If you trust it, add it to your own Git settings with “git config --global”.").replace("{0}", name),
        None => ui_text("This turn has no restore point, so its changes cannot be undone from here. To be able to go back, commit what you have before you send another message."),
    })
}
