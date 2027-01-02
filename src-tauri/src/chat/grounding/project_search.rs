//! Searching one project (report 08 §4.3 item 5, R4.5): the cards and messages of its chats that
//! share, and its library, each result citing where it came from so the answer can link to the
//! message.
//!
//! Every source is ranked on its own and the sources are merged by reciprocal rank fusion, each
//! with the same weight: the chats by keywords (BM25) and, with an embedding model set up, by
//! meaning too; the library by its own hybrid search; the project notebook (R4.3) section by
//! section, and the active decisions (R4.4) one by one, by keywords. What was retracted (a card
//! line that came from a chat that stopped sharing or from a withdrawn decision, the message a
//! withdrawn decision was taken in) is not searched.
//!
//! The merged results are then reranked when a reranker runs on this computer (R5.6): they hold
//! messages of chats kept on this computer, the notebook and decisions, none of which goes to a
//! reranker elsewhere.

mod passed_on;

use crate::chat::artifact_gate::{Gate, Given, GivenSoFar};
use crate::chat::references;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use cortex_artifacts::Classification;
use cortex_retrieval::{fuse_ranks, tokens, Corpus};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::kept_notes::KeptNotes;
use crate::chat::decision_log::retraction::{source_keys, Retracted};
use crate::chat::decision_log::{stored, Log};
use crate::chat::embeddings::local::{LocalServer, Sidecars};
use crate::chat::embeddings::{self, space, EmbeddingSettings};
use crate::chat::error::ChatError;
use crate::chat::kept_here::Chats;
use crate::chat::store::{chat_dir, read_json, write_json, Project, ShareMode};
use crate::support::text::clip;

mod excerpt;
use excerpt::{excerpt, excerpt_limit};
pub(crate) use passed_on::notes;

/// Results a search returns.
const RESULTS: usize = 8;
/// Library passages taken into the fusion.
const LIBRARY_RESULTS: usize = 6;
/// Characters of a message ranked, and embedded: a long answer's first part says what it is about.
const DOC_CHARS: usize = 4_000;
/// Characters of a result's text, around the first word that matched.
const EXCERPT_CHARS: usize = 400;
/// Messages embedded in one search at most: the first search of a large project stays quick,
/// and later searches embed the rest.
const EMBED_PER_SEARCH: usize = 256;
/// Chat documents the semantic ranking keeps, best first.
const SEMANTIC_RESULTS: usize = 20;
/// Fused results a reranker orders, and the characters of each it reads.
const RERANK_POOL: usize = 24;
const RERANK_CHARS: usize = 2_000;

/// Where a document came from: what its citation points at.
#[derive(Debug, Clone, PartialEq)]
pub enum Origin {
    Note {
        source: String,
        path: String,
        line: usize,
        hash: String,
    },
    /// An item of a chat's card, citing the first message it came from (none when it cites none).
    Card {
        chat: String,
        title: String,
        message: Option<usize>,
    },
    /// One message of a chat.
    Message {
        chat: String,
        title: String,
        message: usize,
    },
    /// A passage of the project's library.
    Library { library: String, document: String },
    /// A section of the project's notebook, by its heading.
    Notebook { section: String },
    /// An active decision of the project's log.
    Decision { id: String },
}

impl Origin {
    /// The chat it was said in.
    fn chat(&self) -> Option<String> {
        match self {
            Origin::Card { chat, .. } | Origin::Message { chat, .. } => Some(chat.clone()),
            _ => None,
        }
    }
}

/// A searchable piece of the project.
#[derive(Debug, Clone)]
pub struct Doc {
    pub origin: Origin,
    pub text: String,
    pub date: DateTime<Utc>,
}

/// What [`search`] found, as the tool hands it to the model.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub origin: Origin,
    pub date: DateTime<Utc>,
    /// The text around the first matching word.
    pub text: String,
}

