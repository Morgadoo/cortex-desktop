//! Semantic search for libraries, as Open WebUI, Onyx and LibreChat do: hybrid retrieval.
//!
//! Keyword search (BM25) finds passages that share the question's words; an embedding model
//! finds the ones that mean the same in other words ("cancel the contract" → "termination
//! clause"). With an embedding model set up, both rank the passages and reciprocal rank fusion
//! merges them. Without one, or when it fails, keyword search answers alone.
//!
//! The default model is built in (`base_url` = `builtin`): harrier-oss-v1-0.6b, multilingual,
//! on a `llama-server` the app manages (R5.6, report 05 §9 phase 3); MiniLM, on candle, is the
//! other built-in one, with the `local-models` feature only. Any OpenAI-compatible `/embeddings`
//! endpoint works too: OpenAI, Mistral, Ollama, LM Studio, llama.cpp, vLLM, LocalAI; its key
//! lives in the keychain (`embeddings`).
//! Passage vectors are cached next to each document's text, keyed by model and checked against
//! the index's model and width (`space.rs`), so documents are embedded once and widths never mix.
//!
//! A reranker then orders the candidates by how well they answer (`rerank.rs`): the built-in
//! Qwen3-Reranker-0.6B once downloaded, or a server the user set.
//!
//! Where the vectors are searched (Open WebUI's choice of vector database): on this computer,
//! from the per-document cache (the default; nothing to run), or in a Qdrant server, local or
//! Qdrant Cloud, for large libraries. With Qdrant, vectors are still cached here, so changing
//! stores never embeds again; Qdrant holds a copy of each passage, text and vector, and answers
//! the searches. A Qdrant elsewhere gets no confidential library and, with Privado on, nothing
//! (`reach.rs`).
//!
//! An embedding model or a reranker elsewhere gets no passage of a confidential library either:
//! such a library is found by its words (and by vectors made here before), and keeps that order.

use crate::chat::artifact_gate::Ask;
use crate::chat::egress::{only_while, Key, Pass, Purpose};
use crate::chat::error::ChatError;
use crate::support::settings_file::SettingsFile;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use rig_core::providers::openai::wire::{self as dialects};
use rig_core::providers::openai::OpenAIConfig;
use serde::{Deserialize, Serialize};

use crate::chat::libraries::{self, Passage};
use crate::chat::store::write_json;

pub(crate) mod local;
pub mod reach;
mod rerank;
pub(crate) mod space;

use local::{LocalServer, Sidecars};
use reach::Reach;
#[cfg(test)]
use rerank::{parse_rerank, rerank};

pub const SECRET: &str = "embeddings";
pub const RERANK_SECRET: &str = "rerank";
pub const QDRANT_SECRET: &str = "qdrant";
/// `base_url` (and `rerank_url`) for the models built into Cortex.
pub const BUILTIN: &str = "builtin";
/// Passages sent per request.
const BATCH: usize = 64;
/// Reciprocal rank fusion's damping constant; 60 is the usual choice.
const RRF_K: f64 = 60.0;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct EmbeddingSettings {
    pub enabled: bool,
    /// The server's base URL, ending in `/v1`, or `builtin`.
    pub base_url: String,
    pub model: String,
    /// Whether a key is saved in the keychain (never the key itself).
    pub has_key: bool,
    /// The reranker's base URL (ending in `/v1` where the API has it), or `builtin`; off when
    /// empty.
    pub rerank_url: String,
    pub rerank_model: String,
    pub has_rerank_key: bool,
    /// Where vectors are searched: `local` (this computer) or `qdrant`.
    pub vector_store: String,
    /// The Qdrant server, e.g. `http://localhost:6333`.
    pub qdrant_url: String,
    pub has_qdrant_key: bool,
    /// Skip the reranker when meaning's first result leads its second by a wide margin (R9.16:
    /// on the retrieval self-test this lost no recall and saved a third of reranking time).
    pub skip_sure_rerank: bool,
}

impl Default for EmbeddingSettings {
    /// The built-in harrier and Qwen3 reranker (the canonical vision's local models), with
    /// semantic search off until the user turns it on: a new install sends nothing anywhere.
    fn default() -> Self {
        EmbeddingSettings {
            enabled: false,
            base_url: BUILTIN.into(),
            model: crate::chat::local_models::HARRIER.into(),
            has_key: false,
            rerank_url: BUILTIN.into(),
            rerank_model: crate::chat::local_models::QWEN3_RERANKER.into(),
            has_rerank_key: false,
            vector_store: "local".into(),
            qdrant_url: String::new(),
            has_qdrant_key: false,
            skip_sure_rerank: true,
        }
    }
}

impl EmbeddingSettings {
    /// Whether Qdrant is the chosen store; [`Reach`] says what may go to it.
    fn uses_qdrant(&self) -> bool {
        self.vector_store == "qdrant" && !self.qdrant_url.is_empty()
    }
}

const EMBEDDINGS_FILE: SettingsFile<EmbeddingSettings> =
    SettingsFile::sealed("chat/embeddings.json");

fn settings_path(config_dir: &Path) -> PathBuf {
    EMBEDDINGS_FILE.path(config_dir)
}

