//! Telling when a turn is stuck: the model calls the same tool with the same arguments and gets
//! the same error, again and again (the dogfood's mistral repeated one failed edit nine times).
//! At the third identical failure the model is told, once, to change course; at the fifth the
//! turn ends with a clear message (change `dogfood-fixes-1`).
//!
//! The thresholds and the wording follow OpenHands' stuck detector
//! (`openhands-sdk/openhands/sdk/conversation/stuck_detector.py`: the same action and error 3
//! times, a nudge before stopping), written again here; the article behind the harness study
//! measured that a nudge alone helps more than a hard stop.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use serde_json::Value;

/// Identical failures in a row before the model is told.
pub const NUDGE_AT: usize = 3;
/// Identical failures in a row before the turn ends.
pub const STOP_AT: usize = 5;

/// What the guard makes of the call just made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// Nothing to do.
    Fine,
    /// Add this to the call's result, so the model reads it before its next step.
    Nudge(String),
    /// End the turn: the model kept repeating the same failing call.
    Stop,
}

/// Tracks consecutive identical calls and, separately, identical failures in a turn.
#[derive(Debug, Default)]
pub struct StuckGuard {
    last_call: Option<u64>,
    calls: usize,
    last: Option<u64>,
    repeats: usize,
}

impl StuckGuard {
    /// Independent of the outcome: even successful reads can form a loop.
    pub fn repeated_call(&self, tool: &str) -> Option<String> {
        (self.calls == STOP_AT).then(|| {
            format!(
                "{NUDGE_MARK}{tool}` with the same arguments {STOP_AT} times in a row. \
                     Check whether it is making progress and try a different approach.]"
            )
        })
    }

    /// Records one call: its tool, its arguments, and the error it got (`None` when it worked).
    /// A call that worked, or a different call or error, starts the count again.
    pub fn record(&mut self, tool: &str, arguments: &Value, error: Option<&str>) -> Verdict {
        let call = fingerprint(tool, arguments, "");
        if self.last_call == Some(call) {
            self.calls += 1;
        } else {
            self.last_call = Some(call);
            self.calls = 1;
        }
        let Some(error) = error else {
            self.last = None;
            self.repeats = 0;
            return Verdict::Fine;
        };
        let key = fingerprint(tool, arguments, error);
        if self.last == Some(key) {
            self.repeats += 1;
        } else {
            self.last = Some(key);
            self.repeats = 1;
        }
        match self.repeats {
            NUDGE_AT => Verdict::Nudge(nudge(tool)),
            n if n >= STOP_AT => Verdict::Stop,
            _ => Verdict::Fine,
        }
    }
}

/// The call and its error as one number. Arguments are hashed with their keys sorted, so the
/// order a model writes them in does not make another call.
fn fingerprint(tool: &str, arguments: &Value, error: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    tool.hash(&mut hasher);
    hash_value(arguments, &mut hasher);
    error.trim().hash(&mut hasher);
    hasher.finish()
}

fn hash_value(value: &Value, hasher: &mut DefaultHasher) {
    std::mem::discriminant(value).hash(hasher);
    match value {
        Value::Object(map) => {
            map.len().hash(hasher);
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            for key in keys {
                key.hash(hasher);
                hash_value(&map[key], hasher);
            }
        }
        Value::Array(items) => {
            items.len().hash(hasher);
            items.iter().for_each(|item| hash_value(item, hasher));
        }
        other => other.to_string().hash(hasher),
    }
}

/// How the nudge starts, so a report can tell it from the call's own error.
pub const NUDGE_MARK: &str = "\n\n[Note from the app: you have called `";

/// What the model reads at the third identical failure.
fn nudge(tool: &str) -> String {
    format!(
        "{NUDGE_MARK}{tool}` with the same arguments {NUDGE_AT} times \
         in a row and got the same error each time. Repeating it will not work. Read the error \
         above, then correct the arguments (for an edit, read the file again and copy the exact \
         lines) or try a different approach. After {STOP_AT} identical failures the turn stops.]"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn consecutive_calls_ignore_outcomes_but_reset_on_changed_arguments() {
        let mut guard = StuckGuard::default();
        for i in 0..4 {
            guard.record("read", &json!({"page": 1}), (i % 2 == 0).then_some("busy"));
        }
        for i in 1..=6 {
            guard.record("read", &json!({"page": 2}), (i % 2 == 0).then_some("busy"));
            assert_eq!(guard.repeated_call("read").is_some(), i == 5);
        }
    }

    #[test]
    fn the_third_identical_failure_nudges_and_the_fifth_stops() {
        let mut guard = StuckGuard::default();
        let args = json!({ "path": "a.ts", "old_string": "} } }" });
        let verdicts: Vec<Verdict> = (0..5)
            .map(|_| guard.record("fs_edit", &args, Some("old_string was not found")))
            .collect();
        assert_eq!(verdicts[0], Verdict::Fine);
        assert_eq!(verdicts[1], Verdict::Fine);
        assert!(
            matches!(&verdicts[2], Verdict::Nudge(n) if n.contains("`fs_edit`") && n.contains("3 times"))
        );
        assert_eq!(verdicts[3], Verdict::Fine, "one nudge per run of failures");
        assert_eq!(verdicts[4], Verdict::Stop);
    }

    #[test]
    fn a_success_or_a_different_call_starts_again() {
        let mut guard = StuckGuard::default();
        let args = json!({ "path": "a.ts" });
        let fail = |g: &mut StuckGuard, a: &Value| g.record("fs_edit", a, Some("not found"));
        fail(&mut guard, &args);
        fail(&mut guard, &args);
        assert_eq!(guard.record("fs_edit", &args, None), Verdict::Fine);
        fail(&mut guard, &args);
        assert_eq!(
            fail(&mut guard, &args),
            Verdict::Fine,
            "two since the success"
        );
        // Other arguments, or another error, are another call.
        assert_eq!(fail(&mut guard, &json!({ "path": "b.ts" })), Verdict::Fine);
        assert_eq!(
            guard.record("fs_edit", &args, Some("other error")),
            Verdict::Fine
        );
    }

    #[test]
    fn key_order_does_not_make_another_call() {
        let mut guard = StuckGuard::default();
        let a: Value = serde_json::from_str(r#"{"a":1,"b":2}"#).unwrap();
        let b: Value = serde_json::from_str(r#"{"b":2,"a":1}"#).unwrap();
        guard.record("t", &a, Some("e"));
        guard.record("t", &b, Some("e"));
        assert!(matches!(
            guard.record("t", &a, Some("e")),
            Verdict::Nudge(_)
        ));
    }
}
