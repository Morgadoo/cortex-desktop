//! Calibration of the model tiers and the automation threshold, fitted from labelled decisions.
//!
//! Raw first-token probabilities are overconfident and a model can favour an option whatever the
//! input. Corrected probabilities are `softmax(ln p / T + b)`: a temperature `T` per tier and
//! option count (it never changes the choice), and a bias `b` per tier, question and option (it
//! can). Both are pulled towards "no change" so a few labels move them little. The automation
//! threshold per question is the lowest top probability at which, by an exact binomial test,
//! automated answers are wrong at most `MAX_ERROR` of the time with confidence `1 - DELTA`.
//!
//! Ported, simplified, from privatemode-decisions `decisions/calibration.py`
//! (https://github.com/edgelesssys/privatemode-decisions): one gradient-descent bias fit with the
//! temperature fixed instead of a joint L-BFGS fit, one fixed test sequence, no conformal sets.
//!
//! MIT License. Copyright (c) 2026 Edgeless Systems GmbH. Permission is hereby granted, free of
//! charge, to any person obtaining a copy of this software and associated documentation files
//! (the "Software"), to deal in the Software without restriction, including without limitation
//! the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of
//! the Software, and to permit persons to whom the Software is furnished to do so, subject to the
//! following conditions: The above copyright notice and this permission notice shall be included
//! in all copies or substantial portions of the Software. THE SOFTWARE IS PROVIDED "AS IS",
//! WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES
//! OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL
//! THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER
//! IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE
//! SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{argmax, Question, Tier};

/// Probabilities below this count as this, so a missing option does not become `-inf`.
const FLOOR: f64 = 1e-6;
/// The temperatures searched, as `ln T`: 0.05 to 50.
const LOG_T_BOUNDS: (f64, f64) = (-2.995_732_273_553_991, 3.912_023_005_428_146);
/// How strongly the temperature is pulled towards 1, in pseudo-examples.
const SHRINKAGE: f64 = 5.0;
/// How strongly a bias is pulled towards 0, in pseudo-examples.
const BIAS_STRENGTH: f64 = 2.0;
/// Fewer labels than this for a tier and question and no bias is fitted.
const MIN_BIAS_LABELS: usize = 10;
/// The share of automated answers allowed to be wrong.
const MAX_ERROR: f64 = 0.05;
/// The chance that the bound fails, over the labelled sample.
const DELTA: f64 = 0.1;
/// Threshold levels tested: every 5% of the labelled answers.
const STEP: f64 = 0.05;

/// When a question's answers may act without asking.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Automation {
    /// From this top probability.
    At(f64),
    /// Never: no level passed the test.
    Never,
}

/// What `fit` learned. Empty means "as the tiers say".
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Calibration {
    /// `"<tier>/<options>"` → T.
    pub temperatures: BTreeMap<String, f64>,
    /// `"<tier>/<question>"` → option → b.
    pub biases: BTreeMap<String, BTreeMap<String, f64>>,
    /// Question → automation threshold. Absent: the question's own threshold.
    pub automation: BTreeMap<String, Automation>,
}

fn temperature_key(tier: Tier, options: usize) -> String {
    format!("{}/{options}", tier.key())
}

fn bias_key(tier: Tier, question: &str) -> String {
    format!("{}/{question}", tier.key())
}

impl Calibration {
    /// The corrected probabilities of a model tier's answer to `question`.
    pub(crate) fn apply(&self, tier: Tier, question: &Question, raw: &[f64]) -> Vec<f64> {
        let t = self.temperature(tier, raw.len());
        let biases = self.biases.get(&bias_key(tier, &question.id));
        let bias: Vec<f64> = question
            .options
            .iter()
            .map(|o| biases.and_then(|b| b.get(&o.name)).copied().unwrap_or(0.0))
            .collect();
        correct(raw, t, &bias)
    }

    fn temperature(&self, tier: Tier, options: usize) -> f64 {
        self.temperatures
            .get(&temperature_key(tier, options))
            .copied()
            .unwrap_or(1.0)
    }

    /// Whether a confident answer with top probability `top` may act without asking.
    pub(crate) fn may_act(&self, question: &str, top: f64) -> bool {
        match self.automation.get(question) {
            None => true,
            Some(Automation::At(threshold)) => top >= *threshold,
            Some(Automation::Never) => false,
        }
    }
}

