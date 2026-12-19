//! Evidence from one turn, before tool output is clipped or history compacted.

use super::*;
use crate::chat::code::{self, Unverified};
use std::path::{Path, PathBuf};

/// Cancellation flag for callers that manage their own presentation.
pub(crate) async fn turn(
    host: &Arc<dyn Host>,
    request: &TurnRequest,
    cancel: watch::Receiver<bool>,
) -> Result<bool, ChatError> {
    assessed_turn(host, request, cancel)
        .await
        .map(|end| end == Finish::Cancelled)
}

pub(crate) async fn assessed_turn(
    host: &Arc<dyn Host>,
    request: &TurnRequest,
    cancel: watch::Receiver<bool>,
) -> Result<Finish, ChatError> {
    let run = uuid::Uuid::new_v4().to_string();
    let outcome = traced_turn(host, request, cancel, &run).await;
    if let Ok(dir) = host.config_dir() {
        let ending = match &outcome {
            Ok(Finish::Verified) => "done",
            Ok(Finish::Cancelled) => "cancelled",
            Ok(Finish::Unverified(_)) => "unverified",
            Ok(Finish::Stopped) => "stopped",
            Err(_) => "error",
        };
        crate::chat::traces::end_run(&dir, &run, ending);
    }
    outcome
}