pub(crate) fn load(config_dir: &Path) -> EmbeddingSettings {
    EMBEDDINGS_FILE.load(config_dir)
}

pub(crate) fn save(config_dir: &Path, settings: &EmbeddingSettings) -> Result<(), ChatError> {
    let mut s = settings.clone();
    s.base_url = s.base_url.trim().trim_end_matches('/').to_string();
    s.model = s.model.trim().to_string();
    s.rerank_url = s.rerank_url.trim().trim_end_matches('/').to_string();
    s.rerank_model = s.rerank_model.trim().to_string();
    s.qdrant_url = s.qdrant_url.trim().trim_end_matches('/').to_string();
    if s.vector_store != "qdrant" {
        s.vector_store = "local".into();
    }
    write_json(&settings_path(config_dir), &s)
        .map_err(String::from)
        .map_err(ChatError::Invalid)
}

/// Whether semantic search is set up enough to try.
pub fn ready(settings: &EmbeddingSettings) -> bool {
    settings.enabled && !settings.base_url.is_empty() && !settings.model.is_empty()
}

/// Vectors for `texts`, in order, from the configured model.
pub(in crate::chat) async fn embed(
    config_dir: &Path,
    settings: &EmbeddingSettings,
    texts: Vec<String>,
) -> Result<Vec<Vec<f32>>, ChatError> {
    embed_via(Some(config_dir), &Sidecars, settings, texts).await
}

/// [`embed`] with built-in served models reached through `local`. Every answer has one vector
/// per text, all of one width, or it is an error: a ragged batch is never stored.
pub(in crate::chat) async fn embed_via(
    config_dir: Option<&Path>,
    local: &dyn LocalServer,
    settings: &EmbeddingSettings,
    texts: Vec<String>,
) -> Result<Vec<Vec<f32>>, ChatError> {
    if texts.is_empty() {
        return Ok(Vec::new());
    }
    let n = texts.len();
    let vectors = if settings.base_url == BUILTIN && local::served(&settings.model) {
        let Some(served) = local.endpoint(&settings.model).await? else {
            return Err(ChatError::Invalid(format!(
                "Download {} first (Settings → Model → Models on this computer).",
                crate::chat::local_models::entry(&settings.model)
                    .map_or(settings.model.as_str(), |e| e.name)
            )));
        };
        openai_embed(
            config_dir,
            &served.base_url,
            Key::new(&served.key, &served.base_url),
            &settings.model,
            texts,
        )
        .await?
    } else if settings.base_url == BUILTIN {
        candle_embed(&settings.model, texts).await?
    } else {
        crate::chat::egress::receipt::vector(
            config_dir,
            crate::chat::egress::receipt::Operation::Embed,
            &settings.base_url,
        )?;
        let key = if settings.has_key {
            Key::saved(SECRET, &settings.base_url).await?
        } else {
            None
        };
        openai_embed(config_dir, &settings.base_url, key, &settings.model, texts).await?
    };
    if vectors.len() != n {
        return Err(ChatError::Invalid(format!(
            "The embedding server returned {} vectors for {n} passages.",
            vectors.len()
        )));
    }
    space::width(&vectors)?;
    Ok(vectors)
}

/// Vectors from a built-in model on candle (MiniLM), compiled only with `local-models`.
#[cfg(feature = "local-models")]
async fn candle_embed(model: &str, texts: Vec<String>) -> Result<Vec<Vec<f32>>, ChatError> {
    let root = crate::chat::local_models::root()?;
    let model = model.to_string();
    tokio::task::spawn_blocking(move || {
        crate::chat::local_models::embed_texts(&root, &model, &texts)
    })
    .await
    .map_err(ChatError::internal)?
    .map_err(String::from)
    .map_err(ChatError::Invalid)
}

/// Without `local-models` no built-in model runs on candle (R8.7): search falls back to words.
#[cfg(not(feature = "local-models"))]
async fn candle_embed(model: &str, _texts: Vec<String>) -> Result<Vec<Vec<f32>>, ChatError> {
    let name = crate::chat::local_models::entry(model).map_or(model, |e| e.name);
    Err(ChatError::Invalid(format!(
        "{name} is not part of this build; choose harrier or another embedding model in Settings."
    )))
}

/// The vector of a search query: harrier's get its retrieval instruction.
pub(in crate::chat) async fn embed_query_via(
    config_dir: &Path,
    local: &dyn LocalServer,
    settings: &EmbeddingSettings,
    query: &str,
) -> Result<Vec<f32>, ChatError> {
    Ok(embed_via(
        Some(config_dir),
        local,
        settings,
        vec![local::query_text(&settings.model, query)],
    )
    .await?
    .pop()
    .unwrap_or_default())
}

