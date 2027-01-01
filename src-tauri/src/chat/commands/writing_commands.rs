//! Writing help: continuing what is typed, translating answers and the interface, the interface's translations and their coverage, and rewriting text in place.

use super::*;

/// Translates the interface text still missing for `code` with `model`.
#[tauri::command]
pub async fn chat_translate_ui(
    app: AppHandle,
    model: String,
    code: String,
) -> Result<crate::chat::ui_language::Coverage, String> {
    let dir = config_dir(&app)?;
    let work = crate::chat::ui_language::translate(&dir, &model, &code);
    crate::chat::audit::from("translate_app", "", None, work)
        .await
        .map_err(String::from)
}

/// An answer translated into `language`, Markdown kept; shown beside the original, not stored.
/// `conversation_id` names the chat it comes from, which may keep it on this computer (R5.10).
#[tauri::command]
pub async fn chat_translate<R: tauri::Runtime>(
    app: AppHandle<R>,
    state: State<'_, ChatState>,
    model: String,
    text: String,
    language: String,
    conversation_id: Option<String>,
) -> Result<String, String> {
    let language: String = crate::support::text::clip(language.trim(), 40);
    if language.is_empty() || text.trim().is_empty() {
        return Err("Nothing to translate.".into());
    }
    let prompt = format!(
        "Translate the text below into {language}. Keep its Markdown, code blocks, links and numbers exactly; \
         translate only the prose. Reply with the translation alone.\n\n{}",
        crate::support::text::clip(&text, 30_000)
    );
    let request = rig_core::completion::CompletionRequest::new(
        rig_core::completion::message::Message::user(prompt),
    )
    .max_tokens(8_000u64);
    let dir = config_dir(&app)?;
    let stays = engine::text_stays(&state, &dir, conversation_id.as_deref(), &text);
    let from = conversation_id.unwrap_or_default();
    let (model, gate) = crate::chat::artifact_gate::for_chat(&dir, &model, "", stays).await?;
    let asked = crate::chat::connect::ask_text_gated(&dir, &model, request, 120, Some(&gate));
    crate::chat::audit::from("translation", &from, None, asked)
        .await
        .map_err(String::from)
}

/// Rewrites `text` as asked (shorter, clearer, fixed grammar, …) for editing in place. `context`
/// is the text around it, so a rewritten passage still fits. `artifact_id` names the artifact the
/// text comes from, whose classification decides which model may read it (R5.10), as what the chat
/// `conversation_id` it is written in, and the text itself, refer to.
#[tauri::command]
#[allow(clippy::too_many_arguments)] // what the window sends
pub async fn chat_improve_text<R: tauri::Runtime>(
    app: AppHandle<R>,
    state: State<'_, ChatState>,
    model: String,
    text: String,
    instruction: String,
    context: Option<String>,
    artifact_id: Option<String>,
    conversation_id: Option<String>,
) -> Result<String, String> {
    let instruction: String = crate::support::text::clip(instruction.trim(), 400);
    if text.trim().is_empty() {
        return Err("Nothing to improve.".into());
    }
    let instruction = if instruction.is_empty() {
        "Improve the writing: clearer and tighter, same meaning.".to_string()
    } else {
        instruction
    };
    let context = context
        .filter(|c| !c.trim().is_empty())
        .map(|c| format!("\n\nThe text around it, for reference only (do not repeat it):\n<context>\n{}\n</context>", crate::support::text::clip(&c, 12_000)))
        .unwrap_or_default();
    let prompt = format!(
        "Rewrite the text below. Instruction: {instruction}\n\
         Keep its Markdown, links, code and facts; do not add facts. Reply with the rewritten text alone, \
         with no preamble or quotes.{context}\n\n<text>\n{}\n</text>",
        crate::support::text::clip(&text, 30_000)
    );
    let dir = config_dir(&app)?;
    let stays = engine::text_stays(&state, &dir, conversation_id.as_deref(), &prompt);
    // The text may be a knowledge page's.
    let (of, page) = (dir.clone(), artifact_id.clone());
    let stays = crate::chat::artifact_gate::Ask::new(move || {
        let is = |p: &crate::chat::knowledge::Page| {
            Some(&p.id) == page.as_ref() && p.class.now().stays_here()
        };
        stays.stays() || crate::chat::knowledge::load(&of).iter().any(is)
    });
    let request = rig_core::completion::CompletionRequest::new(
        rig_core::completion::message::Message::user(prompt),
    )
    .max_tokens(8_000u64);
    let (model, gate) =
        crate::chat::artifact_gate::for_errand(&dir, &model, artifact_id, stays).await?;
    let asked = crate::chat::connect::ask_text_gated(&dir, &model, request, 120, Some(&gate));
    let out = crate::chat::audit::from("rewrite", "", None, asked).await?;
    let out = out
        .trim()
        .trim_start_matches("<text>")
        .trim_end_matches("</text>")
        .trim();
    if out.is_empty() {
        return Err("The model gave no text back.".into());
    }
    Ok(out.to_string())
}

