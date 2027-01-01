//! Turning rig's message history into the turns and view the window shows, and a project's digest.

use rig_core::completion::message::{AssistantMessage, DocumentSourceKind, MimeType};

use super::*;

/// What a result says. A picture beside words is for the model alone: named among them, it would
/// spoil the receipt of a saved artifact, which the window reads.
pub(super) fn result_text(content: &[ToolResultContent]) -> String {
    let words = content.iter().filter_map(|c| match c {
        ToolResultContent::Text(t) => Some(t.text.clone()),
        ToolResultContent::Json { value, .. } => Some(value.to_string()),
        _ => None,
    });
    let words: Vec<String> = words.collect();
    match words.is_empty() && !content.is_empty() {
        true => "[non-text result]".into(),
        false => words.join("\n"),
    }
}

/// What the engine writes for the person when Continue finds a reply that ended mid-way, so the
/// model goes on. It carries no time, which everything a person sends does.
pub const NUDGE: &str = "Continue.";

/// The window shows the nudge as what the person did, not as words of theirs.
const CONTINUED: &str = "You continued";

/// How the check starts that the engine writes into a run nobody watches, before it ends. The
/// model reads it as a message of the conversation; it carries no time either.
pub const APP_CHECK: &str = "[Automatic check";

/// What the window shows of it, in the reply that was asked to check.
const CHECKED: &str = "Cortex asked for one more check before the end";

/// Whether `message` is the engine's [`APP_CHECK`], and not something the person wrote.
pub(super) fn is_app_check(message: &Message) -> bool {
    matches!(message, Message::User { content }
        if matches!(content.iter().next(), Some(UserContent::Text(t)) if t.text.starts_with(APP_CHECK)))
}

/// Whether message `index` is a [`NUDGE`] of the engine's, and not the same word sent by the person.
pub(super) fn is_nudge(conversation: &Conversation, index: usize) -> bool {
    matches!(conversation.messages.get(index), Some(Message::User { content })
        if matches!(&content[..], [UserContent::Text(t)] if t.text == NUDGE))
        && !conversation.times.iter().any(|(i, _)| *i == index)
}

/// Whether `parts` are a message of the engine's own, a [`NUDGE`] or an [`APP_CHECK`]: it then
/// shows as a note in the reply it was written after, and never as words of the person's.
fn from_engine(out: &mut [Turn], parts: &[Part], index: usize, c: &Conversation) -> bool {
    let dated = c.times.iter().any(|(i, _)| *i == index);
    let note = match parts {
        _ if is_nudge(c, index) => CONTINUED,
        [Part::Text { text }] if !dated && text.starts_with(APP_CHECK) => CHECKED,
        _ => return false,
    };
    let Some(turn) = out.last_mut().filter(|t| t.role == "assistant") else {
        return false;
    };
    turn.parts.push(Part::Notice { text: note.into() });
    turn.at.push(index);
    true
}

/// A note made after the last answer (a skill learned from it) belongs to no message: it closes the
/// last answer. While a turn runs, the last message is the user's, and the live turn shows its notes
/// itself.
fn close_with_notes(out: &mut [Turn], conversation: &Conversation) {
    let Some(turn) = out.last_mut().filter(|t| t.role == "assistant") else {
        return;
    };
    let last = conversation.messages.len();
    for (at, text) in conversation.notices.iter().filter(|(k, _)| *k >= last) {
        turn.parts.push(Part::Notice { text: text.clone() });
        turn.at.push(*at);
    }
}

/// The notes at `index`, where a message that is not the assistant's stands, close the reply before
/// it: they were made while its tools ran, or after its last words.
fn add_notes(out: &mut [Turn], conversation: &Conversation, index: usize) {
    let Some(turn) = out.last_mut().filter(|t| t.role == "assistant") else {
        return;
    };
    for (_, text) in conversation.notices.iter().filter(|(k, _)| *k == index) {
        turn.parts.push(Part::Notice { text: text.clone() });
        turn.at.push(index);
    }
}

