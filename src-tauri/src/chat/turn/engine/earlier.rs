//! What the person wrote earlier in the chat, for the reviewer of Automatic.

use std::sync::LazyLock;

use regex::Regex;

use super::*;
use crate::chat::artifact_gate::{reader_of, Reader};
use crate::chat::references::{CHAT, DOCUMENT, MENTION};
use crate::chat::storage::uploads;

/// How a message begins that was sent while a turn ran.
pub(super) const GUIDANCE: &str = "(Sent while you were working) ";

/// Whether the message that `request` puts in the chat is the person's own. An edited one is what it
/// was before, and a text that a hook of the person's changed is the hook's.
pub(super) fn is_own(chat: &Conversation, request: &TurnRequest, text: &str) -> bool {
    let own = match request.edit_index {
        Some(index) => chat.own_words.iter().any(|(i, _)| *i == index),
        None => request.own && !request.resume && !request.text.trim().is_empty(),
    };
    own && text == request.text.trim()
}

/// Marks the chat's last message as the person's, and whether it is for a model on this computer.
pub(super) fn mark_own(config_dir: &std::path::Path, chat: &mut Conversation) {
    chat.own_words.push((chat.messages.len() - 1, false));
    written_now(config_dir, chat, chat.messages.len() - 1);
}

/// The text of message `at` was written now: in a chat with a model on this computer, it is for that.
pub(in crate::chat) fn written_now(dir: &std::path::Path, chat: &mut Conversation, at: usize) {
    let here = reader_of(dir, chat.model.as_deref().unwrap_or_default()) == Reader::Here;
    let mark = chat.own_words.iter_mut().find(|(i, _)| *i == at);
    if let Some((_, for_here)) = mark {
        *for_here |= here;
    }
}

/// What the person asked for, as the chat has it now.
pub(super) struct Asked {
    /// The latest message, whoever wrote it.
    latest: String,
    /// The latest is only the button Continue, after the last of `earlier`.
    goes_on: bool,
    /// What the person wrote before it, by index, and whether for a model on this computer.
    earlier: Vec<(usize, String, bool)>,
    /// A message among them may not reach the reviewer, and may take back what was allowed before.
    pub(super) unseen: bool,
}

impl Asked {
    pub(super) fn of(chat: &Conversation) -> Self {
        let last = store::last_prompt(chat).unwrap_or_default();
        let text = |i: usize| chat.messages.get(i).map(context::message_text);
        let before = chat.own_words.iter().filter(|(i, _)| *i < last);
        let said = before.filter_map(|(i, here)| Some((*i, typed(&text(*i)?), *here)));
        let earlier: Vec<_> = said.filter(|(_, text, _)| !text.is_empty()).collect();
        let own = |i: usize| chat.own_words.iter().find(|(at, _)| *at == i);
        let written = store::written(chat).filter(|i| *i < last);
        let readers = written.map(|i| own(i).map(|(_, here)| *here));
        let readers: Vec<_> = readers.skip_while(Option::is_none).collect();
        Asked {
            latest: text(last).unwrap_or_default(),
            goes_on: earlier.last().map(|(i, ..)| *i) == store::written(chat).next_back(),
            unseen: readers.windows(2).any(|two| two[0] != two[1]),
            earlier,
        }
    }

    /// The request and the earlier messages for a reader. What was written to a model on this
    /// computer is not for one elsewhere.
    pub(super) fn for_reader(
        &self,
        reader: Reader,
        filter: Option<&mut privacy::Redactions>,
    ) -> (String, Vec<String>) {
        let may_read = |here: bool| !here || reader == Reader::Here;
        let readable = self.earlier.iter().filter(|(.., here)| may_read(*here));
        let mut words: Vec<String> = readable.map(|(_, text, _)| text.clone()).collect();
        if let Some(filter) = filter {
            words = words.iter().map(|text| filter.redact(text)).collect();
        }
        // After Continue, the request is the last thing that the person wrote.
        let last = self.earlier.last().filter(|(.., here)| may_read(*here));
        let request = words.pop_if(|_| self.goes_on && last.is_some());
        (request.unwrap_or_else(|| self.latest.clone()), words)
    }
}

/// What the message box writes before the person's words (`webview/pages/app/chat/composer/composer.ts`).
static BY_THE_BOX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"\A(?:(?:Use a canvas for this\.|Create .* with generate_image \(.*|Work with the files in the folder `.*`\.|Search the ".*" library \(search_library\).*|Use the ".*" skill\.)(?:\n\n|\z))+"#,
    )
    .expect("a valid pattern")
});

/// What the person typed in a message: no file, no reference, no quote (often of an answer) and no
/// words of the app around it.
pub(super) fn typed(text: &str) -> String {
    let text = text.strip_prefix(GUIDANCE).unwrap_or(text);
    let mut text = attached::without_note(uploads::before_files(text).0);
    for reference in [&MENTION, &CHAT, &DOCUMENT] {
        text = reference.replace_all(&text, "").into_owned();
    }
    let lines: Vec<_> = text.lines().filter(|line| !line.starts_with('>')).collect();
    BY_THE_BOX.replace(&lines.join("\n"), "").trim().to_string()
}