pub(super) fn finish(
    mut steps: TurnSteps<'_>,
    max_steps: usize,
    estimate_at_start: f64,
) -> Result<(Conversation, Finish), ChatError> {
    let evidence = std::mem::take(&mut steps.evidence);
    let stopped = steps.halted || steps.limit.is_some();
    let conversation = limits::finish(steps, max_steps, estimate_at_start)?;
    let finish = if stopped {
        Finish::Stopped
    } else {
        evidence.finish(&conversation)
    };
    Ok((conversation, finish))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Finish {
    Verified,
    Unverified(Unverified),
    Stopped,
    Cancelled,
}

#[derive(Default)]
pub(super) struct Evidence {
    tree: Option<(PathBuf, Option<String>)>,
    configured_test: Option<String>,
    last_test: Option<i64>,
}

impl Evidence {
    pub(super) fn start(dir: &Path, chat: &Conversation) -> Self {
        let Some(task) = code::task_of(dir, chat) else {
            return Self::default();
        };
        let configured_test = task.environment.config.and_then(|config| config.test);
        let tree = {
            let path = PathBuf::from(task.worktree);
            let before = code::capture(&path).ok();
            Some((path, before))
        };
        Self {
            tree,
            configured_test,
            last_test: None,
        }
    }

    pub(super) fn observe(&mut self, call: &ToolCall, output: &str) {
        if call.function.name.as_str() != "bash__run" {
            return;
        }
        let Some(command) = call
            .function
            .arguments
            .get("command")
            .and_then(Value::as_str)
        else {
            return;
        };
        if !test_command(command)
            && self.configured_test.as_deref().map(str::trim) != Some(command.trim())
        {
            return;
        }
        if let Ok(result) = serde_json::from_str::<Value>(output) {
            // A timed-out process may have no exit code; it cannot confirm an earlier pass.
            self.last_test = result["exit_code"].as_i64();
        }
    }

    pub(super) fn finish(self, chat: &Conversation) -> Finish {
        let answer = chat
            .messages
            .last()
            .filter(|m| matches!(m, Message::Assistant(_)))
            .map(context::message_text)
            .unwrap_or_default();
        let changed = self
            .tree
            .is_some_and(|(path, before)| before.is_none() || before != code::capture(&path).ok());
        classify(&answer, changed, self.last_test)
    }
}

pub(in crate::chat::turn) fn classify(
    answer: &str,
    changed: bool,
    last_test: Option<i64>,
) -> Finish {
    use Unverified::*;
    let text = answer.trim().to_lowercase();
    let reason = if text.is_empty() {
        Empty
    } else if pseudo_call(&text) {
        PseudoCall
    } else if announcement(&text) {
        Announcement
    } else if !changed {
        return Finish::Verified;
    } else {
        match last_test {
            Some(0) => return Finish::Verified,
            Some(_) => TestsFailed,
            None => NoTest,
        }
    };
    Finish::Unverified(reason)
}

fn announcement(text: &str) -> bool {
    let sentence = text.trim_end_matches(['.', ':', '…', '!']);
    !sentence.contains(['\n', '!', '?', ':'])
        && !sentence.contains(". ")
        && [
            "let me ",
            "i'll ",
            "i’ll ",
            "i will ",
            "i am going to ",
            "vou ",
            "deixa-me ",
            "voy a ",
            "je vais ",
            "ich werde ",
            "سأفحص",
            "سأتحقق",
        ]
        .iter()
        .any(|prefix| sentence.starts_with(prefix))
}

fn pseudo_call(text: &str) -> bool {
    let text = text
        .split_once('\n')
        .filter(|(line, _)| announcement(line.trim()))
        .map_or(text, |(_, rest)| rest.trim());
    let text = text
        .strip_prefix("```")
        .and_then(|s| s.strip_suffix("```"))
        .map_or(text, |s| {
            s.split_once('\n').map_or(s, |(_, body)| body).trim()
        });
    if [
        "[called tool",
        "<tool_call",
        "<function_call",
        "<function=",
        "<invoke ",
        "<|python_tag|>",
        "[tool_calls]",
        "tool_call:",
        "to=functions.",
    ]
    .iter()
    .any(|prefix| text.starts_with(prefix))
    {
        return true;
    }
    if let Ok(value) = serde_json::from_str::<Value>(text) {
        let call = value.as_array().and_then(|a| a.first()).unwrap_or(&value);
        return call.get("tool_calls").is_some()
            || call.get("tool_call").is_some()
            || call.get("function_call").is_some()
            || call.get("tool").is_some()
            || (call.get("name").is_some()
                && (call.get("arguments").is_some() || call.get("parameters").is_some()));
    }
    let Some((name, args)) = text.split_once(['(', '{']) else {
        return false;
    };
    let name = name.trim();
    (name.contains("__")
        || name.starts_with("functions.")
        || matches!(
            name,
            "read_file" | "write_file" | "edit_file" | "bash" | "run_code" | "shell" | "tool_call"
        ))
        && !name.contains(char::is_whitespace)
        && args.ends_with([')', '}'])
}

// Only a command with an attributable exit status counts. In particular `echo npm test`
// and `npm test || true` cannot supply a passing result.
fn test_command(command: &str) -> bool {
    let command = command.trim().rsplit("&&").next().unwrap_or_default();
    if command.contains([';', '|', '\n', '&']) {
        return false;
    }
    let mut words = command.split_whitespace().skip_while(|w| w.contains('='));
    let program = words
        .next()
        .unwrap_or_default()
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or_default();
    let args: Vec<_> = words.collect();
    match program {
        "pytest" | "pytest-3" | "jest" | "vitest" | "ctest" | "phpunit" | "rspec" => true,
        "python" | "python3" | "py" => args
            .windows(2)
            .any(|w| matches!(w, ["-m", "pytest" | "unittest"])),
        "node" => args.first() == Some(&"--test"),
        "npx" => matches!(args.first(), Some(&"jest" | &"vitest" | &"mocha")),
        "cargo" | "npm" | "pnpm" | "yarn" | "bun" | "go" | "dotnet" | "make" | "mvn" | "gradle"
        | "gradlew" | "deno" => matches!(
            args.as_slice(),
            ["test" | "t", ..] | ["run" | "nextest", "test", ..]
        ),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Unverified::*;

    #[test]
    fn final_answer_only() {
        for (text, reason) in [
            (" \n", Empty),
            ("Let me check the file:", Announcement),
            ("Vou verificar.", Announcement),
            ("<tool_call>bash</tool_call>", PseudoCall),
            ("read_file(path='src')", PseudoCall),
            (r#"{"name":"bash__run","arguments":{}}"#, PseudoCall),
        ] {
            assert_eq!(
                classify(text, true, Some(0)),
                Finish::Unverified(reason),
                "{text}"
            );
        }
        for text in [
            "The entry point is main.",
            "Let me check. It is empty.",
            "Example:\nread_file('src')",
        ] {
            assert_eq!(classify(text, false, None), Finish::Verified);
        }
    }

    #[test]
    fn a_code_task_uses_real_exits_and_only_this_turns_changes() {
        use rig_core::completion::message::{ToolFunction, ToolName};
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path();
        assert!(std::process::Command::new("git")
            .args(["init", "-q"])
            .current_dir(path)
            .status()
            .unwrap()
            .success());
        let mut chat = Conversation::new("chat".into(), None, None);
        chat.messages.push(Message::assistant("Done"));
        let before = code::capture(path).unwrap();
        let mut evidence = Evidence {
            tree: Some((path.into(), Some(before))),
            ..Default::default()
        };
        std::fs::write(path.join("new.rs"), "fn main() {}").unwrap();
        let call = |cmd: &str| {
            ToolCall::from_wire(
                "id",
                ToolFunction::new(
                    ToolName::new("bash__run").unwrap(),
                    serde_json::json!({"command":cmd}),
                ),
            )
        };
        evidence.observe(&call("cargo test"), r#"{"exit_code":0}"#);
        evidence.observe(&call("cargo test"), r#"{"exit_code":101}"#);
        evidence.observe(&call("git status"), r#"{"exit_code":0}"#);
        assert_eq!(evidence.finish(&chat), Finish::Unverified(TestsFailed));
        let review = Evidence {
            tree: Some((path.into(), Some(code::capture(path).unwrap()))),
            ..Default::default()
        };
        assert_eq!(review.finish(&chat), Finish::Verified);
    }

    #[test]
    fn only_the_last_test_exit_counts_for_edits() {
        assert_eq!(classify("Done", true, None), Finish::Unverified(NoTest));
        assert_eq!(
            classify("Done", true, Some(1)),
            Finish::Unverified(TestsFailed)
        );
        assert_eq!(classify("Done", true, Some(0)), Finish::Verified);
        for cmd in [
            "cargo test --workspace",
            "npm test",
            "python3 -B -m unittest",
            "cd app && pytest",
        ] {
            assert!(test_command(cmd));
        }
        for cmd in ["echo npm test", "cat tests.rs", "npm test || true"] {
            assert!(!test_command(cmd));
        }
    }
}
