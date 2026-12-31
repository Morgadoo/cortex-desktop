//! Search mode (Onyx's): one query over everything the app knows (library passages, knowledge
//! pages, earlier chats) and the web, results first, as cards; an answer from them only when
//! asked for.

use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::json;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    /// `library`, `knowledge`, `chat` or `web`.
    pub kind: String,
    pub title: String,
    /// Where it is: the library, the chat's date, the site.
    pub place: String,
    pub snippet: String,
    /// What opens it: a URL, a chat id, a knowledge page id, `library:document`.
    pub target: String,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Results {
    pub cards: Vec<Card>,
    /// What could not be searched, and why.
    pub notes: Vec<String>,
}

/// Readable text for a card: attachment tags, Markdown marks and extra spaces taken out.
fn clip(text: &str, n: usize) -> String {
    let mut plain = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("<attachment") {
        plain.push_str(&rest[..start]);
        rest = rest[start..]
            .find('>')
            .map_or("", |end| &rest[start + end + 1..]);
    }
    plain.push_str(rest);
    let plain = plain.replace("</attachment>", " ");
    let plain = crate::chat::storage::uploads::unquoted(&plain)
        .replace("**", "")
        .replace("__", "")
        .replace('`', "");
    let flat: String = plain
        .split_whitespace()
        .filter(|w| {
            !w.chars()
                .all(|c| c == '#' || c == '-' || c == '>' || c == '*')
        })
        .collect::<Vec<_>>()
        .join(" ");
    if flat.chars().count() > n {
        format!("{}…", crate::support::text::clip(&flat, n))
    } else {
        flat
    }
}

/// Searches the libraries, knowledge pages and chats, and the web when `web` is set.
pub(crate) async fn search(config_dir: &Path, query: &str, web: bool) -> Results {
    let mut out = Results::default();
    let query = query.trim();
    if query.is_empty() {
        return out;
    }
    let (passages, note) = crate::chat::embeddings::search(config_dir, &[], query, 6).await;
    if let Some(note) = note {
        out.notes.push(note);
    }
    for p in passages {
        out.cards.push(Card {
            kind: "library".into(),
            title: p.document.clone(),
            place: p.library.clone(),
            snippet: clip(&p.text, 320),
            target: format!("{}:{}", p.library, p.document),
        });
    }
    let pages = crate::chat::knowledge::load(config_dir);
    for (page, _) in crate::chat::knowledge::rank(&pages, query)
        .into_iter()
        .take(4)
    {
        out.cards.push(Card {
            kind: "knowledge".into(),
            title: page.title.clone(),
            place: "page".into(),
            snippet: clip(&page.body, 320),
            target: page.id.clone(),
        });
    }
    for hit in crate::chat::index::search_chats(config_dir, query)
        .into_iter()
        .take(6)
    {
        out.cards.push(Card {
            kind: "chat".into(),
            title: if hit.title.is_empty() {
                "Untitled".into()
            } else {
                hit.title.clone()
            },
            place: hit.updated_at.format("%Y-%m-%d").to_string(),
            snippet: clip(&hit.snippet, 320),
            target: hit.id.clone(),
        });
    }
    if web {
        match crate::chat::search::search_with(config_dir, query, 6, None).await {
            Ok(found) => {
                // Each card names its site, so one from Wikipedia says so.
                for h in found.hits {
                    let site = h
                        .url
                        .split("://")
                        .nth(1)
                        .and_then(|r| r.split('/').next())
                        .unwrap_or_default()
                        .trim_start_matches("www.")
                        .to_string();
                    out.cards.push(Card {
                        kind: "web".into(),
                        title: h.title,
                        place: site,
                        snippet: clip(&h.snippet, 320),
                        target: h.url,
                    });
                }
            }
            Err(e) => out.notes.push(format!(
                "The web could not be searched: {}",
                e.to_string()
                    .replace(&format!("{} ", crate::chat::search::FAILED), "")
            )),
        }
    }
    out
}

