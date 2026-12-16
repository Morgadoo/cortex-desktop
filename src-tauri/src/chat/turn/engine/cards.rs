//! A project chat's card brought up to date after a turn ends ([`crate::chat::chat_cards`]), in
//! the background: only chats that share with their project get one, and only a model the user
//! set up writes it.

use super::*;
use crate::chat::chat_cards;
use crate::chat::profiles::{self, Profile};

/// How long the summariser may take before the extract writes the card instead.
const CARD_SECS: u64 = 60;

/// Whether `conversation` keeps a card: a saved chat of a project that shares its chats, with
/// its own sharing on. Nothing is summarised for the others.
fn keeps_card(config_dir: &std::path::Path, conversation: &Conversation) -> bool {
    !conversation.temporary
        && conversation.share_with_project
        && conversation.project_id.as_ref().is_some_and(|id| {
            store::load_projects(config_dir)
                .iter()
                .any(|p| &p.id == id && p.share_mode == store::ShareMode::Cards)
        })
}

/// The model that writes the card: the chat's own when it runs on this computer, so a chat kept
/// local stays local; else Rápido, which is local too when Privado is on. `None` when neither
/// resolves to a model the user set up: then nothing is sent and the extract writes the card.
pub(super) async fn card_model(
    config_dir: &std::path::Path,
    conversation: &Conversation,
) -> Option<String> {
    if let Some(own) = conversation
        .model
        .as_deref()
        .filter(|m| profiles::runs_here(m))
    {
        return Some(own.to_string());
    }
    profiles::resolve(config_dir, Profile::Fast).await.ok()
}

/// Updates the card of the chat `id` after a turn, when the chat keeps one.
pub(super) async fn refresh_card(host: &dyn Host, id: &str) {
    let Ok(dir) = host.config_dir() else { return };
    let Ok(conversation) = store::load_conversation(&dir, id) else {
        return;
    };
    if !keeps_card(&dir, &conversation) {
        return;
    }
    let reference = card_model(&dir, &conversation).await;
    refresh_with(host, &dir, &conversation, reference).await;
}

/// Asks `reference` for the card's update (the extract when `None` or when it fails) and saves
/// it into the latest copy of the chat, changing nothing else.
pub(super) async fn refresh_with(
    host: &dyn Host,
    config_dir: &std::path::Path,
    conversation: &Conversation,
    reference: Option<String>,
) {
    let ask = reference.map(|reference| {
        move |prompt: String| async move {
            let model = match host.connect_model(&reference).await {
                Ok(m) => m,
                Err(e) => {
                    warn!("no model for the chat card: {e}");
                    return None;
                }
            };
            // Room for a model that thinks first; the card itself is a few hundred tokens.
            let request = CompletionRequest::new(Message::user(prompt)).max_tokens(2_000u64);
            match tokio::time::timeout(
                std::time::Duration::from_secs(CARD_SECS),
                model.call(request),
            )
            .await
            {
                Ok(Ok(response)) => Some(response.text()),
                Ok(Err(e)) => {
                    warn!("the chat card's model failed: {e}");
                    None
                }
                Err(_) => {
                    warn!("the chat card's model did not answer in time");
                    None
                }
            }
        }
    });
    let Some(card) = chat_cards::update(conversation, ask).await else {
        return;
    };
    // The chat may have moved on while the card was written: only the card changes, and a newer
    // card another refresh saved meanwhile stays.
    let Ok(mut latest) = store::load_conversation(config_dir, &conversation.id) else {
        return;
    };
    if latest
        .card
        .as_ref()
        .is_some_and(|c| c.covers_upto > card.covers_upto && c.covers_upto <= latest.messages.len())
    {
        return;
    }
    latest.card = Some(card);
    if let Err(e) = store::save_conversation(config_dir, &latest) {
        warn!("could not save the card of chat {}: {e}", conversation.id);
    }
}

/// The cards of the other chats of `project` that share with it, as the prompt section, when the
/// project shares its chats. From the conversation index: no sibling's file is opened.
pub(super) fn sibling_cards(
    config_dir: &std::path::Path,
    project: Option<&Project>,
    id: &str,
) -> Option<String> {
    let project = project.filter(|p| p.share_mode == store::ShareMode::Cards)?;
    let rows = cortex_store::index::project_cards(config_dir, &project.id, id);
    crate::chat::chat_cards::prompt_section(&rows, crate::chat::chat_cards::CARDS_BUDGET)
}

#[cfg(test)]
mod tests;
