//! The coding session's prompt (change `dogfood-fixes-1`).

use super::*;

/// The coding rules stay short (about 300 tokens at most, four characters a token) and never name
/// the shell tool when it is not on offer.
#[test]
fn the_work_rules_are_short_and_name_only_tools_on_offer() {
    let with_run = work_rules(true);
    let without = work_rules(false);
    assert!(with_run.len() / 4 <= 300, "{} tokens", with_run.len() / 4);
    assert!(with_run.contains("`run`"));
    assert!(!without.contains("`run`"), "{without}");
    for rule in [
        "never ask the user to run",
        "do not edit plans",
        "never repeat the same call",
        "note in a line what you learned",
    ] {
        assert!(with_run.contains(rule), "{rule}");
    }
    assert!(prompt("/tmp/x").contains("relative to it"));
}
