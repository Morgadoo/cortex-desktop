//! Wikipedia's Action API, asked only when the keyless engines gave nothing for a question
//! (`docs/pesquisa-na-web.md`). One request at a time, at most two per search (two language
//! editions), and an answer that says to wait is obeyed: no retry, and nothing is asked again
//! until the time it gave has passed.

use std::future::Future;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use scraper::Html;
use serde::{Deserialize, Serialize};

use super::{relevance, Hit};
use crate::chat::egress;
use crate::chat::error::ChatError;
use crate::support::settings_file::SettingsFile;

const TIMEOUT: Duration = Duration::from_secs(8);
/// Characters of each article's introduction.
const EXTRACT: &str = "600";
/// How long to stay quiet when told to wait without being told for how long.
const DEFAULT_WAIT: Duration = Duration::from_secs(60);
const LONGEST_WAIT: Duration = Duration::from_secs(3600);

/// Until when nothing is asked, in seconds since 1970. Kept on disk, so that it holds after a
/// restart and for the command line too. Its path is also the lock that makes requests one at a
/// time.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Quiet {
    until: u64,
}

const QUIET: SettingsFile<Quiet> = SettingsFile::plain("chat/wikipedia-wait.json");

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

/// What came back for one request.
pub(super) struct Reply {
    pub status: u16,
    pub retry_after: Option<String>,
    pub body: String,
}

/// Why no more is asked for this search.
#[derive(Debug, PartialEq)]
enum Stop {
    Wait(Duration),
    Failed(String),
}

/// The query without its `site:` filters and `OR`, and the sites it was limited to.
fn split_sites(query: &str) -> (String, Vec<String>) {
    let mut sites = Vec::new();
    let words: Vec<&str> = query
        .split_whitespace()
        .filter(|word| {
            let bare = word.trim_start_matches('(').trim_end_matches(')');
            match bare.strip_prefix("site:") {
                Some(site) => {
                    sites.extend(super::clean_sites(&[site.to_string()]));
                    false
                }
                None => *word != "OR",
            }
        })
        .collect();
    (words.join(" "), sites)
}

/// The language of a query, when its script or its common words tell. A query of names or
/// key words often tells nothing.
fn language_of(query: &str) -> Option<&'static str> {
    let has = |from: char, to: char| query.chars().any(|c| (from..=to).contains(&c));
    for (from, to, code) in [
        ('\u{3040}', '\u{30FF}', "ja"),
        ('\u{AC00}', '\u{D7AF}', "ko"),
        ('\u{3400}', '\u{9FFF}', "zh"),
        ('\u{0600}', '\u{06FF}', "ar"),
        ('\u{0400}', '\u{04FF}', "ru"),
        ('\u{0370}', '\u{03FF}', "el"),
        ('\u{0590}', '\u{05FF}', "he"),
        ('\u{0900}', '\u{097F}', "hi"),
    ] {
        if has(from, to) {
            return Some(code);
        }
    }
    const WORDS: &[(&str, &str)] = &[
        (
            "en",
            "the of is are was what who how when where which why and today news price for",
        ),
        (
            "pt",
            "qual quais quem como onde quando dos das uma não mais são hoje notícias preço em é",
        ),
        (
            "es",
            "cuál cuáles quién cómo dónde cuándo los las una más hoy noticias precio del el y",
        ),
        (
            "fr",
            "quel quelle quels qui comment où quand les des une plus est le du aujourd actualités prix",
        ),
        (
            "de",
            "der die das und ist wie was wer wann wo ein eine heute nachrichten preis von",
        ),
    ];
    let lower = query.to_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| !c.is_alphabetic())
        .filter(|w| !w.is_empty())
        .collect();
    let mut scores: Vec<(usize, &str)> = WORDS
        .iter()
        .map(|(code, list)| {
            let mut score = words
                .iter()
                .filter(|w| list.split(' ').any(|l| l == **w))
                .count();
            // Letters that only one of these languages writes.
            let own: &[char] = match *code {
                "pt" => &['ã', 'õ'],
                "es" => &['ñ', '¿', '¡'],
                "de" => &['ß', 'ä'],
                _ => &[],
            };
            score += 2 * usize::from(lower.contains(own));
            (score, *code)
        })
        .collect();
    scores.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    (scores[0].0 > scores[1].0).then_some(scores[0].1)
}

