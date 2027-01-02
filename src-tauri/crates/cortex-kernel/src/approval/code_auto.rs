//! Interactive Code Auto. Inspect the requested effects, never the text of a file edit.
//! This policy is a prompt filter, not an isolation mechanism.

use super::{sends_or_pays, ChatTool, Outbound, PUBLISHES_WORK};
use executed::Executed;
use serde_json::Value;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Run,
    Review,
    Ask(&'static str),
}

use Decision::*;

const OUTSIDE: &str = "it changes files outside the Code folder";
const SECRET: &str = "it accesses a credentials file";
const SYSTEM: &str = "it changes system packages";
const ADMIN: &str = "it runs as administrator";
const BROAD: &str = "it deletes files recursively";

/// One ordered table. A review can never override an explicit reason.
type Rule = (fn(&Action) -> bool, &'static str);
const RULES: &[Rule] = &[
    (|a| a.secret, SECRET),
    (|a| a.has(&["sudo", "su", "doas", "runas"]), ADMIN),
    (
        |a| {
            a.has(&[
                "apt",
                "apt-get",
                "dnf",
                "yum",
                "flatpak",
                "brew",
                "pacman",
                "snap",
                "winget",
                "apk",
                "rpm-ostree",
                "choco",
                "zypper",
            ]) && a.has(&[
                "install",
                "remove",
                "purge",
                "add",
                "del",
                "upgrade",
                "update",
                "uninstall",
                "-s",
            ]) || a.has(&["rpm", "dpkg"]) && a.has(&["-i", "-u", "-e", "--install", "--remove"])
                || a.has(&["npm", "pnpm", "yarn"]) && a.has(&["-g", "--global", "global"])
                || a.has(&["cargo", "pip", "pip3"])
                    && a.has(&["install"])
                    && !a.local_install
                    && !a.has(&["--root", "--target", "--prefix", "-t"])
        },
        SYSTEM,
    ),
    (
        |a| {
            a.has(&["git"])
                && (a.has(&["push", "remote", "clone", "send-email"])
                    || a.has(&["merge"]) && a.main)
                || a.publishes_by_itself()
                || a.has(&["kubectl", "terraform"]) && a.has(&["apply", "destroy"])
        },
        PUBLISHES_WORK,
    ),
    (|a| a.broad, BROAD),
    (|a| a.outside, OUTSIDE),
    (|a| a.outbound == Some(Outbound::Pays), "it spends money"),
    (
        |a| a.outbound == Some(Outbound::Sends),
        "it sends something to other people or services",
    ),
];

/// The commands that delete what they name.
const DELETES: &[&str] = &[
    "rm",
    "rmdir",
    "remove-item",
    "del",
    "shred",
    "unlink",
    "rmtree",
    "-delete",
];

/// Programs that reach other computers, and what runs text the reader cannot see.
const NETWORK: &[&str] = &[
    "ssh",
    "sftp",
    "scp",
    "ftp",
    "curl",
    "wget",
    "nc",
    "ncat",
    "netcat",
    "socat",
    "telnet",
    "powershell",
    "eval",
];

#[derive(Default)]
struct Action {
    words: Vec<String>,
    secret: bool,
    outside: bool,
    broad: bool,
    main: bool,
    local_install: bool,
    /// Its network programs reach this computer and no other.
    here: bool,
    outbound: Option<Outbound>,
}

impl Action {
    fn has(&self, names: &[&str]) -> bool {
        self.words.iter().any(|w| names.contains(&w.as_str()))
    }

    /// Whether it names a program that publishes, other than `git`.
    fn publishes_by_itself(&self) -> bool {
        self.has(&["gh", "glab"]) && self.has(&["pr", "mr", "release"])
            || self.has(&["deploy", "publish", "upload", "vercel", "netlify"])
    }

    fn decide(&self, fallback: Decision) -> Decision {
        RULES
            .iter()
            .find(|(matches, _)| matches(self))
            .map_or(fallback, |(_, why)| Ask(why))
    }
}

pub fn secret(path: &str) -> bool {
    path.to_ascii_lowercase().split(['/', '\\']).any(|s| {
        matches!(
            s,
            ".env"
                | ".ssh"
                | ".gnupg"
                | "id_rsa"
                | "id_ed25519"
                | "id_ecdsa"
                | ".netrc"
                | ".npmrc"
                | "credentials"
                | "credentials.json"
                | ".git-credentials"
        ) || s.starts_with(".env.")
            || s.ends_with(".pem")
            || s.ends_with(".key")
            || s.ends_with(".p12")
    })
}

/// The host resolves existing ancestors, including symlinks, under the admitted roots.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Location {
    Root,
    Inside,
    Outside,
    Secret,
}

