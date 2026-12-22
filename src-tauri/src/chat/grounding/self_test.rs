//! The retrieval self-test (R9.16): how well library search finds things in this person's own
//! documents, with no labels to write. Each heading asks for its section (`pairs.rs`).
//!
//! Public test sets cannot tell embedding models apart (on Portuguese SQuAD two models were 1.5
//! points apart and word overlap alone scored 88.5), while this test separated harrier from e5 by
//! 16 points of R@10 (JEPA analysis §2 ideas 2 and 4, §4). It scores words alone (the baseline),
//! meaning alone, and the search the app runs now: both fused, then reranked when a reranker
//! runs; and it measures whether the gap between meaning's first two results says when the
//! first one is right.
//!
//! It runs only on this computer: models elsewhere are left out of the test, never sent the
//! person's text. It keeps only the numbers (`self-test.json` beside the library), never text.

use std::path::{Path, PathBuf};
use std::time::Instant;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::chat::embeddings::{self, local, EmbeddingSettings, Reranker};
use crate::chat::error::ChatError;
use crate::chat::libraries::{self, tokens, Passage};
use crate::chat::retrieval::Corpus;
use crate::chat::store::{read_json, write_json};

mod pairs;
mod score;
#[cfg(test)]
mod tests;

pub(crate) use pairs::Set;
pub use score::Scores;
use score::{first_right, DEPTH};

/// Fewer usable headings than this say too little to trust the numbers.
pub(crate) const MIN_HEADINGS: usize = 20;
/// Bounds on the work one test does on a person's computer: passages embedded, and questions
/// asked (each is one call to the reranker).
const MAX_PASSAGES: usize = 1_000;
const MAX_HEADINGS: usize = 60;
/// Texts per embedding call.
const STEP: usize = 8;

/// What one self-test found. Numbers only.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SelfTest {
    /// Questions asked (headings) and passages searched.
    pub headings: usize,
    pub passages: usize,
    /// The embedding model tested; none when search ran on words alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// Words alone (BM25): the baseline that gives the others their meaning.
    pub keyword: Scores,
    /// Meaning alone (embeddings).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub meaning: Option<Scores>,
    /// Library search as it runs now: words and meaning fused, then reranked when one runs.
    pub search: Scores,
    pub reranked: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confidence: Option<Confidence>,
    pub ran_at: DateTime<Utc>,
}

/// The gap between meaning's first and second result as a sign the first is right.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Confidence {
    /// How well the gap separates right firsts from wrong ones (0.5 is chance).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auc: Option<f64>,
    /// The gap above which the top third of questions lie.
    pub threshold: f32,
    /// How often meaning's first result is right in the top and the bottom third, in percent.
    pub right_high: f64,
    pub right_low: f64,
    /// With a reranker: search's R@10 if the top third skipped it, the share of reranking time
    /// that saves (percent), and a rerank's mean time (milliseconds).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub r10_skipping: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub saved: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rerank_ms: Option<f64>,
}

/// Whether a library can be tested, and its last result.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub headings: usize,
    pub minimum: usize,
    pub last: Option<SelfTest>,
}

/// Question and passage vectors, from the embedding model.
pub(in crate::chat::grounding) struct Vectors {
    pub questions: Vec<Vec<f32>>,
    pub passages: Vec<Vec<f32>>,
}

fn result_path(config_dir: &Path, library_id: &str) -> Result<PathBuf, ChatError> {
    let docs = libraries::docs_dir(config_dir, library_id)?;
    Ok(docs.parent().unwrap_or(&docs).join("self-test.json"))
}

/// The questions a library's documents give, at most `max_headings`.
fn library_set(config_dir: &Path, library_id: &str, max_headings: usize) -> Result<Set, ChatError> {
    let library = libraries::load(config_dir, library_id)?;
    let docs = libraries::docs_dir(config_dir, library_id)?;
    let mut set = Set::default();
    for document in &library.documents {
        if let Ok(text) =
            crate::chat::at_rest::read_to_string(docs.join(format!("{}.txt", document.id)))
        {
            set.add(&text, MAX_PASSAGES);
        }
    }
    set.settle(max_headings);
    Ok(set)
}

/// How many headings the library has to ask, and the last result.
pub(crate) fn status(config_dir: &Path, library_id: &str) -> Result<Status, ChatError> {
    Ok(Status {
        headings: library_set(config_dir, library_id, usize::MAX)?.pairs.len(),
        minimum: MIN_HEADINGS,
        last: read_json(&result_path(config_dir, library_id)?),
    })
}