/// The language editions to ask, in order, at most two: the query's (or else the interface's),
/// then English, or the interface's when the query's was English. A search limited to sites is
/// only for Wikipedia when one of them is, and one edition among them is the only one asked.
/// Empty when Wikipedia is not to be asked.
fn editions(query: &str, sites: &[String], interface: &str) -> Vec<String> {
    let interface = interface.split(['-', '_']).next().unwrap_or_default();
    let interface = Some(interface.to_ascii_lowercase())
        .filter(|c| (2..=3).contains(&c.len()) && c.bytes().all(|b| b.is_ascii_lowercase()));
    let first = language_of(query)
        .map(str::to_string)
        .or_else(|| interface.clone())
        .unwrap_or_else(|| "en".into());
    let second = if first != "en" {
        Some("en".to_string())
    } else {
        interface.filter(|c| c != "en")
    };
    if !sites.is_empty() && !sites.iter().any(|s| s == "wikipedia.org") {
        // Only an edition itself: `clean_sites` has already turned a phone's host into it.
        return sites
            .iter()
            .filter_map(|s| s.strip_suffix(".wikipedia.org"))
            .filter(|code| !code.contains('.') && !matches!(*code, "www" | "m"))
            .take(2)
            .map(str::to_string)
            .collect();
    }
    std::iter::once(first).chain(second).collect()
}

