//! The text work behind `fs_edit` and `fs_read` that a weaker model leans on (change
//! `dogfood-fixes-1`): an edit that finds its text in more than one place is refused with the
//! line of each, an edit that finds it nowhere is told the closest lines, a done edit shows the
//! lines around it, and a read by lines comes back numbered as `cat -n` numbers them.
//!
//! The closest-lines hint follows OpenCode's `missHint` (`packages/core/src/tool/plugin/edit.ts`,
//! MIT, © 2025 opencode): each line of the text that was not found votes for where it would start
//! in the file, and the place most lines agree on is shown. Written again here in Rust.

/// Lines of context shown above and below a change.
const CONTEXT: usize = 4;
/// The most lines a snippet or a hint shows.
const MAX_SHOWN: usize = 40;
/// How alike a single line must be to the text's first line to be offered as the closest.
const CLOSE_ENOUGH: f32 = 0.6;

/// Lines `from..to` (0-based, end excluded) of `text`, each numbered from 1 with a tab, as
/// `cat -n` does, so the model can tell the number from the text it copies.
pub(super) fn numbered(lines: &[&str], from: usize, to: usize) -> String {
    let to = to.min(lines.len());
    (from.min(to)..to)
        .map(|i| format!("{:>6}\t{}", i + 1, lines[i]))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The text's lines without their endings, `\r` included.
pub(super) fn lines_of(text: &str) -> Vec<&str> {
    text.split('\n')
        .map(|l| l.strip_suffix('\r').unwrap_or(l))
        .collect()
}

/// The 1-based line where byte `at` of `text` falls.
fn line_at(text: &str, at: usize) -> usize {
    text[..at].bytes().filter(|b| *b == b'\n').count() + 1
}

/// Where `needle` starts in `text`, every time, without overlaps.
pub(super) fn matches(text: &str, needle: &str) -> Vec<usize> {
    if needle.is_empty() {
        return Vec::new();
    }
    text.match_indices(needle).map(|(at, _)| at).collect()
}

/// What the model is told when `old` is in the file more than once and it did not ask for every
/// one: the line of each, and how to choose.
pub(super) fn ambiguous(text: &str, at: &[usize]) -> String {
    let lines: Vec<String> = at
        .iter()
        .take(20)
        .map(|a| line_at(text, *a).to_string())
        .collect();
    let more = if at.len() > 20 { ", …" } else { "" };
    format!(
        "old_string is in the file {} times (lines {}{more}), so nothing was changed. Include more \
         of the surrounding lines in old_string so it matches only the place you mean, or set \
         replace_all to true to change every one.",
        at.len(),
        lines.join(", ")
    )
}

/// The lines around a change that starts at byte `at` of the edited `text` and spans the
/// replacement `new`: what the model checks instead of reading the file again.
pub(super) fn snippet(text: &str, at: usize, new: &str) -> String {
    let lines = lines_of(text);
    let first = line_at(text, at) - 1;
    let spans = new.matches('\n').count() + 1;
    let from = first.saturating_sub(CONTEXT);
    let to = (first + spans + CONTEXT).min(from + MAX_SHOWN);
    numbered(&lines, from, to)
}

/// What the model is told when `old` is not in the file: the lines most like it, numbered, or
/// that `new` is already there; plain "not found" when nothing comes close.
pub(super) fn miss_hint(text: &str, old: &str, new: &str) -> String {
    let mut message = String::from("old_string was not found in the file, so nothing was changed.");
    let file = lines_of(text);
    if !new.trim().is_empty() && text.contains(new) {
        let at = text.find(new).map_or(1, |a| line_at(text, a));
        message.push_str(&format!(
            " new_string is already in the file at line {at}: the edit may already be applied. \
             Read the file before trying again."
        ));
        return message;
    }
    if let Some((from, to)) = voted_place(&file, old).or_else(|| closest_line(&file, old)) {
        message.push_str(
            " The closest lines in the file are below (the number and tab before each line are \
             not part of the file). Copy old_string from them exactly, spaces included:\n",
        );
        message.push_str(&numbered(&file, from, to));
    } else {
        message.push_str(" Read the file (with start_line) and copy the exact text.");
    }
    message
}

/// Where most of `old`'s lines would put its first line, if at least half of them agree: the
/// window to show, with two lines of context.
fn voted_place(file: &[&str], old: &str) -> Option<(usize, usize)> {
    let wanted: Vec<(usize, &str)> = lines_of(old)
        .into_iter()
        .enumerate()
        .map(|(i, l)| (i, l.trim()))
        .filter(|(_, l)| l.len() > 2)
        .collect();
    if wanted.is_empty() {
        return None;
    }
    let mut votes: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
    for (offset, line) in &wanted {
        for (at, candidate) in file.iter().enumerate() {
            if candidate.trim() == *line && at >= *offset {
                *votes.entry(at - offset).or_default() += 1;
            }
        }
    }
    // The most votes, and the earliest place among equals, so the answer does not depend on the
    // map's order.
    let (start, count) = votes
        .into_iter()
        .max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(&a.0)))?;
    if count * 2 < wanted.len() {
        return None;
    }
    let spans = old.matches('\n').count() + 1;
    let from = start.saturating_sub(2);
    Some((from, (start + spans + 2).min(from + MAX_SHOWN)))
}

