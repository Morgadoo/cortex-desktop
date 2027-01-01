//! Search mode (Onyx's): one query over everything the app knows (library passages, knowledge
//! pages, earlier chats) and the web, results first, as cards; an answer from them only when
//! asked for.

use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::chat::artifact_gate::{Ask, Gate, Given};
use crate::chat::error::ChatError;
use crate::chat::kept_here;
use crate::chat::libraries::{self, Document, Library, Passage};
use crate::chat::{index, store};

/// Characters of a result that are shown, and that an answer is made from.
const SNIPPET: usize = 320;

/// Said instead of web results when the search refers to confidential content.
const QUESTION_STAYS: &str = "The web was not searched: this search refers to something confidential, which stays on this computer.";

/// What a card stands for, by id: all that the window sends back of it. Its text is found again here.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Source {
    Library {
        library: String,
        document: String,
        passage: usize,
    },
    Knowledge {
        id: String,
    },
    Chat {
        id: String,
    },
    Web {
        url: String,
    },
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    #[serde(flatten)]
    pub source: Source,
    pub title: String,
    /// Where it is: the library, the chat's date, the site.
    pub place: String,
    pub snippet: String,
}

/// The web results of the last search, which an answer is made from.
#[derive(Debug, Default)]
pub(crate) struct WebFound(std::sync::Mutex<Vec<Card>>);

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

/// The document a passage is from: passages name their library and document, which two may share.
fn source_of(config_dir: &Path, libraries: &[Library], p: &Passage) -> Option<Source> {
    let named = libraries.iter().filter(|l| l.name == p.library);
    let documents = named.flat_map(|l| l.documents.iter().map(move |d| (l, d)));
    let mut same: Vec<_> = documents.filter(|(_, d)| d.name == p.document).collect();
    if same.len() > 1 {
        let holds = |(l, d): &(&Library, &Document)| {
            passage_of(config_dir, l, &d.id, p.passage).is_some_and(|text| text == p.text)
        };
        same.sort_by_key(|one| !holds(one));
    }
    let (library, document) = same.first()?;
    Some(Source::Library {
        library: library.id.clone(),
        document: document.id.clone(),
        passage: p.passage,
    })
}

fn passage_of(config_dir: &Path, library: &Library, document: &str, n: usize) -> Option<String> {
    let text = libraries::document_text(config_dir, &library.id, document, usize::MAX).ok()?;
    libraries::passages(&text).into_iter().nth(n)
}

/// Searches the libraries, knowledge pages and chats, and the web when `web` is set. A `query` that
/// `stays` here goes to no service elsewhere.
pub(crate) async fn search(
    config_dir: &Path,
    query: &str,
    web: bool,
    stays: &Ask,
    kept: &WebFound,
) -> Results {
    let results = search_kept(config_dir, query, web, stays).await;
    let of_web = |card: &&Card| matches!(card.source, Source::Web { .. });
    let found = results.cards.iter().filter(of_web).cloned().collect();
    *kept.0.lock().unwrap_or_else(|e| e.into_inner()) = found;
    results
}

async fn search_kept(config_dir: &Path, query: &str, web: bool, stays: &Ask) -> Results {
    let mut out = Results::default();
    let query = query.trim();
    if query.is_empty() {
        return out;
    }
    let (passages, note) = crate::chat::embeddings::search(config_dir, &[], query, 6, stays).await;
    if let Some(note) = note {
        out.notes.push(note);
    }
    let libraries = libraries::list(config_dir);
    for p in passages {
        let Some(source) = source_of(config_dir, &libraries, &p) else {
            continue;
        };
        out.cards.push(Card {
            source,
            title: p.document.clone(),
            place: p.library.clone(),
            snippet: clip(&p.text, SNIPPET),
        });
    }
    let pages = crate::chat::knowledge::load(config_dir);
    for (page, _) in crate::chat::knowledge::rank(&pages, query)
        .into_iter()
        .take(4)
    {
        out.cards.push(Card {
            source: Source::Knowledge {
                id: page.id.clone(),
            },
            title: page.title.clone(),
            place: "page".into(),
            snippet: clip(&page.body, SNIPPET),
        });
    }
    for hit in crate::chat::index::search_chats(config_dir, query)
        .into_iter()
        .take(6)
    {
        out.cards.push(Card {
            source: Source::Chat { id: hit.id.clone() },
            title: if hit.title.is_empty() {
                "Untitled".into()
            } else {
                hit.title.clone()
            },
            place: hit.updated_at.format("%Y-%m-%d").to_string(),
            snippet: clip(&hit.snippet, SNIPPET),
        });
    }
    if web && stays.stays() {
        out.notes.push(QUESTION_STAYS.into());
    } else if web {
        let asked = crate::chat::search::search_with(config_dir, query, 6, None);
        match crate::chat::egress::only_while(stays.open(), asked).await {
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
                        source: Source::Web { url: h.url },
                        title: h.title,
                        place: site,
                        snippet: clip(&h.snippet, SNIPPET),
                    });
                }
            }
            Err(_) if stays.stays() => out.notes.push(QUESTION_STAYS.into()),
            Err(e) => out.notes.push(format!(
                "The web could not be searched: {}",
                e.to_string()
                    .replace(&format!("{} ", crate::chat::search::FAILED), "")
            )),
        }
    }
    out
}