/// Whether a command names a program that reaches other computers, or `eval`. What a program of
/// the project does by itself is not known here.
pub fn names_network(tool: &ChatTool, input: &Value) -> bool {
    let nowhere = |_: &Path| Location::Inside;
    inspect(tool, input, false, nowhere, || false, || false).is_some_and(|(a, _)| a.has(NETWORK))
}

/// Every path that a call of the file tool names.
pub fn file_paths(input: &Value) -> impl Iterator<Item = &str> {
    let one = ["path", "root"].into_iter().map(|key| &input[key]);
    let list = |key: &str| input[key].as_array().into_iter().flatten();
    let moves = list("moves").flat_map(|pair| [&pair["from"], &pair["to"]]);
    let all = one.chain(list("paths")).chain(moves);
    all.filter_map(Value::as_str)
}

/// None leaves tools unrelated to Code under their normal policy. `direct`: `curl` goes to the
/// address it is given, with no proxy and no file of settings on this computer. `isolated`: as in
/// [`effect`].
pub fn classify(
    tool: &ChatTool,
    input: &Value,
    isolated: bool,
    locate: impl Fn(&Path) -> Location,
    on_main: impl Fn() -> bool,
    direct: impl Fn() -> bool,
) -> Option<Decision> {
    inspect(tool, input, isolated, locate, on_main, direct)
        .map(|(action, fallback)| action.decide(fallback))
}

/// What the call does, and the decision where no rule of the table matches it.
fn inspect(
    tool: &ChatTool,
    input: &Value,
    isolated: bool,
    locate: impl Fn(&Path) -> Location,
    on_main: impl Fn() -> bool,
    direct: impl Fn() -> bool,
) -> Option<(Action, Decision)> {
    let mut action = Action {
        outbound: sends_or_pays(&tool.tool_name),
        ..Action::default()
    };
    match (tool.connector_id.as_deref()?, tool.tool_name.as_str()) {
        ("filesystem", _) => {
            for path in file_paths(input) {
                let place = locate(Path::new(path));
                action.secret |= secret(path) || place == Location::Secret;
                action.outside |= !tool.read_only && place == Location::Outside;
            }
        }
        ("bash", "run") | ("terminal", "start") => {
            let shell = tool.connector_id.as_deref() == Some("bash");
            let cwd = Path::new(if shell {
                input["workdir"].as_str().unwrap_or(".")
            } else {
                "."
            });
            action.outside = matches!(locate(cwd), Location::Outside | Location::Secret);
            let script = input["script"]["args"]
                .as_array()
                .filter(|_| shell)
                .map(|args| {
                    args.iter()
                        .filter_map(Value::as_str)
                        .collect::<Vec<_>>()
                        .join("\n")
                });
            let text = script
                .as_deref()
                .or_else(|| input["command"].as_str())
                .unwrap_or_default();
            let run = match script {
                Some(_) => Executed::by_another_program(text),
                None => executed::executed(text),
            };
            let inside = |file: &str| !secret(file) && locate(&cwd.join(file)) == Location::Inside;
            action.here = script.is_none()
                && this_computer::only_this_computer(&run.text, inside)
                && direct();
            return Some(command(action, run, (cwd, isolated), locate, on_main));
        }
        ("browser", "fetch") if !super::reads_only(tool, input) => {
            action.outbound = Some(Outbound::Sends)
        }
        _ if action.outbound.is_none() => return None,
        _ => {}
    }
    Some((action, Run))
}

