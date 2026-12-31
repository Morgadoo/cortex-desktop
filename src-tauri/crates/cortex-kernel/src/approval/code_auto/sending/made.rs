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
    let named = named(&text);
    let Some((_, last)) = named.last() else {
        return false;
    };
    let words = text[..pipe_after(&text, *last)].replace(QUOTES, "");
    let words = words.replace(['`', '[', ']', ',', ';', '|', '&', '<', '>'], " ");
    // What follows a substitution belongs to its word: `a-$(uname -s)-b` has no option `-b`.
    let words = words.replace('(', "( ").replace(')', " )");
    let words = words.replace("=-", " -").replace("{-", " -");
    let words: Vec<&str> = words.split_whitespace().collect();
    let is_named = |program: &&Program| named.iter().any(|(name, _)| *name == program.name());
    Program::ALL
        .iter()
        .filter(is_named)
        .any(|program| program.has_one_that_sends(&words))
        || is_given_many(&text, &named)
}

/// Each name of a program in `text`, also where quotes cut it (`c"ur"l`), and where it ends.
fn named(text: &str) -> Vec<(&'static str, usize)> {
    let part = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.');
    let end = |at: usize, name: &str| {
        let (before, mut rest) = text.split_at(at);
        for (nth, letter) in name.chars().enumerate() {
            if nth > 0 {
                rest = rest.trim_start_matches(QUOTES);
            }
            rest = rest.strip_prefix(|c: char| c.eq_ignore_ascii_case(&letter))?;
        }
        let exe = rest.get(..4).filter(|end| end.eq_ignore_ascii_case(".exe"));
        let rest = &rest[exe.map_or(0, str::len)..];
        let whole = !before.trim_end_matches(QUOTES).ends_with(part)
            && !rest.trim_start_matches(QUOTES).starts_with(part);
        whole.then_some(text.len() - rest.len())
    };
    let names = |at| Program::ALL.iter().map(move |program| (program.name(), at));
    text.char_indices()
        .flat_map(|(at, _)| names(at))
        .filter_map(|(name, at)| Some((name, end(at, name)?)))
        .collect()
}

/// Where the program that is named up to `last` gives what it gets to another one, or the end of
/// `text`. A pipe in quotes is text.
fn pipe_after(text: &str, last: usize) -> usize {
    let rest = &text[last..];
    let mut quote = None;
    for (at, c) in rest.char_indices() {
        match quote {
            Some(open) if c == open => quote = None,
            Some(_) => {}
            None if QUOTES.contains(&c) && rest[at + 1..].contains(c) => quote = Some(c),
            None if rest[at..].starts_with(" | ") => return last + at,
            None => {}
        }
    }
    text.len()
}

/// Whether an expansion among the arguments of a program in `named` can be more than one word: one
/// that is in no quotes of its own there, or a list. All of them are followed in one pass.
fn is_given_many(text: &str, named: &[(&str, usize)]) -> bool {
    let mut named = named.iter().peekable();
    // For the arguments being read: the quotes they are in, and whether a backquote there starts a
    // command and does not end the program's own. More than one name can be in the same place.
    let mut reading: Vec<(Option<char>, bool)> = Vec::new();
    let mut starts = true;
    let mut last = ' ';
    for (at, c) in text.char_indices() {
        if named.next_if(|(_, end)| *end == at).is_some() && !reading.contains(&(None, starts)) {
            reading.push((None, starts));
        }
        let next = &text[at + c.len_utf8()..];
        let many = |(quote, starts): &(Option<char>, bool)| match (quote, c) {
            (Some(_), '$') => is_a_list(next),
            (None, '$') => true,
            (None, '`') => *starts,
            _ => false,
        };
        if reading.iter().any(many) {
            return true;
        }
        let ends = matches!(c, '`' | '\n' | ';' | '|' | ')')
            || c == '&' && last != '>' && !next.starts_with('>');
        reading.retain(|(quote, _)| quote.is_some() || !ends);
        if QUOTES.contains(&c) {
            for (quote, _) in &mut reading {
                *quote = match *quote {
                    None => Some(c),
                    Some(open) => Some(open).filter(|open| *open != c),
                };
            }
        }
        starts ^= c == '`';
        last = c;
    }
    false
}

/// `$@` and `${NAME[@]}` are as many words in quotes as they have.
fn is_a_list(name: &str) -> bool {
    let Some(braced) = name.strip_prefix('{') else {
        return name.starts_with('@');
    };
    let after = braced
        .trim_start_matches(['!', '#'])
        .trim_start_matches(|c: char| c.is_ascii_alphanumeric() || c == '_');
    braced.starts_with('@') || after.starts_with("[@]")
}
