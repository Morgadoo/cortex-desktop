//! What a command line does that looks like writing and is not: `sed -n` that prints lines, whose
//! pattern (`/cfg(test)/`) reads like a path, and output sent to `/dev/null` or to the other
//! stream. In a trial, one line of `grep` and `sed -n` asked as if it changed files elsewhere.

use crate::read_only::sed_prints_only;

/// `text` with each `sed -n '<script>'` that only prints lines as `cat`, which reads the same
/// files. Only where it is plain: at the start of a command, its script in single quotes, and
/// no option after it. Anything else stays as it is and is read as a `sed` that may write.
pub(super) fn without_sed_that_prints(text: &str) -> String {
    const SED: &str = "sed -n '";
    let mut result = String::new();
    let mut rest = text;
    while let Some(at) = rest.find(SED) {
        let (before, from) = rest.split_at(at);
        result.push_str(before);
        let printed = starts_a_command(&result)
            .then(|| from[SED.len()..].split_once('\''))
            .flatten()
            .filter(|(script, files)| prints(script, files));
        match printed {
            Some((_, files)) => {
                result.push_str("cat");
                rest = files;
            }
            None => {
                result.push_str(SED);
                rest = &from[SED.len()..];
            }
        }
    }
    result + rest
}

/// Whether a command begins after `before`: outside quotes, with nothing of its own before it.
fn starts_a_command(before: &str) -> bool {
    let quoted = before.contains('\\')
        || before.matches('\'').count() % 2 == 1
        || before.matches('"').count() % 2 == 1;
    let own = before.trim_end_matches([' ', '\t']);
    !quoted && (own.is_empty() || own.ends_with([';', '|', '&', '\n']))
}

fn prints(script: &str, files: &str) -> bool {
    let own = files.split([';', '|', '&', '\n']).next().unwrap_or(files);
    let plain = files.starts_with([' ', '\t'])
        && !own.contains(['\'', '"', '\\', '$', '`', '(', '{', '<', '>'])
        && !own.split_whitespace().any(|word| word.starts_with('-'));
    plain && sed_prints_only(&["-n".to_string(), script.to_string()])
}

/// `text` without the redirections that write no file: `2>&1`, `>/dev/null` and the like.
pub(super) fn without_quiet_redirections(text: &str) -> String {
    let mut result = text.to_string();
    for quiet in ["2>&1", ">&2", "> /dev/null", ">/dev/null"] {
        let mut from = 0;
        while let Some(at) = result[from..].find(quiet).map(|at| at + from) {
            let end = at + quiet.len();
            let ends = result[end..]
                .chars()
                .next()
                .is_none_or(|c| c.is_whitespace() || matches!(c, ';' | '|' | '&' | ')'));
            if ends {
                result.replace_range(at..end, "");
                from = at;
            } else {
                from = end;
            }
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_sed_that_prints_becomes_a_reading() {
        for (text, read) in [
            ("sed -n '/cfg(test)/,$p' a.rs | head", "cat a.rs | head"),
            ("ls; sed -n '1,5p' a.rs; ls", "ls; cat a.rs; ls"),
            ("ls\nsed -n '5p' a.rs", "ls\ncat a.rs"),
        ] {
            assert_eq!(without_sed_that_prints(text), read);
        }
        for text in [
            "sed -n '/a/w ../out' a.rs",
            "sed -n '/a/p' -i ../a.rs",
            "sed -n '/a/p' --in-place ../a.rs",
            "sed -n '/a/p' a.rs > ../b",
            "sed -n '/a/p'w a.rs",
            "sed -n '/a/p' $FILES",
            "sed -n '/a/p' \"-i\" ../a.rs",
            "xargs sed -n '/a/p' a.rs",
            "echo \"; sed -n '/a/p' a.rs\"",
            "sed -i '/a/d' ../a.rs",
        ] {
            assert_eq!(without_sed_that_prints(text), text);
        }
    }

    #[test]
    fn only_output_that_goes_nowhere_is_left_out() {
        for text in [
            "ls 2>&1",
            "ls 2>/dev/null | head",
            "ls > /dev/null; ls",
            "(ls 2>&1)",
        ] {
            assert!(!without_quiet_redirections(text).contains('>'), "{text}");
        }
        for text in [
            "ls >/dev/nullx",
            "ls > out 2>&1",
            "ls 2>/dev/null >> ../out",
            "ls >/dev/null/../x",
        ] {
            assert!(without_quiet_redirections(text).contains('>'), "{text}");
        }
    }
}