/// Vectors from an OpenAI-compatible `/embeddings` endpoint at `base_url`.
async fn openai_embed(
    config_dir: Option<&Path>,
    base_url: &str,
    key: Option<Key>,
    model: &str,
    texts: Vec<String>,
) -> Result<Vec<Vec<f32>>, ChatError> {
    let mut pass = Pass::here_or(config_dir, Purpose::Embeddings);
    let text = match &key {
        Some(key) => key.open(base_url)?.to_string(),
        None => String::new(),
    };
    if let Some(key) = &key {
        pass = pass.carrying(key);
    }
    let config =
        OpenAIConfig::with_key(&dialects::OPENAI, text).with_base_url(base_url.to_string());
    let http = pass.rig(base_url)?;
    let model = config.connect(http).embedding(model.to_string(), None);
    let mut out = Vec::with_capacity(texts.len());
    for chunk in texts.chunks(BATCH) {
        let response = tokio::time::timeout(
            std::time::Duration::from_secs(120),
            model.call(chunk.to_vec()),
        )
        .await
        .map_err(|_| "The embedding server did not answer in time.".to_string())
        .map_err(ChatError::Invalid)?
        .map_err(|e| cortex_kernel::context::short_error(&crate::chat::egress::rig_reason(&e)))
        .map_err(ChatError::Invalid)?;
        if response.embeddings.len() != chunk.len() {
            return Err(ChatError::Invalid(format!(
                "The embedding server returned {} vectors for {} passages.",
                response.embeddings.len(),
                chunk.len()
            )));
        }
        out.extend(
            response
                .embeddings
                .into_iter()
                .map(|e| e.vec.into_iter().map(|v| v as f32).collect::<Vec<f32>>()),
        );
    }
    Ok(out)
}

/// A document's passage vectors, for one model at one width.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Cached {
    pub model: String,
    /// Files from before the width was kept read as 0, and are embedded again.
    #[serde(default)]
    pub dimension: usize,
    pub vectors: Vec<Vec<f32>>,
}

fn cache_path(doc_dir: &Path, document_id: &str, model: &str) -> PathBuf {
    let tag: String = model
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .take(60)
        .collect();
    doc_dir.join(format!("{document_id}.{tag}.vec.json"))
}

/// A document's cached vectors, when they are `model`'s, `dimension` wide, one per passage.
pub(in crate::chat::grounding) fn read_cache(
    doc_dir: &Path,
    document_id: &str,
    model: &str,
    passages: usize,
    dimension: usize,
) -> Option<Vec<Vec<f32>>> {
    let cached: Cached = serde_json::from_str(
        &crate::chat::at_rest::read_to_string(cache_path(doc_dir, document_id, model)).ok()?,
    )
    .ok()?;
    (cached.model == model
        && cached.dimension == dimension
        && cached.vectors.len() == passages
        && cached.vectors.iter().all(|v| v.len() == dimension))
    .then_some(cached.vectors)
}

fn write_cache(
    doc_dir: &Path,
    document_id: &str,
    model: &str,
    dimension: usize,
    vectors: Vec<Vec<f32>>,
) -> Result<(), ChatError> {
    write_json(
        &cache_path(doc_dir, document_id, model),
        &Cached {
            model: model.into(),
            dimension,
            vectors,
        },
    )
    .map_err(String::from)
    .map_err(ChatError::Invalid)
}

pub(in crate::chat) fn cosine(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return 0.0;
    }
    let (mut dot, mut na, mut nb) = (0.0f32, 0.0f32, 0.0f32);
    for (x, y) in a.iter().zip(b) {
        dot += x * y;
        na += x * x;
        nb += y * y;
    }
    if na == 0.0 || nb == 0.0 {
        0.0
    } else {
        dot / (na.sqrt() * nb.sqrt())
    }
}

/// A sparse binary vector of character trigrams. Private facts never use a configured
/// embedding endpoint or vector store. Count shared dimensions without hash collisions.
pub(super) type FactVector = std::collections::HashSet<[char; 3]>;

pub(super) fn fact_vector(text: &str) -> FactVector {
    let mut vector = std::collections::HashSet::new();
    for word in super::retrieval::tokens(text) {
        let chars: Vec<_> = word.chars().collect();
        for w in chars.windows(3) {
            vector.insert([w[0], w[1], w[2]]);
        }
    }
    vector
}

pub(super) fn nearest_facts(query: &str, vectors: &[FactVector]) -> Vec<usize> {
    let q = fact_vector(query);
    if q.is_empty() {
        return Vec::new();
    }
    let mut scores = Vec::new();
    for (i, v) in vectors.iter().enumerate() {
        let shared = q.intersection(v).count();
        if shared >= 2 {
            let cosine = shared as f64 / ((q.len() * v.len()) as f64).sqrt();
            if cosine >= 0.25 {
                scores.push((i, cosine));
            }
        }
    }
    scores.sort_by(|a, b| b.1.total_cmp(&a.1));
    scores.into_iter().map(|(i, _)| i).collect()
}