impl Found {
    /// The tag the answer cites this by: `[chat:<id prefix>#<message>]`, or `[document]` as
    /// library citations already are.
    pub(crate) fn cite(&self) -> String {
        match &self.origin {
            Origin::Note {
                source, path, line, ..
            } => note_cite(source, path, *line),
            Origin::Card { chat, message, .. } => {
                format!("[chat:{}#{}]", short(chat), message.unwrap_or(0))
            }
            Origin::Message { chat, message, .. } => format!("[chat:{}#{message}]", short(chat)),
            Origin::Library { document, .. } => format!("[{document}]"),
            Origin::Notebook { section } => format!("[notebook: {section}]"),
            Origin::Decision { id } => crate::chat::decision_log::cite(id),
        }
    }

    pub(crate) fn to_json(&self) -> Value {
        let cite = self.cite();
        match &self.origin {
            Origin::Note {
                source,
                path,
                line,
                hash,
            } => {
                json!({"kind":"note","source":source,"path":path,"line":line,"hash":hash,"cite":cite,"text":self.text})
            }
            Origin::Card {
                chat,
                title,
                message,
            } => {
                json!({ "cite": cite, "kind": "card", "chat": chat, "title": title, "message": message.unwrap_or(0), "date": self.date.format("%Y-%m-%d").to_string(), "text": self.text })
            }
            Origin::Message {
                chat,
                title,
                message,
            } => {
                json!({ "cite": cite, "kind": "message", "chat": chat, "title": title, "message": message, "date": self.date.format("%Y-%m-%d").to_string(), "text": self.text })
            }
            Origin::Library { library, document } => {
                json!({ "cite": cite, "kind": "library", "library": library, "document": document, "text": self.text })
            }
            Origin::Notebook { section } => {
                json!({ "cite": cite, "kind": "notebook", "title": section, "date": self.date.format("%Y-%m-%d").to_string(), "text": self.text })
            }
            Origin::Decision { id } => {
                json!({ "cite": cite, "kind": "decision", "id": id, "date": self.date.format("%Y-%m-%d").to_string(), "text": self.text })
            }
        }
    }
}

/// The first eight characters of a chat id: enough to tell a project's chats apart, short
/// enough for the model to copy without a slip.
fn short(id: &str) -> &str {
    id.get(..8).unwrap_or(id)
}

/// The cards and messages of the project's chats that share with it, other than `except`,
/// without what `retracted` names. None when the project's sharing is off.
fn chat_docs(
    config_dir: &Path,
    project: &Project,
    except: &str,
    retracted: &Retracted,
    gate: &Gate,
) -> Vec<Doc> {
    if project.share_mode == ShareMode::Off {
        return Vec::new();
    }
    let mut docs = Vec::new();
    for (summary, card) in crate::chat::index::project_chats(config_dir, &project.id, except) {
        // A chat that read confidential content, only for a model here (R5.10).
        let stays = references::saved_chat_stays(config_dir, &summary.id);
        if !gate.chat(&summary.title, stays) {
            continue;
        }
        let (chat, title, date) = (
            summary.id.clone(),
            summary.title.clone(),
            summary.updated_at,
        );
        if let Some(card) = card {
            let card = retracted.card(&chat, &card);
            for item in card.found.iter().chain(&card.open) {
                docs.push(Doc {
                    origin: Origin::Card {
                        chat: chat.clone(),
                        title: title.clone(),
                        message: item.messages.first().copied(),
                    },
                    text: format!("{}: {}", card.topic, item.text),
                    date,
                });
            }
        }
        for (message, text) in crate::chat::index::chat_messages(config_dir, &chat) {
            let from_retracted = retracted.is_withdrawn_source(&chat, message)
                || source_keys(&text).iter().any(|k| retracted.names(k));
            if from_retracted {
                continue;
            }
            docs.push(Doc {
                origin: Origin::Message {
                    chat: chat.clone(),
                    title: title.clone(),
                    message,
                },
                text: clip(&text, DOC_CHARS),
                date,
            });
        }
    }
    docs
}

