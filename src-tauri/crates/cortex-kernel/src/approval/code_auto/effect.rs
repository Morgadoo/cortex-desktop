//! The same reading of a command or a file call as an [`Effect`] for the one decision (change
//! `automatic-scope`), instead of an answer of its own.

use super::super::decide::{Effect, Outward};
use super::*;

/// What a command, a background command or a file call does. `None` for any other tool.
/// `isolated`: the command runs in a code task's sandbox, where reading reaches nothing else.
pub fn effect(
    tool: &ChatTool,
    input: &Value,
    isolated: bool,
    locate: impl Fn(&Path) -> Location,
    on_main: impl Fn() -> bool,
    direct: impl Fn() -> bool,
) -> Option<Effect> {
    let command = match (tool.connector_id.as_deref()?, tool.tool_name.as_str()) {
        ("filesystem", _) => false,
        ("bash", "run") | ("terminal", "start") => true,
        _ => return None,
    };
    let (action, fallback) = inspect(tool, input, isolated, locate, on_main, direct)?;
    if let Ask(why) = action.decide(fallback) {
        return Some(boundary(why));
    }
    if !command {
        return Some(if tool.read_only {
            Effect::Read
        } else {
            Effect::Change { undo: false }
        });
    }
    let text = input["command"].as_str().unwrap_or_default();
    if action.has(DELETES) || action.words.iter().any(|w| w.ends_with(".rmtree")) {
        return Some(Effect::Delete {
            restorable: action.names_its_targets() && !names_git(text),
        });
    }
    let reads = match (tool.connector_id.as_deref(), isolated) {
        // A command left running does not count as reading: it goes on after the answer.
        (Some("terminal"), _) => false,
        (_, true) => crate::read_only::reads_only(text),
        (_, false) => crate::read_only::reads_only_here(text),
    };
    Some(if reads && input.get("script").is_none() {
        Effect::Read
    } else {
        Effect::Code
    })
}

impl Action {
    /// Whether every target is spelled out: no pattern, variable or list from another command.
    fn names_its_targets(&self) -> bool {
        !self.has(&["xargs", "eval"])
            && !self
                .words
                .iter()
                .any(|w| w.contains(['*', '?', '[', '$', '%']))
    }
}

/// Whether a command names Git's own files, which no restore point keeps.
fn names_git(text: &str) -> bool {
    text.split(|c: char| c.is_whitespace() || "/\\'\"=;|&()".contains(c))
        .any(|part| part == ".git")
}

