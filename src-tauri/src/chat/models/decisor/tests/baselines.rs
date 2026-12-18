//! Trivial readers that every Decisor measurement reports beside the real ones (R5.13, the
//! "independent views" rule): the state's length alone, and its words alone (TF-IDF). If one of
//! them comes close to a model on a test set, the set measures that surface cue, not
//! understanding. The same nearest-centroid rule reads harrier's vectors for the centroid reader.
//!
//! Everything here is fitted only through [`Training`], which refuses a held-out case, so the
//! held-out set (`testset-heldout.json`) can never leak into a fit.

use std::collections::{BTreeMap, HashMap, HashSet};

use super::measure::Case;

/// The cases a reader may be fitted on. Built only from cases that are not held out.
pub(super) struct Training<'a> {
    cases: Vec<&'a Case>,
}

impl<'a> Training<'a> {
    /// Panics on a held-out case: those are only ever read, never fitted.
    pub(super) fn new(cases: impl IntoIterator<Item = &'a Case>) -> Self {
        let cases: Vec<&Case> = cases.into_iter().collect();
        for c in &cases {
            assert!(
                !c.held_out,
                "a held-out case reached a fit: {} / {}",
                c.question, c.state
            );
        }
        Training { cases }
    }

    pub(super) fn cases(&self) -> &[&'a Case] {
        &self.cases
    }

    fn of(&self, question: &str) -> impl Iterator<Item = &&'a Case> {
        let question = question.to_string();
        self.cases.iter().filter(move |c| c.question == question)
    }
}

/// One centroid per option, compared by cosine. The labels are kept sorted, so ties go to the
/// same option every run.
pub(super) struct Centroids {
    labels: Vec<String>,
    centres: Vec<Vec<f64>>,
}

impl Centroids {
    pub(super) fn fit(pairs: impl IntoIterator<Item = (String, Vec<f64>)>) -> Self {
        let mut sums: BTreeMap<String, Vec<f64>> = BTreeMap::new();
        for (label, v) in pairs {
            let v = unit(&v);
            let sum = sums.entry(label).or_insert_with(|| vec![0.0; v.len()]);
            for (s, x) in sum.iter_mut().zip(&v) {
                *s += x;
            }
        }
        let (labels, centres) = sums.into_iter().map(|(l, s)| (l, unit(&s))).unzip();
        Centroids { labels, centres }
    }

    /// The nearest option and the cosine gap to the second (0 with one option).
    pub(super) fn nearest(&self, v: &[f64]) -> Option<(String, f64)> {
        let v = unit(v);
        let mut scores: Vec<(f64, usize)> = self
            .centres
            .iter()
            .enumerate()
            .map(|(i, c)| (dot(c, &v), i))
            .collect();
        scores.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let (best, i) = *scores.first()?;
        let gap = scores.get(1).map_or(0.0, |s| best - s.0);
        Some((self.labels[i].clone(), gap))
    }
}

pub(super) fn unit(v: &[f64]) -> Vec<f64> {
    let n = dot(v, v).sqrt();
    if n > 0.0 {
        v.iter().map(|x| x / n).collect()
    } else {
        v.to_vec()
    }
}

fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

/// "Length only": the option whose training states have the nearest mean log length.
pub(super) fn by_length(train: &Training, question: &str, state: &str) -> Option<String> {
    let mut by_label: BTreeMap<&str, (f64, f64)> = BTreeMap::new();
    for c in train.of(question) {
        let e = by_label.entry(c.label.as_str()).or_default();
        e.0 += log_len(&c.state);
        e.1 += 1.0;
    }
    let x = log_len(state);
    by_label
        .into_iter()
        .map(|(label, (sum, n))| (label, (sum / n - x).abs()))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(label, _)| label.to_string())
}

fn log_len(text: &str) -> f64 {
    (text.chars().count().max(1) as f64).ln()
}

/// "Words only": TF-IDF over the training states of the question, one centroid per option.
pub(super) fn by_words(train: &Training, question: &str, state: &str) -> Option<String> {
    let docs: Vec<(&str, Vec<String>)> = train
        .of(question)
        .map(|c| (c.label.as_str(), words(&c.state)))
        .collect();
    let mut df: HashMap<&str, f64> = HashMap::new();
    for (_, d) in &docs {
        for w in d.iter().collect::<HashSet<_>>() {
            *df.entry(w.as_str()).or_default() += 1.0;
        }
    }
    let n = docs.len() as f64;
    let vocab: Vec<&str> = {
        let mut v: Vec<&str> = df.keys().copied().collect();
        v.sort_unstable();
        v
    };
    let index: HashMap<&str, usize> = vocab.iter().enumerate().map(|(i, w)| (*w, i)).collect();
    let vector = |ws: &[String]| -> Vec<f64> {
        let mut tf: HashMap<&str, f64> = HashMap::new();
        for w in ws {
            *tf.entry(w.as_str()).or_default() += 1.0;
        }
        let mut v = vec![0.0; vocab.len()];
        for (w, t) in tf {
            if let Some(&i) = index.get(w) {
                v[i] = (1.0 + t.ln()) * (n / df[w]).ln();
            }
        }
        v
    };
    let centroids = Centroids::fit(docs.iter().map(|(l, d)| (l.to_string(), vector(d))));
    centroids.nearest(&vector(&words(state))).map(|(l, _)| l)
}

fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}
