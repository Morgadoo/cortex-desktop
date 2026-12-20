//! When a turn's tool results outgrow their share of the window, the oldest are cut, a batch at
//! a time (change `harness-uplift-1`).
//!
//! Before, only the eight most recent results went in full and every step cut one more. The
//! benchmark trajectories showed what that costs a weak model: it read a file, lost it eight
//! calls later, and read it again (75 reads and no edit in one run), and since a message in the
//! middle of the history changed on every step, the provider's prompt cache was of little use.
//! Now nothing is cut until the whole results pass [`budget`] (the model's own words and
//! thinking are not counted: no cut shortens them); then the results before a point are
//! cut together, enough to fall to half the budget, and that point is kept with the conversation
//! ([`clear_point`] only ever moves it forward). Between two cuts the history only grows at its
//! end, so the cache holds, and the model keeps what it read for many more steps.

use rig_core::completion::message::{Message, ToolResultContent, UserContent};

use crate::context::{cleared, head_and_tail_unsaved, is_answer, Summary};

/// The most recent tool results, which are never cut.
pub const KEEP_FULL_RESULTS: usize = 8;
/// The share of the window the whole tool results may fill before the older ones are cut.
const SHARE: f64 = 0.4;
/// The most they may fill, however large the window: every step sends them again.
const MAX_TOKENS: u64 = 64_000;
/// The least, however small the window.
const MIN_TOKENS: u64 = 8_000;

/// Tokens the tool results still whole may reach in a request, for a model with `window`
/// tokens, before the older ones are cut.
pub fn budget(window: u64) -> u64 {
    ((window as f64 * SHARE) as u64).clamp(MIN_TOKENS, MAX_TOKENS)
}

/// The tool results a message holds.
pub fn results_in(message: &Message) -> usize {
    match message {
        Message::User { content } => content
            .iter()
            .filter(|c| matches!(c, UserContent::ToolResult(r) if !is_answer(r)))
            .count(),
        _ => 0,
    }
}

/// Tokens a message's tool results take in a request while they are whole.
fn held(message: &Message) -> u64 {
    let Message::User { content } = message else {
        return 0;
    };
    let mut chars = 0usize;
    for item in content.iter() {
        let UserContent::ToolResult(result) = item else {
            continue;
        };
        if is_answer(result) {
            continue;
        }
        for part in result.content.iter() {
            if let ToolResultContent::Text(text) = part {
                chars += head_and_tail_unsaved(&text.text).len();
            }
        }
    }
    chars as u64 / 4
}

/// Tokens that cutting a message's tool results takes off a request.
fn saving(message: &Message) -> u64 {
    let Message::User { content } = message else {
        return 0;
    };
    let mut chars = 0usize;
    for item in content.iter() {
        let UserContent::ToolResult(result) = item else {
            continue;
        };
        if is_answer(result) {
            continue;
        }
        for part in result.content.iter() {
            if let ToolResultContent::Text(text) = part {
                let shown = head_and_tail_unsaved(&text.text).len();
                chars += shown.saturating_sub(cleared(&text.text).len());
            }
        }
    }
    chars as u64 / 4
}