/// An extract as plain text: tags and entities resolved, spaces collapsed.
fn plain(html: &str) -> String {
    Html::parse_fragment(html)
        .root_element()
        .text()
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// The pages in an answer, best first.
fn parse(body: &serde_json::Value) -> Vec<Hit> {
    let mut pages: Vec<&serde_json::Value> = body
        .pointer("/query/pages")
        .and_then(serde_json::Value::as_array)
        .map(|pages| pages.iter().collect())
        .unwrap_or_default();
    pages.sort_by_key(|p| p.get("index").and_then(serde_json::Value::as_u64));
    let field = |page: &serde_json::Value, name: &str| {
        page.get(name)
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_string()
    };
    pages
        .into_iter()
        .map(|page| Hit {
            title: field(page, "title"),
            url: field(page, "fullurl"),
            snippet: plain(&field(page, "extract")),
        })
        .filter(|h| h.url.starts_with("https://") && !h.title.is_empty())
        .collect()
}

/// The pages of one reply, or why nothing more is asked. The API also answers 200 with an
/// `error` in the body.
fn read(reply: &Reply) -> Result<Vec<Hit>, Stop> {
    let wait = || {
        let told = reply
            .retry_after
            .as_deref()
            .and_then(|v| v.trim().parse().ok())
            .map(Duration::from_secs);
        Stop::Wait(told.unwrap_or(DEFAULT_WAIT).min(LONGEST_WAIT))
    };
    if reply.status == 429 || (reply.status == 503 && reply.retry_after.is_some()) {
        return Err(wait());
    }
    if reply.status != 200 {
        return Err(Stop::Failed(format!(
            "Wikipedia refused the search (HTTP {})",
            reply.status
        )));
    }
    let body: serde_json::Value = serde_json::from_str(&reply.body)
        .map_err(|_| Stop::Failed("Wikipedia sent an answer that could not be read".into()))?;
    match body
        .pointer("/error/code")
        .and_then(serde_json::Value::as_str)
    {
        Some("ratelimited" | "maxlag" | "cirrussearch-too-busy-error") => Err(wait()),
        Some(code) => Err(Stop::Failed(format!("Wikipedia: {code}"))),
        None => Ok(parse(&body)),
    }
}

async fn send(
    pass: egress::Pass,
    url: String,
    params: Vec<(&'static str, String)>,
) -> Result<Reply, ChatError> {
    let response = (pass.client(&url, TIMEOUT)?.direct())
        .get(url)
        .query(&params)
        .send()
        .await
        .map_err(|e| super::no_answer("Wikipedia", e))?;
    Ok(Reply {
        status: response.status().as_u16(),
        retry_after: response
            .headers()
            .get(reqwest::header::RETRY_AFTER)
            .and_then(|v| v.to_str().ok())
            .map(str::to_string),
        body: response
            .text()
            .await
            .map_err(|e| super::no_answer("Wikipedia", egress::Failed::Http(e)))?,
    })
}

/// Up to `max` articles that answer `query`, from the first edition that has any. The error is
/// read after the engines' own refusals; `None` means Wikipedia was not asked.
pub(super) async fn search(
    config_dir: &Path,
    query: &str,
    max: usize,
) -> Option<Result<Vec<Hit>, ChatError>> {
    let interface = crate::chat::ui_language::shown_code(config_dir);
    let pass = egress::Pass::new(config_dir, egress::Purpose::WebSearch);
    let send = |url, params| send(pass.clone(), url, params);
    ask(config_dir, query, max, &interface, send).await
}

async fn ask<F, R>(
    config_dir: &Path,
    query: &str,
    max: usize,
    interface: &str,
    mut send: F,
) -> Option<Result<Vec<Hit>, ChatError>>
where
    F: FnMut(String, Vec<(&'static str, String)>) -> R,
    R: Future<Output = Result<Reply, ChatError>>,
{
    // Never on Private, also when Private allows the chosen engine to search.
    if egress::private_in(config_dir) {
        return None;
    }
    let (subject, sites) = split_sites(query);
    let subject: String = subject.chars().take(300).collect();
    let editions = editions(&subject, &sites, interface);
    if subject.is_empty() || editions.is_empty() {
        return None;
    }
    // Waited for on a blocking thread, then held over the requests: every holder waits there.
    let path = QUIET.path(config_dir);
    let _one_at_a_time = tokio::task::spawn_blocking(move || cortex_store::file_lock::hold(&path))
        .await
        .ok()?;
    if now() < QUIET.load(config_dir).until {
        return Some(Err(ChatError::Invalid("Wikipedia asked to wait".into())));
    }
    for edition in editions {
        let url = format!("https://{edition}.wikipedia.org/w/api.php");
        // Again: the lock and another edition were waited for.
        if egress::private_in(config_dir) {
            return None;
        }
        let params = [
            ("action", "query"),
            ("format", "json"),
            ("formatversion", "2"),
            ("generator", "search"),
            ("gsrsearch", subject.as_str()),
            ("gsrlimit", &max.clamp(1, 8).to_string()),
            ("prop", "extracts|info"),
            ("exintro", "1"),
            ("explaintext", "1"),
            ("exchars", EXTRACT),
            ("exlimit", "max"),
            ("inprop", "url"),
        ]
        .map(|(name, value)| (name, value.to_string()))
        .to_vec();
        crate::chat::audit::searching(config_dir, "Wikipedia");
        let pages = match send(url, params).await {
            Ok(reply) => read(&reply),
            Err(e) => Err(Stop::Failed(e.to_string())),
        };
        match pages {
            Ok(hits) => {
                let hits = relevance::about(&subject, hits);
                if !hits.is_empty() {
                    return Some(Ok(hits));
                }
            }
            Err(Stop::Wait(time)) => {
                let quiet = Quiet {
                    until: now() + time.as_secs(),
                };
                if let Err(e) = QUIET.save(config_dir, &quiet) {
                    log::warn!("Wikipedia's wait not kept: {e}");
                }
                return Some(Err(ChatError::Invalid("Wikipedia asked to wait".into())));
            }
            Err(Stop::Failed(why)) => return Some(Err(ChatError::Invalid(why))),
        }
    }
    Some(Err(ChatError::Invalid(
        "Wikipedia had nothing about it".into(),
    )))
}

#[cfg(test)]
mod tests;