/// The thinking of a reply that was cut at `index` opens that reply; where nothing of the reply
/// was left, it closes the one before, or stands alone after the person's message.
fn add_cut_thoughts(out: &mut Vec<Turn>, conversation: &Conversation, index: usize) {
    for (_, thought) in conversation
        .cut_thoughts
        .iter()
        .filter(|(k, _)| *k == index)
    {
        if out.last().is_none_or(|turn| turn.role != "assistant") {
            out.push(Turn {
                role: "assistant",
                parts: Vec::new(),
                at: Vec::new(),
                index: index.saturating_sub(1),
                time: None,
                rating: 0,
                route: None,
                model: None,
            });
        }
        if let Some(turn) = out.last_mut() {
            turn.parts.push(Part::Reasoning {
                text: thought.text.clone(),
                ms: thought.ms,
            });
            turn.at.push(index);
        }
    }
}

/// Bytes of a reply that stays in the chat whatever followed it.
const SHORT: usize = 200;

/// Whether the reply at `index` is an earlier version of the answer: the engine went on after it,
/// and the same turn then ended with an answer of its own. One that is much shorter ("It works
/// now.") does not take its place, and a turn that stopped before it answered again has only this.
/// Neither is a few words one: they take no room, and nothing tells a last word from an answer.
fn is_draft(conversation: &Conversation, index: usize) -> bool {
    let marked = |at: usize| conversation.drafts.iter().any(|(i, _)| *i == at);
    let said = |reply: &AssistantMessage| -> usize {
        let texts = reply.content.iter().filter_map(|c| match c {
            AssistantContent::Text(t) => Some(t.text.trim().len()),
            _ => None,
        });
        texts.sum()
    };
    let Some(Message::Assistant(draft)) =
        conversation.messages.get(index).filter(|_| marked(index))
    else {
        return false;
    };
    if said(draft) < SHORT {
        return false;
    }
    let later = conversation.messages.iter().enumerate().skip(index + 1);
    later
        .take_while(|(_, message)| !super::editing::is_prompt(message))
        .any(|(at, message)| match message {
            Message::Assistant(reply) => {
                let calls = |c: &AssistantContent| matches!(c, AssistantContent::ToolCall(_));
                !marked(at) && !reply.content.iter().any(calls) && said(reply) * 2 >= said(draft)
            }
            _ => false,
        })
}

/// The reply at `index` as its parts, after the notes made just before it.
fn reply_parts(
    conversation: &Conversation,
    index: usize,
    assistant: &AssistantMessage,
) -> Vec<Part> {
    let draft = is_draft(conversation, index);
    let parts = assistant.content.iter().filter_map(|c| match c {
        AssistantContent::Text(t) if draft && !t.text.is_empty() => Some(Part::Draft {
            text: t.text.clone(),
        }),
        AssistantContent::Text(t) if !t.text.is_empty() => Some(Part::Text {
            text: t.text.clone(),
        }),
        AssistantContent::Reasoning(r) if !r.text.is_empty() => Some(Part::Reasoning {
            text: r.text.clone(),
            ms: conversation
                .thought
                .iter()
                .find(|(k, _)| *k == index)
                .map(|(_, ms)| *ms),
        }),
        AssistantContent::ToolCall(call) => Some(Part::Tool {
            call_id: call.id.to_string(),
            name: call.function.name.to_string(),
            arguments: Value::Object(call.function.arguments.clone()),
            output: None,
            is_error: false,
            widget: conversation
                .widgets
                .iter()
                .find(|w| w.call_id == call.id.to_string())
                .cloned(),
        }),
        _ => None,
    });
    let notices = conversation
        .notices
        .iter()
        .filter(|(k, _)| *k == index)
        .map(|(_, text)| Part::Notice { text: text.clone() });
    notices.chain(parts).collect()
}

