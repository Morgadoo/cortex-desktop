//! What stops reaching a project's chats when a chat's sharing is turned off or a decision is
//! withdrawn (design D4 of `decision-log`, the known risk of R4.2): the other chats' card lines
//! that came from it. A card line knows where it came from by the cite tags in the messages it
//! cites ([`source_keys`], kept in `CardItem.from`), or by citing the very message a withdrawn
//! decision was taken in.

use std::collections::HashSet;

use crate::chat::store::{CardItem, ChatCard, ConversationSummary, ShareMode};

use super::{Log, Status};
use crate::chat::kept_here::Chats;

/// The sources a text cites: `chat:<id or prefix>` for each `[chat:<id>#<n>]` and
/// `decision:<id>` or `notebook:<heading>` for project citations, each once, in order.
pub(crate) fn source_keys(text: &str) -> Vec<String> {
    let mut keys: Vec<String> = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find('[') {
        rest = &rest[open + 1..];
        let Some(close) = rest.find(']') else { break };
        let tag = &rest[..close];
        let key = if let Some(chat) = tag.strip_prefix("chat:") {
            chat.split_once('#')
                .map(|(id, _)| id.trim())
                .filter(|id| id.len() >= 8 && id.chars().all(|c| c.is_ascii_hexdigit() || c == '-'))
                .map(|id| format!("chat:{}", id.to_ascii_lowercase()))
        } else if let Some(id) = tag.strip_prefix("decision:") {
            let id = id.trim();
            (!id.is_empty()
                && id.len() <= 40
                && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
            .then(|| format!("decision:{id}"))
        } else {
            tag.strip_prefix("notebook:")
                .map(|heading| format!("notebook:{}", heading.trim()))
        };
        if let Some(key) = key.filter(|k| !keys.contains(k)) {
            keys.push(key);
        }
    }
    keys
}

/// What a project's chats no longer get: the chats whose sharing is off, the withdrawn
/// decisions, and the messages those decisions were taken in.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Retracted {
    /// Full ids of the project's chats with sharing off.
    pub chats: Vec<String>,
    pub decisions: HashSet<String>,
    /// Once the background job drops a section, its old citations must stay hidden.
    visible_sections: Option<HashSet<String>>,
    /// (chat id, message index) of each withdrawn decision's source.
    pub messages: HashSet<(String, usize)>,
    /// The withdrawn decisions' texts, for the notebook's consolidation.
    pub withdrawn: Vec<String>,
}

impl Retracted {
    /// Apply sharing to the read copy only. A mixed section can still contain the
    /// private chat's words until the next consolidation, so omit the whole section.
    pub(crate) fn filter_sources(
        &mut self,
        mode: ShareMode,
        log: Option<&mut Log>,
        notebook: Option<&mut crate::chat::project_notebook::NotebookText>,
        rows: &[(ConversationSummary, ChatCard)],
    ) {
        if let Some(log) = log {
            log.decisions.retain(|d| {
                if d.source
                    .as_ref()
                    .is_some_and(|s| mode == ShareMode::Off || self.chats.contains(&s.chat))
                {
                    self.decisions.insert(d.id.clone());
                    return false;
                }
                true
            });
        }
        if self.is_empty() && mode != ShareMode::Off {
            return;
        }
        let Some(note) = notebook else {
            self.visible_sections = Some(HashSet::new());
            return;
        };
        let mut sources = self.tainted(rows);
        sources.extend_from_slice(&self.chats);
        if mode == ShareMode::Off {
            sources.extend(
                note.record
                    .cortex
                    .iter()
                    .flat_map(|w| w.sources.iter().cloned()),
            );
        }
        // A card can cite a removed section and itself have contributed to another
        // section. Follow those links until no additional card loses a line.
        loop {
            if let Some((text, _)) =
                crate::chat::project_notebook::retract(&note.markdown, &note.record, &[], &sources)
            {
                note.markdown = text;
            }
            self.visible_sections = Some(
                crate::chat::project_notebook::Notebook::parse(&note.markdown)
                    .sections
                    .into_iter()
                    .map(|s| s.heading)
                    .collect(),
            );
            let before = sources.len();
            for id in self.tainted(rows) {
                if !sources.contains(&id) {
                    sources.push(id);
                }
            }
            if sources.len() == before {
                return;
            }
        }
    }

    /// From the ids of the project's chats whose sharing is off (`index::project_unshared`)
    /// and its decision log.
    pub(crate) fn of(unshared: Vec<String>, log: Option<&Log>) -> Self {
        let mut out = Retracted {
            chats: unshared,
            ..Retracted::default()
        };
        for d in log
            .map(|l| l.decisions.as_slice())
            .unwrap_or_default()
            .iter()
            .filter(|d| d.status == Status::Withdrawn)
        {
            out.decisions.insert(d.id.clone());
            out.withdrawn.push(d.text.clone());
            if let Some((chat, message)) = d
                .source
                .as_ref()
                .and_then(|s| s.message.map(|m| (s.chat.clone(), m)))
            {
                out.messages.insert((chat, message));
            }
        }
        out
    }