/// `softmax(ln p / t + b)`.
pub(crate) fn correct(p: &[f64], t: f64, bias: &[f64]) -> Vec<f64> {
    let z: Vec<f64> = p
        .iter()
        .zip(bias.iter().chain(std::iter::repeat(&0.0)))
        .map(|(p, b)| p.max(FLOOR).ln() / t + b)
        .collect();
    softmax(&z)
}

fn softmax(z: &[f64]) -> Vec<f64> {
    let top = z.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let w: Vec<f64> = z.iter().map(|v| (v - top).exp()).collect();
    let total: f64 = w.iter().sum();
    w.iter().map(|v| v / total).collect()
}

/// One labelled decision: who answered, what they said and what was right.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Labelled {
    pub tier: Tier,
    pub question: String,
    pub options: Vec<String>,
    /// The tier's probabilities before calibration.
    pub raw: Vec<f64>,
    pub label: usize,
}

/// Fits temperatures and biases for the model tiers, then automation thresholds per question.
pub(crate) fn fit(labelled: &[Labelled]) -> Calibration {
    let mut out = Calibration::default();
    let model = |l: &&Labelled| l.tier.is_model() && l.label < l.raw.len();
    let mut by_count: BTreeMap<String, Vec<Row>> = BTreeMap::new();
    for l in labelled.iter().filter(model) {
        by_count
            .entry(temperature_key(l.tier, l.raw.len()))
            .or_default()
            .push(row(&l.raw, l.label));
    }
    for (key, rows) in &by_count {
        out.temperatures.insert(key.clone(), fit_temperature(rows));
    }
    let mut by_question: BTreeMap<(Tier, String), Vec<&Labelled>> = BTreeMap::new();
    for l in labelled.iter().filter(model) {
        by_question
            .entry((l.tier, l.question.clone()))
            .or_default()
            .push(l);
    }
    for ((tier, question), group) in by_question {
        // Options must match to share a bias; a question whose options changed starts over.
        let options = &group[group.len() - 1].options;
        let rows: Vec<Row> = group
            .iter()
            .filter(|l| &l.options == options)
            .map(|l| row(&l.raw, l.label))
            .collect();
        if rows.len() < MIN_BIAS_LABELS {
            continue;
        }
        let t = out.temperature(tier, options.len());
        let bias = fit_bias(&rows, t);
        out.biases.insert(
            bias_key(tier, &question),
            options.iter().cloned().zip(bias).collect(),
        );
    }
    // Thresholds on temperature-only probabilities: the bias is fitted on these same answers'
    // choices, and testing it on them would flatter it.
    let mut per_question: BTreeMap<&str, Vec<(f64, bool)>> = BTreeMap::new();
    for l in labelled.iter().filter(|l| l.label < l.raw.len()) {
        let p = if l.tier.is_model() {
            correct(&l.raw, out.temperature(l.tier, l.raw.len()), &[])
        } else {
            l.raw.clone()
        };
        let chosen = argmax(&p);
        per_question
            .entry(&l.question)
            .or_default()
            .push((p[chosen], chosen == l.label));
    }
    for (question, answers) in per_question {
        if let Some(a) = automation_threshold(&answers) {
            out.automation.insert(question.to_string(), a);
        }
    }
    out
}

/// Log probabilities (floored) and the right option's index.
type Row = (Vec<f64>, usize);

fn row(p: &[f64], label: usize) -> Row {
    (p.iter().map(|v| v.max(FLOOR).ln()).collect(), label)
}

/// Mean negative log-likelihood of `softmax(logs / t + b)`.
fn nll(rows: &[Row], t: f64, bias: &[f64]) -> f64 {
    let total: f64 = rows
        .iter()
        .map(|(logs, gold)| {
            let z: Vec<f64> = logs
                .iter()
                .zip(bias.iter().chain(std::iter::repeat(&0.0)))
                .map(|(l, b)| l / t + b)
                .collect();
            let top = z.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            top + z.iter().map(|v| (v - top).exp()).sum::<f64>().ln() - z[*gold]
        })
        .sum();
    total / rows.len() as f64
}

