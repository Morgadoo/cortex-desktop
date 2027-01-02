//! Changing a conversation: deleting and rewriting messages, bookmarks, branches and versions of an answer.

use super::*;
use crate::error::StoreError;

/// Tags as stored: trimmed, lowercase, without a leading `#`, deduplicated, at most 12.
pub fn clean_tags(tags: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for tag in tags {
        let tag: String = tag
            .trim()
            .trim_start_matches('#')
            .trim()
            .to_lowercase()
            .chars()
            .take(32)
            .collect();
        if !tag.is_empty() && !out.contains(&tag) {
            out.push(tag);
        }
    }
    out.truncate(12);
    out
}

pub(super) fn is_prompt(message: &Message) -> bool {
    matches!(message, Message::User { content } if content.iter().any(|c| matches!(c, UserContent::Text(_))))
        && !is_app_check(message)
}

/// A message as the window shows it: its number can be another message's by now.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct Shown {
    pub index: usize,
    pub time: Option<DateTime<Utc>>,
    /// Compared only without a time: ticking a box changes the text.
    pub text: String,
}

/// The window knows this one, and loads the chat again.
pub const CHAT_CHANGED: &str = "Nothing was done: this chat has changed. It is shown again.";

/// Refuses unless every message in `shown` is still the one at its number.
pub fn check_shown(conversation: &Conversation, shown: &[&Shown]) -> Result<(), StoreError> {
    let turns = turns(conversation);
    let same = |t: &Turn, s: &Shown| t.time == s.time && (t.time.is_some() || said(t) == s.text);
    let is_there = |s: &&Shown| turns.iter().any(|t| t.index == s.index && same(t, s));
    let all = shown.iter().all(is_there).then_some(());
    all.ok_or_else(|| StoreError::Invalid(CHAT_CHANGED.into()))
}

fn said(turn: &Turn) -> String {
    let texts = turn.parts.iter().filter_map(|p| match p {
        Part::Text { text } => Some(text.as_str()),
        _ => None,
    });
    texts.collect::<Vec<_>>().join(" ")
}

/// Notes what the messages in `going`, which are about to go, refer to: what was saved from the chat
/// still follows it.
fn let_go(conversation: &mut Conversation, going: std::ops::Range<usize>) {
    let said = References::said(&conversation.messages[going]);
    let earlier = (!said.is_empty()).then(|| Box::new(said));
    let read = std::mem::take(&mut conversation.tools_read);
    conversation.tools_read = read.with(References {
        earlier,
        ..References::default()
    });
}

/// Removes the message the user typed at `prompt` and the reply to it (everything up to the
/// next typed message), with any other versions of it. Refused inside the summarized part.
pub fn delete_exchange(conversation: &mut Conversation, prompt: usize) -> Result<(), StoreError> {
    if !conversation.messages.get(prompt).is_some_and(is_prompt) {
        return Err(StoreError::Invalid(
            "That is not a message you sent.".into(),
        ));
    }
    delete_exchanges(conversation, &[prompt]).map(|_| ())
}

/// Rewrites a message in place, without asking for a new reply: the text of a message the user
/// sent (its images kept), or the final text of an answer (the turn's tool steps kept). The
/// model reads the rewritten version from then on.
pub fn rewrite_message(
    conversation: &mut Conversation,
    index: usize,
    text: &str,
) -> Result<(), StoreError> {
    migrate(conversation);
    if text.trim().is_empty() {
        return Err(StoreError::Invalid("The message cannot be empty.".into()));
    }
    if conversation
        .summary
        .as_ref()
        .is_some_and(|s| s.upto > index)
    {
        return Err(StoreError::Invalid(
            "This part of the conversation is summarized for the model and cannot be changed."
                .into(),
        ));
    }
    match conversation.messages.get(index) {
        Some(m) if is_prompt(m) => {
            let_go(conversation, index..index + 1);
            if let Some(Message::User { content }) = conversation.messages.get_mut(index) {
                let mut replaced = false;
                let items: Vec<UserContent> = std::mem::take(content);
                let kept: Vec<UserContent> = items
                    .into_iter()
                    .filter_map(|c| match c {
                        UserContent::Text(_) if replaced => None,
                        UserContent::Text(_) => {
                            replaced = true;
                            Some(UserContent::text(text))
                        }
                        other => Some(other),
                    })
                    .collect();
                *content = kept;
            }
        }
        Some(_) => {
            // An answer: its last message with text, after the prompt that asked for it.
            let start = conversation.messages[..=index]
                .iter()
                .rposition(is_prompt)
                .map_or(0, |i| i + 1);
            let at = (start..=index)
                .rev()
                .find(|i| matches!(&conversation.messages[*i], Message::Assistant(a) if a.content.iter().any(|c| matches!(c, AssistantContent::Text(t) if !t.text.trim().is_empty()))))
                .ok_or_else(|| StoreError::Invalid("This answer has no text to edit.".into()))?;
            if let Message::Assistant(assistant) = &mut conversation.messages[at] {
                let mut replaced = false;
                let items: Vec<AssistantContent> = std::mem::take(&mut assistant.content);
                let kept: Vec<AssistantContent> = items
                    .into_iter()
                    .filter_map(|c| match c {
                        AssistantContent::Text(_) if replaced => None,
                        AssistantContent::Text(_) => {
                            replaced = true;
                            Some(AssistantContent::text(text))
                        }
                        other => Some(other),
                    })
                    .collect();
                assistant.content = kept;
            }
        }
        None => return Err(StoreError::Invalid("That message no longer exists.".into())),
    }
    conversation.updated_at = Utc::now();
    Ok(())
}

