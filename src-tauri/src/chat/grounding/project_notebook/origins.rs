//! The chats that a notebook's sections came from, kept through what the person does to them (R5.10).

use std::collections::{BTreeSet, HashSet};

use super::{norm, same_heading, Notebook, NotebookText, Proposal, Record};
use crate::chat::kept_here::Chats;

/// Letters of a line by which it is known in another section: fewer say nothing, as "Nothing yet".
pub(crate) const KNOWN_BY: usize = 16;

/// What a text says by its letters: all of it, and each of its lines.
pub(crate) type Said = (String, HashSet<String>);

/// What `text` says. A link says its name.
pub(crate) fn said(text: &str) -> Said {
    let mut plain = text.to_string();
    for link in cortex_vault::parse(text).links.into_iter().rev() {
        let name = link.alias.filter(|a| !a.is_empty()).unwrap_or(link.target);
        plain.replace_range(link.range, &name);
    }
    let letters = |s: &str| -> String {
        let letters = s.chars().filter(|c| c.is_alphanumeric());
        letters.flat_map(char::to_lowercase).collect()
    };
    let whole = letters(&plain);
    let lines = plain.lines().map(letters).chain([whole.clone()]);
    let lines = lines.filter(|l| !l.is_empty()).collect();
    (whole, lines)
}

impl Record {
    /// The chats that the section `heading` came from.
    pub(crate) fn chats(&self, heading: &str) -> BTreeSet<String> {
        let written = (self.cortex.iter()).filter(|w| same_heading(&w.heading, heading));
        let other = self.origins.get(&norm(heading)).into_iter().flatten();
        let all = written.flat_map(|w| &w.sources).chain(other);
        all.cloned().collect()
    }

    pub(super) fn came_from(&mut self, heading: &str, chats: impl IntoIterator<Item = String>) {
        let mut chats = chats.into_iter().peekable();
        if chats.peek().is_some() {
            self.origins.entry(norm(heading)).or_default().extend(chats);
        }
    }

    /// Whether the section `heading` stays on this computer for the chats it came from.
    pub(crate) fn stays(&self, heading: &str, chats: &Chats) -> bool {
        chats.stay(self.chats(heading).iter().map(String::as_str))
    }

    /// Notes what the person took from one section to another between `before` and `after`: a line that
    /// was copied or moved, a short text that left its section whole, and all of one whose heading went
    /// when another came, keep their chats.
    pub(crate) fn trace(&mut self, before: &str, after: &str) {
        if before == after {
            return;
        }
        let (before, after) = (Notebook::parse(before), Notebook::parse(after));
        let is_in = |book: &Notebook, h: &str| h.is_empty() || book.find(h).is_some();
        let was: Vec<_> = before.parts().map(|(h, text)| (h, said(text))).collect();
        let still = |heading: &str, line: &str| {
            let mut parts = after.parts().filter(|(h, _)| same_heading(h, heading));
            parts.any(|(_, text)| said(text).1.contains(line))
        };
        for (heading, body) in after.parts() {
            let (same, others): (Vec<_>, Vec<_>) =
                was.iter().partition(|(h, _)| same_heading(h, heading));
            let mut new = said(body).1;
            new.retain(|line| !same.iter().any(|(_, (_, lines))| lines.contains(line)));
            for (old, (whole, lines)) in others {
                let known = |line: &String| {
                    line.chars().count() >= KNOWN_BY || line == whole && !still(old, line)
                };
                let renamed = !is_in(&before, heading) && !is_in(&after, old);
                if renamed || lines.intersection(&new).any(known) {
                    let chats = self.chats(old);
                    self.came_from(heading, chats);
                }
            }
        }
    }

    /// Gives each proposal a heading of its own where a section of `markdown` that stays here has it:
    /// the model that wrote it was not told of that one.
    pub(crate) fn beside(&self, markdown: &str, of: &[Proposal], chats: &Chats) -> Vec<Proposal> {
        let (notebook, mut proposals) = (Notebook::parse(markdown), of.to_vec());
        for p in &mut proposals {
            while notebook.find(&p.heading).is_some() && self.stays(&p.heading, chats) {
                p.heading.push_str(" (2)");
            }
        }
        proposals
    }
}

impl NotebookText {
    /// Takes out the sections that stay on this computer for the chats they came from, and gives how
    /// many there were.
    pub(crate) fn set_apart(&mut self, chats: &Chats) -> usize {
        let (record, mut notebook) = (self.record.clone(), Notebook::parse(&self.markdown));
        let before = notebook.sections.len();
        (notebook.sections).retain(|s| !record.stays(&s.heading, chats));
        let apart = before - notebook.sections.len();
        if record.stays("", chats) {
            notebook.preamble.clear();
        }
        self.markdown = notebook.render();
        (self.record.dismissed).retain(|h| !record.stays(h, chats));
        apart
    }
}
