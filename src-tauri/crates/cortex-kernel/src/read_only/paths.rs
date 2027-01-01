//! The paths that a reading command on this computer names, for the app to see where each one
//! really leads: a link inside the folder can point out of it.

use std::path::{Path, PathBuf};

use super::{long_option, reads_only_here, short_option, words, Word};

/// Folders a command may be in after its `cd`s; more than this is not followed.
const MOST_FOLDERS: usize = 16;

/// A path that a command may open.
#[derive(Debug, PartialEq, Eq)]
pub struct Named {
    /// The folder the command would be in.
    pub from: PathBuf,
    /// The path there, or a pattern that the shell replaces by the names it matches.
    pub path: String,
    pub pattern: bool,
    /// The program opens what is in it too, where it is a folder, and follows links there.
    pub opens_folder: bool,
}

/// Every path that `command` may open from `start`. `None` where it does more than read here
/// ([`reads_only_here`]), where one of its options opens paths that it does not name, and where it
/// goes to a folder it does not name.
pub fn named_here(command: &str, start: &Path) -> Option<Vec<Named>> {
    if !reads_only_here(command) {
        return None;
    }
    let mut named = Vec::new();
    // Whether a `cd` counts for what comes after depends on what joins the two: both are looked at.
    let mut folders = vec![start.to_path_buf()];
    for segment in words(command)? {
        let (program, args) = segment.split_first()?;
        let program = program.text.as_str();
        if opens_unnamed(program, args) {
            return None;
        }
        let said = not_opened(program, args);
        for (word, from) in args
            .iter()
            .enumerate()
            .filter(|(at, word)| word.pattern || !said.contains(at))
            .map(|(_, word)| word)
            .flat_map(|w| folders.iter().map(move |f| (w, f)))
        {
            let mut add = |path: &str, pattern: bool| {
                named.push(Named {
                    from: from.clone(),
                    path: path.into(),
                    pattern,
                    opens_folder: program == "diff",
                });
            };
            add(&word.text, word.pattern);
            if let Some((_, value)) = word.text.split_once('=') {
                add(value, false);
            }
            // The value of a short option can be glued to it, after any of its letters.
            if word.text.starts_with('-') && !word.text.starts_with("--") {
                let letters = word.text.char_indices().skip(2);
                letters.for_each(|(at, _)| add(&word.text[at..], false));
            }
        }
        if program == "cd" {
            let [to] = args else { return None };
            if to.pattern || to.text.is_empty() || to.text.starts_with('-') {
                return None;
            }
            let more: Vec<_> = folders.iter().map(|from| from.join(&to.text)).collect();
            folders.extend(more);
            if folders.len() > MOST_FOLDERS {
                return None;
            }
        }
    }
    Some(named)
}

/// The places in `args` of the words that the program does not open: what it only prints or looks
/// for, and options without a value. The shell opens folders for a pattern among them.
fn not_opened(program: &str, args: &[Word]) -> Vec<usize> {
    let flags = match program {
        "echo" | "basename" | "dirname" | "tr" => return (0..args.len()).collect(),
        // Letters that take no value: after any other option the first word may be a file.
        "grep" | "egrep" | "fgrep" => "cEFhHilnoPqrsvwx",
        "rg" => "cFHilnoPqsvwx",
        _ => return Vec::new(),
    };
    let option = |word: &Word| word.text.starts_with('-');
    let plain = |word: &Word| match word.text.strip_prefix('-') {
        Some(letters) => !letters.is_empty() && letters.chars().all(|c| flags.contains(c)),
        None => true,
    };
    if !args.iter().all(plain) {
        return Vec::new();
    }
    let sought = args.iter().position(|word| !option(word));
    let options = (0..args.len()).filter(|at| option(&args[*at]));
    options.chain(sought).collect()
}