/// Only read the notebook into the search when its classification permits it.
fn notebook_text(
    config_dir: &Path,
    project: &Project,
    gate: &Gate,
) -> Option<crate::chat::project_notebook::NotebookText> {
    use crate::chat::project_notebook::stored;
    let store = crate::chat::artifacts::ArtifactStore::local(config_dir);
    let head = match stored::load(&store, &project.id) {
        Ok(Some(head)) => head,
        Ok(None) => return None,
        Err(e) => {
            log::warn!("could not read the project's notebook for a search: {e}");
            return None;
        }
    };
    let envelope = &head.envelope;
    gate.pass(&envelope.title, envelope.classification, ())?;
    Some(head.text())
}

fn notebook_docs(note: crate::chat::project_notebook::NotebookText) -> Vec<Doc> {
    let date = note.updated_at;
    crate::chat::project_notebook::Notebook::parse(&note.markdown)
        .sections
        .into_iter()
        .filter(|s| !s.body.trim().is_empty())
        .map(|s| Doc {
            origin: Origin::Notebook { section: s.heading },
            text: clip(&s.body, DOC_CHARS),
            date,
        })
        .collect()
}

/// The project's active decisions, one document each, with the title of the chat they were taken
/// in, after filtering their sources.
fn decision_docs(log: &Log) -> Vec<Doc> {
    log.active()
        .into_iter()
        .map(|d| Doc {
            origin: Origin::Decision { id: d.id.clone() },
            text: match d.source.as_ref().filter(|s| !s.title.trim().is_empty()) {
                Some(s) => format!("{} (chat \"{}\")", d.text, s.title.trim()),
                None => d.text.clone(),
            },
            date: d.decided_at,
        })
        .collect()
}

/// The documents ranked by keywords, best first; a chat's title or a notebook section's heading
/// counts as part of each.
fn keyword_rank(docs: &[Doc], query: &str) -> Vec<usize> {
    let corpus = Corpus::new(docs.iter().map(|d| {
        let mut words = tokens(&d.text);
        match &d.origin {
            Origin::Card { title, .. } | Origin::Message { title, .. } => {
                words.extend(tokens(title))
            }
            Origin::Notebook { section } => words.extend(tokens(section)),
            Origin::Note { path, .. } => words.extend(tokens(path)),
            Origin::Library { .. } | Origin::Decision { .. } => {}
        }
        words
    }))
    .with_prefixes();
    corpus.search(query).into_iter().map(|(i, _)| i).collect()
}

/// The documents ranked by closeness to `question`, best first; a document without a vector is
/// left out.
fn semantic_rank(question: &[f32], vectors: &[Option<Vec<f32>>]) -> Vec<usize> {
    let mut scored: Vec<(usize, f32)> = vectors
        .iter()
        .enumerate()
        .filter_map(|(i, v)| Some((i, embeddings::cosine(question, v.as_ref()?))))
        .collect();
    scored.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    scored
        .into_iter()
        .take(SEMANTIC_RESULTS)
        .map(|(i, _)| i)
        .collect()
}

/// Whether the embedding model runs on this computer: the built-in one, or a server on this
/// machine.
fn embeds_here(settings: &EmbeddingSettings) -> bool {
    embeddings::local::on_this_computer(&settings.base_url)
}

/// The vectors of a project's chat documents, by a hash of their text, for one model at one
/// width (files from before the width was kept read as 0, and are rebuilt).
#[derive(Debug, Default, Serialize, Deserialize)]
struct VectorCache {
    model: String,
    #[serde(default)]
    dimension: usize,
    vectors: HashMap<String, Vec<f32>>,
}

/// Where every project's vectors are kept; the index's rebuild empties it.
pub(in crate::chat::grounding) fn vectors_dir(config_dir: &Path) -> PathBuf {
    chat_dir(config_dir).join("index").join("project-vectors")
}

fn cache_path(config_dir: &Path, project_id: &str) -> PathBuf {
    let name: String = project_id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    vectors_dir(config_dir).join(format!("{name}.json"))
}