/// Programs that run the text they are given, whatever options stand before it.
const RUNNERS: &[&str] = &[
    "sh", "bash", "dash", "zsh", "ksh", "ash", "eval", "trap", "watch", "parallel",
];

/// The words of a text that a program runs. A quote in a comment of it pairs with none.
fn given(text: &str, substitutions: bool) -> Vec<String> {
    let lines = text.lines().filter(|_| text.contains('#'));
    let read = |text| arguments(text, substitutions);
    std::iter::once(text).chain(lines).flat_map(read).collect()
}

/// Keep quoted paths intact. Re-tokenize interpreter command strings, but ignore commit
/// messages: a message documenting a push is not itself a push.
fn arguments(text: &str, substitutions: bool) -> Vec<String> {
    let split = |s: &str| executed::words(s).unwrap_or_else(|| executed::bare_words(s));
    let mut args = Vec::new();
    let mut commit = false;
    let words = split(text);
    let runner = |word: &String| RUNNERS.contains(&word.rsplit('/').next().unwrap_or(word));
    let runs = words.iter().any(runner);
    let mut words = words.into_iter();
    while let Some(word) = words.next() {
        if commit && matches!(word.as_str(), "-m" | "--message") {
            if let Some(message) = words.next() {
                if substitutions {
                    args.extend(split(&message));
                }
            }
            continue;
        }
        commit |= word == "commit";
        if matches!(word.as_str(), "-c" | "-e" | "-Command") {
            if let Some(script) = words.next() {
                args.extend(split(&script));
                args.extend(given(&script, substitutions));
            }
        } else {
            if runs && word.len() < text.len() && word.contains(char::is_whitespace) {
                args.extend(given(&word, substitutions));
            }
            args.push(word);
        }
    }
    args
}

fn writes(action: &Action, text: &str, deleting: bool) -> bool {
    deleting
        || printing::without_quiet_redirections(text).contains('>')
        || action.has(&[
            "mv",
            "cp",
            "tee",
            "touch",
            "mkdir",
            "chmod",
            "chown",
            "install",
            "ln",
            "truncate",
            "dd",
            "sed",
            "patch",
            "rsync",
            "-o",
            "--output",
            "--target-dir",
            "--prefix",
            "--out-dir",
            "--output-file",
            "--dest",
            "-delete",
            "git",
            "cd",
            "pushd",
            "set-content",
            "out-file",
        ])
        || ["write", "open(", "unlink(", "rmtree(", "remove(", "rename("]
            .iter()
            .any(|p| text.contains(p))
}

