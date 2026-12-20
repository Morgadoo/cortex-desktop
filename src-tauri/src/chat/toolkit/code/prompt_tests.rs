//! The coding session's prompt (change `dogfood-fixes-1`).

use super::*;

#[test]
fn only_managed_tasks_require_checks_and_a_commit() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    std::fs::write(dir.join("package.json"), r#"{"scripts":{"lint":"eslint"}}"#).unwrap();
    std::fs::write(dir.join("Cargo.toml"), "").unwrap();
    let task = session_prompt(dir.to_str().unwrap(), true);
    for hint in [
        "npm run lint",
        "cargo test",
        "CONTRIBUTING.md",
        "terminal_read",
        "git commit",
        "task branch",
    ] {
        assert!(task.contains(hint), "{hint}");
    }
    assert!(!task.contains("npm run build"));
    assert!(!prompt(dir.to_str().unwrap()).contains("task branch"));
}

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

/// Change `harness-uplift-1`: the session is told how the project's tests usually run, from
/// the files at its root, unless its `cortex.json` already names the command.
#[test]
fn the_prompt_names_the_usual_test_command() {
    let dir = tempfile::tempdir().unwrap();
    let said = |dir: &std::path::Path| prompt(dir.to_str().unwrap());
    assert!(!said(dir.path()).contains("suggest the tests run"));
    std::fs::write(dir.path().join("go.mod"), "module x\n").unwrap();
    assert!(said(dir.path()).contains("suggest the tests run with `go test ./...`"));
    let node = tempfile::tempdir().unwrap();
    std::fs::write(node.path().join("package.json"), "{\"name\":\"x\"}").unwrap();
    assert!(
        !said(node.path()).contains("suggest the tests run"),
        "no test script"
    );
    std::fs::write(
        node.path().join("package.json"),
        "{\"scripts\":{\"test\":\"vitest run\"}}",
    )
    .unwrap();
    std::fs::write(node.path().join("pnpm-lock.yaml"), "").unwrap();
    assert!(said(node.path()).contains("with `pnpm test`"));
    let python = tempfile::tempdir().unwrap();
    std::fs::write(python.path().join("pyproject.toml"), "[project]\n").unwrap();
    assert!(said(python.path()).contains("with `python -m pytest`"));
}