fn text_hash(text: &str) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(text.as_bytes())[..16]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Vectors for `docs` (`None` for those not embedded), from the cache and, for at most
/// [`EMBED_PER_SEARCH`] new ones, the model. `allowed` says which documents may be sent to it.
/// Every vector is `dimension` wide. The cache keeps only the current documents' vectors.
async fn doc_vectors(
    local: &dyn LocalServer,
    config_dir: &Path,
    settings: &EmbeddingSettings,
    (project_id, dimension): (&str, usize),
    docs: &[Doc],
    allowed: &[bool],
) -> Result<Vec<Option<Vec<f32>>>, ChatError> {
    let path = cache_path(config_dir, project_id);
    let mut cache: VectorCache = read_json(&path)
        .filter(|c: &VectorCache| c.model == settings.model && c.dimension == dimension)
        .unwrap_or_default();
    cache.model = settings.model.clone();
    cache.dimension = dimension;
    cache.vectors.retain(|_, v| v.len() == dimension);
    let hashes: Vec<String> = docs.iter().map(|d| text_hash(&d.text)).collect();
    let missing: Vec<usize> = (0..docs.len())
        .filter(|&i| allowed[i] && !cache.vectors.contains_key(&hashes[i]))
        .take(EMBED_PER_SEARCH)
        .collect();
    let before = cache.vectors.len();
    if !missing.is_empty() {
        let texts = missing.iter().map(|&i| docs[i].text.clone()).collect();
        let vectors = embeddings::embed_via(Some(config_dir), local, settings, texts).await?;
        if vectors.iter().any(|v| v.len() != dimension) {
            return Err(ChatError::Invalid(
                "The embedding server changed the width of its vectors during the search.".into(),
            ));
        }
        for (i, v) in missing.iter().zip(vectors) {
            cache.vectors.insert(hashes[*i].clone(), v);
        }
    }
    cache.vectors.retain(|h, _| hashes.contains(h));
    if !missing.is_empty() || cache.vectors.len() != before {
        if let Err(e) = write_json(&path, &cache) {
            log::warn!("could not keep the project's search vectors: {e}");
        }
    }
    Ok(hashes
        .iter()
        .zip(allowed)
        .map(|(h, ok)| ok.then(|| cache.vectors.get(h).cloned()).flatten())
        .collect())
}

/// Which documents may be sent to the embedding model: chat documents only, and none of a chat
/// kept on this computer unless the model runs here too (as its card is not sent to a cloud
/// summariser).
fn sendable(config_dir: &Path, project: &Project, docs: &[Doc], here: bool) -> Vec<bool> {
    let file = crate::chat::providers::load(config_dir);
    let local_chats: Vec<String> = crate::chat::index::list(config_dir)
        .into_iter()
        .filter(|s| s.project_id.as_deref() == Some(&project.id))
        // A confidential chat stays here whatever model it was last set to (R5.10).
        .filter(|s| {
            references::saved_chat_stays(config_dir, &s.id)
                || s.model
                    .as_deref()
                    .is_some_and(|m| crate::chat::profiles::runs_here(&file, m))
        })
        .map(|s| s.id)
        .collect();
    docs.iter()
        .map(|d| match &d.origin {
            Origin::Card { chat, .. } | Origin::Message { chat, .. } => {
                here || !local_chats.contains(chat)
            }
            Origin::Note { .. }
            | Origin::Library { .. }
            | Origin::Notebook { .. }
            | Origin::Decision { .. } => false,
        })
        .collect()
}

/// The chat documents ranked by meaning, or the reason that could not be done. The query is
/// embedded first: its width settles the index (rebuilt when the model or width changed).
async fn chat_semantic(
    local: &dyn LocalServer,
    config_dir: &Path,
    settings: &EmbeddingSettings,
    project: &Project,
    docs: &[Doc],
    query: &str,
) -> Result<Vec<usize>, ChatError> {
    let allowed = sendable(config_dir, project, docs, embeds_here(settings));
    let question = embeddings::embed_query_via(config_dir, local, settings, query).await?;
    space::settle(config_dir, &settings.model, question.len())?;
    let sent = docs.iter().zip(&allowed).filter(|(_, allowed)| **allowed);
    let chats: std::collections::BTreeSet<String> =
        sent.filter_map(|(doc, _)| doc.origin.chat()).collect();
    let vectors = crate::chat::egress::only_while(
        GivenSoFar::of(chats.into_iter().map(Given::Chat)).open(config_dir),
        doc_vectors(
            local,
            config_dir,
            settings,
            (&project.id, question.len()),
            docs,
            &allowed,
        ),
    )
    .await?;
    Ok(semantic_rank(&question, &vectors))
}

