//! Artifacts mentioned in a message (`#` in the composer) travel by reference (R5.10): the
//! message holds `<artifact id="…" title="…"/>`, and each request fills in the artifact's
//! current text through the turn's gate. The stored chat never holds the text, so a later request
//! to a cloud model, a title or a card made from the message cannot carry a confidential
//! artifact's content.

use std::path::Path;
use std::sync::LazyLock;

use cortex_store::artifacts::ArtifactStore;
use regex::Regex;
use rig_core::completion::message::{Message, UserContent};

use crate::chat::artifact_gate::Gate;
use crate::chat::canvas;

static MENTION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"<artifact id="([0-9a-fA-F-]{36})"(?: title="([^"]*)")?\s*/>"#)
        .expect("a valid pattern")
});

/// The ids of the artifacts `text` mentions.
pub(in crate::chat) fn ids(text: &str) -> Vec<String> {
    MENTION
        .captures_iter(text)
        .map(|c| c[1].to_string())
        .collect()
}

/// `messages` with every mention in what the person wrote filled in through `gate`.
pub(super) fn expand(mut messages: Vec<Message>, config_dir: &Path, gate: &Gate) -> Vec<Message> {
    let store = ArtifactStore::local(config_dir);
    for message in &mut messages {
        let Message::User { content } = message else {
            continue;
        };
        for part in content.iter_mut() {
            if let UserContent::Text(t) = part {
                if MENTION.is_match(&t.text) {
                    t.text = fill(&t.text, &store, gate);
                }
            }
        }
    }
    messages
}

fn fill(text: &str, store: &ArtifactStore, gate: &Gate) -> String {
    MENTION
        .replace_all(text, |c: &regex::Captures<'_>| {
            let named = c.get(2).map_or("", |m| m.as_str());
            let Some(envelope) = c[1].parse().ok().and_then(|id| store.load(&id).ok()) else {
                return format!("(\u{201c}{named}\u{201d} was mentioned, but it no longer exists.)");
            };
            let title = envelope.title.clone();
            let body = canvas::head_of(store, &envelope).map_or_else(
                || "(This artifact has no text to read.)".to_string(),
                |c| crate::support::text::clip(c.content(), canvas::PROMPT_CHARS),
            );
            match gate.pass(&title, envelope.classification, body) {
                Some(body) => {
                    format!("<attachment name=\"Artifact: {title}\">\n{body}\n</attachment>")
                }
                None => format!(
                    "(\u{201c}{title}\u{201d} was left out: it is confidential and stays on this computer.)"
                ),
            }
        })
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_ids() {
        let id = "01890a5d-ac96-774b-bcce-b302099a8057";
        let text = format!("Look at <artifact id=\"{id}\" title=\"Plan\"/> please");
        assert_eq!(ids(&text), [id]);
        assert!(ids("no mention").is_empty());
    }
}
