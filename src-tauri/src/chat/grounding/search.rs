//! Web search for the `web_search` tool.
//!
//! Keyless by default: Bing's HTML results page, with DuckDuckGo's as a fallback, both parsed
//! with `scraper`. A page is used only if it answers the query (see [`relevance`]); when neither
//! does, the search fails. A robot check is not worked around. Settings can name another engine, as Open WebUI and Onyx allow: a SearXNG
//! instance (self-hosted, private), Brave Search or Tavily (API keys in the keychain). When the
//! chosen engine fails, the keyless search answers instead. When the keyless engine is the chosen
//! one and both pages fail, Wikipedia is asked ([`wikipedia`]), and what it gives is marked.

use crate::chat::egress::{self, Key, Purpose};
use crate::chat::error::ChatError;
use std::path::Path;

use crate::support::settings_file::SettingsFile;
use std::time::Duration;

use base64::Engine;
use scraper::Selector;
use serde::Serialize;

mod relevance;
mod wikipedia;

/// What a search found.
#[derive(Debug)]
pub(in crate::chat) struct Found {
    pub hits: Vec<Hit>,
    /// The web search failed and these are from Wikipedia alone: why it failed.
    pub only_wikipedia: Option<String>,
}

impl From<Vec<Hit>> for Found {
    fn from(hits: Vec<Hit>) -> Self {
        Self {
            hits,
            only_wikipedia: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Hit {
    pub title: String,
    pub url: String,
    pub snippet: String,
}

fn text_of(element: scraper::ElementRef<'_>) -> String {
    element
        .text()
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Bing wraps result links as `/ck/a?...&u=a1<base64url of the target>`.
fn unwrap_bing(href: &str) -> Option<String> {
    let parsed = url::Url::parse(href).ok()?;
    if !parsed.host_str().is_some_and(|h| h.ends_with("bing.com")) {
        return Some(href.to_string());
    }
    let encoded = parsed.query_pairs().find(|(k, _)| k == "u")?.1.into_owned();
    let encoded = encoded.strip_prefix("a1").unwrap_or(&encoded);
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(encoded.trim_end_matches('='))
        .ok()?;
    String::from_utf8(bytes)
        .ok()
        .filter(|u| u.starts_with("http"))
}

pub(in crate::chat::grounding) fn parse_bing(html: &str) -> Vec<Hit> {
    let doc = crate::support::html::document(html);
    let item = Selector::parse("li.b_algo").expect("selector");
    let link = Selector::parse("h2 a").expect("selector");
    let snippet =
        Selector::parse(".b_caption p, p.b_lineclamp2, p.b_lineclamp3, p.b_lineclamp4, p")
            .expect("selector");
    doc.select(&item)
        .filter_map(|li| {
            let a = li.select(&link).next()?;
            let url = unwrap_bing(a.value().attr("href")?)?;
            let title = text_of(a);
            let snippet = li.select(&snippet).next().map(text_of).unwrap_or_default();
            (!title.is_empty()).then_some(Hit {
                title,
                url,
                snippet,
            })
        })
        .collect()
}

/// DuckDuckGo wraps result links as `//duckduckgo.com/l/?uddg=<percent-encoded target>`.
fn unwrap_ddg(href: &str) -> Option<String> {
    let absolute = if href.starts_with("//") {
        format!("https:{href}")
    } else {
        href.to_string()
    };
    let parsed = url::Url::parse(&absolute).ok()?;
    match parsed.query_pairs().find(|(k, _)| k == "uddg") {
        Some((_, target)) => Some(target.into_owned()),
        None => Some(absolute),
    }
}

pub(in crate::chat::grounding) fn parse_ddg(html: &str) -> Vec<Hit> {
    let doc = crate::support::html::document(html);
    let item = Selector::parse(".result").expect("selector");
    let link = Selector::parse("a.result__a").expect("selector");
    let snippet = Selector::parse(".result__snippet").expect("selector");
    doc.select(&item)
        .filter_map(|r| {
            let a = r.select(&link).next()?;
            let url = unwrap_ddg(a.value().attr("href")?)?;
            let title = text_of(a);
            let snippet = r.select(&snippet).next().map(text_of).unwrap_or_default();
            (!title.is_empty() && !url.contains("duckduckgo.com/y.js")).then_some(Hit {
                title,
                url,
                snippet,
            })
        })
        .collect()
}

/// The engines' addresses, which the egress gate is asked about before each request.
const BING: &str = "https://www.bing.com/search";
const DUCKDUCKGO: &str = "https://html.duckduckgo.com/html/";
const BRAVE: &str = "https://api.search.brave.com/res/v1/web/search";
const TAVILY: &str = "https://api.tavily.com/search";

const WAIT: Duration = Duration::from_secs(15);

/// The gate is asked before each request, so also between two engines and after the keychain.
fn client(config_dir: &Path, url: &str) -> Result<egress::Client, ChatError> {
    let pass = egress::Pass::new(config_dir, Purpose::WebSearch);
    pass.check(url)?;
    pass.client(url, WAIT)
}

pub const SECRET: &str = "web-search";
pub const ENGINES: &[&str] = &["auto", "searxng", "brave", "tavily"];

#[derive(Debug, Clone, Serialize, serde::Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct SearchSettings {
    /// `auto` (keyless), `searxng`, `brave` or `tavily`.
    pub engine: String,
    /// SearXNG: the instance's address.
    pub base_url: String,
    /// Whether a key is saved in the keychain (never the key itself).
    pub has_key: bool,
}

impl Default for SearchSettings {
    fn default() -> Self {
        Self {
            engine: "auto".into(),
            base_url: String::new(),
            has_key: false,
        }
    }
}

const SEARCH_FILE: SettingsFile<SearchSettings> = SettingsFile::sealed("chat/search.json");

pub(in crate::chat) fn load_settings(config_dir: &Path) -> SearchSettings {
    SEARCH_FILE.load(config_dir)
}

pub(in crate::chat) fn save_settings(
    config_dir: &std::path::Path,
    settings: &SearchSettings,
) -> Result<(), ChatError> {
    let mut s = settings.clone();
    if !ENGINES.contains(&s.engine.as_str()) {
        s.engine = "auto".into();
    }
    s.base_url = s.base_url.trim().trim_end_matches('/').to_string();
    SEARCH_FILE
        .save(config_dir, &s)
        .map_err(String::from)
        .map_err(ChatError::Invalid)
}

async fn key(address: &str) -> Result<Option<Key>, ChatError> {
    Key::saved(SECRET, address).await
}

/// The service whose key is saved for `engine`; none for one that takes no key.
pub(in crate::chat) fn key_address(engine: &str) -> Option<&'static str> {
    match engine {
        "brave" => Some(BRAVE),
        "tavily" => Some(TAVILY),
        _ => None,
    }
}

/// SearXNG's JSON results (`format=json` must be enabled on the instance).
pub(in crate::chat::grounding) fn parse_searxng(body: &serde_json::Value) -> Vec<Hit> {
    hits_from(body.get("results"), "title", "url", "content")
}

/// Brave Search API: `web.results`.
pub(in crate::chat::grounding) fn parse_brave(body: &serde_json::Value) -> Vec<Hit> {
    hits_from(body.pointer("/web/results"), "title", "url", "description")
}

/// Tavily: `results`.
pub(in crate::chat::grounding) fn parse_tavily(body: &serde_json::Value) -> Vec<Hit> {
    hits_from(body.get("results"), "title", "url", "content")
}

fn hits_from(list: Option<&serde_json::Value>, title: &str, url: &str, snippet: &str) -> Vec<Hit> {
    let field = |v: &serde_json::Value, k: &str| {
        v.get(k)
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_string()
    };
    list.and_then(serde_json::Value::as_array)
        .map(|items| {
            items
                .iter()
                .map(|v| Hit {
                    title: strip_tags(&field(v, title)),
                    url: field(v, url),
                    snippet: strip_tags(&field(v, snippet)),
                })
                .filter(|h| h.url.starts_with("http") && !h.title.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

/// Brave marks matches with `<strong>`; plain text reads better in a tool result.
fn strip_tags(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut inside = false;
    for c in text.chars() {
        match c {
            '<' => inside = true,
            '>' => inside = false,
            c if !inside => out.push(c),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Searches with the engine chosen in Settings, or the keyless one; a failing engine falls back.
/// How recent results must be (Open WebUI's and Onyx's time filters): `day`, `week`, `month`
/// or `year`; anything else means any time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recency {
    Day,
    Week,
    Month,
    Year,
}

impl Recency {
    pub fn parse(text: &str) -> Option<Self> {
        match text.trim().to_lowercase().as_str() {
            "day" | "24h" | "today" => Some(Self::Day),
            "week" => Some(Self::Week),
            "month" => Some(Self::Month),
            "year" => Some(Self::Year),
            _ => None,
        }
    }

    /// The word SearXNG and Tavily use.
    fn word(self) -> &'static str {
        match self {
            Self::Day => "day",
            Self::Week => "week",
            Self::Month => "month",
            Self::Year => "year",
        }
    }

    /// Brave's `freshness`.
    fn brave(self) -> &'static str {
        match self {
            Self::Day => "pd",
            Self::Week => "pw",
            Self::Month => "pm",
            Self::Year => "py",
        }
    }

    /// DuckDuckGo's `df`.
    fn ddg(self) -> &'static str {
        match self {
            Self::Day => "d",
            Self::Week => "w",
            Self::Month => "m",
            Self::Year => "y",
        }
    }

    /// Bing's `filters` (it has no past-year filter; a year leaves results unfiltered there).
    fn bing(self) -> Option<&'static str> {
        match self {
            Self::Day => Some("ex1:\"ez1\""),
            Self::Week => Some("ex1:\"ez2\""),
            Self::Month => Some("ex1:\"ez3\""),
            Self::Year => None,
        }
    }
}

/// Domains to keep results to, from what a model sent: bare hosts like `docs.rs`, lowercase,
/// without scheme, `www.` or path; at most 5.
pub(in crate::chat) fn clean_sites(values: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for v in values {
        let v = v.trim().to_lowercase();
        let v = v.trim_start_matches("site:");
        let v = v.split("://").last().unwrap_or_default();
        let host = v
            .split(['/', '?', '#'])
            .next()
            .unwrap_or_default()
            .trim_start_matches("www.")
            .trim_end_matches('.');
        // A phone's Wikipedia host is the same articles under the edition's own name.
        let host = match host.strip_suffix("m.wikipedia.org") {
            Some(edition) if edition.is_empty() || edition.ends_with('.') => {
                format!("{edition}wikipedia.org")
            }
            _ => host.to_string(),
        };
        if host.contains('.')
            && host
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
            && !out.contains(&host)
        {
            out.push(host);
        }
    }
    out.truncate(5);
    out
}

/// The query with `site:` operators, which Bing, DuckDuckGo, SearXNG and Brave understand.
pub(in crate::chat::grounding) fn with_sites(query: &str, sites: &[String]) -> String {
    match sites {
        [] => query.to_string(),
        [one] => format!("{query} site:{one}"),
        many => format!(
            "{query} ({})",
            many.iter()
                .map(|s| format!("site:{s}"))
                .collect::<Vec<_>>()
                .join(" OR ")
        ),
    }
}

/// Whether a URL is on one of the sites (the site itself or a subdomain of it).
pub(in crate::chat::grounding) fn on_sites(url: &str, sites: &[String]) -> bool {
    let host = url
        .split("://")
        .nth(1)
        .unwrap_or(url)
        .split(['/', '?', '#', ':'])
        .next()
        .unwrap_or_default()
        .to_lowercase();
    sites.is_empty()
        || sites
            .iter()
            .any(|s| host == *s || host.ends_with(&format!(".{s}")))
}

/// Searches only the given sites. Results from other sites are dropped, so an engine that
/// ignores `site:` gives fewer results, never wrong ones.
pub(in crate::chat) async fn search_sites(
    config_dir: &std::path::Path,
    query: &str,
    max: usize,
    recency: Option<Recency>,
    sites: &[String],
) -> Result<Found, ChatError> {
    if sites.is_empty() {
        return search_with(config_dir, query, max, recency).await;
    }
    let settings = load_settings(config_dir);
    let mut found = if settings.engine == "tavily" {
        match tavily(config_dir, query, (max * 2).min(20), recency, sites).await {
            Ok(hits) => hits.into(),
            Err(e) => {
                log::warn!("tavily search failed: {e}");
                search(config_dir, &with_sites(query, sites), 15, recency)
                    .await?
                    .into()
            }
        }
    } else {
        search_with(
            config_dir,
            &with_sites(query, sites),
            (max * 2).min(20),
            recency,
        )
        .await?
    };
    found.hits.retain(|h| on_sites(&h.url, sites));
    found.hits.truncate(max);
    Ok(found)
}

/// The chosen engine's search. `query` may carry `site:` filters.
pub(in crate::chat::grounding) async fn search_with(
    config_dir: &std::path::Path,
    query: &str,
    max: usize,
    recency: Option<Recency>,
) -> Result<Found, ChatError> {
    let settings = load_settings(config_dir);
    if settings.engine == "auto" {
        let scraped = search(config_dir, query, max, recency).await;
        return or_wikipedia(scraped, || wikipedia::search(config_dir, query, max)).await;
    }
    // A chosen engine falls back to the keyless pages only: Wikipedia is for people without one.
    match engine_search(config_dir, &settings, query, max, recency).await {
        Ok(hits) if !hits.is_empty() => Ok(dedup(hits, max).into()),
        Ok(_) => Ok(search(config_dir, query, max, recency).await?.into()),
        // The words were not for another server, so they are not given to a third one either.
        Err(ChatError::Invalid(why)) if why == MOVED => Err(ChatError::Invalid(why)),
        Err(e) => {
            log::warn!(
                "{} search failed, using the keyless search: {e}",
                settings.engine
            );
            Ok(search(config_dir, query, max, recency).await?.into())
        }
    }
}

/// What the model reads with results from Wikipedia alone.
pub(in crate::chat) fn wikipedia_note(why: &str) -> String {
    format!(
        "{why}. These results come only from Wikipedia, an encyclopedia, not from a search of the \
         web. Say that your answer comes from Wikipedia. Do not present them as news, prices, \
         today's events or anything that may have changed since the article was written; if the \
         question asks for that, say plainly that you could not search the web."
    )
}

/// The keyless pages' answer, or Wikipedia's when both pages gave nothing usable. A refusal for
/// another reason (Private) is passed on as it is.
async fn or_wikipedia<F, R>(
    scraped: Result<Vec<Hit>, ChatError>,
    wikipedia: F,
) -> Result<Found, ChatError>
where
    F: FnOnce() -> R,
    R: std::future::Future<Output = Option<Result<Vec<Hit>, ChatError>>>,
{
    let error = match scraped {
        Ok(hits) => return Ok(hits.into()),
        Err(error) => error,
    };
    let text = error.to_string();
    let Some((_, why)) = text.split_once(FAILED) else {
        return Err(error);
    };
    let why = why.trim().trim_end_matches('.');
    match wikipedia().await {
        Some(Ok(hits)) => Ok(Found {
            hits,
            only_wikipedia: Some(why.to_string()),
        }),
        Some(Err(also)) => Err(ChatError::Invalid(format!("{FAILED} {why}; {also}."))),
        None => Err(error),
    }
}

/// What a chosen engine answered. One that sends the search on to another server is not followed.
async fn json(r: reqwest::Response) -> Result<serde_json::Value, ChatError> {
    let status = r.status();
    if status.is_redirection() {
        return Err(ChatError::Invalid(MOVED.into()));
    }
    if !status.is_success() {
        return Err(ChatError::Invalid(format!("HTTP {status}")));
    }
    r.json().await.map_err(ChatError::internal)
}

async fn engine_search(
    config_dir: &std::path::Path,
    settings: &SearchSettings,
    query: &str,
    max: usize,
    recency: Option<Recency>,
) -> Result<Vec<Hit>, ChatError> {
    match settings.engine.as_str() {
        "searxng" => {
            if settings.base_url.is_empty() {
                return Err(ChatError::Invalid("no SearXNG address".into()));
            }
            // A SearXNG on this computer is reachable in Privado; one elsewhere is not.
            let client = client(config_dir, &settings.base_url)?;
            let mut params = vec![("q", query), ("format", "json")];
            if let Some(r) = recency {
                params.push(("time_range", r.word()));
            }
            crate::chat::audit::searching(config_dir, "SearXNG");
            let r = client
                .get(format!("{}/search", settings.base_url))
                .query(&params)
                .send()
                .await?;
            Ok(parse_searxng(&json(r).await?))
        }
        "brave" => {
            let client = client(config_dir, BRAVE)?;
            let key = key(BRAVE)
                .await?
                .ok_or_else(|| ChatError::Invalid("no Brave Search key".into()))?;
            crate::chat::audit::searching(config_dir, "Brave");
            let r = client
                .get(BRAVE)
                .query(&[("q", query), ("count", &max.min(20).to_string())])
                .query(
                    &recency
                        .map(|r| vec![("freshness", r.brave())])
                        .unwrap_or_default(),
                )
                .key("x-subscription-token", "", &key)
                .header("accept", "application/json")
                .send()
                .await?;
            Ok(parse_brave(&json(r).await?))
        }
        "tavily" => tavily(config_dir, query, max, recency, &[]).await,
        other => Err(ChatError::Invalid(format!("unknown engine {other}"))),
    }
}

/// Tavily, which takes the sites as a list instead of `site:` operators.
async fn tavily(
    config_dir: &std::path::Path,
    query: &str,
    max: usize,
    recency: Option<Recency>,
    sites: &[String],
) -> Result<Vec<Hit>, ChatError> {
    let client = client(config_dir, TAVILY)?;
    let key = key(TAVILY)
        .await?
        .ok_or_else(|| ChatError::Invalid("no Tavily key".into()))?;
    let mut body = serde_json::json!({ "query": query, "max_results": max.min(20) });
    if let Some(r) = recency {
        body["time_range"] = r.word().into();
    }
    if !sites.is_empty() {
        body["include_domains"] = sites.into();
    }
    crate::chat::audit::searching(config_dir, "Tavily");
    tavily_answer(client.post(TAVILY).bearer(&key).json(&body)).await
}

async fn tavily_answer(request: egress::Request) -> Result<Vec<Hit>, ChatError> {
    Ok(parse_tavily(&json(request.send().await?).await?))
}

/// One search with a key the person just pasted, so that only a key that works is kept.
pub(in crate::chat) async fn try_tavily_key(
    config_dir: &std::path::Path,
    key: &str,
) -> Result<(), ChatError> {
    let client = client(config_dir, TAVILY)?;
    let Some(key) = Key::new(key, TAVILY) else {
        return key_answer(401);
    };
    // Nothing of the person's: the test only has to be answered.
    let body = serde_json::json!({ "query": "Wikipedia", "max_results": 1 });
    let sent = client.post(TAVILY).bearer(&key).json(&body).send();
    key_answer(sent.await?.status().as_u16())
}

/// What Tavily's answer to the test says about the key.
fn key_answer(status: u16) -> Result<(), ChatError> {
    let why = match status {
        200..=299 => return Ok(()),
        401 | 403 => "Tavily did not accept that key. Copy it again from its page.".to_string(),
        429 | 432 | 433 => "That key has no searches left for now.".to_string(),
        _ => format!("The test search did not work (HTTP {status}). Try again later."),
    };
    Err(ChatError::Invalid(why))
}

/// Marks a search no engine answered, for the chat to say so and offer a search service.
pub(in crate::chat) const FAILED: &str = "[web-search-failed]";

/// Said when the chosen engine sends a search on to another server.
const MOVED: &str = "[web-search-failed] The web search did not work: the search engine you chose sends searches on to another server.";

/// What is said of a service that no request reached.
const UNREACHED: &str = "could not be reached";

/// Said when none was reached. The window (`search-notice.ts`) knows it by these words: it then
/// names the connection, and offers no search key, which would not help.
const OFFLINE: &str = "The web search did not work: there is no connection to the internet.";

/// Why `service` gave no page. Without the address, which is no news to who reads the step.
fn no_answer(service: &str, error: egress::Failed) -> ChatError {
    let connect = error.is_connect();
    error.said(|error| match connect {
        true => format!("{service} {UNREACHED}"),
        false => format!("{service}: {}", error.without_url()),
    })
}

/// What the model reads when a search failed ([`FAILED`]). The window shows the person what comes
/// before "There are no results", and says under the answer what to do about it.
pub(in crate::chat) fn failure_note(error: &str) -> String {
    let reasons = error.split_once("did not work: ").map_or("", |(_, r)| r);
    let offline = !reasons.is_empty()
        && reasons
            .trim_end_matches('.')
            .split("; ")
            .all(|reason| reason.ends_with(UNREACHED));
    let why = if offline {
        format!("{FAILED} {OFFLINE}")
    } else {
        error.to_string()
    };
    format!(
        "{why} There are no results to cite. Tell the user in one short sentence that you could \
         not search the web. Do not say how to set up the search: the app offers that under your \
         answer."
    )
}

/// The text in the page's own search box, when it has one.
fn search_box(html: &str, selector: &str) -> Option<String> {
    let doc = crate::support::html::document(html);
    let selector = Selector::parse(selector).expect("selector");
    doc.select(&selector)
        .find_map(|e| e.value().attr("value"))
        .filter(|v| !v.trim().is_empty())
        .map(str::to_string)
}

/// Why an engine's page is not used.
#[derive(Debug, PartialEq)]
enum Refusal {
    Empty,
    Unrelated,
    RobotCheck,
    Status(u16),
}

impl std::fmt::Display for Refusal {
    /// Read after the engine's name.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refusal::Empty => f.write_str("returned no results"),
            Refusal::Unrelated => f.write_str("sent a page about something else"),
            Refusal::RobotCheck => f.write_str("asked for a robot check"),
            Refusal::Status(status) => write!(f, "refused the search (HTTP {status})"),
        }
    }
}

/// The results on an engine's page, only if they are for `query`.
fn usable(query: &str, shown: Option<String>, hits: Vec<Hit>) -> Result<Vec<Hit>, Refusal> {
    if hits.is_empty() {
        return Err(Refusal::Empty);
    }
    if shown.is_some_and(|shown| !relevance::same_query(query, &shown)) {
        return Err(Refusal::Unrelated);
    }
    relevance::answering(query, hits).ok_or(Refusal::Unrelated)
}

fn bing_page(query: &str, status: u16, html: &str) -> Result<Vec<Hit>, Refusal> {
    if status != 200 {
        return Err(Refusal::Status(status));
    }
    let shown = search_box(html, "input#sb_form_q");
    usable(query, shown, parse_bing(html))
}

fn ddg_page(query: &str, status: u16, html: &str) -> Result<Vec<Hit>, Refusal> {
    // Its robot check comes as 202 with a puzzle. It is left unanswered.
    if status == 202 || html.contains("anomaly-modal") {
        return Err(Refusal::RobotCheck);
    }
    if status != 200 {
        return Err(Refusal::Status(status));
    }
    let shown = search_box(html, "input[name=q]");
    usable(query, shown, parse_ddg(html))
}

async fn page(request: egress::Request) -> Result<(u16, String), egress::Failed> {
    let response = request.send().await?;
    let status = response.status().as_u16();
    let text = response.text().await.map_err(egress::Failed::Http)?;
    Ok((status, text))
}

/// Up to `max` results for `query`, from the first engine that answers it.
pub(in crate::chat::grounding) async fn search(
    config_dir: &std::path::Path,
    query: &str,
    max: usize,
    recency: Option<Recency>,
) -> Result<Vec<Hit>, ChatError> {
    let client = client(config_dir, BING)?;
    let mut errors = Vec::new();

    crate::chat::audit::searching(config_dir, "Bing");
    let bing = client
        .get(BING)
        .query(&[("q", query), ("setlang", "en"), ("count", "15")])
        .query(
            &recency
                .and_then(Recency::bing)
                .map(|f| vec![("filters", f)])
                .unwrap_or_default(),
        );
    match page(bing).await {
        Ok((status, html)) => match bing_page(query, status, &html) {
            Ok(hits) => return Ok(dedup(hits, max)),
            Err(why) => errors.push(format!("Bing {why}")),
        },
        Err(egress::Failed::Refused(why)) => return Err(why),
        Err(e) => errors.push(no_answer("Bing", e).to_string()),
    }

    crate::chat::audit::searching(config_dir, "DuckDuckGo");
    let ddg = client.post(DUCKDUCKGO).form(&match recency {
        Some(r) => vec![("q", query), ("df", r.ddg())],
        None => vec![("q", query)],
    });
    match page(ddg).await {
        Ok((status, html)) => match ddg_page(query, status, &html) {
            Ok(hits) => return Ok(dedup(hits, max)),
            Err(why) => errors.push(format!("DuckDuckGo {why}")),
        },
        Err(egress::Failed::Refused(why)) => return Err(why),
        Err(e) => errors.push(no_answer("DuckDuckGo", e).to_string()),
    }

    log::warn!("web search failed: {}", errors.join("; "));
    Err(ChatError::Invalid(format!(
        "{FAILED} The web search did not work: {}.",
        errors.join("; ")
    )))
}

fn dedup(hits: Vec<Hit>, max: usize) -> Vec<Hit> {
    let mut seen = std::collections::HashSet::new();
    hits.into_iter()
        .filter(|h| seen.insert(h.url.trim_end_matches('/').to_string()))
        .take(max)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Privado: the keyless engines and a SearXNG elsewhere are refused before any request; a
    /// SearXNG on this computer is asked (here nothing answers, so the error is the connection's).
    #[tokio::test]
    async fn privado_keeps_web_search_on_this_computer() {
        let dir = egress::private_folder(false);
        let blocked = |r: Result<Vec<Hit>, ChatError>| {
            r.unwrap_err()
                .to_string()
                .starts_with("[privado-blocked:web-search]")
        };
        assert!(blocked(search(dir.path(), "q", 5, None).await));
        assert!(blocked(
            search_with(dir.path(), "q", 5, None).await.map(|f| f.hits)
        ));
        let engine = |base_url: &str| SearchSettings {
            engine: "searxng".into(),
            base_url: base_url.into(),
            has_key: false,
        };
        let (remote, here) = (
            engine("https://searx.example.org"),
            engine("http://127.0.0.1:9"),
        );
        assert!(blocked(
            engine_search(dir.path(), &remote, "q", 5, None).await
        ));
        assert!(!blocked(
            engine_search(dir.path(), &here, "q", 5, None).await
        ));
    }

    /// Wikipedia is asked only after the keyless pages failed, and its results are marked.
    #[tokio::test]
    async fn wikipedia_is_asked_only_after_both_pages_fail() {
        let asked = std::cell::Cell::new(0);
        let wiki = |answer: Option<Result<Vec<Hit>, ChatError>>| {
            let asked = &asked;
            move || {
                asked.set(asked.get() + 1);
                async move { answer }
            }
        };
        let hit = Hit {
            title: "t".into(),
            url: "https://en.wikipedia.org/wiki/T".into(),
            snippet: String::new(),
        };
        let failed = || ChatError::Invalid(format!("{FAILED} The web search did not work: Bing."));

        let found = or_wikipedia(Ok(vec![hit.clone()]), wiki(None))
            .await
            .unwrap();
        assert!(found.only_wikipedia.is_none());
        let private = ChatError::Invalid("[privado-blocked:web-search] no".into());
        assert!(or_wikipedia(Err(private), wiki(None)).await.is_err());
        assert_eq!(asked.get(), 0);

        let found = or_wikipedia(Err(failed()), wiki(Some(Ok(vec![hit]))))
            .await
            .unwrap();
        assert_eq!(
            found.only_wikipedia.as_deref(),
            Some("The web search did not work: Bing")
        );
        let why = or_wikipedia(
            Err(failed()),
            wiki(Some(Err(ChatError::Invalid("Wikipedia too".into())))),
        )
        .await
        .unwrap_err()
        .to_string();
        assert!(
            why.contains(FAILED) && why.contains("Wikipedia too"),
            "{why}"
        );
        let why = or_wikipedia(Err(failed()), wiki(None)).await.unwrap_err();
        assert_eq!(why.to_string(), failed().to_string());
        assert_eq!(asked.get(), 3);
    }

    /// The words searched for reach only the engine they were meant for.
    #[tokio::test]
    async fn the_words_of_a_search_are_not_sent_on_to_another_server() {
        use axum::http::{header::LOCATION, StatusCode};
        use std::sync::atomic::{AtomicUsize, Ordering};
        async fn serve(app: axum::Router) -> String {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let address = listener.local_addr().unwrap();
            tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
            format!("http://{address}")
        }
        let asked = std::sync::Arc::new(AtomicUsize::new(0));
        let seen = asked.clone();
        let other = serve(axum::Router::new().fallback(move || async move {
            seen.fetch_add(1, Ordering::SeqCst);
            r#"{"results":[]}"#
        }))
        .await;
        for status in [StatusCode::FOUND, StatusCode::TEMPORARY_REDIRECT] {
            let to = format!("{other}/search?q=mine");
            let moved = move || async move { (status, [(LOCATION, to)]) };
            let base_url = serve(axum::Router::new().fallback(moved)).await;
            let dir = tempfile::tempdir().unwrap();
            let settings = SearchSettings {
                engine: "searxng".into(),
                base_url: base_url.clone(),
                ..Default::default()
            };
            save_settings(dir.path(), &settings).unwrap();
            // Nor is another engine asked instead.
            let found = search_with(dir.path(), "mine", 5, None).await;
            assert_eq!(found.unwrap_err().to_string(), MOVED);
            let form = client(dir.path(), &base_url)
                .unwrap()
                .post(&base_url)
                .form(&[("q", "mine")]);
            let _ = form.send().await;
            // Tavily's address is its own: what it answers is read as the others' is.
            let tavily = client(dir.path(), &base_url).unwrap().post(&base_url);
            let found = tavily_answer(tavily.json(&"mine")).await;
            assert_eq!(found.unwrap_err().to_string(), MOVED);
        }
        assert_eq!(asked.load(Ordering::SeqCst), 0);
    }

    /// With no service reached the connection is named, and not three services; one that answered
    /// something else means there is a connection.
    #[tokio::test]
    async fn a_search_without_a_connection_says_so() {
        let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}/?q=secret", closed.local_addr().unwrap());
        drop(closed);
        let dir = tempfile::tempdir().unwrap();
        let error = page(client(dir.path(), &address).unwrap().get(&address))
            .await
            .unwrap_err();
        let bing = no_answer("Bing", error).to_string();
        assert_eq!(bing, "Bing could not be reached");

        let said = |also: &str| {
            failure_note(&format!(
                "{FAILED} The web search did not work: {bing}; {also}."
            ))
        };
        let offline = said("Wikipedia could not be reached");
        assert!(
            offline.starts_with(&format!("{FAILED} {OFFLINE} There are no results")),
            "{offline}"
        );
        let refused = said("DuckDuckGo asked for a robot check");
        assert!(
            refused
                .contains("Bing could not be reached; DuckDuckGo asked for a robot check. There"),
            "{refused}"
        );
    }

    #[test]
    fn bing_results_are_parsed_and_unwrapped() {
        let target =
            base64::engine::general_purpose::URL_SAFE_NO_PAD.encode("https://www.rust-lang.org/");
        let html = format!(
            r#"<ol id="b_results">
              <li class="b_algo"><h2><a href="https://www.bing.com/ck/a?!&amp;&amp;p=x&amp;u=a1{target}&amp;ntb=1">Rust <strong>Programming</strong> Language</a></h2>
                <div class="b_caption"><p>A language empowering everyone.</p></div></li>
              <li class="b_algo"><h2><a href="https://docs.rs/">Docs.rs</a></h2><p>Crate docs</p></li>
              <li class="b_ad"><h2><a href="https://ads.example">Ad</a></h2></li>
            </ol>"#
        );
        let hits = parse_bing(&html);
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].url, "https://www.rust-lang.org/");
        assert_eq!(hits[0].title, "Rust Programming Language");
        assert_eq!(hits[0].snippet, "A language empowering everyone.");
        assert_eq!(hits[1].url, "https://docs.rs/");
    }

    const QUERY: &str = "tallest mountain in Europe";

    #[test]
    fn a_page_about_something_else_is_not_used() {
        // As Bing sent it: the query in the box, results about chimneys.
        let page = include_str!("search/fixtures/bing-unrelated.html");
        assert!(!parse_bing(page).is_empty());
        assert_eq!(bing_page(QUERY, 200, page), Err(Refusal::Unrelated));
        // One shared word out of three is not an answer either.
        let page = include_str!("search/fixtures/bing-one-word.html");
        assert!(bing_page("rust borrow checker", 200, page).is_err());
    }

    #[test]
    fn a_page_for_the_query_is_used_without_its_strays() {
        let page = include_str!("search/fixtures/bing-related.html");
        let hits = bing_page(QUERY, 200, page).unwrap();
        let urls: Vec<&str> = hits.iter().map(|h| h.url.as_str()).collect();
        assert_eq!(
            urls,
            [
                "https://elbrus.example.org/",
                "https://peaks.example.org/europe"
            ]
        );
        // The same results under another query's search box belong to that query.
        assert!(bing_page("tallest mountain in Africa", 200, page).is_err());
    }

    #[test]
    fn refusals_are_respected_and_named() {
        let check = include_str!("search/fixtures/ddg-robot-check.html");
        for status in [200, 202] {
            assert_eq!(ddg_page(QUERY, status, check), Err(Refusal::RobotCheck));
        }
        assert_eq!(bing_page(QUERY, 429, ""), Err(Refusal::Status(429)));
    }

    #[test]
    fn a_page_with_one_word_of_a_longer_question_is_left_out() {
        let hit = |title: &str| Hit {
            title: title.into(),
            url: "https://example.org/".into(),
            snippet: String::new(),
        };
        let kept = relevance::answering(
            "highest mountain in Europe",
            vec![
                hit("The highest mountain in Europe"),
                hit("Elbrus, highest in Europe"),
                hit("What is a mountain?"),
            ],
        )
        .unwrap();
        assert_eq!(kept.len(), 2);
    }

    #[test]
    fn other_languages_and_scripts_are_compared() {
        let hit = |title: &str| Hit {
            title: title.into(),
            url: "https://example.org/".into(),
            snippet: String::new(),
        };
        let both = |query: &str, title: &str| {
            relevance::answering(query, vec![hit(title), hit(title)]).is_some()
        };
        assert!(both(
            "receita de bacalhau à brás",
            "Bacalhau a Bras, a receita"
        ));
        assert!(both(
            "mountains of Europe",
            "The highest mountain in Europe"
        ));
        assert!(both("珠穆朗玛峰的高度", "珠穆朗玛峰高度是多少"));
        assert!(both("أعلى جبل في أوروبا", "ما هو أعلى جبل في أوروبا؟"));
        assert!(both(
            "самая высокая гора Европы",
            "Самая высокая гора: Эльбрус"
        ));
        assert!(both("tokio site:docs.rs", "tokio - Rust"));
        assert!(!both("珠穆朗玛峰的高度", "烟囱清洁服务"));
        assert!(!both("how do bees make honey", "DO | English meaning"));
        // Nothing to compare with: the page is taken as it is.
        assert!(both("C", "Anything"));
    }

    #[test]
    fn only_a_key_that_answers_is_accepted() {
        assert!(key_answer(200).is_ok());
        let why = |status| key_answer(status).unwrap_err().to_string();
        assert!(why(401).contains("did not accept that key"));
        assert!(why(432).contains("no searches left"));
        assert!(why(500).contains("HTTP 500"));
    }

    #[test]
    fn api_engines_are_parsed() {
        let searx = serde_json::json!({ "results": [{ "title": "Rig", "url": "https://rig.rs", "content": "Rust LLM library" }, { "title": "", "url": "https://x" }] });
        assert_eq!(
            parse_searxng(&searx),
            vec![Hit {
                title: "Rig".into(),
                url: "https://rig.rs".into(),
                snippet: "Rust LLM library".into()
            }]
        );
        let brave = serde_json::json!({ "web": { "results": [{ "title": "Tauri <strong>2</strong>", "url": "https://tauri.app", "description": "Build <strong>small</strong> apps" }] } });
        assert_eq!(parse_brave(&brave)[0].snippet, "Build small apps");
        assert_eq!(parse_brave(&brave)[0].title, "Tauri 2");
        let tavily = serde_json::json!({ "results": [{ "title": "Docs", "url": "https://docs.rs", "content": "Crates" }] });
        assert_eq!(parse_tavily(&tavily).len(), 1);
        assert!(parse_brave(&serde_json::json!({})).is_empty());
    }

    #[test]
    fn search_settings_fall_back_to_keyless() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(load_settings(dir.path()).engine, "auto");
        save_settings(
            dir.path(),
            &SearchSettings {
                engine: "bogus".into(),
                base_url: "https://searx.example/ ".into(),
                has_key: false,
            },
        )
        .unwrap();
        let s = load_settings(dir.path());
        assert_eq!(
            (s.engine.as_str(), s.base_url.as_str()),
            ("auto", "https://searx.example")
        );
    }

    #[test]
    fn ddg_results_are_parsed_and_unwrapped() {
        let html = r#"<div class="result"><a class="result__a" href="//duckduckgo.com/l/?uddg=https%3A%2F%2Frig.rs%2Fdocs&amp;rut=1">Rig docs</a>
            <a class="result__snippet">Build LLM apps in Rust.</a></div>"#;
        let hits = parse_ddg(html);
        assert_eq!(
            hits,
            vec![Hit {
                title: "Rig docs".into(),
                url: "https://rig.rs/docs".into(),
                snippet: "Build LLM apps in Rust.".into()
            }]
        );
    }

    #[test]
    fn site_filters() {
        let sites = clean_sites(&[
            "https://www.Docs.rs/rig".into(),
            "site:github.com".into(),
            "docs.rs".into(),
            "not a site".into(),
        ]);
        assert_eq!(sites, ["docs.rs", "github.com"]);
        assert_eq!(with_sites("rig", &sites[..1]), "rig site:docs.rs");
        assert_eq!(
            with_sites("rig", &sites),
            "rig (site:docs.rs OR site:github.com)"
        );
        assert!(on_sites("https://docs.rs/rig-core", &sites));
        assert!(on_sites("https://gist.github.com/x", &sites));
        assert!(!on_sites("https://notgithub.com/x", &sites));
        assert!(on_sites("https://anything.example", &[]));
        assert_eq!(
            clean_sites(&["en.m.wikipedia.org".into(), "m.wikipedia.org".into()]),
            ["en.wikipedia.org", "wikipedia.org"]
        );
        assert_eq!(
            clean_sites(&["www.wikipedia.org".into()]),
            ["wikipedia.org"]
        );
    }

    #[test]
    fn recency_maps_to_each_engine() {
        assert_eq!(Recency::parse("Week"), Some(Recency::Week));
        assert_eq!(Recency::parse("any"), None);
        assert_eq!(
            (
                Recency::Day.word(),
                Recency::Day.brave(),
                Recency::Day.ddg()
            ),
            ("day", "pd", "d")
        );
        assert_eq!(Recency::Month.bing(), Some("ex1:\"ez3\""));
        assert_eq!(Recency::Year.bing(), None, "Bing has no past-year filter");
    }

    #[test]
    fn duplicates_and_extras_are_dropped() {
        let hit = |u: &str| Hit {
            title: "t".into(),
            url: u.into(),
            snippet: String::new(),
        };
        let hits = dedup(
            vec![
                hit("https://a/"),
                hit("https://a"),
                hit("https://b"),
                hit("https://c"),
            ],
            2,
        );
        assert_eq!(
            hits.iter().map(|h| h.url.as_str()).collect::<Vec<_>>(),
            ["https://a/", "https://b"]
        );
    }
}

#[cfg(test)]
mod live {
    /// Hits the network; run with `cargo test -- --ignored live_search`.
    #[tokio::test]
    #[ignore]
    async fn live_search() {
        let query = std::env::var("Q").unwrap_or_else(|_| "rig rust llm library".into());
        let hits = super::search(std::path::Path::new("/nonexistent"), &query, 10, None)
            .await
            .expect("search");
        assert!(!hits.is_empty());
        for h in &hits {
            println!(
                "HIT {} | {} | {}",
                h.title,
                h.url,
                crate::support::text::clip(&h.snippet, 60)
            );
        }
    }
}