/// `ranked` reordered by a reranker on this computer, when one can run; else as it is. A
/// reranker elsewhere is never sent project results.
async fn rerank_here(
    local: &dyn LocalServer,
    settings: &EmbeddingSettings,
    docs: &[Doc],
    ranked: Vec<usize>,
    query: &str,
    note: &mut Option<String>,
) -> Vec<usize> {
    let reranker = match embeddings::resolve_reranker(local, settings).await {
        Ok(Some(r)) if r.here() && ranked.len() > 1 => r,
        Ok(_) => return ranked,
        Err(e) => {
            log::warn!("the reranker could not start: {e}");
            note.get_or_insert_with(|| format!("Reranking could not run ({e})."));
            return ranked;
        }
    };
    let pool: Vec<usize> = ranked.iter().copied().take(RERANK_POOL).collect();
    let texts: Vec<String> = pool
        .iter()
        .map(|&i| clip(&docs[i].text, RERANK_CHARS))
        .collect();
    let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
    match embeddings::rerank_order(None, &reranker, query, &texts, RESULTS).await {
        Ok(order) => order.into_iter().map(|(i, _)| pool[i]).collect(),
        Err(e) => {
            log::warn!(
                "project reranking failed: {}",
                cortex_kernel::provider_error::cleaned(&e)
            );
            note.get_or_insert_with(|| format!("Reranking could not run ({e})."));
            ranked
        }
    }
}

/// Searches the project the chat `except` belongs to; returns the best results and, when
/// semantic search was wanted but could not run, a note saying so.
pub(crate) async fn search(
    config_dir: &Path,
    project: &Project,
    except: &str,
    query: &str,
    gate: &Gate,
) -> (Vec<Found>, Option<String>) {
    search_via(&Sidecars, config_dir, project, except, query, gate).await
}