/// The cards `gate`'s reader may read (R5.10): a confidential chat's or library's only by a model
/// on this computer. The cards come from the window, so each is checked by what it names.
pub(crate) fn readable(
    config_dir: &Path,
    cards: Vec<Card>,
    gate: &crate::chat::artifact_gate::Gate,
) -> Vec<Card> {
    let chats = crate::chat::index::list(config_dir);
    let libraries = crate::chat::libraries::list(config_dir);
    cards
        .into_iter()
        .filter(|c| match c.kind.as_str() {
            "chat" => chats
                .iter()
                .find(|s| s.id == c.target)
                .is_none_or(|s| gate.chat(&s.title, s.confidential)),
            "library" => {
                let class = libraries
                    .iter()
                    .filter(|l| l.name == c.place)
                    .map(|l| l.classification)
                    .find(|k| k.stays_here())
                    .unwrap_or_default();
                gate.pass(&c.place, class, ()).is_some()
            }
            _ => true,
        })
        .collect()
}

/// The prompt for an answer built only from the cards, citing them by number.
pub(in crate::chat) fn answer_prompt(query: &str, cards: &[Card]) -> String {
    let sources: Vec<serde_json::Value> = cards
        .iter()
        .enumerate()
        .map(|(i, c)| json!({ "n": i + 1, "kind": c.kind, "title": c.title, "place": c.place, "text": c.snippet }))
        .collect();
    format!(
        "Answer the question using only the numbered sources below, in the question's language. \
         Cite sources inline as [1], [2]. If they do not answer it, say what is missing. Keep it \
         to a short paragraph or a few bullets.\n\nQuestion: {query}\n\nSources:\n{}",
        serde_json::to_string_pretty(&sources).unwrap_or_default()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_confidential_library_card_reaches_a_model_here_only() {
        use crate::chat::artifact_gate::{Gate, Reader};
        let dir = tempfile::tempdir().unwrap();
        let lib = crate::chat::libraries::create(dir.path(), "Salaries", "").unwrap();
        crate::chat::libraries::create(dir.path(), "Handbook", "").unwrap();
        crate::chat::libraries::set_classification(
            dir.path(),
            &lib.id,
            cortex_artifacts::Classification::Confidential,
        )
        .unwrap();
        let card = |place: &str| Card {
            kind: "library".into(),
            title: "doc".into(),
            place: place.into(),
            snippet: "secret".into(),
            target: format!("{place}:doc"),
        };
        let cards = vec![card("Salaries"), card("Handbook")];
        let cloud = Gate::new(Reader::Cloud);
        let kept = readable(dir.path(), cards.clone(), &cloud);
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].place, "Handbook");
        assert!(cloud.sentence().unwrap().contains("Salaries"));
        let here = Gate::new(Reader::Here);
        assert_eq!(readable(dir.path(), cards, &here).len(), 2);
        assert!(here.read_confidential());
    }

    #[tokio::test]
    async fn one_query_finds_libraries_knowledge_and_chats() {
        let dir = std::env::temp_dir().join(format!("cortex-searchall-{}", std::process::id()));
        let lib = crate::chat::libraries::create(&dir, "Company docs", "").unwrap();
        crate::chat::libraries::add_text(
            &dir,
            &lib.id,
            "handbook.md",
            "The on-call rotation changes every Monday.",
        )
        .unwrap();
        crate::chat::knowledge::write(
            &dir,
            None,
            "On-call",
            "Escalate to Marta during the on-call week.",
            "user",
            &[],
        )
        .unwrap();
        let results = search(&dir, "on-call rotation", false).await;
        let kinds: Vec<&str> = results.cards.iter().map(|c| c.kind.as_str()).collect();
        assert!(kinds.contains(&"library"), "{kinds:?}");
        assert!(kinds.contains(&"knowledge"), "{kinds:?}");
        assert_eq!(results.cards[0].target, "Company docs:handbook.md");
        assert!(search(&dir, "   ", true).await.cards.is_empty());
        let prompt = answer_prompt("Who do I escalate to?", &results.cards);
        assert!(prompt.contains("\"n\": 1") && prompt.contains("[1]"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn card_text_reads_cleanly() {
        let raw = "Summarize in two lines. <attachment name=\"Page: Acme\"> # Acme account\n- **Contract renewal:** 14 April </attachment>";
        assert_eq!(
            clip(raw, 200),
            "Summarize in two lines. Acme account Contract renewal: 14 April"
        );
        assert_eq!(clip("word ".repeat(100).as_str(), 9), "word word…");
    }
}