    /// [`Self::of`] once the decisions and the sections that `chats` keep here are taken out, when it is
    /// given; also how many of those a chat would be told of. The lines that cite one are hidden too.
    pub(crate) fn open(
        unshared: Vec<String>,
        log: Option<&mut Log>,
        notebook: Option<&mut crate::chat::project_notebook::NotebookText>,
        chats: Option<&Chats>,
    ) -> (Self, usize) {
        let Some(chats) = chats else {
            return (Self::of(unshared, log.as_deref()), 0);
        };
        let (mut ids, mut apart) = (Vec::new(), 0);
        let log = log.map(|log| {
            let stays = |d: &mut super::Decision| chats.stay(d.chat());
            for d in log.decisions.extract_if(.., stays) {
                apart += usize::from(d.status == Status::Active);
                ids.push(d.id);
            }
            &*log
        });
        let mut out = Self::of(unshared, log);
        out.decisions.extend(ids);
        if let Some(sections) = notebook.map(|n| n.set_apart(chats)).filter(|n| *n > 0) {
            apart += sections;
            // `filter_sources` says which are left.
            out.visible_sections = Some(HashSet::new());
        }
        (out, apart)
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.chats.is_empty() && self.decisions.is_empty() && self.visible_sections.is_none()
    }

    /// Whether `key` (from [`source_keys`]) names something retracted. A chat is named by its id
    /// or the first characters of it.
    pub(crate) fn names(&self, key: &str) -> bool {
        if let Some(prefix) = key.strip_prefix("chat:") {
            return self.chats.iter().any(|c| c.starts_with(prefix));
        }
        if let Some(heading) = key.strip_prefix("notebook:") {
            return self
                .visible_sections
                .as_ref()
                .is_some_and(|visible| !visible.contains(heading));
        }
        key.strip_prefix("decision:")
            .is_some_and(|id| self.decisions.contains(id))
    }

    /// Whether the message `index` of chat `chat` is where a withdrawn decision was taken.
    pub(crate) fn is_withdrawn_source(&self, chat: &str, index: usize) -> bool {
        self.messages.contains(&(chat.to_string(), index))
    }

    /// Whether the line `item` of chat `chat`'s card came from something retracted.
    pub(crate) fn hides(&self, chat: &str, item: &CardItem) -> bool {
        item.from.iter().any(|k| self.names(k))
            || item
                .messages
                .iter()
                .any(|&m| self.is_withdrawn_source(chat, m))
    }

    /// `card` without the lines that came from something retracted.
    pub(crate) fn card(&self, chat: &str, card: &ChatCard) -> ChatCard {
        let mut out = card.clone();
        out.found.retain(|i| !self.hides(chat, i));
        out.open.retain(|i| !self.hides(chat, i));
        out
    }

    /// The chats of `rows` whose cards have a line that came from something retracted.
    pub(crate) fn tainted(&self, rows: &[(ConversationSummary, ChatCard)]) -> Vec<String> {
        rows.iter()
            .filter(|(s, c)| c.found.iter().chain(&c.open).any(|i| self.hides(&s.id, i)))
            .map(|(s, _)| s.id.clone())
            .collect()
    }

    /// The cards of `rows` without the lines that came from something retracted. A card left
    /// with nothing but its topic stays: the chat is still shared.
    pub(crate) fn cards(
        &self,
        rows: Vec<(ConversationSummary, ChatCard)>,
    ) -> Vec<(ConversationSummary, ChatCard)> {
        if self.is_empty() {
            return rows;
        }
        rows.into_iter()
            .map(|(summary, card)| {
                let card = self.card(&summary.id, &card);
                (summary, card)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::decision_log::Source;

    fn line(text: &str, messages: &[usize], from: &[&str]) -> CardItem {
        CardItem {
            text: text.into(),
            messages: messages.to_vec(),
            from: from.iter().map(|f| f.to_string()).collect(),
        }
    }

    #[test]
    fn tags_name_chats_and_decisions() {
        assert_eq!(
            source_keys("A [chat:AAAAAAAA-1#2], [decision: d1a2b3c4] [chat:aaaaaaaa-1#5] [notebook: x] [chat:12#1] [decision:]"),
            ["chat:aaaaaaaa-1", "decision:d1a2b3c4", "notebook:x"]
        );
    }

    #[test]
    fn lines_from_a_chat_that_stopped_sharing_or_a_withdrawn_decision_are_hidden() {
        let now = chrono::Utc::now();
        let mut log = Log::default();
        let kept = log.add("Kept", None, now).unwrap();
        let gone = log
            .add(
                "Gone",
                Some(Source {
                    chat: "bbbbbbbb-2".into(),
                    title: "B".into(),
                    message: Some(3),
                }),
                now,
            )
            .unwrap();
        log.withdraw(&gone, now).unwrap();
        let r = Retracted::of(vec!["aaaaaaaa-1".into()], Some(&log));
        assert_eq!(r.withdrawn, ["Gone"]);
        assert!(r.hides("c", &line("From A", &[0], &["chat:aaaaaaaa"])));
        assert!(r.hides(
            "c",
            &line("From the decision", &[0], &[&format!("decision:{gone}")])
        ));
        assert!(r.hides("bbbbbbbb-2", &line("Where it was decided", &[2, 3], &[])));
        assert!(!r.hides("c", &line("Same index, other chat", &[3], &[])));
        assert!(!r.hides(
            "c",
            &line(
                "From a decision in force",
                &[0],
                &[&format!("decision:{kept}")]
            )
        ));
        assert!(!r.hides("c", &line("Its own", &[1], &["chat:dddddddd"])));
        let summary = cortex_store::index::summarize(&crate::chat::store::Conversation::new(
            "c".into(),
            None,
            None,
        ));
        let card = ChatCard {
            found: vec![
                line("From A", &[0], &["chat:aaaaaaaa"]),
                line("Own", &[1], &[]),
            ],
            ..ChatCard::default()
        };
        assert_eq!(r.tainted(&[(summary.clone(), card.clone())]), ["c"]);
        let cards = r.cards(vec![(summary, card)]);
        assert_eq!(cards[0].1.found.len(), 1);
        assert_eq!(cards[0].1.found[0].text, "Own");
        assert!(Retracted::of(Vec::new(), None).is_empty());
    }
}