/// Ticks or clears one box of a list in an answer: `before` is the text the person saw, in the
/// turn ending at `index`, and `after` the same with one mark changed. Not an edit of the answer,
/// so a part already summarised can be ticked too, and the chat keeps its place in the list.
pub fn tick(
    conversation: &mut Conversation,
    index: usize,
    before: &str,
    after: &str,
) -> Result<(), StoreError> {
    if !one_mark_apart(before, after) {
        return Err(StoreError::Invalid("Only a box can be ticked.".into()));
    }
    migrate(conversation);
    let end = conversation.messages.len().min(index.saturating_add(1));
    // This answer's messages only: an earlier one may say the same.
    let start = exchange_range(conversation, end.saturating_sub(1)).map_or(0, |r| r.start);
    let text = conversation.messages[start..end]
        .iter_mut()
        .rev()
        .filter_map(|message| match message {
            Message::Assistant(answer) => Some(answer),
            _ => None,
        })
        .flat_map(|answer| answer.content.iter_mut())
        .find_map(|content| match content {
            AssistantContent::Text(text) if text.text == before => Some(text),
            _ => None,
        })
        .ok_or_else(|| StoreError::Invalid("That message no longer exists.".into()))?;
    text.text = after.into();
    Ok(())
}

/// Whether the only difference is what is between the brackets of one box.
fn one_mark_apart(before: &str, after: &str) -> bool {
    let mark = |byte: u8| matches!(byte, b' ' | b'x' | b'X');
    let (old, new) = (before.as_bytes(), after.as_bytes());
    let mut changed = (0..old.len()).filter(|i| old.get(*i) != new.get(*i));
    let (Some(at), None) = (changed.next(), changed.next()) else {
        return false;
    };
    old.len() == new.len()
        && at > 0
        && mark(old[at])
        && mark(new[at])
        && old[at - 1] == b'['
        && old.get(at + 1) == Some(&b']')
}

/// Bookmarks or un-bookmarks the turn ending at message `index`; the snippet is the turn's text.
pub fn set_bookmark(
    conversation: &mut Conversation,
    index: usize,
    on: bool,
) -> Result<(), StoreError> {
    conversation.bookmarks.retain(|(i, _)| *i != index);
    if on {
        let turn = turns(conversation)
            .into_iter()
            .find(|t| t.index == index)
            .ok_or_else(|| StoreError::Invalid("That message no longer exists.".into()))?;
        let text = said(&turn);
        // Attached files and Markdown marks are noise in a list.
        let text = text.split("<attachment").next().unwrap_or_default();
        let flat: String = text
            .chars()
            .filter(|c| !matches!(c, '*' | '#' | '`' | '>' | '_'))
            .collect::<String>()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let snippet = if flat.chars().count() > 140 {
            format!("{}…", crate::text::clip(&flat, 140))
        } else {
            flat
        };
        conversation.bookmarks.push((
            index,
            if snippet.is_empty() {
                format!("{} message", turn.role)
            } else {
                snippet
            },
        ));
        conversation.bookmarks.sort_by_key(|(i, _)| *i);
    }
    Ok(())
}

