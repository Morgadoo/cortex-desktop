//! The self-test's arithmetic: where the right passage ranks, recall at 1 and 10, the mean
//! reciprocal rank, and how well the gap between the first two results predicts a right first.

use serde::{Deserialize, Serialize};

/// Results are scored in the first this many.
pub(crate) const DEPTH: usize = 10;

/// Recall at 1 and at 10, and the mean reciprocal rank in the first 10, in percent (one decimal).
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Scores {
    pub r1: f64,
    pub r10: f64,
    pub mrr: f64,
}

/// The rank (from 1) of the first right passage among the first [`DEPTH`] of `ranked`.
pub(crate) fn first_right(ranked: &[usize], gold: &[usize]) -> Option<usize> {
    ranked
        .iter()
        .take(DEPTH)
        .position(|i| gold.contains(i))
        .map(|p| p + 1)
}

fn percent(x: f64) -> f64 {
    (x * 1000.0).round() / 10.0
}

/// The scores of one ranking per question, given where each found its first right passage.
pub(crate) fn scores(ranks: &[Option<usize>]) -> Scores {
    if ranks.is_empty() {
        return Scores::default();
    }
    let n = ranks.len() as f64;
    let share = |within: usize| {
        ranks
            .iter()
            .filter(|r| r.is_some_and(|r| r <= within))
            .count() as f64
            / n
    };
    Scores {
        r1: percent(share(1)),
        r10: percent(share(DEPTH)),
        mrr: percent(
            ranks
                .iter()
                .map(|r| r.map_or(0.0, |r| 1.0 / r as f64))
                .sum::<f64>()
                / n,
        ),
    }
}

/// The chance that a random right case has a higher value than a random wrong one (ties count
/// half): 0.5 is no signal, 1 a perfect one. `None` without cases of both kinds.
pub(crate) fn auc(right: &[f32], wrong: &[f32]) -> Option<f64> {
    if right.is_empty() || wrong.is_empty() {
        return None;
    }
    let mut wins = 0.0;
    for r in right {
        for w in wrong {
            wins += if r > w {
                1.0
            } else if r == w {
                0.5
            } else {
                0.0
            };
        }
    }
    Some((wins / (right.len() * wrong.len()) as f64 * 1000.0).round() / 1000.0)
}

/// The value above which the top third of `values` lies.
pub(crate) fn top_third(values: &[f32]) -> f32 {
    let mut sorted = values.to_vec();
    sorted.sort_by(f32::total_cmp);
    sorted
        .get(sorted.len() * 2 / 3)
        .copied()
        .unwrap_or(f32::INFINITY)
}

/// The vectors as 8-bit integers, on one scale for all (the largest magnitude maps to 127), and
/// back to floats for the same cosine: what storing them at 8 bits would keep. Measured by the
/// developer test only (R9.17 decides whether vectors are stored so).
#[cfg(test)]
pub(crate) fn eight_bit(vectors: &[Vec<f32>], scale_from: &[Vec<f32>]) -> Vec<Vec<f32>> {
    let max = scale_from
        .iter()
        .flatten()
        .fold(0.0f32, |m, x| m.max(x.abs()))
        .max(f32::MIN_POSITIVE);
    vectors
        .iter()
        .map(|v| {
            v.iter()
                .map(|x| f32::from((x / max * 127.0).round().clamp(-127.0, 127.0) as i8))
                .collect()
        })
        .collect()
}