/// Runs the self-test on a library with the search set up now, and keeps its numbers.
pub(crate) async fn run(config_dir: &Path, library_id: &str) -> Result<SelfTest, ChatError> {
    let set = library_set(config_dir, library_id, MAX_HEADINGS)?;
    if set.pairs.len() < MIN_HEADINGS {
        return Err(ChatError::Invalid(format!(
            "This library has {} headings to test with; the test needs {MIN_HEADINGS}.",
            set.pairs.len()
        )));
    }
    let settings = embeddings::load(config_dir);
    let result = measure(&local::Sidecars, &settings, &set).await?;
    write_json(&result_path(config_dir, library_id)?, &result)
        .map_err(String::from)
        .map_err(ChatError::Invalid)?;
    Ok(result)
}

/// The vectors of a set from the model set up, when semantic search is on and its model runs
/// on this computer; `None` otherwise, so nothing leaves it.
pub(in crate::chat::grounding) async fn vectors(
    local: &dyn local::LocalServer,
    settings: &EmbeddingSettings,
    set: &Set,
) -> Result<Option<Vectors>, ChatError> {
    if !embeddings::ready(settings) || !local::on_this_computer(&settings.base_url) {
        return Ok(None);
    }
    let questions: Vec<String> = set
        .pairs
        .iter()
        .map(|p| local::query_text(&settings.model, &p.heading))
        .collect();
    Ok(Some(Vectors {
        questions: embed_in_steps(local, settings, &questions).await?,
        passages: embed_in_steps(local, settings, &set.passages).await?,
    }))
}

/// Texts embedded a few at a time: on a busy processor a full batch of passages can outlast
/// the embedding call's time limit, and the test must not fail where search would only wait.
async fn embed_in_steps(
    local: &dyn local::LocalServer,
    settings: &EmbeddingSettings,
    texts: &[String],
) -> Result<Vec<Vec<f32>>, ChatError> {
    let mut out = Vec::with_capacity(texts.len());
    for step in texts.chunks(STEP) {
        out.extend(embeddings::embed_via(None, local, settings, step.to_vec()).await?);
    }
    Ok(out)
}

/// [`measure_with`] the models set up, those on this computer only.
pub(in crate::chat::grounding) async fn measure(
    local: &dyn local::LocalServer,
    settings: &EmbeddingSettings,
    set: &Set,
) -> Result<SelfTest, ChatError> {
    let vectors = vectors(local, settings, set).await?;
    let reranker = embeddings::resolve_reranker(local, settings)
        .await?
        .filter(Reranker::here);
    let model = vectors.as_ref().map(|_| settings.model.clone());
    let skip = settings.skip_sure_rerank;
    measure_with(set, model, vectors.as_ref(), reranker.as_ref(), skip).await
}

/// Passage indexes in meaning's order, and the gap between its first two similarities.
fn by_meaning(question: &[f32], passages: &[Vec<f32>]) -> (Vec<usize>, f32) {
    let mut scored: Vec<(usize, f32)> = passages
        .iter()
        .map(|p| embeddings::cosine(question, p))
        .enumerate()
        .collect();
    scored.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    let gap = match scored.as_slice() {
        [a, b, ..] => a.1 - b.1,
        _ => 0.0,
    };
    (scored.into_iter().map(|(i, _)| i).collect(), gap)
}

/// Passages as fusion takes them: the same function as library search, keyed by index.
fn as_passages(order: &[usize], n: usize) -> Vec<Passage> {
    order
        .iter()
        .take(n)
        .map(|i| Passage {
            library: String::new(),
            document: String::new(),
            passage: *i,
            text: String::new(),
            score: 0.0,
        })
        .collect()
}

/// One question's outcome in each configuration.
struct Outcome {
    keyword: Option<usize>,
    meaning: Option<usize>,
    gap: f32,
    fused: Option<usize>,
    search: Option<usize>,
    rerank_ms: f64,
}