/// Merges ranked lists by reciprocal rank fusion: a passage high in either list, or fairly high
/// in both, comes first. Passages are the same when library, document and position match.
/// Equal scores (one passage first in one list, another first in the other) go to the passage
/// the first list ranks higher, so the order never depends on chance.
pub(in crate::chat::grounding) fn fuse(lists: &[Vec<Passage>], k: usize) -> Vec<Passage> {
    // A passage: library, document, position.
    type Key = (String, String, usize);
    // Score, then (list, rank) where the passage was first seen, for ties.
    type Scored = (f64, (usize, usize), Passage);
    let mut scores: HashMap<Key, Scored> = HashMap::new();
    for (which, list) in lists.iter().enumerate() {
        for (rank, p) in list.iter().enumerate() {
            let entry = scores
                .entry((p.library.clone(), p.document.clone(), p.passage))
                .or_insert((0.0, (which, rank), p.clone()));
            entry.0 += 1.0 / (RRF_K + rank as f64 + 1.0);
        }
    }
    let mut merged: Vec<Scored> = scores.into_values().collect();
    merged.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    merged
        .into_iter()
        .take(k)
        .map(|(score, _, mut p)| {
            p.score = (score * 10_000.0).round() / 10_000.0;
            p
        })
        .collect()
}

/// Embeds every passage of the given libraries not cached yet, without the confidential ones when
/// the model is not on this computer; returns how many were embedded.
/// The width comes from the index when it is this model's, else from a one-word probe.
pub(crate) async fn index(
    config_dir: &Path,
    settings: &EmbeddingSettings,
    only: &[String],
) -> Result<usize, ChatError> {
    let dimension = match space::dimension_of(config_dir, &settings.model) {
        Some(d) => d,
        None => {
            let d = space::width(&embed(config_dir, settings, vec!["index".into()]).await?)?;
            space::settle(config_dir, &settings.model, d)?;
            d
        }
    };
    index_at(&Sidecars, config_dir, settings, only, dimension).await
}

/// [`index`] at a known width. A batch of another width means the server's model changed under
/// the same name: the index is rebuilt at the new width, once.
async fn index_at(
    local: &dyn LocalServer,
    config_dir: &Path,
    settings: &EmbeddingSettings,
    only: &[String],
    mut dimension: usize,
) -> Result<usize, ChatError> {
    let mut done = 0;
    let here = local::on_this_computer(&settings.base_url);
    'attempt: for attempt in 0..2 {
        for library in libraries::list(config_dir)
            .into_iter()
            .filter(|l| only.is_empty() || only.contains(&l.id))
            .filter(|l| here || !l.classification.stays_here())
        {
            let doc_dir = libraries::docs_dir(config_dir, &library.id)?;
            'documents: for document in &library.documents {
                let Ok(text) = crate::chat::at_rest::read_to_string(
                    doc_dir.join(format!("{}.txt", document.id)),
                ) else {
                    continue;
                };
                let passages = libraries::passages(&text);
                if passages.is_empty()
                    || read_cache(
                        &doc_dir,
                        &document.id,
                        &settings.model,
                        passages.len(),
                        dimension,
                    )
                    .is_some()
                {
                    continue;
                }
                let mut vectors = Vec::with_capacity(passages.len());
                for batch in passages.chunks(BATCH) {
                    // Before each batch: it may have become confidential since the last one.
                    if !here && libraries::stays(config_dir, &library.id) {
                        break 'documents;
                    }
                    let batch = embed_via(Some(config_dir), local, settings, batch.to_vec());
                    let open = libraries::open_now(config_dir, vec![library.id.clone()]);
                    match only_while(open, batch).await {
                        Ok(made) => vectors.extend(made),
                        // While the key or the server was waited for.
                        Err(_) if !here && libraries::stays(config_dir, &library.id) => {
                            break 'documents
                        }
                        Err(e) => return Err(e),
                    }
                }
                if !here && libraries::stays(config_dir, &library.id) {
                    break 'documents;
                }
                let width = space::width(&vectors)?;
                if width != dimension {
                    if attempt > 0 {
                        return Err(ChatError::Invalid(
                            "The embedding server keeps changing the width of its vectors.".into(),
                        ));
                    }
                    space::settle(config_dir, &settings.model, width)?;
                    dimension = width;
                    done = 0;
                    continue 'attempt;
                }
                done += vectors.len();
                write_cache(&doc_dir, &document.id, &settings.model, dimension, vectors)?;
            }
        }
        break;
    }
    let reach = Reach::now(config_dir, settings);
    if reach.uses_qdrant() {
        qdrant::sync(config_dir, settings, dimension, reach).await?;
    } else if reach == Reach::HeldBack {
        // One refusal for the whole fallback, including searches that index first.
        let _ = crate::chat::egress::receipt::Operation::VectorSearch
            .check(config_dir, &settings.qdrant_url);
    }
    Ok(done)
}

