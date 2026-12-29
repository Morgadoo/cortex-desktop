//! A tool result as the model reads it: long outputs kept whole in a file and cut to their
//! start and end, the person's answers whole, and the latest screenshot only.

use super::*;

pub(super) type VideoFrames =
    std::sync::Mutex<std::collections::HashMap<(String, String), Vec<crate::chat::video::Frame>>>;

/// Replaces screenshots in earlier tool results with a note: only the latest view matters, and
/// each one costs many tokens.
pub(super) fn drop_old_screenshots(messages: &mut [Message]) {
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
    // which is what the model reads, with how to read the rest. The person's answer to
    // `ask_user` is their own input, like a message they type, and stays whole.
    if call.function.name.as_str() == ASK_USER {
        return vec![ToolResultContent::text(text)];
    }
    let command = COMMAND_TOOLS.contains(&call.function.name.as_str());
    let code_command = command && conversation.workdir.is_some();
    let limit = if code_command {
        context::CODE_COMMAND_CHARS
    } else {
        context::MAX_RESULT_CHARS
    };
    if text.chars().count() > limit {
        // Cut the readable report, since a partial JSON object cannot be rendered later.
        if let Some(plain) = cortex_kernel::view::plain(&text) {
            text = plain;
        }
    }
    if text.chars().count() > limit {
        match save_tool_output(config_dir, id, &call.id.to_string(), &text) {
            // A command's errors and summary are at its end, so its end is the longer part.
            Ok(()) if code_command => {
                text = context::code_command_output(&text, Some(&call.id.to_string()))
            }
            Ok(()) if command => text = context::command_head_and_tail(&text, &call.id.to_string()),
            Ok(()) => text = context::head_and_tail(&text, &call.id.to_string()),
            // Nothing to read back, so the note must not name read_tool_output.
            Err(e) => {
                warn!("could not keep a long tool output: {e}");
                text = if code_command {
                    context::code_command_output(&text, None)
                } else {
                    context::head_and_tail_unsaved(&text)
                };
            }
        }
    }
    let mut content = vec![ToolResultContent::text(text)];
    if call.function.name.as_str() == builtins::VIDEO_EVIDENCE {
        if let Ok(mut pending) = host.chat_state().part::<VideoFrames>().lock() {
            for frame in pending
                .remove(&(id.to_owned(), call.id.to_string()))
                .unwrap_or_default()
            {
                content.push(ToolResultContent::image_base64(
                    frame.data,
                    Some(rig_core::completion::message::ImageMediaType::JPEG),
                    None,
                ));
            }
        }
    }
    if call.function.name.as_str() == builtins::CANVAS {
        let waiting = host
            .chat_state()
            .part::<crate::chat::canvas::trial::Pictures>();
        for picture in waiting.take(id, &call.id.to_string()) {
            use base64::Engine;
            content.push(ToolResultContent::image_base64(
                base64::engine::general_purpose::STANDARD.encode(picture),
                Some(rig_core::completion::message::ImageMediaType::JPEG),
                None,
            ));
        }
    }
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