/// Asks every question of `set` of words alone, of meaning alone (with `vectors`), and of the
/// search pipeline (fusion and `reranker`, as library search does, skipping the reranker for a
/// sure first result when `skip_sure`), and scores the answers.
pub(in crate::chat::grounding) async fn measure_with(
    set: &Set,
    model: Option<String>,
    vectors: Option<&Vectors>,
    reranker: Option<&Reranker>,
    skip_sure: bool,
) -> Result<SelfTest, ChatError> {
    let corpus = Corpus::new(set.passages.iter().map(|p| tokens(p)));
    let pool = embeddings::pool(DEPTH, reranker.is_some());
    let mut out = Vec::with_capacity(set.pairs.len());
    for (i, pair) in set.pairs.iter().enumerate() {
        let keyword: Vec<usize> = corpus
            .rank(&tokens(&pair.heading))
            .into_iter()
            .map(|(i, _)| i)
            .collect();
        let (meaning, gap) = match vectors {
            Some(v) => by_meaning(&v.questions[i], &v.passages),
            None => (Vec::new(), 0.0),
        };
        let fused: Vec<usize> = if vectors.is_some() {
            let lists = [
                as_passages(&meaning, pool * embeddings::WIDE),
                as_passages(&keyword, pool * embeddings::WIDE),
            ];
            embeddings::fuse(&lists, pool)
                .into_iter()
                .map(|p| p.passage)
                .collect()
        } else {
            keyword.iter().copied().take(pool).collect()
        };
        // As library search: a sure first result skips the reranker when the setting says so.
        let sure = skip_sure
            && model
                .as_deref()
                .is_some_and(|m| embeddings::sure(m, gap.into()));
        let (searched, rerank_ms) = match reranker.filter(|_| fused.len() > 1 && !sure) {
            Some(reranker) => {
                let texts: Vec<&str> = fused.iter().map(|i| set.passages[*i].as_str()).collect();
                let started = Instant::now();
                let order =
                    embeddings::rerank_order(None, reranker, &pair.heading, &texts, DEPTH).await?;
                let ms = started.elapsed().as_secs_f64() * 1000.0;
                (order.into_iter().map(|(j, _)| fused[j]).collect(), ms)
            }
            None => (fused.clone(), 0.0),
        };
        out.push(Outcome {
            keyword: first_right(&keyword, &pair.gold),
            meaning: vectors.and_then(|_| first_right(&meaning, &pair.gold)),
            gap,
            fused: first_right(&fused, &pair.gold),
            search: first_right(&searched, &pair.gold),
            rerank_ms,
        });
    }
    let all = |f: fn(&Outcome) -> Option<usize>| out.iter().map(f).collect::<Vec<_>>();
    Ok(SelfTest {
        headings: set.pairs.len(),
        passages: set.passages.len(),
        model,
        keyword: score::scores(&all(|o| o.keyword)),
        meaning: vectors.map(|_| score::scores(&all(|o| o.meaning))),
        search: score::scores(&all(|o| o.search)),
        reranked: reranker.is_some(),
        confidence: vectors.map(|_| confidence(&out, reranker.is_some())),
        ran_at: Utc::now(),
    })
}

/// How well meaning's gap predicts a right first result, and what skipping the reranker in the
/// top third of gaps would cost and save.
fn confidence(out: &[Outcome], reranked: bool) -> Confidence {
    let gaps: Vec<f32> = out.iter().map(|o| o.gap).collect();
    let high = score::top_third(&gaps);
    let mut sorted = gaps.clone();
    sorted.sort_by(f32::total_cmp);
    let low = sorted
        .get(sorted.len() / 3)
        .copied()
        .unwrap_or(f32::NEG_INFINITY);
    let right = |o: &Outcome| o.meaning == Some(1);
    let share = |pick: &dyn Fn(&Outcome) -> bool| {
        let chosen: Vec<&Outcome> = out.iter().filter(|o| pick(o)).collect();
        let n = chosen.len().max(1) as f64;
        (chosen.iter().filter(|o| right(o)).count() as f64 / n * 1000.0).round() / 10.0
    };
    let (yes, no): (Vec<&Outcome>, Vec<&Outcome>) = out.iter().partition(|o| right(o));
    let gaps_of = |v: &[&Outcome]| v.iter().map(|o| o.gap).collect::<Vec<_>>();
    let total_ms: f64 = out.iter().map(|o| o.rerank_ms).sum();
    let skipped = |o: &Outcome| o.gap >= high;
    Confidence {
        auc: score::auc(&gaps_of(&yes), &gaps_of(&no)),
        threshold: high,
        right_high: share(&|o| o.gap >= high),
        right_low: share(&|o| o.gap < low),
        r10_skipping: reranked.then(|| {
            let ranks: Vec<Option<usize>> = out
                .iter()
                .map(|o| if skipped(o) { o.fused } else { o.search })
                .collect();
            score::scores(&ranks).r10
        }),
        saved: (reranked && total_ms > 0.0).then(|| {
            let saved: f64 = out.iter().filter(|o| skipped(o)).map(|o| o.rerank_ms).sum();
            (saved / total_ms * 1000.0).round() / 10.0
        }),
        rerank_ms: reranked.then(|| (total_ms / out.len().max(1) as f64).round()),
    }
}
