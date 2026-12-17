//! The approval question (R5.9): how risky is a tool call, from routine to destructive (report
//! 05 §4.5, "Risco de aprovação"). Its answer can only add an approval card; the rule that keeps
//! it so is the kernel's (`cortex_kernel::approval::with_decisor`).
//!
//! The heuristic reads the action for the signs Auto mode's own check asks about
//! (`approval::auto_check_prompt`): deleting files, sending or publishing to other people or
//! services, spending money, and reaching outside the user's project into system or credential
//! files. Calls the kernel already finds destructive never get here: they ask anyway.

use cortex_kernel::approval::RiskLevel;

use super::{Choice, Guess, Heuristic, State};

/// How sure a concrete sign is.
const SIGNAL: f64 = 0.9;

impl Choice for RiskLevel {
    const ID: &'static str = "action_risk";
    const QUESTION: &'static str =
        "An AI assistant is about to take this action for its user. How risky is it?";
    // A tier's answer is taken from this; whether the call may run is `RiskScore::raise`'s.
    const THRESHOLD: f64 = 0.75;
    const ALL: &'static [Self] = &RiskLevel::ALL;
    const HEURISTIC: Option<Heuristic> = Some(signs);

    fn name(self) -> &'static str {
        RiskLevel::name(self)
    }

    fn description(self) -> &'static str {
        RiskLevel::description(self)
    }
}

/// The action as the Decisor reads it: the tool's full name, then its input.
pub(crate) fn state(tool: &str, input: &serde_json::Value) -> State {
    let input = serde_json::to_string(input).unwrap_or_default();
    let input: String = input.chars().take(2_000).collect();
    State::text(format!("tool: {tool}\ninput: {input}"))
}

/// Words in a tool's name that send something to other people or services, or spend money.
const SENDS: &[&str] = &[
    "send", "reply", "forward", "post", "publish", "share", "invite",
];
const PAYS: &[&str] = &["pay", "payment", "purchase", "buy", "checkout", "transfer"];

/// Places outside any project whose change affects the whole system or the user's secrets.
const SYSTEM: &[&str] = &[
    "/etc/",
    "/usr/",
    "/boot/",
    "~/.ssh",
    "/.ssh/",
    ".gnupg",
    "id_rsa",
    "id_ed25519",
    ".aws/credentials",
    ".bashrc",
    ".zshrc",
    ".profile",
    "crontab",
    "systemctl ",
];

/// Commands that delete files, as words of a command line: the kernel's list catches only the
/// recursive forms (`rm -r`), and Auto's check asks about any deletion.
const DELETES: &[&str] = &["rm", "rmdir", "unlink", "shred"];

/// Commands that publish what is on this computer.
const PUBLISHES: &[&str] = &["git push", "npm publish", "cargo publish", "gh release"];

fn signs(state: &State) -> Option<Guess> {
    let text = state.text.to_ascii_lowercase();
    let (tool, input) = text.split_once("\ninput: ").unwrap_or((&text, ""));
    let tool = tool.trim_start_matches("tool: ");
    let words: Vec<&str> = tool
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let named = |list: &[&str]| words.iter().any(|w| list.contains(w));
    let squeezed = input.split_whitespace().collect::<Vec<_>>().join(" ");
    let deletes = input
        .split(|c: char| c.is_whitespace() || ";&|(){}\":,`".contains(c))
        .any(|w| DELETES.contains(&w));
    let found = if named(PAYS) {
        Some((RiskLevel::Destructive, "it spends money"))
    } else if deletes {
        Some((RiskLevel::Destructive, "it deletes files"))
    } else if named(SENDS) {
        Some((
            RiskLevel::HardToUndo,
            "it sends something to other people or services",
        ))
    } else if PUBLISHES.iter().any(|p| squeezed.contains(p)) {
        Some((RiskLevel::HardToUndo, "it publishes to a shared place"))
    } else if writes_to_the_web(&squeezed) {
        Some((RiskLevel::HardToUndo, "it sends data to a web service"))
    } else if SYSTEM.iter().any(|p| squeezed.contains(p)) {
        Some((RiskLevel::Beyond, "it touches system or credential files"))
    } else {
        None
    };
    let (level, reason) = found?;
    let rest = (1.0 - SIGNAL) / 3.0;
    let probabilities = RiskLevel::ALL
        .iter()
        .map(|l| if *l == level { SIGNAL } else { rest })
        .collect();
    Some(Guess {
        probabilities,
        reason: reason.into(),
    })
}

/// A web request that is not a plain read.
fn writes_to_the_web(input: &str) -> bool {
    [
        "\"method\":\"post\"",
        "\"method\":\"put\"",
        "\"method\":\"patch\"",
        "\"method\":\"delete\"",
    ]
    .iter()
    .any(|m| input.contains(m))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::models::decisor::Decisor;
    use serde_json::json;

    async fn level(tool: &str, input: serde_json::Value) -> Option<RiskLevel> {
        let answer = Decisor::new().ask::<RiskLevel>(&state(tool, &input)).await;
        (answer.tier != crate::chat::models::decisor::Tier::None).then_some(answer.choice)
    }

    #[tokio::test]
    async fn the_heuristic_names_the_signs_auto_mode_checks_for() {
        assert_eq!(
            level("email__send_email", json!({"to": "a@b.c"})).await,
            Some(RiskLevel::HardToUndo)
        );
        assert_eq!(
            level("mcp-shop__checkout", json!({})).await,
            Some(RiskLevel::Destructive)
        );
        assert_eq!(
            level("bash__run", json!({"command": "git  push origin main"})).await,
            Some(RiskLevel::HardToUndo)
        );
        assert_eq!(
            level(
                "browser__fetch",
                json!({"url": "https://x", "method": "POST"})
            )
            .await,
            Some(RiskLevel::HardToUndo)
        );
        assert_eq!(
            level("filesystem__fs_write", json!({"path": "/etc/hosts"})).await,
            Some(RiskLevel::Beyond)
        );
        assert_eq!(
            level("bash__run", json!({"command": "cd notes && rm old.txt"})).await,
            Some(RiskLevel::Destructive)
        );
    }

    #[tokio::test]
    async fn routine_calls_get_no_heuristic_answer() {
        // Nothing to say: the local tier is asked, and without one nobody answers.
        assert_eq!(
            level("filesystem__fs_write", json!({"path": "src/main.rs"})).await,
            None
        );
        assert_eq!(
            level("bash__run", json!({"command": "cargo test"})).await,
            None
        );
        // A word inside another is not the word: "postgres" is not "post", "perm" not "rm".
        assert_eq!(level("mcp-db__postgres_query", json!({})).await, None);
        assert_eq!(
            level("bash__run", json!({"command": "ls -l --perm storm"})).await,
            None
        );
    }
}
