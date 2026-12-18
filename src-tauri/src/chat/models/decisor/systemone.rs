//! The Decisor's native reader (R5.11): a choice question for a decision model, Laya, on
//! llama.cpp's `POST /v1/systemone` (PR #29818, the TypeSafe System One API), and its answer
//! read back by option name.
//!
//! The model returns calibrated probabilities in one forward pass, with no text to parse, so
//! none of the generative reader's precautions (`local.rs`) apply. The Decisor's own calibration
//! still corrects them, as it does every model tier.

use serde_json::{json, Map, Value};

use super::{Question, State};
use crate::chat::error::ChatError;

/// The state is cut to this many characters: Laya evaluates the whole prompt in one micro-batch
/// (the server's 4,096 tokens, `sidecar::Mode::DECISION`) and was trained on 1,024 tokens.
pub(crate) const MAX_STATE_CHARS: usize = 6_000;

/// One `choice` question keyed by its id: the English question as the instructions, each
/// option's name with its description as the criteria. Images are not sent: Laya reads text.
pub(crate) fn request(state: &State, question: &Question) -> Value {
    let criteria: Map<String, Value> = question
        .options
        .iter()
        .map(|o| (o.name.clone(), Value::String(o.description.clone())))
        .collect();
    let text: String = state.text.chars().take(MAX_STATE_CHARS).collect();
    json!({
        "state": text,
        "questions": {
            question.id.as_str(): {
                "type": "choice",
                "instructions": question.text,
                "criteria": criteria,
            }
        }
    })
}

/// The probability of each option, in the question's order, from `answers.<id>.probabilities`.
/// An option missing or not a number makes the whole answer unreliable.
pub(crate) fn read(reply: &Value, question: &Question) -> Result<Vec<f64>, ChatError> {
    let probabilities = reply["answers"][question.id.as_str()]["probabilities"]
        .as_object()
        .ok_or_else(|| unreliable("the decision model gave no probabilities".into()))?;
    question
        .options
        .iter()
        .map(|o| {
            probabilities
                .get(&o.name)
                .and_then(Value::as_f64)
                .filter(|p| p.is_finite() && *p >= 0.0)
                .ok_or_else(|| {
                    unreliable(format!(
                        "the decision model said nothing about `{}`",
                        o.name
                    ))
                })
        })
        .collect()
}

/// Why an answer is refused: not a fault, the tier just has no trustworthy answer.
fn unreliable(why: String) -> ChatError {
    ChatError::Invalid(why)
}