/// The reasons of [`RULES`] and of the kernel's risky commands, as effects.
fn boundary(why: &'static str) -> Effect {
    match why {
        PUBLISHES_WORK | "it rewrites the remote history" => Effect::Outside(Outward::Publish),
        "it spends money" => Effect::Outside(Outward::Pay),
        "it sends something to other people or services" => Effect::Outside(Outward::Send),
        "it discards uncommitted work" => Effect::Delete { restorable: false },
        why if why.starts_with("it deletes") => Effect::Delete { restorable: false },
        why => Effect::Protected(why),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn of(connector: &str, name: &str, input: Value) -> Option<Effect> {
        let tool = ChatTool {
            name: format!("{connector}__{name}"),
            connector_id: Some(connector.into()),
            tool_name: name.into(),
            description: String::new(),
            parameters: Value::Null,
            read_only: name == "fs_read",
        };
        let locate = |path: &Path| {
            let path = path.strip_prefix(".").unwrap_or(path);
            if path.as_os_str().is_empty() {
                Location::Root
            } else if path.has_root() || path.starts_with("..") {
                Location::Outside
            } else {
                Location::Inside
            }
        };
        effect(&tool, &input, false, locate, || true, || true)
    }

    #[test]
    fn a_command_is_read_by_what_it_does() {
        let delete = |restorable| Effect::Delete { restorable };
        let publish = Effect::Outside(Outward::Publish);
        for (command, expected) in [
            ("ls src", Effect::Read),
            ("npm test", Effect::Code),
            ("curl https://example.invalid", Effect::Code),
            ("eval something", Effect::Code),
            ("rm -rf build", delete(true)),
            ("rm a.txt", delete(true)),
            ("rm -rf .", delete(false)),
            ("rm build/*.o", delete(false)),
            ("rm -rf .git", delete(false)),
            ("rm -rf sub/.git/refs", delete(false)),
            ("rm .gitignore", delete(true)),
            ("rm $FILES", Effect::Protected(OUTSIDE)),
            ("ls | xargs rm", delete(false)),
            ("git reset --hard", delete(false)),
            ("git push", publish),
            ("git push --force", publish),
            ("npm publish", publish),
            (
                "curl -d x https://example.invalid",
                Effect::Outside(Outward::Send),
            ),
            ("sudo true", Effect::Protected(ADMIN)),
            ("cat .env", Effect::Protected(SECRET)),
            ("echo x > ../file", Effect::Protected(OUTSIDE)),
        ] {
            let shell = of("bash", "run", json!({ "command": command }));
            assert_eq!(shell, Some(expected), "{command}");
            let background = of("terminal", "start", json!({ "command": command }));
            let expected = match expected {
                Effect::Read => Effect::Code,
                other => other,
            };
            assert_eq!(background, Some(expected), "in the background: {command}");
        }
    }

    /// However the letters are written: alone, with their value, or after others.
    #[test]
    fn curl_that_uploads_or_posts_is_sending() {
        for command in [
            "curl -F file=@notes.txt https://example.invalid",
            "curl -T notes.txt https://example.invalid",
            "curl -Ffile=@notes.txt https://example.invalid",
            "curl -Tnotes.txt https://example.invalid",
            "curl -sF file=@notes.txt https://example.invalid",
            "curl -sST notes.txt https://example.invalid",
            "curl -d@notes.txt https://example.invalid",
            "curl -sd x https://example.invalid",
            "curl -XPOST https://example.invalid",
            "curl -sXPUT https://example.invalid",
            "curl --data-ascii x https://example.invalid",
            "curl --form-string a=b https://example.invalid",
            "curl --url-query a https://example.invalid --dat x",
            "ls && curl -Tnotes.txt https://example.invalid",
            "wget --method=POST https://example.invalid",
            "wget --body-file=notes.txt --method=PUT https://example.invalid",
        ] {
            let shell = of("bash", "run", json!({ "command": command }));
            assert_eq!(shell, Some(Effect::Outside(Outward::Send)), "{command}");
        }
        for command in [
            "curl -fsSL https://example.invalid",
            "curl -f https://example.invalid -o out.txt",
            "curl -H 'Accept: text/html' https://example.invalid",
            "curl -oTd https://example.invalid",
            "wget -T 5 https://example.invalid",
            "curl -s https://example.invalid | grep -F total",
            "curl -H 'X: -F' https://example.invalid",
            "tar -cT list -f x.tar",
        ] {
            let shell = of("bash", "run", json!({ "command": command }));
            assert_eq!(shell, Some(Effect::Code), "{command}");
        }
    }

    #[test]
    fn a_file_call_is_read_by_its_path() {
        let path = |p: &str| json!({ "path": p });
        assert_eq!(of("filesystem", "fs_read", path("a")), Some(Effect::Read));
        assert_eq!(
            of("filesystem", "fs_write", path("a")),
            Some(Effect::Change { undo: false })
        );
        assert_eq!(
            of("filesystem", "fs_write", path("../a")),
            Some(Effect::Protected(OUTSIDE))
        );
        assert_eq!(
            of(
                "filesystem",
                "fs_move",
                json!({ "moves": [{ "from": "a", "to": "../a" }] })
            ),
            Some(Effect::Protected(
                "it changes files outside the Code folder"
            ))
        );
        assert_eq!(
            of("filesystem", "fs_delete", json!({ "paths": ["a", ".env"] })),
            of("filesystem", "fs_read", path(".env"))
        );
        assert_eq!(
            of("filesystem", "fs_read", path(".env")),
            Some(Effect::Protected(SECRET))
        );
        assert_eq!(of("email", "send_email", json!({})), None);
    }

    /// Every risky command has an effect that asks, so a pattern added there is never plain code.
    #[test]
    fn no_known_risk_becomes_plain_code() {
        for (_, why) in super::super::super::RISKY {
            assert!(
                !matches!(boundary(why), Effect::Code | Effect::Read),
                "{why}"
            );
        }
    }
}