/// The passages closest in meaning to `query`, best first. The query is embedded first: its
/// width settles the index (rebuilt when the model or the width changed) before any cache is read.
/// The vector of a query that `stays` goes to no Qdrant elsewhere.
async fn semantic(
    local: &dyn LocalServer,
    config_dir: &Path,
    settings: &EmbeddingSettings,
    only: &[String],
    (query, stays): (&str, &Ask),
    k: usize,
) -> Result<Vec<Passage>, ChatError> {
    let asked = embed_query_via(config_dir, local, settings, query);
    let question = only_while(stays.open(), asked);
    let question = question.await?;
    let dimension = question.len();
    space::settle(config_dir, &settings.model, dimension)?;
    index_at(local, config_dir, settings, only, dimension).await?;
    // A batch of another width rebuilt the index: the question no longer matches it.
    let dimension = space::dimension_of(config_dir, &settings.model).unwrap_or(dimension);
    if question.len() != dimension {
        return Err(ChatError::Invalid(
            "The embedding server changed the width of its vectors during the search.".into(),
        ));
    }
    let reach = Reach::now(config_dir, settings);
    if !reach.uses_qdrant() || (reach != Reach::LocalQdrant && stays.stays()) {
        return nearest_here(config_dir, settings, only, &question, k);
    }
    // Libraries Qdrant holds are searched there; the ones kept here (confidential, with a
    // Qdrant elsewhere), here, and both lists merged by their cosine scores.
    let (there, here): (Vec<_>, Vec<_>) = libraries::list(config_dir)
        .into_iter()
        .filter(|l| only.is_empty() || only.contains(&l.id))
        .partition(|l| reach.sends(l));
    let ids = |ls: Vec<libraries::Library>| ls.into_iter().map(|l| l.id).collect::<Vec<_>>();
    let mut hits = Vec::new();
    if !there.is_empty() {
        let there = ids(there);
        let (open, asked) = (libraries::open_now(config_dir, there.clone()), stays.open());
        let search = qdrant::search(config_dir, settings, &there, &question, k);
        hits = match only_while(move || asked() && open(), search).await {
            // The question or a library became confidential while the key was waited for.
            Err(_) if stays.stays() || !libraries::open_now(config_dir, there)() => {
                return nearest_here(config_dir, settings, only, &question, k);
            }
            found => found?,
        };
    }
    if !here.is_empty() {
        hits.extend(nearest_here(
            config_dir,
            settings,
            &ids(here),
            &question,
            k,
        )?);
        hits.sort_by(|a, b| b.score.total_cmp(&a.score));
        hits.truncate(k);
    }
    Ok(hits)
}

/// The `k` passages nearest to `question` in the given libraries (all when empty), from the
/// vectors cached on this computer.
fn nearest_here(
    config_dir: &Path,
    settings: &EmbeddingSettings,
    only: &[String],
    question: &[f32],
    k: usize,
) -> Result<Vec<Passage>, ChatError> {
    let dimension = question.len();
    let mut scored: Vec<(f32, Passage)> = Vec::new();
    for library in libraries::list(config_dir)
        .into_iter()
        .filter(|l| only.is_empty() || only.contains(&l.id))
    {
        let doc_dir = libraries::docs_dir(config_dir, &library.id)?;
        for document in &library.documents {
            let Ok(text) =
                crate::chat::at_rest::read_to_string(doc_dir.join(format!("{}.txt", document.id)))
            else {
                continue;
            };
            let passages = libraries::passages(&text);
            let Some(vectors) = read_cache(
                &doc_dir,
                &document.id,
                &settings.model,
                passages.len(),
                dimension,
            ) else {
                continue;
            };
            for (i, (passage, vector)) in passages.into_iter().zip(vectors).enumerate() {
                let similarity = cosine(question, &vector);
                scored.push((
                    similarity,
                    Passage {
                        library: library.name.clone(),
                        document: document.name.clone(),
                        passage: i,
                        text: passage,
                        score: similarity as f64,
                    },
                ));
            }
        }
    }
    scored.sort_by(|a, b| b.0.total_cmp(&a.0));
    Ok(scored.into_iter().take(k).map(|(_, p)| p).collect())
}

/// harrier's gap between its first and second cosine above which the first is taken as sure:
/// the top third of gaps on the retrieval self-test over the project's reports (R9.16, measured
/// 18/12; `docs/modelos-locais-medicoes.md`). Other models' cosines have other scales, so they
/// are never taken as sure.
const SURE_GAP: f64 = 0.014;

/// Whether `model`'s gap between its first two cosines is wide enough to skip the reranker.
pub(in crate::chat::grounding) fn sure(model: &str, gap: f64) -> bool {
    model.to_lowercase().contains("harrier") && gap >= SURE_GAP
}

/// The gap between meaning's first two results.
fn gap(meaning: &[Passage]) -> f64 {
    match meaning {
        [first, second, ..] => first.score - second.score,
        _ => 0.0,
    }
}

/// How many passages each ranking hands to fusion, per passage fusion keeps.
pub(in crate::chat::grounding) const WIDE: usize = 3;

/// How many fused passages go on: `k`, or four times `k` for a reranker to choose from.
pub(in crate::chat::grounding) fn pool(k: usize, reranked: bool) -> usize {
    if reranked {
        k * 4
    } else {
        k
    }
}

/// Library search: hybrid when semantic search is set up, keyword-only otherwise, then
/// reranked when a reranker can run. The note says when semantic search or reranking was
/// wanted but could not run. A query that `stays` on this computer, for the chat it comes from or
/// for what it refers to, goes to no embedding or reranking service elsewhere, and neither does one
/// asked only of confidential libraries: asked right before each request.
pub(crate) async fn search(
    config_dir: &Path,
    only: &[String],
    query: &str,
    k: usize,
    stays: &Ask,
) -> (Vec<Passage>, Option<String>) {
    search_kept(&Sidecars, config_dir, only, (query, stays), k).await
}