/// The temperature minimising NLL plus `SHRINKAGE / n · (ln T)²`, by golden-section search on
/// `ln T` (the loss has one minimum there).
pub(crate) fn fit_temperature(rows: &[Row]) -> f64 {
    if rows.is_empty() {
        return 1.0;
    }
    let pull = SHRINKAGE / rows.len() as f64;
    let loss = |log_t: f64| nll(rows, log_t.exp(), &[]) + pull * log_t * log_t;
    let (mut a, mut b) = LOG_T_BOUNDS;
    let g = (5f64.sqrt() - 1.0) / 2.0;
    let (mut c, mut d) = (b - g * (b - a), a + g * (b - a));
    let (mut fc, mut fd) = (loss(c), loss(d));
    for _ in 0..80 {
        if fc < fd {
            (b, d, fd) = (d, c, fc);
            c = b - g * (b - a);
            fc = loss(c);
        } else {
            (a, c, fc) = (c, d, fd);
            d = a + g * (b - a);
            fd = loss(d);
        }
    }
    ((a + b) / 2.0).exp()
}

/// A bias per option with `t` fixed, by gradient descent on NLL plus `BIAS_STRENGTH / n · |b|²`
/// (convex, so a fixed step converges), centred on 0.
pub(crate) fn fit_bias(rows: &[Row], t: f64) -> Vec<f64> {
    let Some(k) = rows.first().map(|(logs, _)| logs.len()) else {
        return Vec::new();
    };
    let n = rows.len() as f64;
    let lam = BIAS_STRENGTH / n;
    let mut bias = vec![0.0; k];
    for _ in 0..2_000 {
        let mut grad = vec![0.0; k];
        for (logs, gold) in rows {
            let z: Vec<f64> = logs.iter().zip(&bias).map(|(l, b)| l / t + b).collect();
            for (j, p) in softmax(&z).iter().enumerate() {
                grad[j] += p - if j == *gold { 1.0 } else { 0.0 };
            }
        }
        for j in 0..k {
            bias[j] -= grad[j] / n + 2.0 * lam * bias[j];
        }
    }
    let centre = bias.iter().sum::<f64>() / k as f64;
    bias.iter().map(|b| b - centre).collect()
}

/// `P(X <= k)` for `X ~ Binomial(n, p)`, summed in log space.
pub(crate) fn binomial_cdf(k: usize, n: usize, p: f64) -> f64 {
    if k >= n {
        return 1.0;
    }
    let mut ln_fact = vec![0.0; n + 1];
    for i in 1..=n {
        ln_fact[i] = ln_fact[i - 1] + (i as f64).ln();
    }
    let logs: Vec<f64> = (0..=k)
        .map(|i| {
            ln_fact[n] - ln_fact[i] - ln_fact[n - i]
                + i as f64 * p.ln()
                + (n - i) as f64 * (-p).ln_1p()
        })
        .collect();
    let top = logs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    (top.exp() * logs.iter().map(|v| (v - top).exp()).sum::<f64>()).min(1.0)
}

/// The fewest answers that can pass the test, with no errors among them.
fn smallest() -> usize {
    (DELTA.ln() / (-MAX_ERROR).ln_1p()).ceil() as usize
}

/// Fixed-sequence binomial tests (Learn then Test) over the labelled answers' top
/// probabilities, from the most confident down: the last level that passes sets the threshold.
/// `None` with too few labels to test at all; `Never` when even the first level fails.
pub(crate) fn automation_threshold(answers: &[(f64, bool)]) -> Option<Automation> {
    let min = smallest();
    if answers.len() < min {
        return None;
    }
    let mut sorted = answers.to_vec();
    sorted.sort_by(|a, b| b.0.total_cmp(&a.0));
    let errors: Vec<usize> = sorted
        .iter()
        .scan(0, |wrong, (_, right)| {
            *wrong += usize::from(!right);
            Some(*wrong)
        })
        .collect();
    let levels = (1.0 / STEP).round() as usize;
    let mut chosen = Automation::Never;
    for i in 1..=levels {
        let mut n = (sorted.len() * i).div_ceil(levels);
        // A threshold cannot split a run of equal probabilities.
        while n < sorted.len() && sorted[n].0 == sorted[n - 1].0 {
            n += 1;
        }
        if n < min {
            continue;
        }
        if binomial_cdf(errors[n - 1], n, MAX_ERROR) > DELTA {
            break;
        }
        chosen = Automation::At(sorted[n - 1].0);
    }
    Some(chosen)
}
