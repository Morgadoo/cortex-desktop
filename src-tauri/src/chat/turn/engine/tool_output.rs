//! Long tool results, kept in files and read back in parts with read_tool_output.

use super::*;
use crate::chat::error::ChatError;

pub const READ_TOOL_OUTPUT: &str = "read_tool_output";

pub(super) fn tool_output_path(
    config_dir: &std::path::Path,
    conversation: &str,
    call_id: &str,
) -> Option<std::path::PathBuf> {
    let safe = |s: &str| {
        !s.is_empty()
            && s.len() <= 120
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
            && !s.starts_with('.')
    };
    (safe(conversation) && safe(call_id)).then(|| {
        store::chat_dir(config_dir)
            .join("tool-outputs")
            .join(conversation)
            .join(format!("{call_id}.txt"))
    })
}

/// Keeps a long tool output in `chat/tool-outputs/<conversation>/<call>.txt` (Vibe 3.0.1).
pub(super) fn save_tool_output(
    config_dir: &std::path::Path,
    conversation: &str,
    call_id: &str,
    text: &str,
) -> Result<(), ChatError> {
    let path = tool_output_path(config_dir, conversation, call_id)
        .ok_or_else(|| ChatError::Invalid("unusable call id".into()))?;
    std::fs::create_dir_all(
        path.parent()
            .ok_or_else(|| ChatError::Invalid("no folder".into()))?,
    )
    .map_err(ChatError::internal)?;
    crate::chat::at_rest::write(path, text).map_err(ChatError::internal)
}

/// A part of a saved long output, from `offset` characters, at most 20,000.
pub(in crate::chat::turn) fn read_tool_output(
    config_dir: &std::path::Path,
    conversation: &str,
    call_id: &str,
    offset: usize,
) -> Result<String, ChatError> {
    let path = tool_output_path(config_dir, conversation, call_id)
        .ok_or_else(|| ChatError::Invalid("There is no saved output with that call id.".into()))?;
    let text = crate::chat::at_rest::read_to_string(path)
        .map_err(|_| "There is no saved output with that call id in this conversation.".to_string())
        .map_err(ChatError::Invalid)?;
    let total = text.chars().count();
    let part: String = text.chars().skip(offset).take(20_000).collect();
    let end = (offset + part.chars().count()).min(total);
    Ok(format!(
        "[characters {offset}–{end} of {total}]\n{part}{}",
        if end < total {
            format!("\n[… continue with offset={end}]")
        } else {
            String::new()
        }
    ))
}

pub(super) fn read_tool_output_tool() -> ChatTool {
    ChatTool {
        name: READ_TOOL_OUTPUT.into(),
        description: "Read a part of a long tool result that was shown only in part: give the call id and the offset the result named.".into(),
        parameters: serde_json::json!({
            "type": "object",
            "properties": {
                "call_id": { "type": "string" },
                "offset": { "type": "integer", "minimum": 0 }
            },
            "required": ["call_id"]
        }),
        connector_id: None,
        tool_name: READ_TOOL_OUTPUT.into(),
        read_only: true,
    }
}
/// The tools whose result is a command's output.
const COMMAND_TOOLS: &[&str] = &["bash__run", "terminal_read", "run_code", "run_script"];

/// A tool result's content: its text, cut to its start and end when long (the whole kept in a
/// file), and for computer use, the screenshot taken with it.
pub(super) fn result_content(
    host: &Arc<dyn Host>,
    config_dir: &std::path::Path,
    id: &str,
    conversation: &mut store::Conversation,
    call: &ToolCall,
    mut text: String,
) -> Vec<ToolResultContent> {
    // A long output is kept whole in a file; the conversation keeps its start and end,
    // which is what the model reads, with how to read the rest.
    if text.chars().count() > context::MAX_RESULT_CHARS {
        // What is kept, cut and read back in parts is the text the model reads, with its
        // lines whole, not the report's JSON, which a cut in the middle left unreadable.
        if let Some(plain) = cortex_kernel::view::plain(&text) {
            text = plain;
        }
    }
    if text.chars().count() > context::MAX_RESULT_CHARS {
        match save_tool_output(config_dir, id, &call.id.to_string(), &text) {
            // A command's errors and summary are at its end, so its end is the longer part.
            Ok(()) if COMMAND_TOOLS.contains(&call.function.name.as_str()) => {
                text = context::command_head_and_tail(&text, &call.id.to_string())
            }
            Ok(()) => text = context::head_and_tail(&text, &call.id.to_string()),
            Err(e) => warn!("could not keep a long tool output: {e}"),
        }
    }
    let mut content = vec![ToolResultContent::text(text)];
    // Computer use: the screenshot goes with the result; older ones leave the history.
    if call.function.name.as_str() == crate::chat::computer::TOOL {
        if let Some(data) = crate::chat::computer::take_image(
            &host.chat_state().part::<crate::chat::computer::Screens>(),
            id,
        ) {
            drop_old_screenshots(&mut conversation.messages);
            content.push(ToolResultContent::image_base64(
                data,
                Some(rig_core::completion::message::ImageMediaType::JPEG),
                None,
            ));
        }
    }
    content
}

/// Replaces screenshots in earlier tool results with a note: only the latest view matters, and
/// each one costs many tokens.
fn drop_old_screenshots(messages: &mut [Message]) {
    use rig_core::completion::message::UserContent;
    for message in messages.iter_mut() {
        let Message::User { content } = message else {
            continue;
        };
        for item in content.iter_mut() {
            if let UserContent::ToolResult(result) = item {
                let has_image = result
                    .content
                    .iter()
                    .any(|c| matches!(c, ToolResultContent::Image(_)));
                if has_image {
                    let kept: Vec<ToolResultContent> = result
                        .content
                        .iter()
                        .filter(|c| !matches!(c, ToolResultContent::Image(_)))
                        .cloned()
                        .chain(std::iter::once(ToolResultContent::text(
                            "[earlier screenshot removed]",
                        )))
                        .collect();
                    result.content = kept;
                }
            }
        }
    }
}