async fn search_via(
    local: &dyn LocalServer,
    config_dir: &Path,
    project: &Project,
    except: &str,
    query: &str,
    gate: &Gate,
) -> (Vec<Found>, Option<String>) {
    let store = crate::chat::artifacts::ArtifactStore::local(config_dir);
    let mut log = stored::load(&store, &project.id).unwrap_or_else(|e| {
        log::warn!("could not read the project's decisions for a search: {e}");
        Log::default()
    });
    let unshared = cortex_store::index::project_unshared(config_dir, &project.id, except);
    let mut notebook = notebook_text(config_dir, project, gate);
    let chats_now = Chats::now(config_dir);
    let apart = (!gate.admits(Classification::Confidential)).then_some(&chats_now);
    let (mut retracted, _) = Retracted::open(unshared, Some(&mut log), notebook.as_mut(), apart);
    let rows = if notebook.is_some() && !retracted.is_empty() {
        cortex_store::index::project_cards(config_dir, &project.id, except)
    } else {
        Vec::new()
    };
    retracted.filter_sources(project.share_mode, Some(&mut log), notebook.as_mut(), &rows);
    let mut docs = chat_docs(config_dir, project, except, &retracted, gate);
    let mut note = None;
    let keyword = keyword_rank(&docs, query);
    let settings = embeddings::load(config_dir);
    // A follow-up query can paraphrase a confidential read. Keep keyword search
    // available without giving that query to embedding or ranking services.
    let keywords_only = gate.keeps_question();
    let chats = if !keywords_only && embeddings::ready(&settings) && !docs.is_empty() {
        match chat_semantic(local, config_dir, &settings, project, &docs, query).await {
            // Meaning first, as in the libraries: it settles ties of common words.
            Ok(meaning) => fuse_ranks(&[meaning, keyword]),
            Err(e) => {
                log::warn!(
                    "project semantic search failed, keyword search only: {}",
                    cortex_kernel::provider_error::cleaned(&e)
                );
                note = Some(format!(
                    "Semantic search could not run ({e}); the chats' results are keyword matches."
                ));
                keyword
            }
        }
    } else {
        keyword
    };
    let mut library = Vec::new();
    if let Some(id) = &project.library_id {
        let only = std::slice::from_ref(id);
        let (passages, library_note) = if keywords_only {
            (
                super::libraries::search(config_dir, only, query, LIBRARY_RESULTS),
                None,
            )
        } else {
            let asked = (query, &gate.question());
            embeddings::search_kept(local, config_dir, only, asked, LIBRARY_RESULTS).await
        };
        note = note.or(library_note);
        // The project's library may be confidential (R5.10).
        for p in crate::chat::libraries::readable(config_dir, passages, gate) {
            library.push(docs.len());
            docs.push(Doc {
                origin: Origin::Library {
                    library: p.library,
                    document: p.document,
                },
                text: p.text,
                date: Utc::now(),
            });
        }
    }
    let written_from = notebook.as_ref().map(|n| n.written_from());
    let record = (notebook.as_ref()).map_or_else(Default::default, |n| n.record.clone());
    let notes = notebook.map(notebook_docs).unwrap_or_default();
    let first = docs.len();
    let notebook: Vec<usize> = keyword_rank(&notes, query)
        .into_iter()
        .map(|i| first + i)
        .collect();
    docs.extend(notes);
    // The decision log is an artifact too, with its own classification (R5.10).
    let decided = match stored::pick(store.list(), &project.id) {
        Some(e) if gate.pass(&e.title, e.classification, ()).is_none() => Vec::new(),
        _ => decision_docs(&log),
    };
    let first = docs.len();
    let decisions: Vec<usize> = keyword_rank(&decided, query)
        .into_iter()
        .map(|i| first + i)
        .collect();
    docs.extend(decided);
    // Each is given only when something was found in it: a chat that searched holds nothing else.
    let of_notebook = super::project_notebook::stored::find(&store, &project.id);
    let of_log = stored::pick(store.list(), &project.id);
    for (found, of) in [(&notebook, of_notebook), (&decisions, of_log)] {
        if let Some(e) = of.filter(|_| !found.is_empty()) {
            gate.pass_artifact(&e.id.to_string(), &e.title, e.classification, ());
        }
    }
    // One list per source, so each weighs the same.
    let mut attached = Vec::new();
    let folder = super::notes::grant(config_dir, &project.id).and_then(|g| {
        let kept = KeptNotes::now(config_dir, &g.root);
        g.open(config_dir).map(|s| (g, s, kept))
    });
    if let Some((grant, session, kept)) = &folder {
        let managed =
            super::project_notebook::stored::managed_paths(config_dir, &project.id, &grant.root);
        // Notebook context goes through classification and source retraction above.
        let may = |p: &str, text: &str| !managed.contains(p) && kept.may(gate, p, text);
        let notes = note_docs(session, may);
        for hit in note_hits(local, config_dir, session, query, notes, keywords_only).await {
            attached.push(docs.len());
            docs.push(Doc {
                origin: hit.origin,
                text: hit.text,
                date: hit.date,
            });
        }
    }
    let fused = fuse_ranks(&[chats, library, notebook, decisions, attached]);
    let ranked = if keywords_only {
        fused
    } else {
        rerank_here(local, &settings, &docs, fused, query, &mut note).await
    };
    let ranked: Vec<usize> = ranked.into_iter().take(RESULTS).collect();
    let chats = ranked.iter().filter_map(|&i| docs[i].origin.chat());
    chats.for_each(|chat| gate.gave(Given::Chat(chat)));
    let found: Vec<Found> = ranked
        .into_iter()
        .map(|i| Found {
            origin: docs[i].origin.clone(),
            date: docs[i].date,
            text: excerpt(&docs[i].text, query),
        })
        .collect();
    passed_on::mark(&found, &record, &log, &chats_now, gate);
    if let Some((_, session, kept)) = &folder {
        kept.gave_all(gate, session, found.iter().filter_map(|f| f.origin.note()));
    }
    passed_on::name_chats(&found, &written_from.unwrap_or_default(), gate);
    (found, note)
}

