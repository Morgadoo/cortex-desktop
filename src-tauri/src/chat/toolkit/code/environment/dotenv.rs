//! The variables in a task's copied env files, for the processes the user starts (setup, Run,
//! Tests, the Terminal panel): `KEY=VALUE` lines as dotenv tools read them. Values are never
//! logged or shown; the model's tools never get them (design D3).

use std::path::Path;

/// Variables read from one file at most.
const MAX_VARIABLES: usize = 1_000;

/// Whether a copied file is read for variables: one `cortex.json`'s `env` names, or one named
/// `.env` or `.env.<something>`.
pub(super) fn is_env_file(rel: &str, named: &[String]) -> bool {
    let name = rel.rsplit('/').next().unwrap_or(rel);
    named.iter().any(|n| n == rel) || name == ".env" || name.starts_with(".env.")
}

/// A plain variable name: a letter or `_`, then letters, digits and `_`.
fn is_name(key: &str) -> bool {
    let mut chars = key.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// A double-quoted value's escapes: `\n`, `\t`, `\"`, `\\`; others are kept as written.
fn unescape(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('"') => out.push('"'),
            Some('\\') => out.push('\\'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

/// The end of a double-quoted value that starts after the opening quote: the first quote not
/// escaped.
fn closing_quote(text: &str) -> Option<usize> {
    let mut escaped = false;
    for (i, c) in text.char_indices() {
        match c {
            '\\' if !escaped => escaped = true,
            '"' if !escaped => return Some(i),
            _ => escaped = false,
        }
    }
    None
}

/// One line's value: `'single'` taken as written, `"double"` with escapes (it may go on over the
/// next lines), else up to a ` #` comment, trimmed. Variables are not expanded.
fn value<'a>(rest: &str, lines: &mut impl Iterator<Item = &'a str>) -> String {
    let rest = rest.trim_start();
    if let Some(inner) = rest.strip_prefix('\'') {
        return inner
            .find('\'')
            .map_or(inner, |end| &inner[..end])
            .to_string();
    }
    if let Some(inner) = rest.strip_prefix('"') {
        let mut text = inner.to_string();
        loop {
            if let Some(end) = closing_quote(&text) {
                return unescape(&text[..end]);
            }
            match lines.next() {
                Some(next) => {
                    text.push('\n');
                    text.push_str(next);
                }
                None => return unescape(&text),
            }
        }
    }
    let end = rest
        .char_indices()
        .find(|&(i, c)| c == '#' && (i == 0 || rest[..i].ends_with([' ', '\t'])))
        .map_or(rest.len(), |(i, _)| i);
    rest[..end].trim().to_string()
}

/// The variables of a dotenv file's text, in order: blank lines and `#` comments skipped, an
/// optional `export ` before the name, lines without a plain name or `=` skipped, values with a
/// NUL dropped.
pub(super) fn parse(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        if out.len() >= MAX_VARIABLES {
            break;
        }
        let line = line.trim_start();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let line = line.strip_prefix("export ").unwrap_or(line);
        let Some((key, rest)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let value = value(rest, &mut lines);
        if is_name(key) && !value.contains('\0') {
            out.push((key.to_string(), value));
        }
    }
    out
}

/// Names an env file may not set: they change what a shell, a loader or an interpreter runs
/// (the command's own approval would not cover that), or where it looks for its files. Upper
/// case; compared ignoring case, as Windows does.
const BLOCKED: &[&str] = &[
    "PATH",
    "BASH_ENV",
    "ENV",
    "SHELLOPTS",
    "BASHOPTS",
    "PS4",
    "PROMPT_COMMAND",
    "IFS",
    "HOME",
    "SHELL",
    "ZDOTDIR",
    "NODE_OPTIONS",
    "NODE_PATH",
    "PYTHONSTARTUP",
    "PYTHONPATH",
    "PYTHONHOME",
    "PERL5OPT",
    "PERL5LIB",
    "RUBYOPT",
    "RUBYLIB",
    "JAVA_TOOL_OPTIONS",
    "_JAVA_OPTIONS",
    "COMSPEC",
    "PATHEXT",
];
/// Prefixes an env file may not set: the loaders' (`LD_PRELOAD`, `DYLD_INSERT_LIBRARIES`), git's
/// (`GIT_SSH_COMMAND`), bash's exported functions and the app's own.
const BLOCKED_PREFIXES: &[&str] = &["LD_", "DYLD_", "GIT_", "BASH_FUNC_", "CORTEX_"];

/// Whether an env file may set `key`.
pub(super) fn allowed(key: &str) -> bool {
    let upper = key.to_ascii_uppercase();
    !BLOCKED.contains(&upper.as_str()) && !BLOCKED_PREFIXES.iter().any(|p| upper.starts_with(p))
}

/// The variables of the env files among `copies` (relative paths in `dir`, the task's folder
/// of copies), in their order, a later file's value winning. Names that are not [`allowed`]
/// are dropped, and logged by name only.
pub(super) fn read(dir: &Path, copies: &[String], named: &[String]) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for rel in copies.iter().filter(|rel| is_env_file(rel, named)) {
        let Ok(text) = std::fs::read_to_string(dir.join(rel)) else {
            continue;
        };
        let mut dropped: Vec<String> = Vec::new();
        for (key, value) in parse(&text) {
            if !allowed(&key) {
                dropped.push(key);
                continue;
            }
            out.retain(|(k, _)| *k != key);
            out.push((key, value));
        }
        if !dropped.is_empty() {
            log::warn!(
                "{rel}: not passing {} to the task's processes: an env file may not set them",
                dropped.join(", ")
            );
        }
    }
    out
}
