//! Highlight code on blocking workers, sharing grammars and cached ranges across calls.
use super::*;
use crate::chat::toolkit::highlight::{CodeHighlight, HighlightBlock, HighlightHtml, Syntax};

#[tauri::command]
pub async fn highlight_code(
    state: State<'_, ChatState>,
    language: String,
    code: String,
) -> Result<HighlightHtml, String> {
    let syntax = state.part::<Syntax>();
    tokio::task::spawn_blocking(move || syntax.html(HighlightBlock { language, code }))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn highlight_code_batch(
    state: State<'_, ChatState>,
    blocks: Vec<HighlightBlock>,
) -> Result<Vec<CodeHighlight>, String> {
    let syntax = state.part::<Syntax>();
    tokio::task::spawn_blocking(move || syntax.batch(blocks))
        .await
        .map_err(|e| e.to_string())
}
