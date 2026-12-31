//! A line that the shell makes into another one before it runs: with a variable, a substitution, a
//! text for a shell, a function. It is not interpreted. Where it names `curl` or `wget`, it sends
//! if an option that sends, or the beginning of one, stands anywhere in it up to the pipe that
//! follows the last of the two, or if an expansion that can be more than one word stands among the
//! program's arguments.

use super::options::Program;

const QUOTES: [char; 2] = ['\'', '"'];

pub(super) fn sends(text: &str) -> bool {
    let text = text.replace("\\\r\n", " ").replace("\\\n", " ");
    let folder = if cfg!(windows) { "/" } else { "" };
    let text = text.replace("\\n", "\n").replace('\\', folder);
    let Some(up_to) = pipe_after_the_last(&text) else {
        return false;
    };
    let words = text[..up_to].replace(QUOTES, "");
    let words = words.replace(['`', '[', ']', ',', ';', '|', '&', '<', '>'], " ");
    // What follows a substitution belongs to its word: `a-$(uname -s)-b` has no option `-b`.
    let words = words.replace('(', "( ").replace(')', " )");
    let words = words.replace("=-", " -").replace("{-", " -");
    let words: Vec<&str> = words.split_whitespace().collect();
    Program::ALL.iter().any(|program| {
        let mut named = after_each(&text, program.name()).peekable();
        named.peek().is_some() && program.has_one_that_sends(&words)
            || named.any(|(before, rest)| is_given_many(before, rest))
    })
}

/// Where the last of the programs in `text` gives what it gets to another one, or the end: what
/// follows is not its own. `None` where neither is named. A pipe in quotes is text.
fn pipe_after_the_last(text: &str) -> Option<usize> {
    let named = Program::ALL.iter().flat_map(|p| after_each(text, p.name()));
    let rest = named.map(|(_, rest)| rest).min_by_key(|rest| rest.len())?;
    let mut quote = None;
    for (at, c) in rest.char_indices() {
        match quote {
            Some(open) if c == open => quote = None,
            Some(_) => {}
            None if QUOTES.contains(&c) && rest[at + 1..].contains(c) => quote = Some(c),
            None if rest[at..].starts_with(" | ") => return Some(text.len() - rest.len() + at),
            None => {}
        }
    }
    Some(text.len())
}

/// What stands before and after each `name` in `text`, also where quotes cut it (`c"ur"l`).
fn after_each<'a>(text: &'a str, name: &'a str) -> impl Iterator<Item = (&'a str, &'a str)> {
    let part = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.');
    text.char_indices().filter_map(move |(at, _)| {
        let (before, mut rest) = text.split_at(at);
        for letter in name.chars() {
            let mut chars = rest.trim_start_matches(QUOTES).chars();
            chars.next().filter(|c| c.eq_ignore_ascii_case(&letter))?;
            rest = chars.as_str();
        }
        let after = rest.get(..4).filter(|end| end.eq_ignore_ascii_case(".exe"));
        let after = &rest[after.map_or(0, str::len)..];
        let whole = !text[at..].starts_with(QUOTES)
            && !before.trim_end_matches(QUOTES).ends_with(part)
            && !after.trim_start_matches(QUOTES).starts_with(part);
        whole.then_some((before, after))
    })
}

/// Whether an expansion among the arguments in `rest` can be more than one word: one that is in no
/// quotes of its own there, or a list. `before` tells whether a backquote ends the command.
fn is_given_many(before: &str, rest: &str) -> bool {
    let mut quote = None;
    let mut last = ' ';
    for (at, c) in rest.char_indices() {
        let next = &rest[at + c.len_utf8()..];
        match quote {
            Some(open) if c == open => quote = None,
            Some(_) if c == '$' && is_a_list(next) => return true,
            Some(_) => {}
            None => match c {
                '\'' | '"' => quote = Some(c),
                '$' => return true,
                '`' => return before.matches('`').count().is_multiple_of(2),
                '\n' | ';' | '|' | ')' => return false,
                '&' if last != '>' && !next.starts_with('>') => return false,
                _ => {}
            },
        }
        last = c;
    }
    false
}

/// `$@` and `${NAME[@]}` are as many words in quotes as they have.
fn is_a_list(name: &str) -> bool {
    let braced = name
        .strip_prefix('{')
        .and_then(|name| name.split('}').next());
    name.starts_with('@')
        || braced.is_some_and(|name| name.starts_with('@') || name.contains("[@]"))
}