/// The region of this computer's clock and whether it counts 12 or 24 hours, for the times the
/// window writes.
#[tauri::command]
pub fn chat_system_clock() -> crate::support::system_clock::SystemClock {
    crate::support::system_clock::read()
}

/// Every translation of interface text known for `code`. The app's window asks for its language's
/// at startup ('' for English), so `code` is also kept as the language it is shown in, for what
/// the backend writes with no window there (an agent run's report).
#[tauri::command]
pub fn chat_ui_translations(
    app: AppHandle,
    code: String,
) -> Result<std::collections::BTreeMap<String, String>, String> {
    let config_dir = config_dir(&app)?;
    crate::chat::ui_language::remember_shown(&config_dir, &code);
    Ok(crate::chat::ui_language::translations(&config_dir, &code))
}

/// The translations for `code` of the few `strings` a small window shows (the quick-ask bar is not
/// the app's page, so it asks for its own text). Only catalog text has a translation.
// IPC: own permission (see permissions/windows.toml)
#[tauri::command]
pub fn chat_ui_translations_of(
    app: AppHandle,
    code: String,
    strings: Vec<String>,
) -> Result<std::collections::BTreeMap<String, String>, String> {
    let mut all = crate::chat::ui_language::translations(&config_dir(&app)?, &code);
    Ok(strings
        .into_iter()
        .filter_map(|s| all.remove(&s).map(|t| (s, t)))
        .collect())
}

/// How much of the interface `code` covers.
#[tauri::command]
pub fn chat_ui_coverage(
    app: AppHandle,
    code: String,
) -> Result<crate::chat::ui_language::Coverage, String> {
    Ok(crate::chat::ui_language::coverage(
        &config_dir(&app)?,
        &code,
    ))
}

/// Ticks or clears a box of a list in an answer.
#[tauri::command]
pub(crate) fn chat_tick(
    app: AppHandle,
    state: State<'_, ChatState>,
    id: String,
    index: usize,
    before: String,
    after: String,
) -> Result<(), String> {
    if state.is_running(&id) {
        return Err("Wait for the reply to finish.".into());
    }
    let dir = config_dir(&app)?;
    store::edit_conversation(&dir, &id, |conversation| {
        Ok(store::tick(conversation, index, &before, &after)?)
    })
}

/// A continuation for the message being typed (Open WebUI's autocomplete): a few words, or
/// nothing when the message reads as finished. What is typed in a confidential chat (`id`) goes to
/// no model elsewhere.
#[tauri::command]
pub async fn chat_complete_prompt<R: tauri::Runtime>(
    app: AppHandle<R>,
    state: State<'_, ChatState>,
    model: String,
    text: String,
    id: Option<String>,
) -> Result<String, String> {
    let text: String = text
        .chars()
        .rev()
        .take(2_000)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    if text.trim().chars().count() < 8 {
        return Ok(String::new());
    }
    let prompt = format!(
        "The user is typing a message to an AI assistant. Suggest how their sentence most likely \
         continues: at most 12 words, in their language and voice, continuing exactly where the text \
         stops (start with a space when the next word is new). Reply with the continuation only, no \
         quotes. If the message already reads as complete, reply with nothing.\n\n<typed>{text}</typed>"
    );
    let request = rig_core::completion::CompletionRequest::new(
        rig_core::completion::message::Message::user(prompt),
    )
    .max_tokens(600u64);
    let dir = config_dir(&app)?;
    let stays = engine::text_stays(&state, &dir, id.as_deref(), &text);
    let Ok((model, gate)) = crate::chat::artifact_gate::for_chat(&dir, &model, "", stays).await
    else {
        return Ok(String::new());
    };
    let asked = crate::chat::connect::ask_text_gated(&dir, &model, request, 10, Some(&gate));
    let out = match crate::chat::audit::from("typing", "", None, asked).await {
        Ok(out) => out,
        Err(e) if e.to_string().contains("no text") || crate::chat::connect::skipped(&e) => {
            return Ok(String::new())
        }
        Err(e) => return Err(e.into()),
    };
    let out = out
        .trim_end()
        .trim_start_matches(['"', '\''])
        .trim_end_matches(['"', '\''])
        .to_string();
    // A continuation, not a new message: keep it short and on one line.
    let out: String = out
        .lines()
        .next()
        .unwrap_or_default()
        .split_whitespace()
        .take(14)
        .collect::<Vec<_>>()
        .join(" ");
    if out.is_empty() {
        return Ok(String::new());
    }
    let joined = if text.ends_with(' ') || out.starts_with([',', '.', '?', '!', ';', ':']) {
        out
    } else {
        format!(" {out}")
    };
    Ok(joined)
}