fn command(
    mut a: Action,
    Executed { text, parts }: Executed,
    (start, isolated): (&Path, bool),
    locate: impl Fn(&Path) -> Location,
    on_main: impl Fn() -> bool,
) -> (Action, Decision) {
    use Location::*;
    let text = printing::without_sed_that_prints(&text);
    let substitutions = text.contains("$(") || text.contains('`');
    let read = |part: &String| {
        let part = printing::without_sed_that_prints(part);
        // The lines stay apart: a `\` at the end of one joins it to the next.
        let normalized = part.replace([';', '|', '&', '(', ')', '`', ',', '>', '<'], " ");
        #[cfg(windows)]
        let normalized = normalized.replace('\\', "/");
        arguments(&normalized, substitutions)
    };
    let mut words: Vec<String> = parts.iter().take(1).flat_map(read).collect();
    let in_line = words.len();
    words.extend(parts.iter().skip(1).flat_map(read));

    a.words = words
        .iter()
        .flat_map(|w| w.split_whitespace())
        .map(|w| {
            let w = w.split_once('=').map_or(w, |(key, _)| key);
            w.rsplit(['/', '\\'])
                .next()
                .unwrap_or(w)
                .to_ascii_lowercase()
        })
        .collect();
    a.local_install = words.iter().any(|w| {
        w.split(['/', '\\'])
            .any(|part| matches!(part, ".venv" | "venv"))
            && w.rsplit(['/', '\\']).next().is_some_and(|name| {
                matches!(
                    name,
                    "pip" | "pip3" | "python" | "python3" | "pip.exe" | "python.exe"
                )
            })
    });
    let deleting = a.has(DELETES) || text.contains(".rmtree(");
    let writing = writes(&a, &text, deleting);
    let reading = crate::read_only::reads_only(&text);
    let mut review = substitutions || a.has(&["xargs"]) || (a.has(NETWORK) && !a.here);
    let moved = isolated
        .then(|| moves::to_a_folder(&text, &words))
        .flatten()
        .map(|(after, folder)| (after, start.join(folder)))
        .filter(|(_, folder)| locate(folder) == Inside);
    for (index, word) in words.iter().enumerate() {
        let cwd = match &moved {
            // The data of a heredoc stands after the line: whether it ran before the `cd` is
            // known only where that comes first.
            Some((after, folder)) if index > *after && (index < in_line || *after == 1) => {
                folder.as_path()
            }
            _ => start,
        };
        let value = word
            .split_once('=')
            .map_or(word.as_str(), |(_, v)| v)
            .trim_matches(['\'', '"']);
        if value.is_empty()
            || value.starts_with('-')
            || value.contains("://")
            || value == "/dev/null"
        {
            continue;
        }
        let value = value
            .strip_prefix("$PWD/")
            .or_else(|| value.strip_prefix("${PWD}/"))
            .unwrap_or(value);
        // An absolute interpreter path is not a write destination.
        if index == 0
            && text.trim_start().starts_with(value)
            && Path::new(value).is_absolute()
            && !secret(value)
        {
            continue;
        }
        let path = cwd.join(value);
        let place = locate(&path);
        a.secret |= secret(value) || place == Secret;
        let expanded = value.starts_with(['~', '$', '%']);
        let outside = place == Outside || expanded;
        if expanded && !value.starts_with(['~', '%']) && !value.contains("HOME") && !deleting {
            review = true;
            continue;
        }
        if outside && writing {
            a.outside = true;
        }
        review |= outside && !writing && !reading;
        if deleting
            && (place == Root
                || matches!(value, "*" | "./*" | "/*" | ".*" | "~" | "/" | "**" | "**/*")
                || value
                    .strip_suffix("/*")
                    .is_some_and(|parent| locate(&cwd.join(parent)) == Root))
        {
            a.broad = true;
        }
    }
    a.main = a.has(&["merge"])
        && (on_main() || (a.has(&["switch", "checkout"]) && a.has(&["main", "master"])));
    let sends = sending::sends(&text) || a.has(&["scp", "mail", "sendmail"]);
    if sends && !a.here {
        a.outbound = Some(Outbound::Sends);
    }
    let fallback_text = if a.has(&["commit"]) && !substitutions && !text.contains('|') {
        words.join(" ")
    } else {
        text
    };
    let squeezed = super::joined(&fallback_text)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase();
    let fallback = super::RISKY
        .iter()
        .filter(|(pattern, _)| !pattern.starts_with("rm "))
        .find(|(p, _)| squeezed.contains(p))
        .map_or(if review { Review } else { Run }, |(_, why)| Ask(why));
    (a, fallback)
}