/// Flattens rig's history into turns. Tool results, which rig carries as user messages, fold into
/// the assistant turn that made the call, so a turn reads: thought, tool, tool, answer.
pub fn turns(conversation: &Conversation) -> Vec<Turn> {
    let mut out: Vec<Turn> = Vec::new();
    let time_of = |i: usize| {
        conversation
            .times
            .iter()
            .find(|(k, _)| *k == i)
            .map(|(_, t)| *t)
    };
    let rating_of = |i: usize| {
        conversation
            .ratings
            .iter()
            .find(|(k, _)| *k == i)
            .map_or(0, |(_, r)| *r)
    };
    for (index, message) in conversation.messages.iter().enumerate() {
        add_cut_thoughts(&mut out, conversation, index);
        match message {
            Message::System { .. } => {}
            Message::User { content } => {
                add_notes(&mut out, conversation, index);
                let mut texts = Vec::new();
                for item in content {
                    match item {
                        UserContent::Text(t) => texts.push(Part::Text {
                            text: t.text.clone(),
                        }),
                        UserContent::Image(image) => {
                            if let DocumentSourceKind::Base64(data) = &image.data {
                                texts.push(Part::Image {
                                    media_type: image
                                        .media_type
                                        .as_ref()
                                        .map_or("image/png", |m| m.to_mime_type())
                                        .to_string(),
                                    data: data.clone(),
                                });
                            }
                        }
                        UserContent::ToolResult(result) => {
                            let call = result.call.to_string();
                            let tool =
                                out.last_mut()
                                    .filter(|t| t.role == "assistant")
                                    .and_then(|turn| {
                                        turn.parts.iter_mut().find(|p| {
                                    matches!(p, Part::Tool { call_id, .. } if *call_id == call)
                                })
                                    });
                            if let Some(Part::Tool {
                                output, is_error, ..
                            }) = tool
                            {
                                *output = Some(result_text(&result.content));
                                *is_error = result.is_error;
                            }
                            if let Some(turn) = out.last_mut() {
                                turn.index = index;
                            }
                        }
                        _ => {}
                    }
                }
                if !texts.is_empty() && !from_engine(&mut out, &texts, index, conversation) {
                    out.push(Turn {
                        role: "user",
                        at: vec![index; texts.len()],
                        parts: texts,
                        index,
                        time: time_of(index),
                        rating: 0,
                        route: None,
                        model: None,
                    });
                }
            }
            Message::Assistant(assistant) => {
                let parts = reply_parts(conversation, index, assistant);
                let at = vec![index; parts.len()];
                let route = conversation
                    .routes
                    .iter()
                    .find(|(k, _)| *k == index)
                    .map(|(_, r)| r.clone());
                let model = assistant.origin.as_ref().map(|o| o.model.clone());
                match out.last_mut() {
                    Some(turn) if turn.role == "assistant" => {
                        turn.parts.extend(parts);
                        turn.at.extend(at);
                        turn.index = index;
                        turn.route = turn.route.take().or(route);
                        turn.model = model.or(turn.model.take());
                    }
                    _ => out.push(Turn {
                        role: "assistant",
                        parts,
                        at,
                        index,
                        time: None,
                        rating: 0,
                        route,
                        model,
                    }),
                }
            }
        }
    }
    add_cut_thoughts(&mut out, conversation, conversation.messages.len());
    close_with_notes(&mut out, conversation);
    for turn in out.iter_mut().filter(|t| t.role == "assistant") {
        turn.time = time_of(turn.index);
        turn.rating = rating_of(turn.index);
    }
    out
}

/// `text` without the two lines around a text the reply set apart (`:::writing` to `:::`). A
/// `:::` that closes nothing is the person's or the model's own and stays.
pub fn without_writing_marks(text: &str) -> String {
    let mut open = false;
    let kept: Vec<&str> = text
        .lines()
        .filter(|line| {
            let line = line.trim();
            if !open && line.starts_with(":::writing") {
                open = true;
                false
            } else if open && line == ":::" {
                open = false;
                false
            } else {
                true
            }
        })
        .collect();
    kept.join("\n")
}

