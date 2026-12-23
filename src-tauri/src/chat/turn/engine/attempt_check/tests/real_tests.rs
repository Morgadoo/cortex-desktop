//! The check through the real Shell connector and sandbox, with the commands projects use
//! (`npm test`, `cargo test`), in Automatic: no card, offline, and what is said when the
//! packages are not there. Each test says so and stops where a program or the sandbox is
//! missing.

use super::*;
use crate::tools::connectors::bash::BashConnector;
use crate::tools::registry::ApprovalDecision;

/// The turn's end, the result and the cards asked for a project with `files` checked by
/// `command`, whose assistant runs `edit`. `None` where it cannot run.
async fn real(
    program: &str,
    files: &[(&str, &str)],
    command: &str,
    edit: &str,
) -> Option<(AttemptCheck, usize, String)> {
    if crate::chat::sandbox::find_program(program).is_none() {
        eprintln!("skipped: no {program} here");
        return None;
    }
    let config = json!({ "test": command }).to_string();
    let mut files = files.to_vec();
    files.push(("cortex.json", &config));
    let f = Fixture::with_files(&files, vec![])?;
    let cache = tempfile::tempdir().unwrap();
    f.host
        .registry
        .register(BashConnector::for_tests(f.host.dir.path(), cache.path()));
    // Any card would stop the call.
    *f.host.answer.lock().unwrap() = ApprovalDecision::Deny;
    f.model(vec![
        calls("bash__run", json!({ "command": edit })),
        says(DONE),
        // Asked only after a failure.
        says("There is nothing I can fix."),
    ]);
    f.run().await;
    let check = f.check().expect("a result");
    let output = f
        .output(&check)
        .map(|path| crate::chat::at_rest::read_to_string(path).unwrap());
    let cards = f.host.approvals.lock().unwrap().len();
    Some((check, cards, output.unwrap_or_default()))
}

const NODE: &[(&str, &str)] = &[
    (
        "package.json",
        r#"{"name":"n","scripts":{"test":"node --test"}}"#,
    ),
    ("sum.js", "module.exports = (a, b) => a - b;\n"),
    (
        "sum.test.js",
        "const t = require('node:test');\nconst sum = require('./sum.js');\n\
         t('adds', () => require('node:assert').equal(sum(2, 3), 5));\n",
    ),
];

#[tokio::test]
async fn npm_test_runs_in_automatic_without_a_card() {
    for (edit, expected) in [
        ("sed -i 's/a - b/a + b/' sum.js", CheckOutcome::Passed),
        ("sed -i 's/a - b/a * b/' sum.js", CheckOutcome::Failed),
    ] {
        let Some((check, cards, output)) = real("npm", NODE, "npm test", edit).await else {
            return;
        };
        assert_eq!((check.outcome, cards), (expected, 0), "{output}");
    }
}

#[tokio::test]
async fn npm_test_without_its_packages_is_not_a_failed_test() {
    let files = [
        (
            "package.json",
            r#"{"name":"n","scripts":{"test":"some-runner"}}"#,
        ),
        ("a.js", "1\n"),
    ];
    let Some((check, cards, output)) = real("npm", &files, "npm test", "echo 2 > a.js").await
    else {
        return;
    };
    assert_eq!(
        (check.outcome, cards),
        (CheckOutcome::NotFound, 0),
        "{output}"
    );
    assert_eq!(check.exit_code, Some(127), "{output}");
}

const MANIFEST: &str = "[package]\nname = \"c\"\nversion = \"0.1.0\"\nedition = \"2021\"\n";
const LIB: &str = "pub fn sum(a: i32, b: i32) -> i32 { a - b }\n\
     #[cfg(test)]\nmod tests { #[test] fn adds() { assert_eq!(super::sum(2, 3), 5); } }\n";

#[tokio::test]
async fn cargo_test_runs_in_automatic_without_a_card() {
    let files = [
        ("Cargo.toml", MANIFEST),
        (".gitignore", "target\nCargo.lock\n"),
        ("src/lib.rs", LIB),
    ];
    for (edit, expected) in [
        ("sed -i 's/a - b/a + b/' src/lib.rs", CheckOutcome::Passed),
        ("sed -i 's/a - b/a * b/' src/lib.rs", CheckOutcome::Failed),
    ] {
        let Some((check, cards, output)) = real("cargo", &files, "cargo test", edit).await else {
            return;
        };
        assert_eq!((check.outcome, cards), (expected, 0), "{output}");
    }
}

#[tokio::test]
async fn cargo_test_without_its_packages_is_not_a_failed_test() {
    let manifest = format!("{MANIFEST}[dependencies]\nno-such-package-here = \"1\"\n");
    let files = [
        ("Cargo.toml", manifest.as_str()),
        (".gitignore", "target\nCargo.lock\n"),
        ("src/lib.rs", LIB),
    ];
    let edit = "sed -i 's/a - b/a + b/' src/lib.rs";
    let Some((check, cards, output)) = real("cargo", &files, "cargo test", edit).await else {
        return;
    };
    assert_eq!(
        (check.outcome, cards),
        (CheckOutcome::NotFound, 0),
        "{output}"
    );
}
