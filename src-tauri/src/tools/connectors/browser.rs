use crate::tools::auth::{AuthMechanism, Readiness};
use crate::tools::error::ToolError;
use crate::tools::icons::bundled_icon_data_uri;
use crate::tools::registry::{Connector, ConnectorDescriptor, ToolDefinition};
use async_trait::async_trait;
use reqwest::header::{HeaderMap, HeaderName, HeaderValue, USER_AGENT};
use reqwest::{Client, Method, StatusCode};
use scraper::{ElementRef, Html, Node, Selector};
use serde_json::{json, Value};
use std::sync::LazyLock;
use std::time::Duration;

const MAX_RESPONSE_BYTES: usize = 5 * 1024 * 1024;
/// Cap extracted page text returned to the model (avoids blowing context on huge pages).
const MAX_TEXT_CHARS: usize = 100_000;
const USER_AGENT_VALUE: &str = "Cortex-Desktop/1.0";

/// How many other servers one request may be sent on to.
const MAX_MOVES: usize = 10;

pub struct BrowserConnector;

impl BrowserConnector {
    pub fn new() -> Self {
        Self
    }

    /// The client for `url`. Follows a redirect on the same origin only; `http_fetch` takes the
    /// others.
    fn client(url: &str) -> Result<Client, ToolError> {
        let builder = Client::builder()
            .timeout(Duration::from_secs(30))
            .redirect(crate::support::http::same_origin());
        crate::support::http::build(url, builder).map_err(ToolError::ExecutionFailed)
    }

    /// The gate's answer for `url`, asked again for each address a redirect leads to.
    fn allowed(url: &str) -> Result<(), ToolError> {
        crate::chat::egress::check(crate::chat::egress::Purpose::WebPage, url)
            .map_err(|b| ToolError::AccessDenied(b.message()))
    }

    fn validate_url(url: &str) -> Result<(), ToolError> {
        let parsed = url::Url::parse(url)
            .map_err(|e| ToolError::InvalidInput(format!("invalid URL: {e}")))?;
        match parsed.scheme() {
            "http" | "https" => Ok(()),
            other => Err(ToolError::InvalidInput(format!(
                "unsupported URL scheme: {other} (only http/https allowed)"
            ))),
        }
    }

    fn parse_headers(input: Option<&Value>) -> Result<HeaderMap, ToolError> {
        let mut headers = HeaderMap::new();
        headers.insert(USER_AGENT, HeaderValue::from_static(USER_AGENT_VALUE));

        let Some(Value::Object(map)) = input else {
            return Ok(headers);
        };

        for (key, value) in map {
            let value_str = value
                .as_str()
                .ok_or_else(|| ToolError::InvalidInput(format!("header {key} must be a string")))?;
            let name = HeaderName::from_bytes(key.as_bytes())
                .map_err(|e| ToolError::InvalidInput(format!("invalid header name {key}: {e}")))?;
            let val = HeaderValue::from_str(value_str).map_err(|e| {
                ToolError::InvalidInput(format!("invalid header value for {key}: {e}"))
            })?;
            headers.insert(name, val);
        }

        Ok(headers)
    }