/// Keeps a branch of the conversation: the messages up to and including the turn ending at `upto`
/// (all when `None`), optionally without attached files and images. Notes keyed to dropped
/// messages go with them; other versions past the cut are not carried over.
pub fn branch_copy(
    conversation: &mut Conversation,
    upto: Option<usize>,
    without_files: bool,
) -> Result<(), StoreError> {
    migrate(conversation);
    if let Some(upto) = upto {
        if upto >= conversation.messages.len() {
            return Err(StoreError::Invalid("That message no longer exists.".into()));
        }
        // The turn's tool results follow its last assistant message; keep them with it.
        let mut end = upto + 1;
        while conversation.messages.get(end).is_some_and(|m| matches!(m, Message::User { content } if content.iter().all(|c| matches!(c, UserContent::ToolResult(_))))) {
            end += 1;
        }
        let len = conversation.messages.len();
        conversation.messages.truncate(end);
        if end < len {
            shift_all(&mut conversation.times, end, len);
            shift_all(&mut conversation.ratings, end, len);
            shift_all(&mut conversation.rating_reasons, end, len);
            shift_all(&mut conversation.bookmarks, end, len);
            shift_all(&mut conversation.thought, end, len);
            conversation.cut_thoughts.retain(|(i, _)| *i < end);
            shift_all(&mut conversation.drafts, end, len);
            shift_all(&mut conversation.own_words, end, len);
            shift_all(&mut conversation.notices, end, len);
            shift_all(&mut conversation.routes, end, len);
            conversation.branches.retain(|v| v.start() < end);
            conversation.versions = None;
            if conversation.summary.as_ref().is_some_and(|s| s.upto > end) {
                conversation.summary = None;
            }
        }
    }
    // A branch can be handed to another agent; its source's run belongs only to the source.
    conversation.run_start = None;
    if without_files {
        for message in &mut conversation.messages {
            if let Message::User { content } = message {
                content.retain(|c| !matches!(c, UserContent::Image(_)));
                for c in content.iter_mut() {
                    if let UserContent::Text(t) = c {
                        t.text = strip_attachments(&t.text);
                    }
                }
                if content.is_empty() {
                    content.push(UserContent::text("(attachments removed)"));
                }
            }
        }
    }
    Ok(())
}

