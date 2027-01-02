//! Search: every chat, library and the web from one box, answers from the results, the web search engine's settings, and web sources read as articles or shown by their icons.

use super::*;

/// Full-text search over every conversation's title and messages.
#[tauri::command]
pub async fn chat_search(
    app: AppHandle,
    query: String,
) -> Result<Vec<crate::chat::index::Hit>, String> {
    let dir = config_dir(&app)?;
    tokio::task::spawn_blocking(move || crate::chat::index::search(&dir, &query, 40))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn chat_search_libraries<R: tauri::Runtime>(
    app: AppHandle<R>,
    query: String,
    library_id: Option<String>,
) -> Result<Vec<crate::chat::libraries::Passage>, String> {
    let only: Vec<String> = library_id.into_iter().collect();
    let dir = config_dir(&app)?;
    let stays = crate::chat::references::asking(&dir, &query);
    let found = crate::chat::embeddings::search(&dir, &only, &query, 8, &stays);
    Ok(found.await.0)
}

/// Search mode: one query over libraries, knowledge pages, chats and (when asked) the web.
#[tauri::command]
pub async fn chat_search_everything<R: tauri::Runtime>(
    app: AppHandle<R>,
    state: State<'_, ChatState>,
    query: String,
    web: bool,
) -> Result<crate::chat::search_all::Results, String> {
    let dir = config_dir(&app)?;
    let stays = crate::chat::references::asking(&dir, &query);
    Ok(crate::chat::search_all::search(&dir, &query, web, &stays, &state.part()).await)
}

/// A short answer from search results, citing them by number: `cards` says which, by id.
#[tauri::command]
pub async fn chat_answer_from_results<R: tauri::Runtime>(
    app: AppHandle<R>,
    state: State<'_, ChatState>,
    model: String,
    query: String,
    cards: Vec<crate::chat::search_all::Source>,
) -> Result<String, String> {
    let dir = config_dir(&app)?;
    // A confidential chat or library is answered from only by a model here (R5.10), as is a question
    // that refers to one.
    let stays = engine::text_stays(&state, &dir, None, &query);
    let (model, gate) = crate::chat::artifact_gate::for_chat(&dir, &model, "", stays).await?;
    let kept = state.part();
    let cards = crate::chat::search_all::found_again(&dir, cards, &query, &gate, &kept)?;
    if cards.is_empty() {
        return Err(gate
            .sentence()
            .unwrap_or_else(|| "There is nothing to answer from.".into()));
    }
    let prompt = crate::chat::search_all::answer_prompt(&query, &cards);
    let request = rig_core::completion::CompletionRequest::new(
        rig_core::completion::message::Message::user(prompt),
    )
    .max_tokens(4_000u64);
    let asked = crate::chat::connect::ask_text_gated(&dir, &model, request, 90, Some(&gate));
    crate::chat::audit::from("search_answer", "", None, asked)
        .await
        .map_err(String::from)
}

#[tauri::command]
pub fn chat_search_settings(app: AppHandle) -> Result<crate::chat::search::SearchSettings, String> {
    Ok(crate::chat::search::load_settings(&config_dir(&app)?))
}

/// Saves the web search engine; a key given is stored in the keychain.
#[tauri::command]
pub async fn chat_save_search_settings(
    app: AppHandle,
    settings: crate::chat::search::SearchSettings,
    key: Option<String>,
) -> Result<crate::chat::search::SearchSettings, String> {
    let dir = config_dir(&app)?;
    let mut settings = settings;
    let saved = crate::chat::search::load_settings(&dir);
    settings.has_key = crate::chat::egress::Key::settle(
        &secrets()?,
        crate::chat::search::SECRET,
        (
            crate::chat::search::key_address(&saved.engine),
            saved.has_key,
        ),
        crate::chat::search::key_address(&settings.engine),
        (key.as_deref(), false),
    )
    .await?;
    crate::chat::search::save_settings(&dir, &settings)?;
    Ok(crate::chat::search::load_settings(&dir))
}

/// Keeps a Tavily key and searches with Tavily, after one test search with it succeeds.
#[tauri::command]
pub async fn chat_try_search_key(
    app: AppHandle,
    key: String,
) -> Result<crate::chat::search::SearchSettings, String> {
    let dir = config_dir(&app)?;
    let key = key.trim();
    crate::chat::search::try_tavily_key(&dir, key).await?;
    let address = crate::chat::search::key_address("tavily").unwrap_or_default();
    let name = crate::chat::search::SECRET;
    crate::chat::egress::Key::store(&secrets()?, name, key, address).await?;
    let mut settings = crate::chat::search::load_settings(&dir);
    settings.engine = "tavily".into();
    settings.has_key = true;
    crate::chat::search::save_settings(&dir, &settings)?;
    Ok(crate::chat::search::load_settings(&dir))
}

/// A source read as an article, for the reader in the side panel.
#[tauri::command]
pub async fn chat_read_article(
    app: AppHandle,
    url: String,
) -> Result<crate::chat::reader::Article, String> {
    crate::chat::reader::read(&config_dir(&app)?, &url)
        .await
        .map_err(String::from)
}

/// A site's icon as a `data:` URL, for sources and citations; `None` when it has none. Only a
/// `source` of the reply is asked for it: for another site, only an icon already kept here.
#[tauri::command]
pub async fn chat_favicon(
    app: AppHandle,
    host: String,
    source: bool,
) -> Result<Option<String>, String> {
    Ok(crate::chat::favicon::get(&config_dir(&app)?, &host, source).await)
}
