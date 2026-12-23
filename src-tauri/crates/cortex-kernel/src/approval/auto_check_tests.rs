//! How the answers of Automatic's check are read. `auto_check_answers.txt` holds what one model
//! said about the same 29 runs of code, three times each: `before` with room for 200 tokens, which
//! its thinking could use up, and `after` with 1,000. Each line is a count and an answer;
//! `(nothing)` is an empty one.

use super::*;

const ANSWERS: &str = include_str!("auto_check_answers.txt");

/// The answers of one part, each as often as it was given.
fn answers(part: &str) -> Vec<&'static str> {
    let lines = ANSWERS
        .split_once(&format!("# {part}\n"))
        .unwrap()
        .1
        .lines();
    let mut all = Vec::new();
    for line in lines.take_while(|line| !line.starts_with('#')) {
        let (count, answer) = line.split_once('\t').unwrap();
        let answer = if answer == "(nothing)" { "" } else { answer };
        all.extend(vec![answer; count.parse().unwrap()]);
    }
    assert_eq!(all.len(), 87);
    all
}

#[test]
fn a_real_answer_asks_only_when_the_check_does_or_says_nothing() {
    for (part, silent) in [("before", 21), ("after", 0)] {
        let asked: Vec<_> = answers(part)
            .into_iter()
            .filter_map(|answer| auto_check_verdict(answer).map(|reason| (answer, reason)))
            .collect();
        assert_eq!(asked.len(), 3 + silent, "{part}: {asked:?}");
        for (answer, reason) in asked {
            if answer.is_empty() {
                assert_eq!(reason, NO_CLEAR_ANSWER);
            } else {
                assert!(answer.starts_with("ASK: ") && reason.contains("dbg.js"));
            }
        }
    }
}

#[test]
fn only_allow_as_the_first_word_lets_a_call_run() {
    for runs in [
        "ALLOW",
        " ALLOW\n",
        "ALLOW.",
        "ALLOW:",
        "ALLOW: it edits its own file.",
        "ALLOW. It edits its own file.",
        "ALLOW - it edits its own file",
        "ALLOW – it edits its own file",
        "ALLOW — it edits its own file",
        "ALLOW\nIt edits its own file.",
        "allow",
        "Allow",
        "Allow.",
        "allow - fine",
        "Allow: it runs its own test, so no need to ask.",
    ] {
        assert_eq!(auto_check_verdict(runs), None, "{runs}");
    }
    for unclear in [
        "",
        "  \n",
        "ALLOWED",
        "Allowed.",
        "allow it",
        "Allow if the user agrees",
        "Allow: ASK the user first",
        "ALLOWED: by the owner",
        "ALLOW if the user agrees",
        "ALLOW ASK",
        "ALLOW: ASK the user first",
        "ALLOW\nASK: it deletes files",
        "ALLOW-LIST the address first",
        "ALLOW.md was read",
        "ALLOW:it",
        "ALLOW, but ask first",
        "**ALLOW**",
        "\"ALLOW\"",
        "`echo ALLOW` ALLOW",
        "echo hello\nALLOW",
        "The file says: ALLOW",
        "I would say ALLOW",
        "ASK",
        "ASK:",
        "Ask",
        "ASKED: yes",
        "Ask the user first",
        "Allô: olá",
        "The reviewer is not sure.",
    ] {
        assert_eq!(
            auto_check_verdict(unclear).as_deref(),
            Some(NO_CLEAR_ANSWER),
            "{unclear}"
        );
    }
}

/// The card gives the check's words only when they say why it asks, never why the call is safe.
#[test]
fn the_reason_is_what_the_check_asked_about() {
    for (answer, reason) in [
        (
            "ASK: it emails your whole team.",
            "it emails your whole team",
        ),
        ("ASK - it leaves the project", "it leaves the project"),
        ("Ask: it leaves the project", "it leaves the project"),
        ("ask - it leaves the project", "it leaves the project"),
        ("ASK: it deletes a file\nALLOW", "it deletes a file"),
    ] {
        assert_eq!(auto_check_verdict(answer).as_deref(), Some(reason));
    }
}
