//! The part of a found text that is shown: around its first matching word.

use super::*;

/// The text around the first word of `query` found in `text`, at most [`EXCERPT_CHARS`].
pub(super) fn excerpt(text: &str, query: &str) -> String {
    excerpt_limit(text, query, EXCERPT_CHARS)
}

pub(super) fn excerpt_limit(text: &str, query: &str, limit: usize) -> String {
    let lower = text.to_lowercase();
    let start = tokens(query)
        .iter()
        .filter_map(|w| lower.find(w.as_str()))
        .min()
        .filter(|_| lower.len() == text.len())
        .unwrap_or(0);
    // From the start when the match fits; otherwise from a word a little before it.
    let mut from = if start + 60 <= limit {
        0
    } else {
        start.saturating_sub(80.min(limit / 2))
    };
    while !text.is_char_boundary(from) {
        from -= 1;
    }
    if from > 0 {
        if let Some(space) = text[from..start].find(char::is_whitespace) {
            from += space + 1;
        }
    }
    let body = clip(&text[from..], limit);
    if from > 0 {
        format!("…{body}")
    } else {
        body
    }
}
