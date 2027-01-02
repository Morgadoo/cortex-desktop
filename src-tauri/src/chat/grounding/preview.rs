//! Link previews for the hover card on a citation, as Vibe shows them: the page's title, its
//! description, and its preview image.
//!
//! Read from the page's Open Graph tags (or its `<title>` and description), with the image
//! fetched by the app and handed to the page as a `data:` URL, since the page may only load
//! images from itself. Kept in `chat/previews/` so a source is fetched once.

use crate::chat::egress::Pass;
use crate::chat::error::ChatError;
use std::path::{Path, PathBuf};
use std::time::Duration;

use base64::Engine as _;
use serde::{Deserialize, Serialize};

use crate::chat::store::{chat_dir, write_json};
use crate::support::http::read_up_to;

const MAX_PAGE_BYTES: usize = 512 * 1024;
const MAX_IMAGE_BYTES: usize = 1_500 * 1024;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub url: String,
    pub site: String,
    pub title: String,
    pub description: String,
    /// A `data:` URL, when the page has a usable preview image.
    pub image: Option<String>,
    pub published: Option<String>,
}

fn cache_path(config_dir: &Path, url: &str) -> PathBuf {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    url.hash(&mut hasher);
    chat_dir(config_dir)
        .join("previews")
        .join(format!("{:016x}.json", hasher.finish()))
}

fn decode(text: &str) -> String {
    text.replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&#x27;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&nbsp;", " ")
}

/// The content of `<meta property|name="key" content="…">`, in either attribute order.
fn meta(html: &str, keys: &[&str]) -> Option<String> {
    let tag = regex::Regex::new(r"(?is)<meta\b[^>]*>").ok()?;
    let attr = |t: &str, name: &str| -> Option<String> {
        let re =
            regex::Regex::new(&format!(r#"(?is)\b{name}\s*=\s*(?:"([^"]*)"|'([^']*)')"#)).ok()?;
        re.captures(t)
            .and_then(|c| c.get(1).or(c.get(2)))
            .map(|m| m.as_str().to_string())
    };
    for key in keys {
        for m in tag.find_iter(html) {
            let t = m.as_str();
            let named = attr(t, "property")
                .or_else(|| attr(t, "name"))
                .map(|v| v.to_ascii_lowercase());
            if named.as_deref() == Some(*key) {
                if let Some(content) = attr(t, "content")
                    .map(|c| decode(c.trim()))
                    .filter(|c| !c.is_empty())
                {
                    return Some(content);
                }
            }
        }
    }
    None
}

/// Title, description, image URL and date from a page's HTML.
pub(in crate::chat::grounding) fn parse(
    html: &str,
) -> (String, String, Option<String>, Option<String>) {
    let title = meta(html, &["og:title", "twitter:title"]).or_else(|| {
        regex::Regex::new(r"(?is)<title[^>]*>(.*?)</title>")
            .ok()?
            .captures(html)
            .map(|c| decode(c[1].trim()))
    });
    let description = meta(
        html,
        &["og:description", "twitter:description", "description"],
    );
    let image = meta(
        html,
        &[
            "og:image",
            "og:image:url",
            "twitter:image",
            "twitter:image:src",
        ],
    );
    let published = meta(
        html,
        &[
            "article:published_time",
            "og:published_time",
            "date",
            "pubdate",
        ],
    );
    (
        title
            .unwrap_or_default()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" "),
        description
            .unwrap_or_default()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" "),
        image,
        published,
    )
}

async fn fetch_image(client: &crate::chat::egress::Client, url: &str) -> Option<String> {
    crate::chat::egress::Pass::app(crate::chat::egress::Purpose::LinkPreview)
        .check(url)
        .ok()?;
    let response = client.get(url).send().await.ok()?;
    if !response.status().is_success() {
        return None;
    }
    let mime = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let bytes = read_up_to(response, MAX_IMAGE_BYTES + 1).await.ok()?;
    if bytes.is_empty() || bytes.len() > MAX_IMAGE_BYTES {
        return None;
    }
    let mime = if mime.starts_with("image/") && !mime.contains("svg") {
        mime.split(';').next().unwrap_or("image/jpeg").to_string()
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        "image/jpeg".into()
    } else if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        "image/png".into()
    } else if bytes.len() > 12 && &bytes[8..12] == b"WEBP" {
        "image/webp".into()
    } else {
        return None;
    };
    Some(format!(
        "data:{mime};base64,{}",
        base64::engine::general_purpose::STANDARD.encode(&bytes)
    ))
}

/// The preview of a web page, from the cache or the page, which is never one of this computer or its
/// network. The window asks only for a source of the reply (`chat/source-sites.ts`).
pub async fn get(config_dir: &Path, url: &str) -> Result<Preview, ChatError> {
    let parsed = url::Url::parse(url)
        .map_err(|_| "Not a web address.".to_string())
        .map_err(ChatError::Invalid)?;
    if parsed.scheme() != "https" && parsed.scheme() != "http" {
        return Err(ChatError::Invalid("Not a web address.".into()));
    }
    let host = parsed
        .host_str()
        .unwrap_or_default()
        .trim_start_matches("www.")
        .to_string();
    if !crate::chat::favicon::valid_host(&host) {
        return Err(ChatError::Invalid("Not a public web address.".into()));
    }
    let path = cache_path(config_dir, url);
    if let Some(cached) = crate::chat::at_rest::read_to_string(&path)
        .ok()
        .and_then(|t| serde_json::from_str::<Preview>(&t).ok())
    {
        return Ok(cached);
    }
    let pass = Pass::new(config_dir, crate::chat::egress::Purpose::LinkPreview).outside();
    let preview = fetch(&pass, &parsed, host).await?;
    let _ = write_json(&path, &preview);
    Ok(preview)
}