/// Where tool results are cut from now on: `cleared_upto` while the whole results fit [`budget`],
/// else far enough forward to bring it down to half the budget, never into the
/// [`KEEP_FULL_RESULTS`] most recent results. The result is a message index, as
/// [`crate::context::request_messages`] takes it; it is never before `cleared_upto` unless the history got
/// shorter (an edit, a regeneration), and then it is the history's end.
pub fn clear_point(
    messages: &[Message],
    summary: Option<&Summary>,
    cleared_upto: usize,
    window: u64,
) -> usize {
    let len = messages.len();
    let start = summary.map_or(0, |s| s.upto.min(len));
    let point = cleared_upto.min(len);
    let high = budget(window);
    // Only what a cut can take back counts: the results still whole. The model's own words,
    // its thinking and its calls grow with every step and no cut shortens them, so counting
    // them made a long run cut a result on every step once they alone passed the budget.
    let mut tokens: u64 = messages[point.max(start)..].iter().map(held).sum();
    if tokens <= high {
        return point;
    }
    // The message that holds the oldest of the results that stay whole.
    let mut seen = 0usize;
    let Some(limit) = (start..len).rev().find(|i| {
        seen += results_in(&messages[*i]);
        seen >= KEEP_FULL_RESULTS
    }) else {
        return point;
    };
    let mut point = point.max(start);
    while point < limit && tokens > high / 2 {
        tokens = tokens.saturating_sub(saving(&messages[point]));
        point += 1;
    }
    point
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::{estimate_tokens, request_messages};
    use rig_core::completion::message::{AssistantContent, AssistantMessage, CallId, ToolName};

    fn result(id: &str, text: &str) -> Message {
        Message::tool_result(
            CallId::from_wire(id),
            ToolName::new("fs_read").unwrap(),
            text,
        )
    }

    fn call(id: &str) -> Message {
        Message::Assistant(AssistantMessage::new(vec![AssistantContent::tool_call(
            id,
            ToolName::new("fs_read").unwrap(),
            serde_json::json!({}),
        )]))
    }

    /// A turn of `n` calls whose results are `chars` long each.
    fn turn(n: usize, chars: usize) -> Vec<Message> {
        let mut messages = vec![Message::user("go")];
        for i in 0..n {
            messages.push(call(&format!("c{i}")));
            messages.push(result(&format!("c{i}"), &"x".repeat(chars)));
        }
        messages
    }

    fn whole(messages: &[Message], point: usize) -> usize {
        request_messages(messages, None, point)
            .iter()
            .filter(|m| serde_json::to_string(m).is_ok_and(|s| s.len() > 4_000))
            .count()
    }

    #[test]
    fn the_budget_follows_the_window_within_its_bounds() {
        assert_eq!(budget(100_000), 40_000);
        assert_eq!(budget(1_000_000), MAX_TOKENS);
        assert_eq!(budget(8_000), MIN_TOKENS);
    }

    #[test]
    fn what_the_model_wrote_does_not_make_every_step_cut_a_result() {
        // A long run: the model's own words alone are past the budget, its results are small.
        let mut messages = vec![Message::user("go")];
        for i in 0..40 {
            messages.push(Message::assistant("y".repeat(12_000)));
            messages.push(call(&format!("c{i}")));
            messages.push(result(&format!("c{i}"), &"x".repeat(2_000)));
        }
        assert!(estimate_tokens(&request_messages(&messages, None, 0)) > budget(128_000));
        assert_eq!(
            clear_point(&messages, None, 0, 128_000),
            0,
            "40 results of 2,000 characters fit: nothing is cut, and the cached history holds"
        );
    }

    #[test]
    fn nothing_is_cut_while_the_request_fits() {
        // 20 results of 8,000 characters are about 40,000 tokens: under a 128k window's budget.
        let messages = turn(20, 8_000);
        assert_eq!(clear_point(&messages, None, 0, 128_000), 0);
        assert_eq!(whole(&messages, 0), 20, "the model still has what it read");
    }

    #[test]
    fn over_the_budget_a_batch_goes_and_the_point_then_holds() {
        // 40 results of 8,000 characters are about 80,000 tokens: over the 51,200 budget.
        let mut messages = turn(40, 8_000);
        let point = clear_point(&messages, None, 0, 128_000);
        assert!(point > 0);
        let after = estimate_tokens(&request_messages(&messages, None, point));
        // The whole results fall to half the budget; the heads of the cut ones and the calls
        // ride on top of that.
        assert!(after <= budget(128_000) / 2 + 5_000, "{after}");
        assert!(after > budget(128_000) / 4, "no more than needed: {after}");
        assert!(whole(&messages, point) >= KEEP_FULL_RESULTS);
        // The next steps add results at the end and move nothing: the prefix is the same.
        for i in 0..5 {
            messages.push(call(&format!("n{i}")));
            messages.push(result(&format!("n{i}"), &"y".repeat(8_000)));
            assert_eq!(clear_point(&messages, None, point, 128_000), point);
        }
    }

    #[test]
    fn the_most_recent_results_always_stay() {
        // Eight huge results alone are over a small window's budget, and still stay.
        let messages = turn(KEEP_FULL_RESULTS, 20_000);
        let point = clear_point(&messages, None, 0, 16_000);
        assert_eq!(whole(&messages, point), KEEP_FULL_RESULTS);
        // A ninth makes the oldest go.
        let messages = turn(KEEP_FULL_RESULTS + 1, 20_000);
        let point = clear_point(&messages, None, 0, 16_000);
        assert_eq!(whole(&messages, point), KEEP_FULL_RESULTS);
        assert_eq!(point, 4, "up to the oldest result that stays");
    }

    #[test]
    fn a_shorter_history_pulls_the_point_back() {
        let messages = turn(3, 100);
        assert_eq!(clear_point(&messages, None, 50, 128_000), messages.len());
        assert_eq!(results_in(&messages[2]), 1);
        assert_eq!(results_in(&messages[1]), 0);
    }
}