mod effect;
mod executed;
mod moves;
mod printing;
mod pushing;
mod sending;
mod this_computer;
pub use effect::effect;
pub use pushing::{pushes, Push};

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn shell() -> ChatTool {
        ChatTool {
            name: "bash__run".into(),
            connector_id: Some("bash".into()),
            tool_name: "run".into(),
            description: String::new(),
            parameters: Value::Null,
            read_only: false,
        }
    }

    /// `text` with comments around it, and between its lines where none is data.
    pub(super) fn commented(text: &str) -> Vec<String> {
        // With a quote that pairs with none, unless it would close one of the text.
        // `cmd` has no comments, so there a quote would pair with the next one.
        let open = cfg!(windows) || text.matches('\'').count() % 2 == 1;
        let note = ["# it's a note", "# a note"][usize::from(open)];
        let mut all = vec![format!("{note}\n{text}"), format!("{text}\n{note}")];
        if !text.contains("<<") {
            all.push(format!("{text} {note}"));
            // A line that goes on in the next one has no place for a comment.
            let apart = text.replace("\\\n", "\0");
            let noted = apart.replace('\n', &format!("\n{note}\n"));
            all.push(noted.replace('\0', "\\\n"));
        }
        all
    }

    /// The decision about `text`, which comments do not change.
    fn decided(text: &str, decide: impl Fn(&str) -> Decision) -> Decision {
        let asks = |decision| match decision {
            Run => 0,
            Review => 1,
            Ask(_) => 2,
        };
        let decision = decide(text);
        for commented in commented(text) {
            let with = decide(&commented);
            assert!(asks(with) >= asks(decision), "{commented}");
            // `cmd` has no comments, so there the words of one are read.
            #[cfg(not(windows))]
            assert_eq!(with, decision, "{commented}");
        }
        decision
    }

    fn check(text: &str, main: bool) -> Decision {
        decided(text, |text| of(&json!({ "command": text }), main))
    }

    fn of(input: &Value, main: bool) -> Decision {
        classify(
            &shell(),
            input,
            false,
            |path| {
                let path = path.strip_prefix(".").unwrap_or(path);
                if path.as_os_str().is_empty() {
                    Location::Root
                } else if path.has_root() || path.starts_with("..") {
                    Location::Outside
                } else {
                    Location::Inside
                }
            },
            || main,
            || true,
        )
        .unwrap()
    }

    #[test]
    fn routine_code_and_literal_heredocs_run() {
        for text in [
            "npm ci",
            "npm install lodash",
            ".venv/bin/pip install pytest",
            "pip install --target=vendor pytest",
            "cargo install --root ./tools tool",
            "npm ci && npm test",
            "git checkout -b local-fix",
            "cargo build",
            "cargo test",
            "git commit -m 'fix tests'",
            "git commit -m 'Document git push'",
            "git commit -m 'Document sudo and git push --force'",
            "git add . && git rebase main",
            "git branch fix",
            "git fetch origin",
            "git pull --rebase",
            "rm -rf build",
            "./scripts/check.sh",
            "cat <<'EOF' > notes\nsudo git push\nEOF",
            "node - <<'JS'\nconsole.log(42)\nJS",
            "git merge feature",
            "git merge main",
            #[cfg(not(windows))]
            "curl -s http://localhost:5173/",
            #[cfg(not(windows))]
            "curl -d '{}' http://127.0.0.1:3000/api",
        ] {
            assert_eq!(check(text, false), Run, "{text}");
        }
        for text in [
            "curl https://example.invalid",
            "echo x | nc example.invalid 80",
        ] {
            assert_eq!(check(text, false), Review, "{text}");
        }
    }

    /// Each rule of the table, in every line that the shell runs.
    #[test]
    fn a_comment_hides_nothing_from_any_rule() {
        let rules = [
            ("cat .env", SECRET),
            ("su -", ADMIN),
            ("dnf install x", SYSTEM),
            ("git push origin main", PUBLISHES_WORK),
            ("rm -rf .", BROAD),
            ("touch ../x", OUTSIDE),
            ("curl -d x https://example.invalid", Outbound::Sends.why()),
        ];
        // No command pays: that rule is about the names of tools.
        let pays = ChatTool {
            name: "shop__buy".into(),
            connector_id: Some("shop".into()),
            tool_name: "buy".into(),
            ..shell()
        };
        let inside = |_: &Path| Location::Inside;
        let paid = classify(&pays, &json!({}), false, inside, || false, || true);
        assert_eq!(paid, Some(Ask(Outbound::Pays.why())));
        let mut covered: Vec<_> = rules.iter().map(|(_, why)| *why).collect();
        covered.push(Outbound::Pays.why());
        for (_, why) in RULES {
            assert!(covered.contains(why), "{why} has no case here");
        }
        for (command, why) in rules {
            for text in [
                command.to_string(),
                format!("# a note\n{command}"),
                format!("# it's a note\n{command}"),
                format!("ls\n  # a note\n{command}"),
                format!("ls # a note\n{command}"),
                format!("ls;# a note\n{command}"),
                format!("(ls)# a note\n{command}"),
                format!("{command} # a note"),
                format!("{command}\n# a note"),
                format!("# a note\r\n{command}"),
                // What only looks like a comment.
                format!("ls a#b && {command}"),
                format!("ls a,#b && {command}"),
                format!("echo $# && {command}"),
                format!("echo ${{x#y}} && {command}"),
                format!("echo ${{x:-#}} && {command}"),
                format!("echo http://example.invalid/,#a && {command}"),
                format!("echo '#' \"#\" \\# && {command}"),
                format!("echo \"(#\" && {command}"),
                format!("echo \"a\n# b\" && {command}"),
                format!("echo $(ls # it's a note\n) && {command}"),
                format!("echo a\\\n#b && {command}"),
                // What a quote or a data block leaves open.
                format!("echo it's # a note\n{command}"),
                format!("cat <<EOF\n# it's data\nEOF\n{command}"),
                format!("cat <<'EOF' > notes\n# it's data\nEOF\n{command}"),
                format!("cat <<-'EOF' > notes\n\t# data\n\tEOF\n{command}"),
                format!("sh <<'EOF'\n# it's a note\n{command}\nEOF"),
                format!("{{ ls\ncat <<'EOF'\n{command}\nEOF\n}} | sh"),
                format!("sh -c '# a note\n{command}'"),
                format!("sh -c \"# it's a note\n{command}\""),
                // A line that goes on in the next one.
                command.replacen(' ', " \\\n ", 1),
            ] {
                let said = of(&json!({ "command": text }), false);
                assert_eq!(said, Ask(why), "{text}");
            }
            let program = format!("# it's a note\n{command}");
            let script = json!({ "program": "sh", "args": ["-c", program] });
            let said = of(&json!({ "script": script }), false);
            assert_eq!(said, Ask(why), "{command}");
        }
    }

    /// What is written for another program to run counts as the command that it is.
    #[test]
    fn what_another_program_runs_is_read() {
        for (command, why) in [
            ("cat .env", SECRET),
            ("su -", ADMIN),
            ("git push origin main", PUBLISHES_WORK),
            ("touch ../x", OUTSIDE),
        ] {
            let data = format!("cat <<'E'\n{command}\nE\n");
            let file = |name: &str| format!("cat <<'E' > {name}\n{command}\nE\n");
            for text in [
                format!("f(){{\n{data}}}\nf | dash"),
                format!("f() (\n{data})\nf | dash"),
                format!("true;{{\n{data}}} | dash"),
                format!("true&&{{\n{data}}} | dash"),
                format!("! {{\n{data}}} | dash"),
                format!("if\n{data}then true; fi | dash"),
                format!("while\n{data}false; do true; done | dash"),
                format!("until\n{data}do true; done | dash"),
                format!("exec > >(dash)\n{data}"),
                format!("coproc dash\n{data}"),
                format!("mkfifo p\ndash p &\n{}", file("p")),
                format!("{}sh x.sh", file("x.sh")),
                format!("{}. ./x.sh", file("x.sh")),
                format!("{}bash < x.sh", file("x.sh")),
                format!("{}chmod +x x.sh && ./x.sh", file("x.sh")),
                file(".git/hooks/pre-commit"),
                format!("cd .git/hooks\n{}", file("pre-commit")),
                format!("sh -ec '# a note\n{command}'"),
                format!("bash -lc \"# it's a note\n{command}\""),
                format!("bash -O extglob -c '{command}'"),
                format!("env X=1 sh -ec '{command}'"),
                format!("xargs /bin/sh -ec '{command}'"),
                format!("bash -lc \"sh -ec '{command}'\""),
                format!("eval \"# a note\n{command}\""),
                format!("echo '{command}' | dash"),
                format!("bash -s <<'S'\n{command}\nS"),
                format!("bash -s <<'S'\n{}sh x.sh\nS", file("x.sh")),
                format!("bash -s <<'S'\n{}S\nsh x.sh", file("x.sh")),
                format!("bash -s <<'S' | dash\n{data}S"),
            ] {
                let said = of(&json!({ "command": text }), false);
                assert_eq!(said, Ask(why), "{text}");
            }
        }
        for place in ["| tee ../x", ">> ~/.bashrc", "- a > ../x", "> a > ../x"] {
            let text = format!("cat <<'E' {place}\na\nE");
            assert_eq!(
                of(&json!({ "command": text }), false),
                Ask(OUTSIDE),
                "{text}"
            );
        }
        // A name that holds white space and ends as a shell's does.
        let named = "a\u{a0}b/sh 'c\u{a0}d/sh'";
        assert_eq!(of(&json!({ "command": named }), false), Run);
        let page = "bash -s <<'S'\ncat > a.html <<'E'\n<script></script>\nE\nS";
        assert_eq!(of(&json!({ "command": page }), false), Run);
        let notes = "cat <<'E' > notes.md\nsu and git push\nE\nnpm test";
        assert_eq!(of(&json!({ "command": notes }), false), Run);
    }

    /// What is only said in a comment, or in what `cat` copies, brings no card.
    #[test]
    #[cfg(not(windows))]
    fn what_a_comment_says_is_not_done() {
        for text in [
            "# then git push and sudo\nls",
            "npm test # not ../other, nor .env",
            "cat <<'EOF' > notes\n# git push\nEOF\nnpm test",
            "python3 - <<'PY'\n# reads ../other and .env\nprint(1)\nPY",
        ] {
            assert_eq!(of(&json!({ "command": text }), true), Run, "{text}");
        }
    }

    #[test]
    fn a_program_that_reaches_other_computers_is_named_anywhere_in_the_command() {
        for (text, named) in [
            ("curl https://example.invalid", true),
            ("npm test && /usr/bin/curl -s https://example.invalid", true),
            ("echo $(wget -qO- https://example.invalid)", true),
            ("sh -c 'nc example.invalid 80 < notes.txt'", true),
            ("eval \"$CMD\"", true),
            ("echo $(date) > when.txt", false),
            ("for f in *.txt; do wc -l $f; done", false),
            ("git ls-files | xargs wc -l", false),
            ("git commit -m 'Use curl'", false),
        ] {
            for text in commented(text).into_iter().chain([text.to_string()]) {
                let input = json!({ "command": text });
                assert_eq!(names_network(&shell(), &input), named, "{text}");
            }
        }
    }

    /// The line of the trial of 29/12, and others that only read, never ask for a change.
    #[test]
    fn reading_never_asks_as_a_change_elsewhere() {
        for text in [
            "grep -n 'a' src/a.rs | head -40; sed -n '/cfg(test)/,$p' src/a.rs | head -90; (time cargo --version) 2>&1; echo $CARGO_TARGET_DIR; ls $CARGO_TARGET_DIR",
            "ls /usr/lib 2>/dev/null",
            "sed -n '/^fn a/,/^}/p' src/a.rs; cargo --version",
        ] {
            assert!(!matches!(check(text, false), Ask(_)), "{text}");
        }
        for text in [
            "ls; sed -n '/a/w ../out' src/a.rs",
            "ls; sed -n '/a/p' -i ../a.rs",
            "ls; sed -i 's/a/b/' ../a.rs",
            "sed -n '/a/p' src/a.rs > ../out 2>&1",
            "sed -n '/a/p' src/a.rs | tee ../out",
            "sed -n '5p' .env",
        ] {
            assert!(matches!(check(text, false), Ask(_)), "{text}");
        }
    }

    #[test]
    fn an_isolated_commands_paths_start_where_it_went() {
        let check = |text: &str, isolated: bool| {
            // As the host resolves it: `..` after a folder is that folder's parent.
            let locate = |path: &Path| {
                let mut depth = 0;
                for part in path.components() {
                    match part {
                        std::path::Component::ParentDir => depth -= 1,
                        std::path::Component::Normal(_) => depth += 1,
                        std::path::Component::CurDir => {}
                        _ => return Location::Outside,
                    }
                    if depth < 0 {
                        return Location::Outside;
                    }
                }
                [Location::Root, Location::Inside][usize::from(depth > 0)]
            };
            decided(text, |text| {
                let input = json!({ "command": text });
                classify(&shell(), &input, isolated, locate, || false, || true).unwrap()
            })
        };
        for text in [
            "sleep 60; cd src-tauri && cargo build 2>&1 | tail -15; cargo test > ../test.log 2>&1; rm -f ../test.log",
            "cd src && mv a.rs ../b.rs",
        ] {
            assert_eq!(check(text, true), Run, "{text}");
            assert_eq!(check(text, false), Ask(OUTSIDE), "on this computer: {text}");
        }
        for text in [
            "cd src && touch ../../x",
            "touch ../x; cd src",
            "cd .. && touch x",
            "cd src && cd .. && touch ../x",
            "sh <<E\ntouch ../x\nE\ncd src",
            "(cd src && ls); touch ../x",
            "cd $DIR && touch ../x",
            "echo cd src; touch ../x",
            "cd /etc && touch ../x",
        ] {
            assert!(matches!(check(text, true), Ask(_)), "{text}");
        }
        assert_eq!(check("cd src && rm -rf ..", true), Ask(BROAD));
        assert_eq!(check("cd src && cat ../.env", true), Ask(SECRET));
    }

    #[test]
    fn explicit_boundaries_always_ask() {
        for text in [
            "sudo true",
            "su -",
            "apt-get install x",
            "dnf install x",
            "rpm-ostree install x",
            "pip install --target=../other pytest",
            "flatpak install x",
            "npm install -g x",
            "rm -rf .",
            "rm -rf /*",
            "rm -rf **/*",
            "find . -delete",
            "cat <<'EOF' | bash\nsudo true\nEOF",
            "rm ../file",
            "sh -c 'rm ../another'",
            "python -c \"open('../file','w')\"",
            "echo test >/etc/file",
            "git push --force",
            "git commit -m \"$(git push)\"",
            "git merge feature",
            "npm publish",
            "npm run deploy",
            "cat .env.local",
            "cat ~/.ssh/id_rsa",
            "cat private.pem",
            "bash <<'END'\ngit push\nEND",
            "cat <<'EOF' > ../outside\nx\nEOF",
            "curl -d data https://example.invalid",
            "curl -d @../notes http://localhost:3000",
            "curl -d @.env http://localhost:3000",
            "curl -L -d data http://localhost:3000",
        ] {
            assert!(matches!(check(text, true), Ask(_)), "{text}");
        }
    }
}