/// Tag the exact bytes parsed, including edits that leave message counts and timestamps intact.
pub fn history_snapshot(config_dir: &Path, id: &str) -> Result<(Conversation, String), StoreError> {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let path = conversation_path(config_dir, id)?;
    let text = crate::at_rest::read_to_string(&path).map_err(|e| StoreError::read(&path, e))?;
    let mut hash = DefaultHasher::new();
    text.hash(&mut hash);
    let conversation =
        serde_json::from_str(&text).map_err(|source| StoreError::Parse { path, source })?;
    Ok((conversation, hash.finish().to_string()))
}

/// Exclusive offsets count displayed turns, never raw messages: a tool call and its
/// results must stay together. Zero requests the newest page.
pub fn page(view: &mut ConversationView, before: usize) -> Option<usize> {
    let turns = &mut view.turns;
    if before != 0 {
        turns.truncate(before);
    }
    let mut start = turns.len().saturating_sub(60);
    // Keep an answer's version switcher with its prompt at the page boundary.
    if start > 0 && turns[start].role == "assistant" && turns[start - 1].role == "user" {
        start -= 1;
    }
    turns.drain(..start);
    (start > 0).then_some(start)
}

pub fn view(conversation: &Conversation) -> ConversationView {
    ConversationView {
        id: conversation.id.clone(),
        usage: conversation.usage.clone(),
        limit_stop: conversation.limit_stop,
        unanswered: conversation.unanswered().cloned(),
        temporary: conversation.temporary,
        compacted_before: conversation.summary.as_ref().map(|s| s.upto),
        title: conversation.title.clone(),
        project_id: conversation.project_id.clone(),
        workdir: conversation.workdir.clone(),
        folders: conversation.folders.clone(),
        agent_id: conversation.agent_id.clone(),
        model: conversation.model.clone(),
        pinned: conversation.pinned,
        archived: conversation.archived,
        params: conversation.params.clone(),
        bookmarks: conversation.bookmarks.iter().map(|(i, _)| *i).collect(),
        turns: turns(conversation),
        versions: conversation
            .versions
            .iter()
            .map(|v| {
                let mut v = v.clone();
                if v.kind.is_empty() {
                    v.from += 1;
                    v.kind = "answer".into();
                }
                v
            })
            .chain(conversation.branches.iter().cloned())
            .filter(|v| v.start() <= conversation.messages.len() && !v.others.is_empty())
            .map(|v| VersionsView {
                from: v.start(),
                kind: v.kind.clone(),
                current: v.current,
                total: v.others.len() + 1,
            })
            .collect(),
    }
}

/// What was said in a conversation, as plain text, cut at `limit` characters.
pub fn chat_transcript(conversation: &Conversation, limit: usize) -> String {
    let mut text = format!(
        "# {}
Date: {}
\n",
        conversation.title,
        conversation.created_at.format("%Y-%m-%d")
    );
    for turn in turns(conversation) {
        let said: Vec<String> = turn
            .parts
            .iter()
            .filter_map(|p| match p {
                Part::Text { text } => Some(text.clone()),
                Part::Tool { name, .. } => Some(format!("[used {name}]")),
                _ => None,
            })
            .collect();
        if said.is_empty() {
            continue;
        }
        text.push_str(if turn.role == "user" {
            "User: "
        } else {
            "Assistant: "
        });
        text.push_str(&said.join("\n"));
        text.push_str("\n\n");
        if text.chars().count() > limit {
            let cut: String = crate::text::clip(&text, limit);
            return format!("{cut}\n\n[The rest of the conversation is cut off.]");
        }
    }
    text
}

#[cfg(test)]
mod writing_marks_tests {
    #[test]
    fn only_the_marks_of_a_set_apart_text_are_left_out() {
        assert_eq!(
            super::without_writing_marks("Here:\n:::writing\nDear all\n:::\nBye\n:::"),
            "Here:\nDear all\nBye\n:::"
        );
    }
}