#[cfg(test)]
pub(in crate::chat::grounding) async fn search_via(
    local: &dyn LocalServer,
    config_dir: &Path,
    only: &[String],
    query: &str,
    k: usize,
) -> (Vec<Passage>, Option<String>) {
    search_kept(local, config_dir, only, (query, &Ask::new(|| false)), k).await
}

pub(in crate::chat::grounding) async fn search_kept(
    local: &dyn LocalServer,
    config_dir: &Path,
    only: &[String],
    (query, stays): (&str, &Ask),
    k: usize,
) -> (Vec<Passage>, Option<String>) {
    let settings = load(config_dir);
    let mut note = None;
    let (dir, asked, of) = (config_dir.to_path_buf(), only.to_vec(), stays.clone());
    let stays = &Ask::new(move || of.stays() || libraries::all_stay(&dir, &asked));
    let reranker = rerank::resolve(local, &settings).await.unwrap_or_else(|e| {
        log::warn!("the reranker could not start: {e}");
        note = Some(format!(
            "Reranking could not run ({e}); these are in search order."
        ));
        None
    });
    let reranker = reranker.filter(|r| r.here() || !stays.stays());
    let pool = pool(k, reranker.is_some());
    let keyword = libraries::search(config_dir, only, query, pool * WIDE);
    let mut skip_rerank = false;
    let asks = ready(&settings) && (local::on_this_computer(&settings.base_url) || !stays.stays());
    let candidates = if !asks {
        keyword.into_iter().take(pool).collect::<Vec<_>>()
    } else {
        match semantic(
            local,
            config_dir,
            &settings,
            only,
            (query, stays),
            pool * WIDE,
        )
        .await
        {
            // Meaning first: it decides ties, which come from a passage that only shares
            // common words with the question.
            Ok(meaning) => {
                if Reach::now(config_dir, &settings) == Reach::HeldBack {
                    note.get_or_insert_with(|| reach::HELD_BACK.into());
                }
                skip_rerank = settings.skip_sure_rerank && sure(&settings.model, gap(&meaning));
                fuse(&[meaning, keyword], pool)
            }
            Err(e) => {
                log::warn!("semantic search failed, keyword search only: {e}");
                note = Some(format!(
                    "Semantic search could not run ({e}); these are keyword matches."
                ));
                keyword.into_iter().take(pool).collect()
            }
        }
    };
    let Some(reranker) = reranker.filter(|_| candidates.len() > 1 && !skip_rerank) else {
        return (candidates.into_iter().take(k).collect(), note);
    };
    // Before anything is sent: a reranker elsewhere reads no passage of a confidential library.
    let kept = if reranker.here() {
        vec![false; candidates.len()]
    } else {
        let libraries = libraries::list(config_dir);
        let kept = |p| libraries::stays_here(&libraries, p);
        candidates.iter().map(kept).collect()
    };
    let sent = |i: &usize| !kept[*i];
    let open: Vec<usize> = (0..candidates.len()).filter(sent).collect();
    if open.len() < 2 {
        return (candidates.into_iter().take(k).collect(), note);
    }
    let texts: Vec<&str> = open.iter().map(|&i| candidates[i].text.as_str()).collect();
    let (dir, asked) = (config_dir.to_path_buf(), stays.open());
    let sent: Vec<Passage> = open.iter().map(|&i| candidates[i].clone()).collect();
    let still_open = move || {
        let libraries = libraries::list(&dir);
        asked() && !sent.iter().any(|p| libraries::stays_here(&libraries, p))
    };
    let ordered = rerank::order(Some(config_dir), &reranker, query, &texts, k);
    match only_while(still_open, ordered).await {
        Ok(order) if open.len() == candidates.len() => (rerank::apply(&candidates, order), note),
        Ok(order) => (rerank::apply_around(candidates, &open, order, k), note),
        Err(e) => {
            log::warn!("reranking failed: {e}");
            note.get_or_insert_with(|| {
                format!("Reranking could not run ({e}); these are in search order.")
            });
            (candidates.into_iter().take(k).collect(), note)
        }
    }
}

pub(in crate::chat::grounding) use rerank::{
    order as rerank_order, resolve as resolve_reranker, Reranker,
};

/// Qdrant as the vector store, over its REST API.
pub mod qdrant;

