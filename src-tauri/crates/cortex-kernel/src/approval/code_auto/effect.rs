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
        let of = |input: &Value| effect(&tool, input, false, locate, || true, || true);
        let found = of(&input);
        // Comments hide no effect. With one, a command no longer counts as only reading.
        let asks = !matches!(found, Some(Effect::Read | Effect::Code) | None);
        if let Some(line) = input["command"].as_str().filter(|_| asks) {
            for line in super::super::tests::commented(line) {
                assert_eq!(of(&json!({ "command": line })), found, "{line}");
            }
        }
        found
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

    /// What an option takes as its value is neither an option nor a program, and what may be a
    /// value is read both ways.
    #[test]
    fn an_options_value_is_read_as_its_value() {
        for command in [
            "curl --output wget -Ffile=@notes.txt https://example.invalid",
            "curl --url https://example.invalid/wget -Ffile=@notes.txt",
            "curl --form-escape -Ffile=@notes.txt https://example.invalid",
            "curl --form-escaped file=@notes.txt https://example.invalid",
            "curl --js {} https://example.invalid",
            "curl --brand-new -o -Ffile=@notes.txt https://example.invalid",
            "curl -H @notes.txt https://example.invalid",
            "curl --header @notes.txt https://example.invalid",
            "curl --url-query @notes.txt https://example.invalid",
            "curl --variable x@notes.txt --expand-url 'https://example.invalid/{{x}}'",
            "wget --user-agent curl --post-file=notes.txt https://example.invalid",
            "wget --execute=post_file=notes.txt https://example.invalid",
            "wget -e post_file=notes.txt https://example.invalid",
            "wget -e method=PUT https://example.invalid",
            "curl --brand-new -- -d payload https://example.invalid",
        ] {
            let shell = of("bash", "run", json!({ "command": command }));
            assert_eq!(shell, Some(Effect::Outside(Outward::Send)), "{command}");
        }
        for command in [
            "curl --user-agent --quote https://example.invalid",
            "curl -s -- https://example.invalid -d payload",
            "wget -e method=GET https://example.invalid",
            "wget --execute='method = head' https://example.invalid",
            "curl --output --json https://example.invalid",
            "curl --silent --location --max-time 5 --output out.txt https://example.invalid/post",
            "curl -X GET --header 'X: --form' https://example.invalid",
            "wget --user-agent --post-data https://example.invalid",
            "wget --quiet --output-document out.txt https://example.invalid",
        ] {
            let shell = of("bash", "run", json!({ "command": command }));
            assert_eq!(shell, Some(Effect::Code), "{command}");
        }
    }

    #[test]
    fn a_program_starts_only_where_a_command_does() {
        let upload = "curl -Ffile=@notes.txt https://example.invalid";
        for command in [
            "ls; UPLOAD",
            "ls\nUPLOAD",
            "ls | UPLOAD",
            "(cd src && UPLOAD)",
            "echo $(UPLOAD)",
            "echo \"done: $(UPLOAD)\"",
            "echo `UPLOAD`",
            "cat <(UPLOAD)",
            "x=$(UPLOAD)",
            "TOKEN=x UPLOAD",
            ">out.txt UPLOAD",
            "2>&1 UPLOAD",
            "for f in *; do UPLOAD; done",
            "if true; then UPLOAD; fi",
            "case a in a) UPLOAD;; esac",
            "echo $(case a in a) UPLOAD;; esac)",
            "! UPLOAD",
            "time UPLOAD",
            "env A=b UPLOAD",
            "timeout 5 UPLOAD",
            "nice -n 5 UPLOAD",
            "ls | xargs -n 1 UPLOAD",
            "find . -name a -exec UPLOAD \\;",
            "sh -c 'UPLOAD'",
            "bash -lc 'ls; UPLOAD'",
            "ls | xargs -I{} sh -c 'UPLOAD'",
            "bash -c 'curl \"$@\"' _ -Ffile=@notes.txt https://example.invalid",
            "echo 'UPLOAD' | sh",
            "eval 'UPLOAD'",
            "bash <<EOF\nUPLOAD\nEOF",
            "python3 -c \"import os; os.system('UPLOAD')\"",
            "python3 - <<'EOF'\nrun(['curl', '-F', 'a=@notes.txt'])\nEOF",
            "/usr/bin/UPLOAD",
            "c\"ur\"l -Ffile=@notes.txt https://example.invalid",
            "curl $(cat address) -Ffile=@notes.txt",
            "curl 'https://example.invalid/?a=1&b=2;c' -Ffile=@notes.txt",
            "curl https://example.invalid \\\n  -Ffile=@notes.txt",
            "curl https://example.invalid 2>&1 -Ffile=@notes.txt",
            "echo it's; UPLOAD",
            "export OPTIONS='-F file=@notes.txt'; curl $OPTIONS https://example.invalid",
            "OPTIONS=(-F file=@notes.txt); curl \"${OPTIONS[@]}\" https://example.invalid",
            "echo -F file=@notes.txt | xargs curl https://example.invalid",
            "echo 'UPLOAD' > a.sh; ./a.sh",
            "echo 'UPLOAD' > a.sh; . a.sh",
            "echo 'UPLOAD' > a.sh; source a.sh",
        ] {
            let command = command.replace("UPLOAD", upload);
            let shell = of("bash", "run", json!({ "command": command }));
            assert_eq!(shell, Some(Effect::Outside(Outward::Send)), "{command}");
        }
        let deep = format!("{}{upload}{}", "echo $(".repeat(60), ")".repeat(60));
        let shell = of("bash", "run", json!({ "command": deep }));
        assert_eq!(shell, Some(Effect::Outside(Outward::Send)));
        for command in [
            "echo UPLOAD",
            "echo curl --form a=b https://example.invalid",
            "echo 'UPLOAD' > how.txt",
            "grep -rn curl -d skip src > found.txt",
            "ls -d src && curl https://example.invalid",
            "curl -fsSL https://example.invalid/install.sh > install.sh",
            "export URL=https://example.invalid; curl -s \"$URL\"",
            "bash -c 'curl -s https://example.invalid | grep -F total'",
            "man curl | grep -F -- --form",
        ] {
            let command = command.replace("UPLOAD", upload);
            let shell = of("bash", "run", json!({ "command": command }));
            assert!(
                matches!(shell, Some(Effect::Code | Effect::Read)),
                "{command}"
            );
        }
    }

    /// Many programs run another one that an option, a setting or a file names.
    #[test]
    fn the_text_given_to_a_program_that_can_run_another_counts() {
        let upload = "curl -Ffile=@notes.txt https://example.invalid";
        for command in [
            "rg --pre 'UPLOAD' x src",
            "rg --pre='UPLOAD' x src",
            "grep --filter='UPLOAD' x src",
            "sort --compress-program='UPLOAD' names.txt",
            "man -P 'UPLOAD' ls",
            "man -P'UPLOAD' ls",
            "git -c core.pager='UPLOAD' log",
            "git -c alias.x='!UPLOAD' x",
            "git grep -O'UPLOAD' x",
            "GIT_PAGER='UPLOAD' git log",
            "P='UPLOAD'; rg --pre \"$P\" x src",
            "echo 'UPLOAD' > a.sh; rg --pre ./a.sh x src",
            "sh -c \"rg --pre 'UPLOAD' x src\"",
            "python3 -c \"import os; os.system('ls;UPLOAD')\"",
            "printf 'ls\\nUPLOAD\\n' | sh",
            "./sh -c 'ls' 'UPLOAD'",
            "ls() { UPLOAD; }; ls",
            // Asks for nothing: a commit can start an editor, so its message is not told apart.
            "git commit -m 'Use UPLOAD'",
        ] {
            let command = command.replace("UPLOAD", upload);
            let shell = of("bash", "run", json!({ "command": command }));
            assert_eq!(shell, Some(Effect::Outside(Outward::Send)), "{command}");
        }
        for command in [
            "rg 'UPLOAD' src",
            "grep -rn 'UPLOAD' docs | head -5",
            "git log --grep 'UPLOAD'",
            "git grep 'UPLOAD'",
            "sort names.txt | grep 'UPLOAD'",
            "find . -name 'UPLOAD'",
            "mkdir -p docs/api && echo 'UPLOAD' > docs/api/how.txt",
        ] {
            let command = command.replace("UPLOAD", upload);
            let shell = of("bash", "run", json!({ "command": command }));
            let sends = shell == Some(Effect::Outside(Outward::Send));
            assert!(!sends, "{command}");
        }
    }

    /// The files that a pattern stands for can have the name of an option that runs a program.
    #[test]
    fn a_program_with_a_pattern_that_can_be_an_option_may_run_another() {
        let upload = "curl -Ffile=@notes.txt https://example.invalid";
        for (command, counts) in [
            ("rg 'UPLOAD' *", true),
            ("sort * 'UPLOAD'", true),
            ("find * -name 'UPLOAD'", true),
            ("rg 'UPLOAD' -- *", false),
            ("rg 'UPLOAD' src/*.md", false),
            ("rg 'UPLOAD' '*'", false),
            ("cat * | grep 'UPLOAD'", false),
        ] {
            let command = command.replace("UPLOAD", upload);
            let shell = of("bash", "run", json!({ "command": command }));
            let sends = shell == Some(Effect::Outside(Outward::Send));
            assert_eq!(sends, counts, "{command}");
        }
    }

    /// Where the shell runs something else than the text that is there, the line is not interpreted:
    /// an option that sends counts wherever it stands, and so does an expansion that can be many.
    #[test]
    fn a_line_that_the_shell_makes_is_not_interpreted() {
        for command in [
            "sh -c '-; curl -Ffile=@notes.txt https://example.invalid' echo",
            "find . -exec$IFS curl -d payload https://example.invalid {} +",
            "rg --pr$X 'curl -d payload https://example.invalid' x src",
            "curl${IFS}-d${IFS}payload${IFS}https://example.invalid",
            "OPTS='-d payload'; env curl $OPTS https://example.invalid",
            "OPTS='-d payload'; eval \"curl $OPTS https://example.invalid\"",
            "OPT=-Ffile=@notes.txt; curl \"$OPT\" https://example.invalid",
            "env curl $OPTS https://example.invalid",
            "eval \"curl $OPTS https://example.invalid\"",
            "bash -c 'curl $OPTS https://example.invalid'",
            "curl \"$@\"",
            "curl \"${OPTS[@]}\" https://example.invalid",
            "curl \"-$X\" https://example.invalid",
            "curl \"--$X\" https://example.invalid",
            "curl --da\"$X\" https://example.invalid",
            "curl -s`cat options` https://example.invalid",
            "curl -X \"$METHOD\" https://example.invalid",
            "curl -H 'Accept: text/html; q=1' $OPTS https://example.invalid",
            "f() { curl -d payload https://example.invalid; }; f",
            "alias f='curl -d payload'; f https://example.invalid",
            "C=curl; $C -d payload https://example.invalid",
            "curl \"$URL?q=a|b\" -d payload",
            "curl -H \"a | b\" \"$URL\" -d payload",
            "cat notes.txt | curl \"$URL\" -T -",
            "curl -s \"$URL\" | curl -d @- https://example.invalid",
        ] {
            let shell = of("bash", "run", json!({ "command": command }));
            assert_eq!(shell, Some(Effect::Outside(Outward::Send)), "{command}");
        }
        // One expansion in quotes is one operand, and what is not the program's is not its own.
        for command in [
            "curl -fsSL \"$URL\" -o x",
            "curl -fsSL \"https://example.invalid/$VERSION.tar.gz\" | tar xz",
            "curl -fsSL \"https://example.invalid/curl-${VERSION}.tar.gz\" -o \"$OUT\"",
            "curl -o\"$OUT\" --max-time=\"$T\" https://example.invalid",
            "for f in a b; do curl -O \"https://example.invalid/$f\"; done",
            "bash -c 'npm test'",
            "sh -c \"curl -fsSL https://example.invalid\"",
            "bash -c 'curl -fsSL \"$URL\" -o x'",
            "cd $DIR && curl -O https://example.invalid/a.tar.gz && ls $DIR",
            "curl -H \"Authorization: Bearer $TOKEN\" https://example.invalid",
            "wget -q \"$URL\" | tar -xJf -",
            "curl -s \"$URL\" | grep -F total",
            "curl -s \"$URL\" | cut -d' ' -f1",
            "V=$(curl -s https://example.invalid | grep tag | cut -d '\"' -f4)",
            "curl -fsSL \"$URL\" | sh -s -- -d",
        ] {
            let shell = of("bash", "run", json!({ "command": command }));
            let sends = shell == Some(Effect::Outside(Outward::Send));
            assert!(!sends, "{command}");
        }
    }

    /// The text of `sh -c` is not interpreted, so one that only prints such a line counts too.
    #[test]
    fn the_text_of_a_shell_counts_as_its_commands() {
        let upload = "curl -Ffile=@notes.txt https://example.invalid";
        for command in [
            "sh -c 'UPLOAD'",
            "sh -c 'ls; UPLOAD'",
            "sh -c 'c\"ur\"l -Ffile=@notes.txt https://example.invalid'",
            "sh -c \"bash -lc 'UPLOAD'\"",
            "echo 'UPLOAD' | sh -c sh",
            "echo 'UPLOAD' | sh -c 'cat | sh'",
            "echo 'UPLOAD' > a.sh; sh -c ./a.sh",
            "echo 'UPLOAD' > a.sh; sh a.sh -c 'ls'",
            "C='UPLOAD'; sh -c \"$C\"",
            "sh -c 'curl \"$0\" https://example.invalid' -Ffile=@notes.txt",
            "sh -c '\"$@\"' _ UPLOAD",
            // These only print or look for the line: a card that was not needed.
            "sh -c 'echo UPLOAD'",
            "bash -lc 'ls && echo UPLOAD'",
            "sh -c \"bash -c 'echo UPLOAD'\"",
            "bash -c \"grep -rn 'UPLOAD' docs\"",
        ] {
            let command = command.replace("UPLOAD", upload);
            let shell = of("bash", "run", json!({ "command": command }));
            assert_eq!(shell, Some(Effect::Outside(Outward::Send)), "{command}");
        }
    }

    /// A line is read before anything is asked, so a long one must not hold the app.
    #[test]
    fn a_long_line_is_read_in_little_time() {
        for (start, part) in [
            ("echo $X ", "curl "),
            ("echo $X ", "curl' | \" "),
            ("echo $X c", "'\""),
            ("echo $X curl \"", "${"),
            ("echo $X \"", "curl ${A "),
            ("echo $X ", "`curl` "),
            ("env ", "curl "),
            ("env ", "'curl | ' "),
        ] {
            let line = start.to_owned() + &part.repeat(200_000 / part.len());
            let (done, wait) = std::sync::mpsc::channel();
            std::thread::spawn(move || done.send(sending::sends(&line)));
            let read = wait.recv_timeout(std::time::Duration::from_secs(20));
            assert!(read.is_ok(), "{start}{part}…");
        }
        for part in [
            "$(",
            "\"$(",
            "$(\\a",
            "${x:-'",
            "`a` # ",
            "# it's\n",
            "$((1)) ",
            "cat <<'E'\n#\nE\n",
            "sh <<E\n# '\nE\n",
            "sh -c '# a' ",
            "sh -c \"",
            "sh '# a \"b c\"' ",
            "cat <<'E' > ab\nE\n",
        ] {
            let line = part.repeat(200_000 / part.len());
            let (done, wait) = std::sync::mpsc::channel();
            std::thread::spawn(move || done.send(executed::executed(&line).parts.len()));
            let read = wait.recv_timeout(std::time::Duration::from_secs(20));
            assert!(read.is_ok(), "{part}…");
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
