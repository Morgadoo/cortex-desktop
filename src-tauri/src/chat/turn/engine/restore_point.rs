//! The restore point of a code task's worktree that a turn makes before its first edit.

use super::steps::TurnSteps;
use super::*;

impl TurnSteps<'_> {
    pub(super) async fn checkpoint_before_writes(&mut self) {
        if !self.checkpointed
            && self.conversation.code_task_id.is_some()
            && self.request.approval != ApprovalMode::Plan
            && self.calls.iter().any(|c| edits_files(c, &self.offered))
        {
            self.checkpointed = true;
            restore_point(&self.config_dir, &self.conversation).await;
        }
    }
}

/// Whether a call may change the files of the chat's folder: a file tool that writes, a shell
/// command, or a background command started in the Terminal.
fn edits_files(call: &ToolCall, offered: &[ChatTool]) -> bool {
    let name = call.function.name.as_str();
    name == crate::chat::terminal::START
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
/// A failure is logged and the turn goes on: a missing point must not stop the agent.
async fn restore_point(config_dir: &std::path::Path, conversation: &Conversation) {
    let (config, id, turn) = (
        config_dir.to_path_buf(),
        conversation.id.clone(),
        turn_number(conversation),
    );
    let made = tokio::task::spawn_blocking(move || {
        crate::chat::code::make_point(&config, &id, Some(turn.max(1)))
    })
    .await;
    match made {
        Ok(Ok(_)) => {}
        Ok(Err(e)) => warn!("no restore point before this turn: {e}"),
        Err(e) => warn!("no restore point before this turn: {e}"),
    }
}