async fn fetch(pass: &Pass, url: &url::Url, site: String) -> Result<Preview, ChatError> {
    let client = pass.browser(url.as_str(), Duration::from_secs(8))?;
    let response = client.get(url).send().await?;
    let page_url = response.url().clone();
    let bytes = read_up_to(response, MAX_PAGE_BYTES).await;
    let bytes = bytes.map_err(ChatError::internal)?;
    let html = String::from_utf8_lossy(&bytes);
    let (title, description, image, published) = parse(&html);
    let image = match image.and_then(|i| page_url.join(&i).ok()) {
        Some(src) if src.scheme() == "https" || src.scheme() == "http" => {
            fetch_image(&client, src.as_str()).await
        }
        _ => None,
    };
    Ok(Preview {
        url: url.to_string(),
        site,
        title,
        description,
        image,
        published,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Privado refuses a link preview with its code, even with internet search allowed.
    #[tokio::test]
    async fn privado_fetches_no_link_preview() {
        let dir = crate::chat::egress::private_folder(true);
        let e = get(dir.path(), "https://example.org/a").await.unwrap_err();
        assert!(
            e.to_string().starts_with("[privado-blocked:link-preview]"),
            "{e}"
        );
    }

    #[tokio::test]
    async fn a_local_address_is_refused_also_after_a_redirect_and_a_page_is_read_to_the_limit() {
        use crate::chat::egress::Purpose;
        use axum::response::IntoResponse;
        use std::sync::{Arc, Mutex};
        let asked = Arc::new(Mutex::new(Vec::new()));
        let seen = asked.clone();
        let app = axum::Router::new().fallback(
            move |uri: axum::http::Uri, headers: axum::http::HeaderMap| async move {
                seen.lock().unwrap().push(uri.path().to_string());
                let port = headers["host"].to_str().unwrap().rsplit(':').next();
                let inside = format!("http://0.0.0.0:{}/inside", port.unwrap());
                match uri.path() {
                    "/away" => axum::response::Redirect::temporary(&inside).into_response(),
                    "/image" => {
                        format!("<title>A</title><meta property='og:image' content='{inside}'>")
                            .into_response()
                    }
                    // Never ends: only a read that stops at its limit does.
                    "/endless" => {
                        axum::body::Body::from_stream(futures::stream::repeat_with(|| {
                            Ok::<_, std::io::Error>("<title>B</title>".repeat(1000))
                        }))
                        .into_response()
                    }
                    _ => "<title>Inside</title>".into_response(),
                }
            },
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let start = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let dir = tempfile::tempdir().unwrap();
        assert!(get(dir.path(), &format!("{start}/page")).await.is_err());
        assert!(asked.lock().unwrap().is_empty());

        // The first address stands for one elsewhere; `0.0.0.0` is this computer.
        let pass = Pass::new(dir.path(), Purpose::LinkPreview).reaching(Arc::new(|found| {
            found == [std::net::IpAddr::from([127, 0, 0, 1])]
        }));
        let read = |path: &str| {
            let url = url::Url::parse(&format!("{start}{path}")).unwrap();
            let pass = pass.clone();
            async move { fetch(&pass, &url, "site".into()).await }
        };
        assert!(read("/away").await.is_err());
        let page = read("/image").await.unwrap();
        assert_eq!((page.title.as_str(), page.image), ("A", None));
        assert_eq!(read("/endless").await.unwrap().title, "B");
        assert_eq!(*asked.lock().unwrap(), ["/away", "/image", "/endless"]);
    }

    #[test]
    fn reads_open_graph_and_fallbacks() {
        let html = r#"<html><head><title>Fallback title</title>
            <meta content="Room rents rise in Portugal - The Portugal News" property="og:title">
            <meta name="description" content="Renting a room has become more expensive &amp; scarce.">
            <meta property="og:image" content='/img/rent.jpg'>
            <meta property="article:published_time" content="2026-11-14T10:00:00Z"></head></html>"#;
        let (title, description, image, published) = parse(html);
        assert_eq!(title, "Room rents rise in Portugal - The Portugal News");
        assert_eq!(
            description,
            "Renting a room has become more expensive & scarce."
        );
        assert_eq!(image.as_deref(), Some("/img/rent.jpg"));
        assert_eq!(published.as_deref(), Some("2026-11-14T10:00:00Z"));
        let (title, description, image, _) = parse("<title>\n Only a title </title>");
        assert_eq!(
            (title.as_str(), description.as_str(), image),
            ("Only a title", "", None)
        );
    }

    #[test]
    fn refuses_what_is_not_a_public_page() {
        let dir = tempfile::tempdir().unwrap();
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        assert!(rt.block_on(get(dir.path(), "file:///etc/passwd")).is_err());
        assert!(rt
            .block_on(get(dir.path(), "http://localhost:8080/"))
            .is_err());
        assert!(rt.block_on(get(dir.path(), "not a url")).is_err());
    }
}
