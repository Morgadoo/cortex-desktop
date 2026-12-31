//! "Rápido (vetores)" (R5.13): the local tier's fast first pass for the routing questions. harrier
//! (the app's embedding model) turns the message into a vector, and the nearest of one centroid
//! per option answers when it is clearly nearest; otherwise the generative reader decides.
//!
//! Measured in `docs/modelos-locais-medicoes.md` (R5.13): on the held-out set the centroids were
//! right on 31 of 32 routing states against the generative reader's 25, in about 0.2 s instead of
//! 5 s. They missed 2 of 8 personal-data states and half the risks, so those questions never come
//! here.
//!
//! What is kept: per option, a count and the sum of unit vectors, in `models/decisor-vectors.json`
//! in the local data folder, sealed when encryption at rest is on (vectors of a person's messages
//! are personal data: they can be turned back into text). Never a message's text (the Decisor's log keeps only its SHA-256). The sums
//! start from the R5.11 labelled set (`testset.json`; the held-out set is never used) and grow
//! with the person's corrections of Automático's profile. The embedding server is asked only on
//! this computer, as for the rest of the local tier (Privado, #135).

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::local::on_this_computer;
use super::{argmax, Guess, Question, State};
use crate::chat::error::ChatError;
use crate::support::settings_file::SettingsFile;

/// The questions this reader answers: routing only. Personal data and an action's risk always go
/// to the generative reader.
pub(crate) const QUESTIONS: &[&str] = &["mode", "escalate"];
/// Below this cosine gap between the nearest and the second option there is no answer and the
/// generative reader decides. Chosen on the R5.11 set by leave-one-out (the most accurate of the
/// gaps tried), never on the held-out set.
pub(crate) const MIN_GAP: f64 = 0.05;
/// Softmax temperature over cosines: at `MIN_GAP` the nearest of three options gets at least 0.86,
/// above the routing questions' thresholds (0.70 and 0.75).
const TEMPERATURE: f64 = 0.02;
/// The file of sums, beside the models (it is tied to the embedding model's file), under the
/// local data folder (`models_root`'s parent), as `device.json` is.
const FILE: SettingsFile<Sums> = SettingsFile::sealed("models/decisor-vectors.json");
/// A message is cut to this before embedding (harrier's server reads 4 096 tokens at most).
const MAX_STATE_CHARS: usize = 4_000;
const TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);

/// Per question and option, how many vectors were added and their sum.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Sums {
    /// The embedding model the vectors came from; sums of another model are dropped.
    pub model: String,
    pub questions: BTreeMap<String, BTreeMap<String, Sum>>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Sum {
    pub n: u32,
    pub sum: Vec<f32>,
}

impl Sums {
    pub(crate) fn new(model: &str) -> Self {
        Sums {
            model: model.to_string(),
            questions: BTreeMap::new(),
        }
    }

    /// Adds the unit vector of `v` to `option` of `question`.
    pub(crate) fn add(&mut self, question: &str, option: &str, v: &[f32]) {
        let v = unit(v);
        let sum = self
            .questions
            .entry(question.to_string())
            .or_default()
            .entry(option.to_string())
            .or_default();
        if sum.sum.len() != v.len() {
            *sum = Sum {
                n: 0,
                sum: vec![0.0; v.len()],
            };
        }
        for (s, x) in sum.sum.iter_mut().zip(&v) {
            *s += *x as f32;
        }
        sum.n += 1;
    }

    /// The answer for `v`: probabilities in the question's option order, or `None` when an
    /// option has no vector yet or the nearest is not clearly nearest (`MIN_GAP`).
    pub(crate) fn guess(&self, question: &Question, v: &[f32]) -> Option<Guess> {
        let sums = self.questions.get(&question.id)?;
        let v = unit(v);
        let cosines = question
            .options
            .iter()
            .map(|o| {
                let s = sums
                    .get(&o.name)
                    .filter(|s| s.n > 0 && s.sum.len() == v.len())?;
                Some(dot(&unit(&s.sum), &v))
            })
            .collect::<Option<Vec<f64>>>()?;
        let mut sorted = cosines.clone();
        sorted.sort_by(|a, b| b.total_cmp(a));
        let gap = sorted[0] - sorted.get(1).copied().unwrap_or(f64::NEG_INFINITY);
        if gap < MIN_GAP {
            return None;
        }
        let exp: Vec<f64> = cosines
            .iter()
            .map(|c| ((c - sorted[0]) / TEMPERATURE).exp())
            .collect();
        let total: f64 = exp.iter().sum();
        let probabilities: Vec<f64> = exp.iter().map(|e| e / total).collect();
        let top = probabilities[argmax(&probabilities)];
        Some(Guess {
            probabilities,
            reason: format!(
                "the routing vectors are {:.0}% sure (gap {gap:.2})",
                top * 100.0
            ),
        })
    }
}

pub(super) fn unit(v: &[f32]) -> Vec<f64> {
    let n = v.iter().map(|x| f64::from(*x).powi(2)).sum::<f64>().sqrt();
    v.iter()
        .map(|x| if n > 0.0 { f64::from(*x) / n } else { 0.0 })
        .collect()
}