    async fn http_fetch(
        &self,
        url: &str,
        method: Method,
        headers: HeaderMap,
        body: Option<Value>,
    ) -> Result<Fetched, ToolError> {
        Self::validate_url(url)?;
        Self::allowed(url)?;

        let failed = |e: reqwest::Error| ToolError::ExecutionFailed(e.to_string());
        let sends = method != Method::GET || body.is_some();
        let mut request = Self::client(url)?.request(method, url).headers(headers);
        if let Some(body) = body {
            request = request.json(&body);
        }

        let mut response = request.send().await.map_err(failed)?;
        for _ in 0..MAX_MOVES {
            let Some(next) = moved_to(&response, sends) else {
                break;
            };
            Self::allowed(next.as_str())?;
            // A plain read: the headers of the call were for the server it named.
            let request = Self::client(next.as_str())?
                .get(next)
                .header(USER_AGENT, USER_AGENT_VALUE);
            response = request.send().await.map_err(failed)?;
        }

        let status = response.status().as_u16();
        let final_url = response.url().to_string();
        let moved = response
            .status()
            .is_redirection()
            .then(|| response.headers().get(reqwest::header::LOCATION))
            .flatten()
            .and_then(|to| to.to_str().ok())
            .map(str::to_string);
        let content_type = response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_string();

        let bytes = response
            .bytes()
            .await
            .map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;

        if bytes.len() > MAX_RESPONSE_BYTES {
            return Err(ToolError::ExecutionFailed(format!(
                "response exceeds {} byte limit",
                MAX_RESPONSE_BYTES
            )));
        }

        let body_text = String::from_utf8_lossy(&bytes).into_owned();
        Ok(Fetched {
            status,
            content_type,
            body_text,
            final_url,
            moved,
            bytes: bytes.len(),
        })
    }
}

/// The address on another server that a plain read may go on to. A request that sent something
/// (`sends`) goes nowhere else: the person was not asked about that server.
fn moved_to(response: &reqwest::Response, sends: bool) -> Option<url::Url> {
    let status = response.status();
    let moves = matches!(
        status,
        StatusCode::MOVED_PERMANENTLY
            | StatusCode::FOUND
            | StatusCode::SEE_OTHER
            | StatusCode::TEMPORARY_REDIRECT
            | StatusCode::PERMANENT_REDIRECT
    );
    if sends || !moves {
        return None;
    }
    let to = response.headers().get(reqwest::header::LOCATION)?;
    let next = response.url().join(to.to_str().ok()?).ok()?;
    matches!(next.scheme(), "http" | "https").then_some(next)
}

/// A response, read whole. The address after redirects and the size go back to the model with
/// the content, and the chat records them in its page-read log.
struct Fetched {
    status: u16,
    content_type: String,
    body_text: String,
    final_url: String,
    /// Where a redirect that was not followed leads.
    moved: Option<String>,
    bytes: usize,
}

#[async_trait]
impl Connector for BrowserConnector {
    fn id(&self) -> &str {
        "browser"
    }

    fn descriptor(&self) -> ConnectorDescriptor {
        ConnectorDescriptor {
            id: "browser".into(),
            display_name: "Browser".into(),
            description: None,
            version: "1.0.0".into(),
            icon: bundled_icon_data_uri("browser"),
            auth: AuthMechanism::None,
        }
    }

    fn tools(&self) -> Vec<ToolDefinition> {
        vec![
            ToolDefinition {
                name: "fetch".into(),
                read_only: Some(false),
                title: Some("Fetch URL".into()),
                description: "Fetch a URL and return the response. HTML is converted to plain text by default.".into(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "url": { "type": "string" },
                        "method": { "type": "string", "enum": ["GET", "POST"], "default": "GET" },
                        "headers": { "type": "object", "additionalProperties": { "type": "string" } },
                        "body": { "type": "object", "description": "JSON body for POST requests" },
                        "format": { "type": "string", "enum": ["text", "html", "json"], "default": "text" }
                    },
                    "required": ["url"]
                }),
                ..Default::default()
            },
            ToolDefinition {
                name: "navigate".into(),
                // Arbitrary GET URLs can trigger side effects or transmit sensitive data.
                read_only: Some(false),
                title: Some("Navigate Page".into()),
                description: "Fetch a web page and return its title, plain-text content, and outbound links.".into(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "url": { "type": "string" },
                        "max_links": { "type": "integer", "default": 30 }
                    },
                    "required": ["url"]
                }),
                ..Default::default()
            },
        ]
    }

    fn readiness(&self) -> Readiness {
        Readiness::Ready
    }

    async fn invoke(&self, tool_name: &str, input: Value) -> Result<Value, ToolError> {
        match tool_name {
            "fetch" => self.tool_fetch(input).await,
            "navigate" => self.tool_navigate(input).await,
            _ => Err(ToolError::UnknownTool(tool_name.into())),
        }
    }
}

