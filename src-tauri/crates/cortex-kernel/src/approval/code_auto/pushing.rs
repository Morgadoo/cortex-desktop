//! Which remotes a command pushes to, where its words say it for certain (change
//! `push-card-says-where`). Nothing is asked about here: this is only for what the card says.

use super::{inspect, Location};
use crate::read_only::{reads, words, Word};
use crate::tool::ChatTool;
use serde_json::Value;
use std::path::Path;

/// What the words of a command say of where it pushes.
#[derive(Debug, PartialEq, Eq)]
pub enum Push {
    Nowhere,
    /// It pushes, or may by another program, and the words do not say where for certain.
    Unclear,
    /// The remote of its `git push`; `None` where it names none.
    To(Option<String>),
}

/// The options of `git push` that change neither where it goes nor how the next word is read.
const OPTIONS: &[&str] = &[
    "--all",
    "--atomic",
    "--branches",
    "--delete",
    "--dry-run",
    "--follow-tags",
    "--force",
    "--force-if-includes",
    "--force-with-lease",
    "--mirror",
    "--no-verify",
    "--porcelain",
    "--progress",
    "--prune",
    "--quiet",
    "--set-upstream",
    "--tags",
    "--verbose",
];

pub fn pushes(tool: &ChatTool, input: &Value) -> Push {
    let inside = |_: &Path| Location::Inside;
    let Some((action, _)) = inspect(tool, input, false, inside, || false, || false) else {
        return Push::Nowhere;
    };
    if !(action.has(&["git"]) && action.has(&["push"]) || action.publishes_by_itself()) {
        return Push::Nowhere;
    }
    let text = input["command"].as_str().unwrap_or_default();
    match remote_of(text).filter(|_| input.get("script").is_none()) {
        None => Push::Unclear,
        Some(None) => Push::Nowhere,
        Some(Some(remote)) => Push::To(remote),
    }
}

/// The remote of the one `git push` of a line, whose other commands only read, add or commit.
/// `None` where that is not certain.
fn remote_of(text: &str) -> Option<Option<Option<String>>> {
    // `cmd` reads these in its own way.
    if cfg!(windows) && text.contains(['%', '^', '\'', '\\', '!']) {
        return None;
    }
    let mut found = None;
    for argv in words(text)? {
        let name = |at: usize| argv.get(at).map(|word| word.text.as_str());
        match (name(0), name(1)) {
            (Some("git"), Some("push")) if found.is_none() => found = Some(remote(&argv[2..])?),
            (Some("git"), Some("add" | "commit")) => {}
            (first, _) if first != Some("cd") && reads(&argv) => {}
            _ => return None,
        }
    }
    Some(found)
}

/// The first word that is no option, where every option is a known one.
fn remote(words: &[Word]) -> Option<Option<String>> {
    let known = |word: &Word| match word.text.strip_prefix('-') {
        _ if word.pattern => false,
        None => !word.text.is_empty(),
        Some(short) if !short.starts_with('-') => {
            !short.is_empty() && short.chars().all(|c| "dfnquv".contains(c))
        }
        Some(_) => {
            let lease = word.text.starts_with("--force-with-lease=");
            lease || OPTIONS.contains(&word.text.as_str())
        }
    };
    let mut names = words.iter().filter(|word| !word.text.starts_with('-'));
    (words.iter().all(known)).then(|| names.next().map(|word| word.text.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn of(input: Value) -> Push {
        let tool = ChatTool {
            name: "bash__run".into(),
            connector_id: Some("bash".into()),
            tool_name: "run".into(),
            description: String::new(),
            parameters: Value::Null,
            read_only: false,
        };
        pushes(&tool, &input)
    }

    #[test]
    fn a_plain_push_says_its_remote() {
        for (line, remote) in [
            ("git push", None),
            ("git push -u origin work", Some("origin")),
            (
                "git push origin work --force-with-lease=work:abc",
                Some("origin"),
            ),
            ("ls && git push 2>&1 | tail -3", None),
            ("git push -qf a HEAD && git status", Some("a")),
            ("git status && git push", None),
            ("git add -A && git commit -m \"x\" && git push", None),
            (
                "git add . && git commit -qm 'a; $b\n\nc' && git push origin HEAD",
                Some("origin"),
            ),
        ] {
            let said = of(json!({ "command": line }));
            assert_eq!(said, Push::To(remote.map(str::to_string)), "{line}");
        }
    }

    #[test]
    fn what_is_not_certain_is_unclear() {
        for line in [
            "cd ../other && git push",
            "git -C ../other push",
            "git -c remote.origin.url=x push origin",
            "GIT_DIR=x git push",
            "git push $REMOTE",
            "git push \"$(cat where)\"",
            "git push; true",
            "git push &",
            "git push\ngit push other",
            "sh -c 'git push origin'",
            "/usr/bin/git push",
            "git commit -m \"$(date)\" && git push",
            "git -c a.b=c commit -m x && git push",
            "git -C ../other commit -m x && git push",
            "git config a.b c && git push",
            "git checkout -b x && git push",
            "git switch x && git push",
            "git pull && git push",
            "git stash && git push",
            "git push a && git push b",
            "git remote set-url origin x && git push",
            "git push --repo=x",
            "git push --repo x",
            "git push --recurse-submodules=on-demand origin",
            "git push -o x origin",
            "git push --receive-pack=x origin",
            "git push o*",
            "git push ''",
            "git push origin && ./more.sh git push",
            "git lfs push origin",
            "gh pr create",
            "npm publish",
        ] {
            assert_eq!(of(json!({ "command": line })), Push::Unclear, "{line}");
        }
        let script = json!({ "program": "sh", "args": ["-c", "git push origin"] });
        assert_eq!(of(json!({ "script": script })), Push::Unclear);
    }

    #[test]
    fn what_does_not_push_says_nothing() {
        for line in [
            "git clone x",
            "git remote -v",
            "echo git push",
            "cargo test",
            "git commit -m push",
        ] {
            assert_eq!(of(json!({ "command": line })), Push::Nowhere, "{line}");
        }
    }
}