/// The one line most like `old`'s first non-blank line, when it is alike enough: a typo or a
/// changed word in a one-line edit.
fn closest_line(file: &[&str], old: &str) -> Option<(usize, usize)> {
    let first = lines_of(old)
        .into_iter()
        .map(str::trim)
        .find(|l| !l.is_empty())?;
    let (at, ratio) = file
        .iter()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty())
        .map(|(i, l)| (i, similar::TextDiff::from_chars(l.trim(), first).ratio()))
        .max_by(|a, b| a.1.total_cmp(&b.1))?;
    (ratio >= CLOSE_ENOUGH).then(|| (at.saturating_sub(3), at + 4))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "fn a() {\n    one();\n}\n\nfn b() {\n    one();\n}\n";

    #[test]
    fn numbering_looks_like_cat_n() {
        let lines = lines_of("x\r\ny\nz");
        assert_eq!(numbered(&lines, 1, 3), "     2\ty\n     3\tz");
        assert_eq!(numbered(&lines, 2, 99), "     3\tz", "past the end is cut");
    }

    #[test]
    fn an_ambiguous_old_string_names_each_line() {
        let at = matches(FILE, "one();");
        assert_eq!(at.len(), 2);
        let told = ambiguous(FILE, &at);
        assert!(told.contains("2 times (lines 2, 6)"), "{told}");
        assert!(told.contains("replace_all"), "{told}");
    }

    #[test]
    fn a_snippet_shows_the_change_with_numbered_context() {
        let text = (1..=20)
            .map(|i| format!("line {i}"))
            .collect::<Vec<_>>()
            .join("\n");
        let at = text.find("line 10").unwrap();
        let shown = snippet(&text, at, "line 10");
        assert!(shown.starts_with("     6\tline 6"), "{shown}");
        assert!(shown.ends_with("    14\tline 14"), "{shown}");
        // A replacement over several lines shows them all.
        let shown = snippet(&text, at, "a\nb\nc");
        assert!(shown.ends_with("    16\tline 16"), "{shown}");
    }

    #[test]
    fn a_miss_shows_the_lines_most_of_the_text_agrees_on() {
        let file = "use x;\n\nfn render() {\n    let rows = h('div', {});\n    return rows;\n}\n";
        // The model invented the last line, as the dogfood's mistral did.
        let old = "    let rows = h('div', {});\n    return rows;\n} } }";
        let told = miss_hint(file, old, "    let rows = [];");
        assert!(
            told.contains("     4\t    let rows = h('div', {});"),
            "{told}"
        );
        assert!(told.contains("     5\t    return rows;"), "{told}");
        assert!(!told.contains("     1\tuse x;"), "only the window: {told}");
    }

    #[test]
    fn a_one_line_typo_finds_the_closest_line() {
        let told = miss_hint(FILE, "fn bb() {", "fn c() {");
        assert!(told.contains("     5\tfn b() {"), "{told}");
    }

    #[test]
    fn an_edit_already_made_says_so() {
        let told = miss_hint(FILE, "fn old() {", "fn b() {");
        assert!(told.contains("already in the file at line 5"), "{told}");
    }

    #[test]
    fn nothing_close_says_only_not_found() {
        let told = miss_hint(FILE, "completely unrelated text here", "x");
        assert!(told.starts_with("old_string was not found"), "{told}");
        assert!(!told.contains('\t'), "no lines: {told}");
    }
}