/// A message without its `<attachment …>…</attachment>` blocks.
pub(super) fn strip_attachments(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find("<attachment name=\"") {
        out.push_str(&rest[..start]);
        match rest[start..].find("</attachment>") {
            Some(end) => rest = &rest[start + end + "</attachment>".len()..],
            None => {
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out.trim_end().to_string()
}

/// Whether an exchange starts at message `index`. A nudge goes on with the reply before it, if any.
fn starts_exchange(conversation: &Conversation, index: usize) -> bool {
    let goes_on = || index > 0 && !starts_exchange(conversation, index - 1);
    is_prompt(&conversation.messages[index]) && !(is_nudge(conversation, index) && goes_on())
}

/// The messages of the exchange holding message `index`: from the prompt the user typed up to the
/// next one. Tool results and follow-up answers stay with it.
pub(super) fn exchange_range(
    conversation: &Conversation,
    index: usize,
) -> Option<std::ops::Range<usize>> {
    if index >= conversation.messages.len() {
        return None;
    }
    let len = conversation.messages.len();
    let starts = |i: &usize| starts_exchange(conversation, *i);
    let start = (0..=index).rev().find(starts).unwrap_or(0);
    Some(start..(start + 1..len).find(starts).unwrap_or(len))
}

/// Moves a branch point and those inside its stored branches back by `by` messages.
pub(super) fn shift_branch(point: &mut Versions, by: usize) {
    point.from -= by;
    for nested in point.nested.iter_mut().flatten() {
        shift_branch(nested, by);
    }
}

/// Deletes the exchanges holding the given messages (each turn's last message index): the prompt
/// and everything answering it, so the history still alternates as providers expect. Timestamps,
/// ratings, bookmarks and branch points after them move back; branch points inside them, and
/// the other versions they hold, go. Exchanges already summarized for the model stay.
/// Returns how many exchanges went.
pub fn delete_exchanges(
    conversation: &mut Conversation,
    indices: &[usize],
) -> Result<usize, StoreError> {
    migrate(conversation);
    let mut ranges: Vec<std::ops::Range<usize>> = indices
        .iter()
        .filter_map(|&i| exchange_range(conversation, i))
        .collect();
    if ranges.is_empty() {
        return Err(StoreError::Invalid(
            "Those messages no longer exist.".into(),
        ));
    }
    ranges.sort_by_key(|r| r.start);
    ranges.dedup();
    let count = ranges.len();
    let first = ranges[0].start;
    if conversation
        .summary
        .as_ref()
        .is_some_and(|s| s.upto > first)
    {
        return Err(StoreError::Invalid(
            "This part of the conversation is summarized for the model and cannot be removed."
                .into(),
        ));
    }
    // How the last turn ended goes with its message, and stays when only earlier ones go.
    let how = conversation.unanswered().cloned();
    let kept_last = ranges
        .last()
        .is_some_and(|r| r.end < conversation.messages.len());
    for range in ranges.into_iter().rev() {
        let (start, end) = (range.start, range.end);
        let_go(conversation, start..end);
        conversation.messages.drain(start..end);
        shift_all(&mut conversation.times, start, end);
        shift_all(&mut conversation.ratings, start, end);
        shift_all(&mut conversation.rating_reasons, start, end);
        shift_all(&mut conversation.bookmarks, start, end);
        shift_all(&mut conversation.thought, start, end);
        // Of a reply with nothing else left, the thought is keyed to the message that follows.
        shift_all(&mut conversation.cut_thoughts, start + 1, end + 1);
        shift_all(&mut conversation.drafts, start, end);
        shift_all(&mut conversation.own_words, start, end);
        shift_all(&mut conversation.notices, start, end);
        shift_all(&mut conversation.routes, start, end);
        // A limit stop belongs to the answer it ended: gone with it, moved back with later ones.
        if let Some(stop) = conversation.limit_stop.as_mut() {
            if (start..end).contains(&stop.at) {
                conversation.limit_stop = None;
            } else if stop.at >= end {
                stop.at -= end - start;
            }
        }
        conversation
            .branches
            .retain(|v| !(start..end).contains(&v.start()));
        for point in conversation
            .branches
            .iter_mut()
            .filter(|v| v.start() >= end)
        {
            shift_branch(point, end - start);
        }
    }
    conversation.unanswered = how
        .filter(|_| kept_last)
        .map(|how| (conversation.messages.len(), how));
    conversation.updated_at = Utc::now();
    Ok(count)
}

/// Drops entries keyed inside `start..end` and moves later ones back.
pub(super) fn shift_all<T>(entries: &mut Vec<(usize, T)>, start: usize, end: usize) {
    entries.retain(|(i, _)| !(start..end).contains(i));
    for (i, _) in entries.iter_mut() {
        if *i >= end {
            *i -= end - start;
        }
    }
}

/// Index of the last message the user typed.
pub fn last_prompt(conversation: &Conversation) -> Option<usize> {
    conversation.messages.iter().rposition(is_prompt)
}

/// The messages that somebody wrote, by index: not the button Continue, nor the app's own check.
pub fn written(conversation: &Conversation) -> impl DoubleEndedIterator<Item = usize> + '_ {
    let is_written =
        |i: &usize| is_prompt(&conversation.messages[*i]) && !is_nudge(conversation, *i);
    (0..conversation.messages.len()).filter(is_written)
}

/// Moves a branch point saved in the old single-point format into the tree.
pub(super) fn migrate(conversation: &mut Conversation) {
    if let Some(mut v) = conversation.versions.take() {
        if v.kind.is_empty() {
            v.from += 1;
            v.kind = "answer".into();
        }
        conversation.branches.push(v);
    }
}

/// Takes the branch points that sit inside the messages from `start` on.
pub(super) fn take_inner(conversation: &mut Conversation, start: usize) -> Vec<Versions> {
    let (inner, outer): (Vec<_>, Vec<_>) = std::mem::take(&mut conversation.branches)
        .into_iter()
        .partition(|v| v.start() > start);
    conversation.branches = outer;
    inner
}

/// Keeps everything from message `from` on as a branch before it is replaced; the new
/// continuation shows last. Branch points further along go with the stored branch.
pub fn keep_branch(conversation: &mut Conversation, from: usize, kind: &str) {
    migrate(conversation);
    let tail: Vec<Message> = conversation
        .messages
        .get(from..)
        .map(<[Message]>::to_vec)
        .unwrap_or_default();
    if tail.is_empty() {
        return;
    }
    let_go(conversation, from..conversation.messages.len());
    let inner = take_inner(conversation, from);
    let mut point = match conversation.branches.iter().position(|v| v.start() == from) {
        Some(i) => conversation.branches.remove(i),
        None => Versions {
            from,
            kind: kind.to_string(),
            ..Default::default()
        },
    };
    point.nested.resize(point.others.len(), Vec::new());
    let at = point.current.min(point.others.len());
    point.others.insert(at, tail);
    point.nested.insert(at, inner);
    if point.others.len() > 20 {
        point.others.remove(0);
        point.nested.remove(0);
    }
    point.current = point.others.len();
    point.kind = kind.to_string();
    conversation.branches.push(point);
    conversation.branches.sort_by_key(Versions::start);
}

/// Shows branch `target` (0-based) at the branch point that starts at message `from`.
/// The answer text of every version at a branch point, in switcher order, to compare them
/// (Open WebUI's Compare Text).
pub fn version_texts(conversation: &Conversation, from: usize) -> Result<Vec<String>, StoreError> {
    let mut conversation = conversation.clone();
    migrate(&mut conversation);
    let point = conversation
        .branches
        .iter()
        .find(|v| v.start() == from)
        .ok_or_else(|| StoreError::Invalid("There are no other versions here.".into()))?;
    let start = point.start();
    let live: Vec<Message> = conversation
        .messages
        .get(start..)
        .map(<[Message]>::to_vec)
        .unwrap_or_default();
    let mut all: Vec<Vec<Message>> = point.others.clone();
    all.insert(point.current.min(all.len()), live);
    Ok(all
        .iter()
        .map(|messages| {
            // The reply: assistant text up to the next message the user typed.
            let skip = usize::from(messages.first().is_some_and(is_prompt));
            messages
                .iter()
                .skip(skip)
                .take_while(|m| !is_prompt(m))
                .filter_map(|m| match m {
                    Message::Assistant(a) => Some(
                        a.content
                            .iter()
                            .filter_map(|c| {
                                if let AssistantContent::Text(t) = c {
                                    Some(t.text.as_str())
                                } else {
                                    None
                                }
                            })
                            .collect::<Vec<_>>()
                            .join("\n"),
                    ),
                    _ => None,
                })
                .filter(|t| !t.trim().is_empty())
                .collect::<Vec<_>>()
                .join("\n\n")
        })
        .collect())
}

pub fn select_version(
    conversation: &mut Conversation,
    from: usize,
    target: usize,
) -> Result<(), StoreError> {
    migrate(conversation);
    let index = conversation
        .branches
        .iter()
        .position(|v| v.start() == from)
        .ok_or_else(|| StoreError::Invalid("There are no other versions here.".into()))?;
    let start = conversation.branches[index].start();
    if start > conversation.messages.len() || target > conversation.branches[index].others.len() {
        return Err(StoreError::Invalid("There is no such version.".into()));
    }
    let mut point = conversation.branches.remove(index);
    point.nested.resize(point.others.len(), Vec::new());
    let_go(conversation, start..conversation.messages.len());
    let live = conversation.messages.split_off(start);
    let live_inner = take_inner(conversation, start);
    let at = point.current.min(point.others.len());
    point.others.insert(at, live);
    point.nested.insert(at, live_inner);
    let chosen = point.others.remove(target);
    let chosen_inner = point.nested.remove(target);
    conversation.messages.extend(chosen);
    conversation.branches.extend(chosen_inner);
    conversation.times.retain(|(i, _)| *i < start);
    conversation.thought.retain(|(i, _)| *i < start);
    conversation.cut_thoughts.retain(|(i, _)| *i < start);
    conversation.drafts.retain(|(i, _)| *i < start);
    conversation.own_words.retain(|(i, _)| *i < start);
    conversation.notices.retain(|(i, _)| *i < start);
    conversation.routes.retain(|(i, _)| *i < start);
    conversation.ratings.retain(|(i, _)| *i < start);
    // The stop explained the version that was swapped out, not the one shown now.
    if conversation.limit_stop.is_some_and(|stop| stop.at >= start) {
        conversation.limit_stop = None;
    }
    conversation.unanswered = None;
    if conversation
        .summary
        .as_ref()
        .is_some_and(|s| s.upto > start)
    {
        conversation.summary = None;
    }
    point.current = target;
    conversation.branches.push(point);
    conversation.branches.sort_by_key(Versions::start);
    Ok(())
}
