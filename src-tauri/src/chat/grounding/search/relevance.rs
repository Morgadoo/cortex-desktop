//! Whether a keyless engine's page answers the query that was sent. Bing serves clients it takes
//! for programs a page about something else, under the right title and with the query in its own
//! search box, so the results themselves are compared with the query.
//!
//! Only the scraped pages are checked. SearXNG, Brave and Tavily answer through their APIs, and
//! a result there may rightly share no word with the query.

use super::Hit;

/// Words that match almost any page, in the languages of the interface.
const STOPWORDS: &[&str] = &[
    "and", "are", "best", "can", "mais", "more", "most", "did", "does", "for", "from", "how",
    "its", "the", "this", "that", "was", "what", "when", "where", "which", "who", "why", "with",
    "you", "your", "about", "como", "com", "dos", "das", "por", "para", "que", "uma", "qual",
    "onde", "los", "las", "una", "les", "des", "pour", "que", "der", "die", "und", "das", "ist",
    "wie", "was",
];

/// Lowercase, without the accents of Latin letters, so `brás` finds `Bras`.
fn fold(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|c| match c {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'a',
            'ç' => 'c',
            'è' | 'é' | 'ê' | 'ë' => 'e',
            'ì' | 'í' | 'î' | 'ï' => 'i',
            'ñ' => 'n',
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' => 'o',
            'ù' | 'ú' | 'û' | 'ü' => 'u',
            'ý' | 'ÿ' => 'y',
            c => c,
        })
        .collect()
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
}

/// Scripts written without spaces between words, or with particles joined to them.
fn unspaced(c: char) -> bool {
    matches!(c,
        '\u{0E00}'..='\u{0EFF}'      // Thai, Lao
        | '\u{3040}'..='\u{30FF}'    // Japanese kana
        | '\u{3400}'..='\u{9FFF}'    // Han
        | '\u{AC00}'..='\u{D7AF}'    // Hangul
        | '\u{F900}'..='\u{FAFF}')
}

/// What to look for: words of the query, or pairs of characters where words are not spaced.
/// `site:` filters and `OR` are the engine's, not the subject's.
fn terms(query: &str) -> Vec<String> {
    let subject = query
        .split_whitespace()
        .filter(|w| !w.trim_start_matches('(').starts_with("site:") && *w != "OR")
        .collect::<Vec<_>>()
        .join(" ");
    let subject = fold(&subject);
    let mut out: Vec<String> = Vec::new();
    for word in words(&subject) {
        if word.chars().any(unspaced) {
            let chars: Vec<char> = word.chars().collect();
            if chars.len() < 3 {
                out.push(word.to_string());
            } else {
                out.extend(chars.windows(2).map(|w| w.iter().collect()));
            }
        } else {
            let telling = word.chars().count() >= 3 || word.chars().any(|c| c.is_ascii_digit());
            if telling && !STOPWORDS.contains(&word) {
                // The singular also finds the plural.
                let stem = match word.strip_suffix('s') {
                    Some(stem) if stem.chars().count() > 3 => stem,
                    _ => word,
                };
                out.push(stem.to_string());
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

/// How many of the terms a result's title, description or address has.
fn matched(hit: &Hit, terms: &[String]) -> usize {
    let text = fold(&format!("{} {} {}", hit.title, hit.snippet, hit.url));
    let found: Vec<&str> = words(&text).collect();
    terms
        .iter()
        .filter(|term| {
            if term.chars().any(unspaced) {
                text.contains(term.as_str())
            } else {
                found.iter().any(|w| w.starts_with(term.as_str()))
            }
        })
        .count()
}

/// The results that belong to `query`, or `None` when the page is about something else: fewer
/// than two results (or the only one) have two of its words (or its only word).
pub(super) fn answering(query: &str, hits: Vec<Hit>) -> Option<Vec<Hit>> {
    let terms = terms(query);
    // A query of nothing but short and common words cannot be judged.
    if terms.is_empty() {
        return Some(hits);
    }
    let needed = terms.len().min(2);
    let close = hits.iter().filter(|h| matched(h, &terms) >= needed).count();
    if close < hits.len().clamp(1, 2) {
        return None;
    }
    // A query with three words or more is about more than any one of them: a page with a
    // single one, such as "What is a mountain?" for the highest in Europe, is not an answer.
    let least = if terms.len() >= 3 { 2 } else { 1 };
    Some(
        hits.into_iter()
            .filter(|h| matched(h, &terms) >= least)
            .collect(),
    )
}

/// Wikipedia's articles that are about `query`. Its API searches what was sent, so the pages are
/// judged one by one, and a short title named in the query counts: "Luís de Camões" for "Camões
/// biografia".
pub(super) fn about(query: &str, hits: Vec<Hit>) -> Vec<Hit> {
    let terms = terms(query);
    if terms.is_empty() {
        return hits;
    }
    let needed = terms.len().min(2);
    hits.into_iter()
        .filter(|h| {
            let title = Hit {
                title: h.title.clone(),
                url: String::new(),
                snippet: String::new(),
            };
            matched(h, &terms) >= needed || matched(&title, &terms) > 0
        })
        .collect()
}

/// Whether the text in a page's own search box is the query that was sent.
pub(super) fn same_query(sent: &str, shown: &str) -> bool {
    let plain = |s: &str| fold(s).split_whitespace().collect::<Vec<_>>().join(" ");
    plain(sent) == plain(shown)
}
