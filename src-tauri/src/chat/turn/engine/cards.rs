//! A project chat's card brought up to date after a turn ends ([`crate::chat::chat_cards`]), in
//! the background: only chats that share with their project get one, and only a model the user
//! set up writes it.

use super::*;
use crate::chat::chat_cards;
use crate::chat::profiles::{self, Profile};

/// How long the summariser may take before the extract writes the card instead.
const CARD_SECS: u64 = 60;

/// Whether `conversation` keeps a card: a saved chat of a project that shares its chats, with
/// its own sharing on, that read nothing confidential. Nothing is summarised for the others.
fn keeps_card(config_dir: &std::path::Path, conversation: &Conversation) -> bool {
    // A chat that read confidential content gives its project nothing more (R5.10): its card
    // reaches the other chats and the notebook, which may be read by a cloud model.
    !conversation.temporary
        && !conversation.confidential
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
    let file = providers::load(config_dir);
    if let Some(own) = conversation
        .model
        .as_deref()
        .filter(|m| profiles::runs_here(&file, m))
    {
        return Some(own.to_string());
    }
    profiles::resolve(config_dir, Profile::Fast).await.ok()
}

/// Updates the card of the chat `id` after a turn, when the chat keeps one. Returns the chat's
/// project when a card was saved, so its notebook can follow.
pub(super) async fn refresh_card(host: &dyn Host, id: &str) -> Option<String> {
    let dir = host.config_dir().ok()?;
    let conversation = store::load_conversation(&dir, id).ok()?;
    if !keeps_card(&dir, &conversation) {
        return None;
    }
    // Nor is one that refers to such content summarised.
    let stays = routing::chat_stays(host, &dir, &conversation);
    if stays.stays() {
        return None;
    }
    let reference = card_model(&dir, &conversation).await;
    let refresh = refresh_with(host, &dir, &conversation, reference);
    crate::chat::egress::only_while(move || !stays.stays(), refresh)
        .await
        .then(|| conversation.project_id.clone())
        .flatten()
}

/// Asks the model `reference` for a background summary (`what`: the chat card, the notebook),
/// with no tools, within `secs` seconds; `None` when it cannot be reached, fails or is late.
/// `max_tokens` leaves room for a model that thinks first.
pub(super) async fn ask_model(
    host: &dyn Host,
    reference: &str,
    prompt: String,
    max_tokens: u64,
    secs: u64,
    what: &str,
) -> Option<String> {
    // With Privado on, only a model here writes it; with none it is skipped (R5.8).
    let reference = match host.config_dir() {
        Ok(dir) => match crate::chat::connect::errand(&dir, reference).await {
            Ok(model) => model,
            Err(e) => {
                debug!("no {what} now: {e}");
                return None;
            }
        },
        Err(_) => reference.to_string(),
    };
    let filtered = (host.config_dir()).is_ok_and(|dir| privacy::applies(&dir, &reference, None));
    let model = match host.connect_model(&reference).await {
        Ok(m) => m,
        Err(e) => {
            warn!("no model for the {what}: {e}");
            return None;
        }
    };
    let request = CompletionRequest::new(Message::user(prompt)).max_tokens(max_tokens);
    let mut request = crate::chat::connect::as_errand(&reference, request);
    let mut redactions = privacy::Redactions::default();
    if let Ok(dir) = host.config_dir() {
        redactions = privacy::filter(&dir, &reference, &mut request, filtered);
        crate::chat::connect::record_egress(&dir, what, "", None, &reference, &request, Vec::new());
    }
    match tokio::time::timeout(std::time::Duration::from_secs(secs), model.call(request)).await {
        Ok(Ok(response)) => Some(redactions.restore(&response.text())),
        Ok(Err(e)) => {
            warn!("the {what}'s model failed: {}", cleaned(&e));
            None
        }
        Err(_) => {
            warn!("the {what}'s model did not answer in time");
            None
        }
    }
}

/// Asks `reference` for the card's update (the extract when `None` or when it fails) and saves
/// it into the latest copy of the chat, changing nothing else. Returns whether it saved one.
pub(super) async fn refresh_with(
    host: &dyn Host,
    config_dir: &std::path::Path,
    conversation: &Conversation,
    reference: Option<String>,
) -> bool {
    let model = reference.clone();
    let ask = reference.map(|reference| {
        move |prompt: String| async move {
            ask_model(host, &reference, prompt, 2_000, CARD_SECS, "chat card").await
        }
    });
    let Some(chat_cards::Updated { card, decisions }) = chat_cards::update(conversation, ask).await
    else {
        return false;
    };
    // The chat may have moved on while the card was written: only the card changes, and a newer
    // card another refresh saved meanwhile stays.
    let Ok(latest) = store::load_conversation(config_dir, &conversation.id) else {
        return false;
    };
    // Sharing turned off meanwhile: what was just summarised goes nowhere.
    if !keeps_card(config_dir, &latest) {
        return false;
    }
    propose_decisions(host, config_dir, conversation, &decisions, model);
    let saved = store::update_conversation(config_dir, &conversation.id, |latest| {
        let newer = latest.card.as_ref().is_some_and(|c| {
            c.covers_upto > card.covers_upto && c.covers_upto <= latest.messages.len()
        });
        let keeps = !newer && keeps_card(config_dir, latest);
        if keeps {
            latest.card = Some(card);
        }
        keeps
    });
    match saved {
        Ok(saved) => saved.is_some(),
        Err(e) => {
            warn!("could not save the card of chat {}: {e}", conversation.id);
            false
        }
    }
}

/// Files the decisions the card update found as proposals in the chat's project's log: they
/// wait for the person on the Decisions tab (R4.4), and an open tab is told.
fn propose_decisions(
    host: &dyn Host,
    config_dir: &std::path::Path,
    conversation: &Conversation,
    decisions: &[store::CardItem],
    model: Option<String>,
) {
    use crate::chat::decision_log::{stored, Source};
    let Some(project) = conversation.project_id.as_ref().and_then(|id| {
        store::load_projects(config_dir)
            .into_iter()
            .find(|p| &p.id == id)
    }) else {
        return;
    };
    if decisions.is_empty() {
        return;
    }
    let artifacts = crate::chat::artifacts::ArtifactStore::local(config_dir);
    let Ok(mut log) = stored::load(&artifacts, &project.id) else {
        return;
    };
    let now = chrono::Utc::now();
    let chats = crate::chat::kept_here::Chats::now(config_dir);
    let added = decisions
        .iter()
        .filter_map(|d| {
            let source = Source {
                chat: conversation.id.clone(),
                title: conversation.title.clone(),
                message: d.messages.first().copied(),
            };
            log.propose_beside(&chats, &d.text, Some(source), model.clone(), now)
        })
        .count();
    // Nothing new (all known, declined or waiting already): no version.
    if added == 0 {
        return;
    }
    let author = stored::Author::Cortex { model };
    match stored::save(&artifacts, &project, &log, author, "Proposed") {
        Ok(_) => host.emit(ChatEvent::Decisions {
            conversation_id: conversation.id.clone(),
            project_id: project.id,
        }),
        Err(e) => warn!(
            "could not file the decisions of chat {}: {e}",
            conversation.id
        ),
    }
}

#[cfg(test)]
mod tests;