#[cfg(test)]
pub(in crate::chat) mod reach_tests;
#[cfg(test)]
pub(in crate::chat::grounding) mod retrieval_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn p(document: &str, passage: usize) -> Passage {
        Passage {
            library: "L".into(),
            document: document.into(),
            passage,
            text: format!("{document} {passage}"),
            score: 0.0,
        }
    }

    #[test]
    fn rerank_answers_in_both_shapes() {
        let cohere = serde_json::json!({ "results": [{ "index": 2, "relevance_score": 0.91 }, { "index": 0, "relevance_score": 0.12 }, { "index": 9, "relevance_score": 0.99 }] });
        assert_eq!(
            parse_rerank(&cohere, 3, 5).unwrap(),
            [(2, 0.91), (0, 0.12)],
            "out-of-range indexes are dropped"
        );
        let tei = serde_json::json!([{ "index": 0, "score": 0.2 }, { "index": 1, "score": 0.8 }]);
        assert_eq!(parse_rerank(&tei, 2, 1).unwrap(), [(1, 0.8)]);
        assert!(parse_rerank(&serde_json::json!({ "results": [] }), 2, 1).is_err());
    }

    #[tokio::test]
    async fn a_reranker_reorders_passages() {
        // A stand-in reranker that scores passages by how many times they say "termination".
        let app = axum::Router::new().route(
            "/v1/rerank",
            axum::routing::post(|axum::Json(body): axum::Json<serde_json::Value>| async move {
                let docs = body["documents"].as_array().cloned().unwrap_or_default();
                let results: Vec<serde_json::Value> = docs
                    .iter()
                    .enumerate()
                    .map(|(i, d)| serde_json::json!({ "index": i, "relevance_score": d.as_str().unwrap_or("").matches("termination").count() as f64 }))
                    .collect();
                axum::Json(serde_json::json!({ "results": results }))
            }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let settings = EmbeddingSettings {
            rerank_url: format!("http://{addr}/v1"),
            rerank_model: "bge-reranker".into(),
            ..Default::default()
        };
        let candidates = vec![
            p("pricing", 0),
            Passage {
                text: "termination termination clause".into(),
                ..p("contract", 3)
            },
            Passage {
                text: "termination notice".into(),
                ..p("faq", 1)
            },
        ];
        let order = rerank(&settings, "", "how do I cancel", &candidates, 2)
            .await
            .unwrap();
        assert_eq!(order.iter().map(|(i, _)| *i).collect::<Vec<_>>(), [1, 2]);
    }

    #[test]
    fn fusion_breaks_ties_by_the_first_list() {
        // "x" leads by meaning, "y" by keywords: equal scores, every time the same order.
        let meaning = vec![p("x", 0), p("y", 0)];
        let keyword = vec![p("y", 0), p("x", 0)];
        for _ in 0..50 {
            let fused = fuse(&[meaning.clone(), keyword.clone()], 2);
            assert_eq!(fused[0].score, fused[1].score);
            assert_eq!(
                (fused[0].document.as_str(), fused[1].document.as_str()),
                ("x", "y")
            );
        }
    }

    #[test]
    fn fusion_rewards_agreement() {
        // "b" is second by keywords and first by meaning: it wins over each list's other top hit.
        let keyword = vec![p("a", 0), p("b", 0), p("c", 0)];
        let meaning = vec![p("b", 0), p("d", 0), p("a", 1)];
        let fused = fuse(&[keyword, meaning], 3);
        assert_eq!(fused[0].document, "b");
        assert_eq!(fused.len(), 3);
        assert!(fused[0].score > fused[1].score);
    }

    #[test]
    fn cosine_and_cache() {
        assert!((cosine(&[1.0, 0.0], &[1.0, 0.0]) - 1.0).abs() < 1e-6);
        assert_eq!(cosine(&[1.0, 0.0], &[0.0, 1.0]), 0.0);
        assert_eq!(
            cosine(&[1.0], &[1.0, 2.0]),
            0.0,
            "different widths never match"
        );
        let dir = tempfile::tempdir().unwrap();
        write_cache(
            dir.path(),
            "doc",
            "nomic-embed-text:v1.5",
            2,
            vec![vec![0.1, 0.2], vec![0.3, 0.4]],
        )
        .unwrap();
        assert_eq!(
            read_cache(dir.path(), "doc", "nomic-embed-text:v1.5", 2, 2)
                .unwrap()
                .len(),
            2
        );
        assert!(
            read_cache(dir.path(), "doc", "nomic-embed-text:v1.5", 3, 2).is_none(),
            "a changed document is embedded again"
        );
        assert!(
            read_cache(dir.path(), "doc", "other-model", 2, 2).is_none(),
            "each model has its own vectors"
        );
        assert!(
            read_cache(dir.path(), "doc", "nomic-embed-text:v1.5", 2, 3).is_none(),
            "vectors of another width are never read"
        );
    }

    #[test]
    fn qdrant_ids_and_hits() {
        assert_eq!(qdrant::collection("minilm-l6"), "cortex_minilm_l6");
        let a = qdrant::point_id("lib", "doc", 0);
        assert_eq!(a, qdrant::point_id("lib", "doc", 0), "stable");
        assert_ne!(a, qdrant::point_id("lib", "doc", 1));
        assert!(a < 1 << 63);
        let library: libraries::Library = serde_json::from_value(serde_json::json!({ "id": "L1", "name": "Contracts", "documents": [{ "id": "D1", "name": "lease.pdf", "chars": 10, "addedAt": "2026-01-01T00:00:00Z" }], "createdAt": "2026-01-01T00:00:00Z" })).unwrap();
        let answer = serde_json::json!({ "result": [
            { "id": 1, "score": 0.81, "payload": { "library_id": "L1", "document_id": "D1", "passage": 3, "text": "Termination clause" } },
            { "id": 2, "score": 0.5, "payload": { "library_id": "L1", "document_id": "gone", "passage": 0, "text": "x" } },
        ] });
        let hits = qdrant::read_hits(&answer, &[library]);
        assert_eq!(hits.len(), 1, "passages of removed documents are dropped");
        assert_eq!(
            (
                hits[0].library.as_str(),
                hits[0].document.as_str(),
                hits[0].passage
            ),
            ("Contracts", "lease.pdf", 3)
        );
    }

    /// With a Qdrant server at `CORTEX_TEST_QDRANT` (e.g. http://localhost:6333) and the built-in
    /// MiniLM downloaded under `CORTEX_TEST_MODELS`: libraries are embedded on this computer,
    /// stored in Qdrant, found by meaning, and removed documents leave Qdrant too.
    #[cfg(feature = "local-models")]
    #[tokio::test]
    #[ignore]
    async fn a_qdrant_server_stores_and_finds_passages() {
        let (Ok(url), Ok(models)) = (
            std::env::var("CORTEX_TEST_QDRANT"),
            std::env::var("CORTEX_TEST_MODELS"),
        ) else {
            return;
        };
        crate::chat::local_models::init(Path::new(&models));
        let dir = tempfile::tempdir().unwrap();
        let settings = EmbeddingSettings {
            enabled: true,
            base_url: BUILTIN.into(),
            model: "minilm-l6".into(),
            qdrant_url: url,
            vector_store: "qdrant".into(),
            ..Default::default()
        };
        save(dir.path(), &settings).unwrap();
        assert!(qdrant::check(dir.path(), &settings)
            .await
            .unwrap()
            .starts_with("Qdrant"));
        let lib = libraries::create(dir.path(), "Contracts", "").unwrap();
        libraries::add_text(dir.path(), &lib.id, "lease.txt", "Either party may end this agreement by giving thirty days written notice to the other party.").unwrap();
        libraries::add_text(
            dir.path(),
            &lib.id,
            "bakery.txt",
            "Fresh sourdough loaves are baked every Saturday morning and sold until noon.",
        )
        .unwrap();
        let other = libraries::create(dir.path(), "Recipes", "").unwrap();
        libraries::add_text(
            dir.path(),
            &other.id,
            "soup.txt",
            "Simmer the lentils with cumin and garlic for forty minutes.",
        )
        .unwrap();
        assert_eq!(index(dir.path(), &settings, &[]).await.unwrap(), 3);
        let question = embed(
            dir.path(),
            &settings,
            vec!["How can I cancel the contract?".into()],
        )
        .await
        .unwrap()
        .pop()
        .unwrap();
        let hits = qdrant::search(dir.path(), &settings, &[], &question, 3)
            .await
            .unwrap();
        eprintln!("{hits:?}");
        assert_eq!(hits.len(), 3);
        assert_eq!(
            hits[0].document, "lease.txt",
            "found by meaning: no word in common"
        );
        let only = qdrant::search(
            dir.path(),
            &settings,
            std::slice::from_ref(&other.id),
            &question,
            3,
        )
        .await
        .unwrap();
        assert!(
            only.iter().all(|p| p.library == "Recipes"),
            "limited to the libraries asked"
        );
        // Through the app's search: semantic and keyword fused.
        let (fused, note) = search_via(
            &Sidecars,
            dir.path(),
            &[],
            "How can I cancel the contract?",
            2,
        )
        .await;
        assert!(note.is_none(), "{note:?}");
        assert_eq!(fused[0].document, "lease.txt");
        // Removing a document removes its passages from Qdrant.
        let lease = libraries::load(dir.path(), &lib.id)
            .unwrap()
            .documents
            .into_iter()
            .find(|d| d.name == "lease.txt")
            .unwrap();
        libraries::remove(dir.path(), &lib.id, &lease.id).unwrap();
        index(dir.path(), &settings, &[]).await.unwrap();
        let after = qdrant::search(dir.path(), &settings, &[], &question, 3)
            .await
            .unwrap();
        assert_eq!(after.len(), 2);
        assert!(after.iter().all(|p| p.document != "lease.txt"));
        libraries::delete(dir.path(), &other.id).unwrap();
        index(dir.path(), &settings, &[]).await.unwrap();
        let (_, raw) = (0, reqwest::Client::new().post(format!("{}/collections/{}/points/count", settings.qdrant_url, qdrant::collection("minilm-l6"))).json(&serde_json::json!({"exact": true, "filter": { "must": [{ "key": "library_id", "match": { "any": [lib.id, other.id] } }] }})).send().await.unwrap().json::<serde_json::Value>().await.unwrap());
        assert_eq!(
            raw.pointer("/result/count")
                .and_then(serde_json::Value::as_u64),
            Some(1),
            "a deleted library's passages are gone too: {raw}"
        );
    }

    #[test]
    fn settings_round_trip_and_readiness() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!ready(&load(dir.path())), "off until set up");
        save(
            dir.path(),
            &EmbeddingSettings {
                enabled: true,
                base_url: " http://localhost:11434/v1/ ".into(),
                model: "nomic-embed-text".into(),
                has_key: false,
                ..Default::default()
            },
        )
        .unwrap();
        let s = load(dir.path());
        assert_eq!(s.base_url, "http://localhost:11434/v1");
        assert!(ready(&s));
    }
}