/// Whether a program with `args` follows the links it finds in a folder, or takes the names of
/// files from another file.
fn opens_unnamed(program: &str, args: &[Word]) -> bool {
    let args: Vec<String> = args.iter().map(|word| word.text.clone()).collect();
    let long = |names: &[&str]| long_option(&args, names);
    let short = |letters: &[char]| short_option(&args, letters);
    match program {
        "grep" | "egrep" | "fgrep" => short(&['R']) || long(&["--dereference-recursive"]),
        "rg" => short(&['L']) || long(&["--follow"]),
        "find" => args
            .iter()
            .any(|arg| arg.starts_with("-L") || matches!(arg.as_str(), "-follow" | "-files0-from")),
        "ls" => short(&['L']) || long(&["--dereference"]),
        "du" => short(&['L']) || long(&["--dereference", "--files0-from"]),
        "tree" => short(&['l']) || long(&["--fromfile", "--fromtabfile"]),
        "diff" => short(&['r']) || long(&["--recursive"]),
        "wc" | "sort" => long(&["--files0-from"]),
        "file" => short(&['f']) || long(&["--files-from"]),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(command: &str) -> Option<Vec<String>> {
        let named = named_here(command, Path::new("/w"))?;
        let full = |n: Named| n.from.join(n.path).to_string_lossy().into_owned();
        Some(named.into_iter().map(full).collect())
    }

    #[test]
    fn every_path_a_command_may_open_is_named() {
        for (command, path) in [
            ("cat a", "/w/a"),
            ("cat a b", "/w/b"),
            ("grep --file=list x", "/w/list"),
            ("grep -flist x", "/w/list"),
            ("grep -inflist x", "/w/list"),
            ("cd sub && cat a", "/w/sub/a"),
            ("cd sub || cat a", "/w/a"),
            ("cd sub | cat a", "/w/a"),
            ("cd a && cd b && cat c", "/w/a/b/c"),
            ("ls | head -5 a", "/w/a"),
        ] {
            let found = paths(command).unwrap();
            assert!(found.iter().any(|p| p == path), "{command}: {found:?}");
        }
        assert!(named_here("cat a*", Path::new("/w")).unwrap()[0].pattern);
        assert!(!named_here("grep 'a*' b", Path::new("/w")).unwrap()[0].pattern);
    }

    #[test]
    fn what_opens_more_than_it_names_is_not_told() {
        for command in [
            "cat ../a",
            "npm test",
            "cd && ls",
            "cd - && ls",
            "cd s* && ls",
            "grep -R x .",
            "grep -nR x .",
            "grep --deref x .",
            "rg -L x",
            "rg --follow x",
            "find -L . -name a",
            "find . -follow",
            "ls -RL",
            "du --deref",
            "tree -l",
            "diff -r a b",
            "diff --rec a b",
            "sort --files0-from=list",
            "wc --files0=list",
            "file -f list",
        ] {
            assert_eq!(paths(command), None, "{command}");
        }
    }

    /// A word that is printed or looked for is not opened, whatever has its name.
    #[test]
    fn what_a_command_does_not_open_is_not_named() {
        for command in [
            "echo a",
            "basename a",
            "grep a b",
            "grep -rn a b",
            "rg -n a b",
            "tr a b",
        ] {
            let found = paths(command).unwrap();
            assert!(!found.iter().any(|p| p == "/w/a"), "{command}: {found:?}");
        }
        for command in ["grep -rn a b", "rg -in a b"] {
            assert_eq!(paths(command).unwrap(), ["/w/b"], "{command}");
        }
        // Here a dash begins the name of a file.
        let named = paths("grep -e x -f -rn").unwrap();
        assert!(named.contains(&"/w/-rn".into()), "{named:?}");
        for command in ["grep a b", "grep -rn a b", "rg -n a b"] {
            let found = paths(command).unwrap();
            assert!(found.iter().any(|p| p == "/w/b"), "{command}: {found:?}");
        }
        // The first word is a file where another says what to look for, or may.
        for command in [
            "grep a -f list",
            "grep a -e x",
            "grep -e x a",
            "grep --regexp=x a",
            "grep -A 3 a b",
            "grep -- a b",
            "rg -r a b",
            "rg --files a",
            "cat a",
            "echo a*",
        ] {
            let found = paths(command).unwrap();
            let named = |p: &String| p.starts_with("/w/a");
            assert!(found.iter().any(named), "{command}: {found:?}");
        }
    }
}