impl BrowserConnector {
    async fn tool_fetch(&self, input: Value) -> Result<Value, ToolError> {
        let url = input
            .get("url")
            .and_then(Value::as_str)
            .ok_or_else(|| ToolError::InvalidInput("url is required".into()))?;

        let method = input.get("method").and_then(Value::as_str).unwrap_or("GET");

        let method = match method.to_uppercase().as_str() {
            "GET" => Method::GET,
            "POST" => Method::POST,
            other => {
                return Err(ToolError::InvalidInput(format!(
                    "unsupported method: {other}"
                )))
            }
        };

        let format = input
            .get("format")
            .and_then(Value::as_str)
            .unwrap_or("text");

        let headers = Self::parse_headers(input.get("headers"))?;
        let body = input.get("body").cloned();

        let Fetched {
            status,
            content_type,
            body_text,
            final_url,
            moved,
            bytes,
        } = self.http_fetch(url, method, headers, body).await?;

        let content = match format {
            "html" => json!(body_text),
            "json" => serde_json::from_str(&body_text).unwrap_or(json!({ "raw": body_text })),
            _ => {
                let text = if looks_like_html(&content_type, &body_text) {
                    html_to_text(&body_text)
                } else {
                    body_text
                };
                json!(truncate_chars(text, MAX_TEXT_CHARS))
            }
        };

        let mut out = json!({
            "url": url,
            "final_url": final_url,
            "status": status,
            "content_type": content_type,
            "bytes": bytes,
            "format": format,
            "content": content,
        });
        if let Some(moved) = moved {
            out["redirect_not_followed"] = json!(moved);
        }
        Ok(out)
    }

    async fn tool_navigate(&self, input: Value) -> Result<Value, ToolError> {
        let url = input
            .get("url")
            .and_then(Value::as_str)
            .ok_or_else(|| ToolError::InvalidInput("url is required".into()))?;

        let max_links = input.get("max_links").and_then(Value::as_u64).unwrap_or(30) as usize;

        let headers = Self::parse_headers(None)?;
        let Fetched {
            status,
            content_type,
            body_text,
            final_url,
            bytes,
            ..
        } = self.http_fetch(url, Method::GET, headers, None).await?;

        let title = extract_title(&body_text);
        let text = truncate_chars(html_to_text(&body_text), MAX_TEXT_CHARS);
        let links = extract_links(&body_text, url, max_links);

        Ok(json!({
            "url": url,
            "final_url": final_url,
            "status": status,
            "content_type": content_type,
            "bytes": bytes,
            "title": title,
            "content": text,
            "links": links,
        }))
    }
}

pub(crate) fn extract_title(html: &str) -> String {
    let document = Html::parse_document(html);
    static TITLE: LazyLock<Selector> = LazyLock::new(|| Selector::parse("title").expect("title"));
    document
        .select(&TITLE)
        .next()
        .map(|el| collapse_whitespace(&el.text().collect::<String>()))
        .unwrap_or_default()
}

fn extract_links(html: &str, base_url: &str, max_links: usize) -> Vec<Value> {
    let base = url::Url::parse(base_url).ok();
    let document = Html::parse_document(html);
    static ANCHORS: LazyLock<Selector> =
        LazyLock::new(|| Selector::parse("a[href]").expect("a[href]"));

    let mut links = Vec::new();
    for el in document.select(&ANCHORS) {
        if links.len() >= max_links {
            break;
        }
        let Some(href) = el.value().attr("href") else {
            continue;
        };
        let href = href.trim();
        if href.is_empty() || href.starts_with('#') || href.starts_with("javascript:") {
            continue;
        }

        let resolved = base
            .as_ref()
            .and_then(|b| b.join(href).ok())
            .map(|u| u.to_string())
            .unwrap_or_else(|| href.to_string());

        if (resolved.starts_with("http://") || resolved.starts_with("https://"))
            && !links
                .iter()
                .any(|v: &Value| v.as_str() == Some(resolved.as_str()))
        {
            links.push(json!(resolved));
        }
    }

    links
}