pub(super) fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

/// The R5.11 labelled states of the routing questions: (question, option, state).
pub(crate) fn seeds() -> Vec<(String, String, String)> {
    #[derive(Deserialize)]
    struct Set {
        cases: Vec<Case>,
    }
    #[derive(Deserialize)]
    struct Case {
        question: String,
        label: String,
        state: String,
    }
    let set: Set =
        serde_json::from_str(include_str!("testset.json")).unwrap_or(Set { cases: Vec::new() });
    set.cases
        .into_iter()
        .filter(|c| QUESTIONS.contains(&c.question.as_str()))
        .map(|c| (c.question, c.label, c.state))
        .collect()
}

/// harrier's server on this computer: where to send a text.
#[derive(Debug, Clone)]
pub(crate) struct Embedder {
    pub base_url: String,
    pub key: Option<String>,
    /// The model's id, kept with the sums.
    pub model: String,
}

impl Embedder {
    /// The text's vector. Refused before any request when the server is not on this computer.
    pub(crate) async fn embed(&self, text: &str) -> Result<Vec<f32>, ChatError> {
        if !on_this_computer(&self.base_url) {
            return Err(ChatError::Invalid(
                "the Decisor's vectors are only asked on this computer".into(),
            ));
        }
        let text: String = text.chars().take(MAX_STATE_CHARS).collect();
        let client = crate::chat::egress::only_here().client(&self.base_url, TIMEOUT)?;
        let root = self.base_url.trim().trim_end_matches('/');
        let root = root.strip_suffix("/v1").unwrap_or(root);
        let mut request = client
            .post(format!("{root}/v1/embeddings"))
            .json(&json!({ "input": [text] }));
        let key = self.key.as_deref().unwrap_or_default();
        if let Some(key) = &crate::chat::egress::Key::new(key, &self.base_url) {
            request = request.bearer(key);
        }
        let response = request.send().await?;
        if !response.status().is_success() {
            return Err(ChatError::Invalid(format!(
                "the embedding server answered {}",
                response.status()
            )));
        }
        let reply: Value = response.json().await.map_err(ChatError::internal)?;
        reply["data"][0]["embedding"]
            .as_array()
            .filter(|v| !v.is_empty())
            .ok_or_else(|| ChatError::Invalid("no vector in the reply".into()))?
            .iter()
            .map(|x| {
                x.as_f64()
                    .map(|x| x as f32)
                    .ok_or_else(|| ChatError::Invalid("a vector with a non-number".into()))
            })
            .collect()
    }
}

/// The stored sums when they are of `model` and cover every routing question.
pub(crate) fn load(models_root: &Path, model: &str) -> Option<Sums> {
    let sums = FILE.try_load(data_dir(models_root)).ok()?;
    (sums.model == model && QUESTIONS.iter().all(|q| sums.questions.contains_key(*q)))
        .then_some(sums)
}

fn save(models_root: &Path, sums: &Sums) -> Result<(), ChatError> {
    FILE.save(data_dir(models_root), sums)
        .map_err(|e| ChatError::internal(e.to_string()))
}

/// Where the file lives: the local data folder, the models root's parent.
pub(crate) fn path(models_root: &Path) -> std::path::PathBuf {
    FILE.path(data_dir(models_root))
}

fn data_dir(models_root: &Path) -> &Path {
    models_root.parent().unwrap_or(models_root)
}

/// Builds the sums from the seed states and saves them. Slow (one request per state): run in
/// the background, never while a decision waits.
pub(crate) async fn seed(models_root: &Path, embedder: &Embedder) -> Result<Sums, ChatError> {
    let mut sums = Sums::new(&embedder.model);
    for (question, option, state) in seeds() {
        let v = embedder.embed(&state).await?;
        sums.add(&question, &option, &v);
    }
    save(models_root, &sums)?;
    Ok(sums)
}

/// The answer of this reader, or `None` (another question, sums not seeded yet, the server
/// unreachable, or not clearly nearest): the generative reader decides then.
pub(crate) async fn guess(
    models_root: &Path,
    embedder: &Embedder,
    state: &State,
    question: &Question,
) -> Option<Guess> {
    if !QUESTIONS.contains(&question.id.as_str()) {
        return None;
    }
    let sums = load(models_root, &embedder.model)?;
    let v = match embedder.embed(&state.text).await {
        Ok(v) => v,
        Err(e) => {
            log::debug!("the Decisor's vectors gave no answer: {e}");
            return None;
        }
    };
    sums.guess(question, &v)
}

/// Adds a corrected or confirmed message to `option`'s sum: only the vector's sum is kept.
pub(crate) async fn learn(
    models_root: &Path,
    embedder: &Embedder,
    question: &str,
    option: &str,
    text: &str,
) -> Result<(), ChatError> {
    if !QUESTIONS.contains(&question) {
        return Ok(());
    }
    let Some(mut sums) = load(models_root, &embedder.model) else {
        return Ok(());
    };
    let v = embedder.embed(text).await?;
    sums.add(question, option, &v);
    save(models_root, &sums)
}

#[cfg(test)]
mod tests;