pub(super) fn note_cite(source: &str, path: &str, line: usize) -> String {
    format!(
        "[note:{}]",
        &text_hash(&format!("{source}:{path}:{line}"))[..12]
    )
}

/// Keep a short matching passage for local relevance checks, without starting an embedder.
pub(crate) fn note_locations(
    session: &super::notes::Session,
    query: &str,
) -> Vec<(String, String, usize, String, String)> {
    // The personal vault belongs to no project, so no notebook copies are managed in it.
    let docs = note_docs(session, |_, _| true);
    keyword_rank(&docs, query)
        .into_iter()
        .take(RESULTS)
        .filter_map(|i| {
            let Origin::Note {
                source,
                path,
                line,
                hash,
            } = &docs[i].origin
            else {
                return None;
            };
            Some((
                source.clone(),
                path.clone(),
                *line,
                hash.clone(),
                excerpt_limit(&docs[i].text, query, 120),
            ))
        })
        .collect()
}

/// The blocks of the notes that `may` names by their place and text.
pub(crate) fn note_docs(
    session: &super::notes::Session,
    may: impl Fn(&str, &str) -> bool,
) -> Vec<Doc> {
    let Ok(vault) = session.vault.lock() else {
        return Vec::new();
    };
    let mut docs = Vec::new();
    for (path, entry) in vault.files() {
        if entry.note.is_none()
            || (path.starts_with("Caderno/History/") && path.ends_with(".history.md"))
        {
            continue;
        }
        let Ok(note) = vault.read(path) else { continue };
        if !may(path, &note.text) {
            continue;
        }
        let mut block = String::new();
        let mut start = 1;
        for (i, line) in note.text.lines().chain(std::iter::once("")).enumerate() {
            if !block.is_empty()
                && (line.trim().is_empty()
                    || line.starts_with('#')
                    || block.len() + line.len() > DOC_CHARS)
            {
                docs.push(Doc {
                    origin: Origin::Note {
                        source: session.id.clone(),
                        path: path.clone(),
                        line: start,
                        hash: note.hash.clone(),
                    },
                    text: std::mem::take(&mut block),
                    date: Utc::now(),
                });
            }
            if !line.trim().is_empty() {
                if block.is_empty() {
                    start = i + 1;
                } else {
                    block.push('\n');
                }
                block.push_str(line);
            }
        }
    }
    docs
}

async fn note_hits(
    local: &dyn LocalServer,
    dir: &Path,
    session: &super::notes::Session,
    query: &str,
    docs: Vec<Doc>,
    keywords_only: bool,
) -> Vec<Found> {
    if docs.is_empty() {
        return Vec::new();
    }
    let mut ranked = keyword_rank(&docs, query);
    let settings = embeddings::load(dir);
    if !keywords_only && embeddings::ready(&settings) && embeds_here(&settings) {
        if let Ok(question) = embeddings::embed_query_via(dir, local, &settings, query).await {
            let key = format!("notes-{}", session.id);
            if let Ok(vectors) = doc_vectors(
                local,
                dir,
                &settings,
                (&key, question.len()),
                &docs,
                &vec![true; docs.len()],
            )
            .await
            {
                ranked = fuse_ranks(&[semantic_rank(&question, &vectors), ranked]);
            }
        }
    }
    ranked
        .into_iter()
        .take(RESULTS)
        .map(|i| Found {
            origin: docs[i].origin.clone(),
            date: docs[i].date,
            text: excerpt(&docs[i].text, query),
        })
        .collect()
}

#[cfg(test)]
mod perf_tests;
#[cfg(test)]
mod tests;