fn looks_like_html(content_type: &str, body: &str) -> bool {
    let ct = content_type.to_lowercase();
    if ct.contains("text/html") || ct.contains("application/xhtml") {
        return true;
    }
    let trimmed = body.trim_start();
    trimmed.starts_with("<!DOCTYPE")
        || trimmed.starts_with("<!doctype")
        || trimmed.starts_with("<html")
        || trimmed.starts_with("<HTML")
}

fn truncate_chars(s: String, max_chars: usize) -> String {
    let n = s.chars().count();
    if n <= max_chars {
        return s;
    }
    let kept: String = crate::support::text::clip(&s, max_chars);
    format!("{kept}\n\n[truncated: {n} characters in page, showing first {max_chars}]")
}

pub(crate) fn html_to_text(html: &str) -> String {
    let document = Html::parse_document(html);
    static BODY: LazyLock<Selector> = LazyLock::new(|| Selector::parse("body").expect("body"));
    let root = document
        .select(&BODY)
        .next()
        .unwrap_or_else(|| document.root_element());
    collapse_whitespace(&collect_visible_text(root))
}

const SKIP_TEXT_TAGS: &[&str] = &["script", "style", "noscript", "svg", "head"];

fn collect_visible_text(element: ElementRef<'_>) -> String {
    if SKIP_TEXT_TAGS.contains(&element.value().name()) {
        return String::new();
    }

    let mut out = String::new();
    for child in element.children() {
        match child.value() {
            Node::Text(text) => out.push_str(&text.text),
            Node::Element(_) => {
                if let Some(el) = ElementRef::wrap(child) {
                    out.push_str(&collect_visible_text(el));
                }
            }
            _ => {}
        }
    }
    out
}