/// Said when an answer is asked from a result that is not there any more, or cannot be read.
const GONE: &str = "One of these results is no longer there or cannot be read. Search again.";

/// The cards of `sources` as they are now, for `gate`'s reader (R5.10): a confidential chat's or
/// library's only for a model on this computer. The window gives ids alone; one that is not known or
/// cannot be read is an error, since what it holds may be confidential.
pub(crate) fn found_again(
    config_dir: &Path,
    sources: Vec<Source>,
    query: &str,
    gate: &Gate,
    kept: &WebFound,
) -> Result<Vec<Card>, ChatError> {
    let gone = || ChatError::Invalid(GONE.into());
    let mut out = Vec::new();
    for source in sources {
        let (title, place, text) = match &source {
            Source::Library {
                library,
                document,
                passage,
            } => {
                let library = libraries::find(config_dir, library)?.ok_or_else(gone)?;
                let named = library.documents.iter().find(|d| d.id == *document);
                let name = named.ok_or_else(gone)?.name.clone();
                if gate
                    .pass(&library.name, library.classification, ())
                    .is_none()
                {
                    continue;
                }
                gate.gave(Given::Library(library.id.clone()));
                let text = passage_of(config_dir, &library, document, *passage);
                (name, library.name, text.ok_or_else(gone)?)
            }
            Source::Chat { id } => {
                let chat = store::find_conversation(config_dir, id)?.ok_or_else(gone)?;
                if !gate.source_chat(config_dir, id, &chat.title) {
                    continue;
                }
                let hits = index::search_chats_in(config_dir, query, &|s| s.id == *id);
                let said = hits.into_iter().next().map(|hit| hit.snippet);
                let date = chat.updated_at.format("%Y-%m-%d").to_string();
                (chat.title, date, said.unwrap_or_default())
            }
            Source::Knowledge { id } => {
                let pages = crate::chat::knowledge::load(config_dir);
                let page = pages.into_iter().find(|p| p.id == *id).ok_or_else(gone)?;
                if gate.pass(&page.title, page.class.now(), ()).is_none() {
                    continue;
                }
                kept_here::gave(gate, &page);
                (page.title, "page".into(), page.body)
            }
            Source::Web { .. } => {
                let kept = kept.0.lock().unwrap_or_else(|e| e.into_inner());
                let card = kept.iter().find(|card| card.source == source);
                let card = card.ok_or_else(gone)?.clone();
                (card.title, card.place, card.snippet)
            }
        };
        out.push(Card {
            source,
            title,
            place,
            snippet: clip(&text, SNIPPET),
        });
    }
    Ok(out)
}

