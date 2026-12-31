//! Whether `curl` or `wget` sends something, by its options as the program itself reads them: the
//! case of a letter counts, letters can stand in one group and a value can be glued to its letter.

use super::arguments;

/// `curl`'s letters that take a value: what follows one, in the word or as the next one, is not an
/// option.
const TAKE_VALUE: &str = "AbcCdDeEFhHKmoPQrtTuUwxXyYz";

/// Its letters that upload, post or give commands to a server. What a file of settings (`-K`) asks
/// for is not known here.
const SENDS: &str = "dFTKQ";

/// The same in long options, of which any beginning counts.
const CURL_SENDS: &[&str] = &[
    "config",
    "data-ascii",
    "data-binary",
    "data-raw",
    "data-urlencode",
    "form-string",
    "json",
    "mail-from",
    "mail-rcpt",
    "quote",
    "upload-file",
];
const WGET_SENDS: &[&str] = &["body-data", "body-file", "post-data", "post-file"];

#[derive(Clone, Copy, PartialEq)]
enum Program {
    Curl,
    Wget,
}

/// Whether a `curl` or `wget` in `text` sends more than the address it asks for.
pub(super) fn sends(text: &str, substitutions: bool) -> bool {
    // A line that goes on, and a redirection, do not end a command. A substitution may stand in
    // the middle of one.
    let mut text = text.replace("\\\r\n", " ").replace("\\\n", " ");
    for redirection in [">&", "&>", ">|"] {
        text = text.replace(redirection, " ");
    }
    #[cfg(windows)]
    let text = text.replace('\\', "/");
    let text = text
        .replace(['(', ')', '`', ',', '>', '<'], " ")
        .replace([';', '|', '&', '\n'], " ; ");
    let mut program = None;
    let words = arguments(&text, substitutions);
    let mut words = words.iter().map(String::as_str);
    while let Some(word) = words.next() {
        let name = word.rsplit(['/', '\\']).next().unwrap_or(word);
        let name = name.to_ascii_lowercase();
        match name.strip_suffix(".exe").unwrap_or(&name) {
            ";" => program = None,
            "curl" => program = Some(Program::Curl),
            "wget" => program = Some(Program::Wget),
            _ => {}
        }
        let Some(program) = program else { continue };
        let found = match word.strip_prefix("--") {
            Some(option) => long(program, option, &mut words),
            None if program == Program::Curl => word
                .strip_prefix('-')
                .is_some_and(|letters| short(letters, &mut words)),
            None => false,
        };
        if found {
            return true;
        }
    }
    false
}

fn long<'a>(program: Program, option: &str, rest: &mut impl Iterator<Item = &'a str>) -> bool {
    let (name, value) = match option.split_once('=') {
        Some((name, value)) => (name, Some(value)),
        None => (option, None),
    };
    let name = name.strip_prefix("expand-").unwrap_or(name);
    let begins = |full: &&str| name.len() > 2 && full.starts_with(name);
    let (sending, method) = match program {
        Program::Curl => (CURL_SENDS, "request"),
        Program::Wget => (WGET_SENDS, "method"),
    };
    if begins(&method) {
        return changes(value.or_else(|| rest.next()));
    }
    sending.iter().any(begins)
}

fn short<'a>(letters: &str, rest: &mut impl Iterator<Item = &'a str>) -> bool {
    for (at, letter) in letters.char_indices() {
        if SENDS.contains(letter) {
            return true;
        }
        if TAKE_VALUE.contains(letter) {
            let glued = &letters[at + letter.len_utf8()..];
            let value = match glued {
                "" => rest.next(),
                glued => Some(glued),
            };
            return letter == 'X' && changes(value);
        }
    }
    false
}

/// Whether a request with this method does more than ask for a page.
fn changes(method: Option<&str>) -> bool {
    let reads = ["get", "head", "options"];
    method.is_none_or(|m| !reads.iter().any(|read| m.eq_ignore_ascii_case(read)))
}
