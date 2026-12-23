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

/// Deletes a saved output nothing points at any more.
pub(super) fn forget_tool_output(config_dir: &std::path::Path, conversation: &str, call_id: &str) {
    if let Some(path) = tool_output_path(config_dir, conversation, call_id) {
        let _ = std::fs::remove_file(path);
    }
}

/// The whole of a saved output, for the person to read.
pub(in crate::chat) fn saved_tool_output(
    config_dir: &std::path::Path,
    conversation: &str,
    call_id: &str,
) -> Result<String, ChatError> {
    tool_output_path(config_dir, conversation, call_id)
        .and_then(|path| crate::chat::at_rest::read_to_string(path).ok())
        .ok_or_else(|| ChatError::Invalid("This output is no longer kept.".into()))
}

/// A part of a saved long output, from `offset` characters, at most 20,000, to the end of a line.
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
    let mut part: String = text.chars().skip(offset).take(20_000).collect();
    if offset + part.chars().count() < total {
        part.truncate(cortex_kernel::context::whole_lines(&part).len());
    }
    let end = (offset + part.chars().count()).min(total);
    Ok(format!(
        "[characters {offset}–{end} of {total}]\n{part}{}",
        if end < total {
            // The part ends its line already, unless the line was too long to keep whole.
            let end_line = if part.ends_with('\n') { "" } else { "\n" };
            format!("{end_line}[… continue with offset={end}]")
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

#[cfg(test)]
mod tests {
    use super::*;

    /// The parts of a saved table, each read where the one before says, are the whole of it, and
    /// each ends with a row.
    #[test]
    fn the_parts_of_a_saved_table_end_with_a_row_and_make_it_whole() {
        let dir = tempfile::tempdir().unwrap();
        let rows: Vec<String> = (0..3_000).map(|n| format!("{n};água;12,50")).collect();
        let table = rows.join("\n");
        save_tool_output(dir.path(), "c1", "call-1", &table).unwrap();
        let (mut whole, mut offset, mut parts) = (String::new(), Some(0), 0);
        while let Some(at) = offset {
            let read = read_tool_output(dir.path(), "c1", "call-1", at).unwrap();
            let (_, body) = read.split_once("]\n").unwrap();
            let (part, next) = match body.split_once("[… continue with offset=") {
                Some((part, next)) => (part, next.trim_end_matches(']').parse().ok()),
                None => (body, None),
            };
            assert!(next.is_none() || part.ends_with('\n'), "{offset:?}");
            whole.push_str(part);
            (offset, parts) = (next, parts + 1);
        }
        assert_eq!((whole, parts), (table, 3));
    }
}