/// The prompt for an answer built only from the cards, citing them by number.
pub(in crate::chat) fn answer_prompt(query: &str, cards: &[Card]) -> String {
    let sources: Vec<serde_json::Value> = cards
        .iter()
        .enumerate()
        .map(|(i, c)| json!({ "n": i + 1, "source": c.source, "title": c.title, "place": c.place, "text": c.snippet }))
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

    /// The one card of the library `name`, which holds `text`.
    fn card_of(dir: &Path, name: &str, text: &str) -> Source {
        let library = libraries::create(dir, name, "").unwrap();
        let library = libraries::add_text(dir, &library.id, "doc", text).unwrap();
        Source::Library {
            document: library.documents[0].id.clone(),
            library: library.id,
            passage: 0,
        }
    }

    #[test]
    fn a_confidential_library_card_reaches_a_model_here_only() {
        use crate::chat::artifact_gate::Reader;
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        let cards = vec![
            card_of(dir, "Salaries", "secret"),
            card_of(dir, "Handbook", "open"),
        ];
        let Source::Library { library, .. } = &cards[0] else {
            unreachable!()
        };
        let class = cortex_artifacts::Classification::Confidential;
        libraries::set_classification(dir, library, class).unwrap();
        let again = |gate: &Gate| {
            let kept = WebFound::default();
            found_again(dir, cards.clone(), "x", gate, &kept).unwrap()
        };
        let cloud = Gate::new(Reader::Cloud);
        let kept = again(&cloud);
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].place, "Handbook");
        assert!(cloud.sentence().unwrap().contains("Salaries"));
        let here = Gate::new(Reader::Here);
        let texts: Vec<String> = again(&here).into_iter().map(|c| c.snippet).collect();
        assert_eq!(texts, ["secret", "open"]);
        assert!(here.read_confidential());
    }

    /// A chat that refers to a confidential artifact, without having been marked for it.
    #[test]
    fn a_chat_that_refers_to_what_stays_is_answered_from_by_a_model_here_only() {
        use crate::chat::artifact_gate::Reader;
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        let plan = crate::chat::canvas::write(dir, "x", None, Some("Plan"), "secret", "user");
        let plan = plan.unwrap().id;
        let mut chat = store::Conversation::new("c-1".into(), None, None);
        chat.title = "Pay".into();
        let text = format!(r#"The salaries of <artifact id="{plan}" title="Plan"/>"#);
        chat.messages = vec![rig_core::completion::Message::user(text)];
        store::save_conversation(dir, &chat).unwrap();
        let again = |gate: &Gate| {
            let (cards, kept) = (vec![Source::Chat { id: "c-1".into() }], WebFound::default());
            found_again(dir, cards, "salaries", gate, &kept).unwrap()
        };
        let cloud = Gate::new(Reader::Cloud);
        assert_eq!(again(&cloud).len(), 1);
        assert!(cloud.given().may_leave(dir));
        let class = cortex_artifacts::Classification::Confidential;
        let artifacts = cortex_store::artifacts::ArtifactStore::local(dir);
        artifacts
            .set_classification(&plan.parse().unwrap(), class)
            .unwrap();
        assert!(
            !cloud.given().may_leave(dir),
            "asked again before it is sent"
        );
        let cloud = Gate::new(Reader::Cloud);
        assert!(again(&cloud).is_empty() && cloud.sentence().unwrap().contains("Pay"));
        let here = Gate::new(Reader::Here);
        assert!(again(&here).len() == 1 && here.read_confidential());
    }

    /// The question became confidential while the libraries were searched.
    #[test]
    fn a_confidential_page_is_answered_from_by_a_model_here_only() {
        use crate::chat::artifact_gate::Reader;
        use crate::chat::knowledge;
        use cortex_artifacts::Classification::Confidential;
        let folder = tempfile::tempdir().unwrap();
        let dir = folder.path();
        let id = knowledge::write(dir, None, "Pay", "MARKER", "user", &[])
            .unwrap()
            .id;
        let found = |reader| {
            let (gate, kept) = (Gate::new(reader), WebFound::default());
            let page = vec![Source::Knowledge { id: id.clone() }];
            let cards = found_again(dir, page, "pay", &gate, &kept).unwrap();
            (cards.len(), gate.read_confidential())
        };
        assert_eq!(found(Reader::Cloud), (1, false));
        kept_here::classify::<Vec<knowledge::Page>>(dir, &id, Confidential).unwrap();
        assert_eq!(found(Reader::Cloud), (0, false));
        assert_eq!(found(Reader::Here), (1, true));
        // An answer made from an open one stays once the chat that the page came from does.
        let from = ["<chat id=\"one\"/>".to_string()];
        let id = knowledge::write(dir, None, "Plan", "x", "user", &from)
            .unwrap()
            .id;
        let mut chat = store::Conversation::new("one".into(), None, None);
        store::save_conversation(dir, &chat).unwrap();
        let (gate, kept) = (Gate::new(Reader::Cloud), WebFound::default());
        found_again(dir, vec![Source::Knowledge { id }], "x", &gate, &kept).unwrap();
        assert!(!gate.stays(dir));
        chat.confidential = true;
        store::save_conversation(dir, &chat).unwrap();
        assert!(gate.stays(dir));
    }

    #[tokio::test]
    async fn the_web_is_not_asked_a_question_that_came_to_stay() {
        use crate::chat::embeddings::{self, retrieval_tests};
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::Arc;
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        card_of(dir, "Handbook", "The rota changes every Monday.");
        let model = retrieval_tests::Fake::start(false).await;
        retrieval_tests::harrier(dir, "");
        let mut settings = embeddings::load(dir);
        settings.base_url = model.url.clone();
        embeddings::save(dir, &settings).unwrap();
        let asked = Arc::new(AtomicUsize::new(0));
        let seen = asked.clone();
        let web = axum::Router::new().fallback(move || async move {
            seen.fetch_add(1, Ordering::SeqCst);
            // With nothing found, other engines would be asked.
            r#"{"results":[{"url":"https://example.org/rota","title":"Rota","content":"rota"}]}"#
        });
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move { axum::serve(listener, web).await.unwrap() });
        let engine = crate::chat::search::SearchSettings {
            engine: "searxng".into(),
            // This computer, counted as another machine.
            base_url: format!("http://0.0.0.0:{port}"),
            ..Default::default()
        };
        crate::chat::search::save_settings(dir, &engine).unwrap();
        let inputs = model.inputs.clone();
        let stays = Ask::new(move || !inputs.lock().unwrap().is_empty());
        let kept = WebFound::default();
        let found = search(dir, "rota", true, &stays, &kept).await;
        assert!(!model.inputs.lock().unwrap().is_empty() && !found.cards.is_empty());
        assert!(found.notes.contains(&QUESTION_STAYS.to_string()));
        // Or after the search of the web began.
        let times = Arc::new(AtomicUsize::new(0));
        let later = Ask::new(move || times.fetch_add(1, Ordering::SeqCst) > 0);
        let found = search(dir, "rota", true, &later, &kept).await;
        assert!(found.notes.contains(&QUESTION_STAYS.to_string()));
        assert_eq!(asked.load(Ordering::SeqCst), 0);
        search(dir, "rota", true, &Ask::new(|| false), &kept).await;
        assert!(asked.load(Ordering::SeqCst) > 0);
    }

    /// Nothing is answered from a result whose class cannot be known.
    #[test]
    fn a_result_that_is_gone_or_cannot_be_read_is_refused() {
        use crate::chat::artifact_gate::Reader;
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        let library = card_of(dir, "Salaries", "secret");
        let mut chat = store::Conversation::new("c-1".into(), None, None);
        chat.title = "Pay".into();
        store::save_conversation(dir, &chat).unwrap();
        let chat = Source::Chat { id: "c-1".into() };
        let refused = |source: &Source| {
            let (gate, kept) = (Gate::new(Reader::Cloud), WebFound::default());
            found_again(dir, vec![source.clone()], "x", &gate, &kept).is_err()
        };
        assert!(!refused(&library) && !refused(&chat));
        for wanted in ["library.json", "c-1.json"] {
            let mut files = walkdir::WalkDir::new(dir).into_iter().flatten();
            let file = files.find(|e| e.file_name() == wanted).unwrap();
            std::fs::write(file.path(), "{ broken").unwrap();
        }
        assert!(refused(&library) && refused(&chat));
        let id = String::from("nothing");
        assert!(refused(&Source::Chat { id: id.clone() }));
        assert!(refused(&Source::Knowledge { id }));
        let url = "https://example.org/not-found-by-a-search".into();
        assert!(refused(&Source::Web { url }));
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
        let (kept, open) = (WebFound::default(), Ask::new(|| false));
        let results = search(&dir, "on-call rotation", false, &open, &kept).await;
        let sources: Vec<&Source> = results.cards.iter().map(|c| &c.source).collect();
        let page = |s: &&Source| matches!(s, Source::Knowledge { .. });
        assert!(sources.iter().any(page), "{sources:?}");
        let handbook = libraries::load(&dir, &lib.id).unwrap().documents[0]
            .id
            .clone();
        let of = |s: &Source| matches!(s, Source::Library { library, document, passage: 0 } if *library == lib.id && *document == handbook);
        assert!(of(sources[0]), "{sources:?}");
        assert_eq!(results.cards[0].title, "handbook.md");
        assert!(search(&dir, "   ", true, &open, &kept)
            .await
            .cards
            .is_empty());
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