fn collapse_whitespace(s: &str) -> String {
    let mut out = String::with_capacity(s.len().min(4096));
    let mut last_was_space = false;
    for ch in s.chars() {
        if ch.is_whitespace() {
            if !last_was_space {
                out.push(' ');
                last_was_space = true;
            }
        } else {
            out.push(ch);
            last_was_space = false;
        }
    }
    out.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn html_to_text_strips_scripts_and_tags() {
        let html = r#"<!DOCTYPE html><html><head><title>T</title></head>
        <body><p>Hello</p><script>alert('x'); huge = "data";</script><style>.x{}</style></body></html>"#;
        let text = html_to_text(html);
        assert!(text.contains("Hello"));
        assert!(!text.contains("alert"));
        assert!(!text.contains("huge"));
        assert!(!text.contains(".x{}"));
    }

    #[test]
    fn extract_title_and_links_use_scraper() {
        let html = r#"<html><head><title>My &amp; Page</title></head>
        <body><a href="/path">x</a><a href="https://example.com/a">y</a></body></html>"#;
        assert_eq!(extract_title(html), "My & Page");
        let links = extract_links(html, "https://site.test/page", 10);
        assert_eq!(links.len(), 2);
        assert!(links[0].as_str() == Some("https://site.test/path"));
        assert!(links[1].as_str() == Some("https://example.com/a"));
    }

    /// A redirect that repeats what was sent is followed on the same website only.
    #[tokio::test]
    async fn what_is_sent_is_not_repeated_on_another_website() {
        use axum::http::{header::LOCATION, StatusCode};
        use axum::routing::post;
        use std::sync::atomic::{AtomicUsize, Ordering};

        async fn serve(app: axum::Router) -> String {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let address = listener.local_addr().unwrap();
            tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
            format!("http://{address}")
        }
        let got = std::sync::Arc::new(AtomicUsize::new(0));
        let count = |got: std::sync::Arc<AtomicUsize>| {
            post(move || async move {
                got.fetch_add(1, Ordering::SeqCst);
                "got it"
            })
        };
        let other = serve(axum::Router::new().route("/in", count(got.clone()))).await;
        let to = format!("{other}/in");
        let away = to.clone();
        let app = axum::Router::new()
            .route("/in", count(got.clone()))
            .route(
                "/here",
                post(|| async { (StatusCode::TEMPORARY_REDIRECT, [(LOCATION, "/in")]) }),
            )
            .route(
                "/seen",
                post({
                    let to = to.clone();
                    move || async move { (StatusCode::FOUND, [(LOCATION, to)]) }
                }),
            )
            .route(
                "/away",
                post(move || async move { (StatusCode::TEMPORARY_REDIRECT, [(LOCATION, away)]) }),
            );
        let start = serve(app).await;
        let browser = BrowserConnector::new();
        let send = |path: &str| json!({ "url": format!("{start}{path}"), "method": "POST", "body": { "a": 1 } });

        let out = browser.invoke("fetch", send("/away")).await.unwrap();
        assert_eq!(out["status"], 307, "{out}");
        assert_eq!(out["redirect_not_followed"], json!(to));
        assert_eq!(got.load(Ordering::SeqCst), 0);
        // Nor is another website told where a request that sent something leads.
        let out = browser.invoke("fetch", send("/seen")).await.unwrap();
        assert_eq!(out["status"], 302, "{out}");
        assert_eq!(out["redirect_not_followed"], json!(to));
        assert_eq!(got.load(Ordering::SeqCst), 0);
        let out = browser.invoke("fetch", send("/here")).await.unwrap();
        assert_eq!(out["content"], "got it", "{out}");
        assert_eq!(got.load(Ordering::SeqCst), 1);
    }

    /// A plain read goes on to another server without the headers meant for the first, and with
    /// Privado on it does not go there at all.
    #[tokio::test]
    async fn a_read_goes_on_without_its_headers_and_only_where_privado_lets_it() {
        use crate::chat::egress;
        use axum::http::{header::LOCATION, HeaderMap};
        type Seen = std::sync::Arc<std::sync::Mutex<Vec<bool>>>;

        async fn serve(app: axum::Router) -> u16 {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let port = listener.local_addr().unwrap().port();
            tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
            port
        }
        let seen = Seen::default();
        let keyed = seen.clone();
        let other = serve(
            axum::Router::new().fallback(move |headers: HeaderMap| async move {
                keyed
                    .lock()
                    .unwrap()
                    .push(headers.contains_key("x-api-key"));
                "the page"
            }),
        )
        .await;
        // `0.0.0.0` is this computer's too, and counts as another machine.
        let moved = move || async move {
            let to = [(LOCATION, format!("http://0.0.0.0:{other}/page"))];
            (StatusCode::FOUND, to)
        };
        let start = serve(axum::Router::new().fallback(moved)).await;
        let read =
            json!({ "url": format!("http://127.0.0.1:{start}/"), "headers": { "X-Api-Key": "k" } });
        let browser = BrowserConnector::new();

        let dir = tempfile::tempdir().unwrap();
        let _here = egress::in_folder(dir.path());
        let out = browser.invoke("fetch", read.clone()).await.unwrap();
        assert_eq!(out["content"], "the page", "{out}");
        assert_eq!(*seen.lock().unwrap(), [false]);

        egress::set_private(dir.path(), true);
        let refused = browser.invoke("fetch", read).await;
        assert!(
            matches!(&refused, Err(ToolError::AccessDenied(m)) if m.contains("[privado-blocked:web-page]")),
            "{refused:?}"
        );
        assert_eq!(seen.lock().unwrap().len(), 1);
    }

    #[test]
    fn looks_like_html_sniffs_doctype() {
        assert!(looks_like_html(
            "text/plain",
            "<!DOCTYPE html><html></html>"
        ));
        assert!(!looks_like_html("text/plain", "plain notes"));
    }
}
