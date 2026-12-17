//! The free tier: answers from the state alone, and the first typed question, `Effort`.
//!
//! `router::route` already decides "fast or strong" by what a message holds. Its signals for
//! the strong model (code, attachments, images, length, analysis words) are concrete, so they
//! count as sure; its fallback, "a quick message", is a guess, so it stays below the threshold
//! and a model tier is asked.

use super::{Choice, Guess, State};
use crate::chat::router;

/// How sure a concrete signal for the strong model is.
const SIGNAL: f64 = 0.9;
/// How sure the "nothing special, so fast" fallback is: below `Effort::THRESHOLD`.
const FALLBACK: f64 = 0.6;

/// Does a message need the strong model or will the fast one do?
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Effort {
    Fast,
    Strong,
}

impl Choice for Effort {
    const ID: &'static str = "effort";
    const QUESTION: &'static str =
        "Does answering this message well need a strong model, or will a fast small model do?";
    // Report 05 §4.5: "answer now or escalate" is taken from 0.75.
    const THRESHOLD: f64 = 0.75;
    const ALL: &'static [Self] = &[Effort::Fast, Effort::Strong];
    const HEURISTIC: Option<super::Heuristic> = Some(effort);

    fn name(self) -> &'static str {
        match self {
            Effort::Fast => "fast",
            Effort::Strong => "strong",
        }
    }

    fn description(self) -> &'static str {
        match self {
            Effort::Fast => "a short or simple message a small model answers well",
            Effort::Strong => {
                "code, analysis, long or attached input, images, or several questions"
            }
        }
    }
}

/// `router::route` as probabilities over [`Effort::ALL`].
fn effort(state: &State) -> Option<Guess> {
    let route = router::route(&state.text, state.images);
    let strong = if route.strong { SIGNAL } else { 1.0 - FALLBACK };
    Some(Guess {
        probabilities: vec![1.0 - strong, strong],
        reason: route.reason.into(),
    })
}
