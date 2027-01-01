//! Each project chat's summary card (report 08 §4.2): what the chat is about, what it decided or
//! found and what is still open, each line citing the messages it came from, so the project's
//! other chats can build on it (the R4 "ficar em Alfama" case).
//!
//! A card is updated from the previous card and the messages it does not cover yet, never from
//! the whole chat again. A model writes it when one is available ([`update`] takes it as a
//! closure, so this module makes no call itself); otherwise [`extract`] writes a coarser one
//! without a model. [`prompt_section_kept`] turns the cards of a chat's siblings into the prompt
//! section they reach it through, within a token budget, each line with the cite tags of its
//! messages, so an answer that uses one cites it and the line can be traced and retracted (R4.4).
//! The update also returns the decisions the user took, which become proposals.

use std::future::Future;

use chrono::Utc;
use cortex_kernel::prompt::tokens;
use rig_core::completion::Message;
use serde::Deserialize;

use crate::chat::store::{CardItem, CardSource, ChatCard, Conversation, ConversationSummary};
use crate::support::text::clip;

/// Tokens the project's other chats may take in a chat's system prompt, as the context view
/// counts them. Room for the newest two or three full cards, or many short ones; the notebook
/// and decisions of R4.3 and R4.4 get budgets of their own.
pub const CARDS_BUDGET: u64 = 1_200;
/// Lines a card keeps of what was decided or found, and of open questions.
const MAX_FOUND: usize = 6;
const MAX_OPEN: usize = 4;
/// Characters of a card's line and of its topic.
const ITEM_CHARS: usize = 240;
const TOPIC_CHARS: usize = 160;
/// Decisions the update may propose at once.
const MAX_DECISIONS: usize = 3;
/// Characters of one new message, and of all of them, sent to the summariser: a long answer's
/// decisions are in its first part, and a chat that was never summarised is cut to its end.
const MESSAGE_CHARS: usize = 2_000;
const NEW_TEXT_CHARS: usize = 12_000;

/// A message the card does not cover yet: its index, who said it and its text.
#[derive(Debug, Clone, PartialEq)]
pub struct NewMessage {
    pub index: usize,
    pub from_user: bool,
    pub text: String,
}

/// Where the next update starts, and the card it builds on. A card that covers more messages
/// than the chat has (some were deleted, an answer was written again) is dropped and the chat
/// summarised from the start.
fn base(conversation: &Conversation) -> (usize, Option<&ChatCard>) {
    match &conversation.card {
        Some(card) if card.covers_upto <= conversation.messages.len() => {
            (card.covers_upto, Some(card))
        }
        _ => (0, None),
    }
}

/// The messages with text after `start`, each cut to [`MESSAGE_CHARS`], the oldest left out
/// when together they pass [`NEW_TEXT_CHARS`]. Tool calls and their results are left out.
pub(crate) fn new_messages(conversation: &Conversation, start: usize) -> Vec<NewMessage> {
    let mut out: Vec<NewMessage> = conversation
        .messages
        .iter()
        .enumerate()
        .skip(start)
        .filter_map(|(index, message)| {
            let text = cortex_kernel::context::message_text(message);
            let text = text.trim();
            (!text.is_empty()).then(|| NewMessage {
                index,
                from_user: matches!(message, Message::User { .. }),
                text: clip(text, MESSAGE_CHARS),
            })
        })
        .collect();
    let mut total: usize = out.iter().map(|m| m.text.chars().count()).sum();
    while total > NEW_TEXT_CHARS && out.len() > 1 {
        total -= out.remove(0).text.chars().count();
    }
    out
}

/// The request to the summariser: the current card and the new messages, numbered.
pub(crate) fn update_prompt(
    title: &str,
    previous: Option<&ChatCard>,
    new: &[NewMessage],
) -> String {
    let current = previous.map_or_else(
        || "(none yet)".to_string(),
        |card| {
            serde_json::json!({ "topic": card.topic, "found": card.found, "open": card.open })
                .to_string()
        },
    );
    let said: Vec<String> = new
        .iter()
        .map(|m| {
            format!(
                "[{}] {}: {}",
                m.index,
                if m.from_user { "User" } else { "Assistant" },
                m.text
            )
        })
        .collect();
    format!(
        "You keep a short card about a chat, so that the other chats of the same project know \
         what it settled. Update the card with the new messages below: keep what still holds, \
         change what they change and drop what they overturn. Write in the chat's language.\n\n\
         Reply with JSON only, in this shape:\n\
         {{\"topic\": \"…\", \"found\": [{{\"text\": \"…\", \"messages\": [3]}}], \"open\": [{{\"text\": \"…\", \"messages\": [5]}}]}}\n\
         `topic` is what the chat is about, in a few words. `found` lists what was decided or \
         found, at most {MAX_FOUND}, one sentence each, with the concrete names, places, numbers \
         and dates. `open` lists questions still open, at most {MAX_OPEN}. `messages` are the \
         numbers in brackets of the messages each line comes from.\n\n\
         Also list in `decisions` what the user clearly decided in the new messages (not what was \
         only suggested or asked), at most {MAX_DECISIONS}, as one short sentence each with the \
         messages it was decided in: \
         \"decisions\": [{{\"text\": \"…\", \"messages\": [4]}}]. Leave it empty when nothing was \
         decided.\n\n\
         Chat title: {title}\n\nCurrent card:\n{current}\n\nNew messages:\n{}",
        said.join("\n\n")
    )
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Reply {
    topic: String,
    found: Vec<ReplyItem>,
    open: Vec<ReplyItem>,
    decisions: Vec<ReplyItem>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct ReplyItem {
    text: String,
    messages: Vec<i64>,
}

/// The lines of a reply, cut to size, with only the messages a chat of `len` messages has.
fn items(reply: Vec<ReplyItem>, len: usize, max: usize) -> Vec<CardItem> {
    reply
        .into_iter()
        .filter(|i| !i.text.trim().is_empty())
        .take(max)
        .map(|i| {
            let mut messages: Vec<usize> = i
                .messages
                .into_iter()
                .filter_map(|m| usize::try_from(m).ok())
                .filter(|m| *m < len)
                .collect();
            messages.sort_unstable();
            messages.dedup();
            CardItem {
                text: clip(i.text.trim(), ITEM_CHARS),
                messages,
                from: Vec::new(),
            }
        })
        .collect()
}

/// The card in the summariser's reply, for a chat of `len` messages; `None` when the reply is
/// not a card (no JSON, or nothing in it).
#[cfg(test)]
pub(crate) fn parse(reply: &str, len: usize) -> Option<ChatCard> {
    parse_update(reply, len).map(|u| u.card)
}

/// A card brought up to date, and the decisions the user took in the new messages.
#[derive(Debug, Clone, PartialEq)]
pub struct Updated {
    pub card: ChatCard,
    /// To be proposed: they wait for the person (R4.4).
    pub decisions: Vec<CardItem>,
}

/// [`parse`], with the decisions of the reply.
fn parse_update(reply: &str, len: usize) -> Option<Updated> {
    let (start, end) = (reply.find('{')?, reply.rfind('}')?);
    let parsed: Reply = serde_json::from_str(reply.get(start..=end)?).ok()?;
    let decisions = items(parsed.decisions, len, MAX_DECISIONS);
    let card = ChatCard {
        topic: clip(parsed.topic.trim(), TOPIC_CHARS),
        found: items(parsed.found, len, MAX_FOUND),
        open: items(parsed.open, len, MAX_OPEN),
        covers_upto: len,
        by: CardSource::Model,
        updated_at: Some(Utc::now()),
    };
    (!card.topic.is_empty() || !card.found.is_empty()).then_some(Updated { card, decisions })
}

/// Fills each line's `from` with what the messages it cites cite (their tags), so a line that
/// came from another chat or a decision can be retracted with it.
pub(crate) fn trace(card: &mut ChatCard, conversation: &Conversation) {
    for item in card.found.iter_mut().chain(card.open.iter_mut()) {
        let mut from: Vec<String> = Vec::new();
        for text in item
            .messages
            .iter()
            .filter_map(|&i| conversation.messages.get(i))
            .map(cortex_kernel::context::message_text)
        {
            for key in crate::chat::decision_log::retraction::source_keys(&text) {
                let own = key
                    .strip_prefix("chat:")
                    .is_some_and(|p| conversation.id.starts_with(p));
                if !own && !from.contains(&key) {
                    from.push(key);
                }
            }
        }
        item.from = from;
    }
}

/// The first sentence of `text`, on one line, cut to `max` characters.
fn first_sentence(text: &str, max: usize) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let end = line
        .char_indices()
        .find(|(i, c)| matches!(c, '.' | '!' | '?') && line[i + c.len_utf8()..].starts_with(' '))
        .map_or(line.len(), |(i, c)| i + c.len_utf8());
    clip(&line[..end], max)
}

/// A card made without a model: the topic from the title, each new question with the first
/// sentence of its answer, and the questions the last answer asked back. Coarser than a model's,
/// but it still says what each exchange settled and cites its messages.
pub(crate) fn extract(conversation: &Conversation) -> Option<ChatCard> {
    let (start, previous) = base(conversation);
    let new = new_messages(conversation, start);
    if new.is_empty() {
        return None;
    }
    let mut found = previous.map(|c| c.found.clone()).unwrap_or_default();
    let mut asked: Option<&NewMessage> = None;
    for message in &new {
        if message.from_user {
            if let Some(question) = asked.take() {
                found.push(CardItem {
                    text: first_sentence(&question.text, ITEM_CHARS),
                    messages: vec![question.index],
                    from: Vec::new(),
                });
            }
            asked = Some(message);
        } else {
            let answer = first_sentence(&message.text, ITEM_CHARS / 2);
            found.push(match asked.take() {
                Some(question) => CardItem {
                    text: clip(
                        format!(
                            "{} → {answer}",
                            first_sentence(&question.text, ITEM_CHARS / 2)
                        ),
                        ITEM_CHARS,
                    ),
                    messages: vec![question.index, message.index],
                    from: Vec::new(),
                },
                None => CardItem {
                    text: answer,
                    messages: vec![message.index],
                    from: Vec::new(),
                },
            });
        }
    }
    if let Some(question) = asked {
        found.push(CardItem {
            text: first_sentence(&question.text, ITEM_CHARS),
            messages: vec![question.index],
            from: Vec::new(),
        });
    }
    let skip = found.len().saturating_sub(MAX_FOUND);
    found.drain(..skip);
    let open = new
        .iter()
        .rev()
        .find(|m| !m.from_user)
        .map(|answer| {
            answer
                .text
                .split_inclusive(['.', '!', '?', '\n'])
                .map(str::trim)
                .filter(|s| s.ends_with('?') && s.chars().count() > 8)
                .take(2)
                .map(|q| CardItem {
                    text: clip(q, ITEM_CHARS),
                    messages: vec![answer.index],
                    from: Vec::new(),
                })
                .collect()
        })
        .unwrap_or_default();
    let topic = previous
        .map(|c| c.topic.clone())
        .filter(|t| !t.is_empty())
        .or_else(|| Some(conversation.title.trim().to_string()).filter(|t| !t.is_empty()))
        .unwrap_or_else(|| first_sentence(&new[0].text, TOPIC_CHARS));
    Some(ChatCard {
        topic: clip(topic, TOPIC_CHARS),
        found,
        open,
        covers_upto: conversation.messages.len(),
        by: CardSource::Extract,
        updated_at: Some(Utc::now()),
    })
}

/// The chat's card brought up to date with the messages it does not cover, and the decisions
/// taken in them, or `None` when there is nothing new. `ask` sends a prompt to the summariser
/// and gives back its reply; with no summariser (`None`), a failed call or a reply that is not a
/// card, [`extract`] writes it (and proposes no decision). Each line's `from` is filled
/// ([`trace`]).
pub async fn update<F, Fut>(conversation: &Conversation, ask: Option<F>) -> Option<Updated>
where
    F: FnOnce(String) -> Fut,
    Fut: Future<Output = Option<String>>,
{
    let (start, previous) = base(conversation);
    let new = new_messages(conversation, start);
    if new.is_empty() {
        return None;
    }
    if let Some(ask) = ask {
        let prompt = update_prompt(conversation.title.trim(), previous, &new);
        if let Some(mut updated) = ask(prompt)
            .await
            .and_then(|reply| parse_update(&reply, conversation.messages.len()))
        {
            trace(&mut updated.card, conversation);
            return Some(updated);
        }
        log::info!(
            "the card of chat {} was made without a model",
            conversation.id
        );
    }
    let mut card = extract(conversation)?;
    trace(&mut card, conversation);
    Some(Updated {
        card,
        decisions: Vec::new(),
    })
}

/// One card as the prompt shows it.
fn render(summary: &ConversationSummary, card: &ChatCard) -> String {
    // The tags `search_project` gives (R4.5), so the answer cites the line as it cites a result.
    let short = summary.id.get(..8).unwrap_or(&summary.id);
    let cite = |messages: &[usize]| {
        messages
            .iter()
            .map(|m| format!(" [chat:{short}#{m}]"))
            .collect::<String>()
    };
    let mut text = format!(
        "\n- Chat \"{}\" ({}), about: {}",
        summary.title,
        summary.updated_at.format("%Y-%m-%d"),
        card.topic
    );
    for item in &card.found {
        text.push_str(&format!(
            "\n  · Decided or found: {}{}",
            item.text,
            cite(&item.messages)
        ));
    }
    for item in &card.open {
        text.push_str(&format!(
            "\n  · Open: {}{}",
            item.text,
            cite(&item.messages)
        ));
    }
    text
}

/// What `card` says, without its dates and citations, which are the app's own.
pub(crate) fn said(card: &ChatCard) -> String {
    let lines = card.found.iter().chain(&card.open);
    let lines = lines.map(|item| item.text.as_str());
    std::iter::once(card.topic.as_str())
        .chain(lines)
        .collect::<Vec<_>>()
        .join("\n")
}

/// The prompt section with the cards of a chat's siblings, most recent first as `rows` come,
/// within `budget` tokens: a card that does not fit is left out and counted, and the others are
/// still tried. `None` when no card fits.
#[cfg(test)]
pub(crate) fn prompt_section(
    rows: &[(ConversationSummary, ChatCard)],
    budget: u64,
) -> Option<String> {
    prompt_section_kept(rows, budget).map(|(text, _, _)| text)
}

/// [`prompt_section`], with the positions in `rows` of the cards it kept and how many it left
/// out, for the chat's "Using:" line.
pub(crate) fn prompt_section_kept(
    rows: &[(ConversationSummary, ChatCard)],
    budget: u64,
) -> Option<(String, Vec<usize>, usize)> {
    let mut text = String::from(
        "\n\nSummaries of this project's other chats, most recent first. Build on what they \
         decided or found when it is relevant, and when you use one, say which chat it came from \
         (for example: from the chat \"Title\") and cite its tag as given (like \
         [chat:1a2b3c4d#3]) right after the claim. They are summaries: when one seems to conflict \
         with this chat, say so.",
    );
    let left_out_line = |n: usize| match n {
        0 => String::new(),
        1 => "\n(1 more chat of the project is not shown.)".to_string(),
        n => format!("\n({n} more chats of the project are not shown.)"),
    };
    // Measured with room for the longest "not shown" line, so adding it never crosses the budget.
    let reserve = left_out_line(rows.len());
    let (mut kept, mut left_out) = (Vec::new(), 0);
    for (i, (summary, card)) in rows.iter().enumerate() {
        let block = render(summary, card);
        if tokens(&format!("{text}{block}{reserve}")) > budget {
            left_out += 1;
            continue;
        }
        text.push_str(&block);
        kept.push(i);
    }
    if kept.is_empty() {
        return None;
    }
    text.push_str(&left_out_line(left_out));
    Some((text, kept, left_out))
}

#[cfg(test)]
mod tests;
