//! Site icons for sources and citations, as Vibe shows them next to each source.
//!
//! The page may only load images from itself (its CSP), so the app fetches a site's icon once,
//! keeps it in `chat/favicons/`, and hands it to the page as a `data:` URL. The site's own
//! `/favicon.ico` comes first, then the icon its home page declares. A site without one is
//! remembered for a week so it is not asked again on every render. Only a site that a reply got
//! something from is asked, and never one on this computer or its network.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use base64::Engine as _;

use crate::chat::store::chat_dir;
use crate::support::http::read_up_to;

/// Largest icon kept.
const MAX_ICON_BYTES: usize = 200 * 1024;
/// Of a home page, the part read to find its icon link.
const MAX_PAGE_BYTES: usize = 256 * 1024;
/// How long "this site has no icon" is remembered.
const MISS_TTL: Duration = Duration::from_secs(7 * 86_400);

/// A host name as it may appear in a URL: letters, digits, dots and hyphens.
pub(in crate::chat::grounding) fn valid_host(host: &str) -> bool {
    !host.is_empty()
        && host.len() <= 253
        && host.contains('.')
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
        && !host.starts_with('.')
        && !host.contains("..")
}

fn cache_path(config_dir: &Path, host: &str) -> PathBuf {
    chat_dir(config_dir)
        .join("favicons")
        .join(format!("{host}.txt"))
}

/// What kind of image the bytes are, by their first bytes or the server's word for it.
fn image_type(bytes: &[u8], content_type: &str) -> Option<&'static str> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        return Some("image/png");
    }
    if bytes.starts_with(&[0, 0, 1, 0]) {
        return Some("image/x-icon");
    }
    if bytes.starts_with(b"GIF8") {
        return Some("image/gif");
    }
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return Some("image/jpeg");
    }
    if bytes.len() > 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some("image/webp");
    }
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(512)]).to_ascii_lowercase();
    if head.contains("<svg") || content_type.contains("svg") {
        return Some("image/svg+xml");
    }
    None
}

/// The icon a home page declares: `<link rel="icon" href="…">` and its variants.
pub(in crate::chat::grounding) fn icon_link(html: &str) -> Option<String> {
    let tag = regex::Regex::new(r#"(?is)<link\b[^>]*>"#).ok()?;
    let rel = regex::Regex::new(r#"(?is)\brel\s*=\s*["']([^"']*)["']"#).ok()?;
    let href = regex::Regex::new(r#"(?is)\bhref\s*=\s*["']([^"']+)["']"#).ok()?;
    let mut best: Option<(u8, String)> = None;
    for m in tag.find_iter(html) {
        let t = m.as_str();
        let Some(r) = rel.captures(t).map(|c| c[1].to_ascii_lowercase()) else {
            continue;
        };
        let Some(h) = href.captures(t).map(|c| c[1].trim().to_string()) else {
            continue;
        };
        // Prefer a plain icon, then the Apple touch icon (larger, but always an image).
        let rank = if r.split_whitespace().any(|w| w == "icon") {
            2
        } else if r.contains("apple-touch-icon") {
            1
        } else {
            continue;
        };
        if best.as_ref().is_none_or(|(b, _)| rank > *b) {
            best = Some((rank, h));
        }
    }
    best.map(|(_, h)| h.replace("&amp;", "&"))
}

async fn fetch_image(client: &crate::chat::egress::Client, url: &str) -> Option<String> {
    crate::chat::egress::Pass::app(crate::chat::egress::Purpose::SiteIcon)
        .check(url)
        .ok()?;
    let response = client.get(url).send().await.ok()?;
    if !response.status().is_success() {
        return None;
    }
    let content_type = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let bytes = read_up_to(response, MAX_ICON_BYTES + 1).await.ok()?;
    if bytes.is_empty() || bytes.len() > MAX_ICON_BYTES {
        return None;
    }
    let mime = image_type(&bytes, &content_type)?;
    Some(format!(
        "data:{mime};base64,{}",
        base64::engine::general_purpose::STANDARD.encode(&bytes)
    ))
}

/// The icon of the site at `origin`, as `https://example.com`.
async fn fetch(pass: &crate::chat::egress::Pass, origin: &str) -> Option<String> {
    let client = pass.browser(origin, Duration::from_secs(6)).ok()?;
    if let Some(icon) = fetch_image(&client, &format!("{origin}/favicon.ico")).await {
        return Some(icon);
    }
    let base = url::Url::parse(origin).ok()?;
    let response = client.get(&base).send().await.ok()?;
    let page_url = response.url().clone();
    let bytes = read_up_to(response, MAX_PAGE_BYTES).await.ok()?;
    let html = String::from_utf8_lossy(&bytes);
    let link = icon_link(&html)?;
    let target = page_url.join(&link).ok()?;
    if target.scheme() != "https" && target.scheme() != "http" {
        return None;
    }
    fetch_image(&client, target.as_str()).await
}

/// The site's icon as a `data:` URL, from the cache or, for a `source` of the reply, the site;
/// `None` when it has none, or when it is not cached and the site may not be asked.
pub async fn get(config_dir: &Path, host: &str, source: bool) -> Option<String> {
    let host = host.trim().trim_start_matches("www.").to_ascii_lowercase();
    if !valid_host(&host) {
        return None;
    }
    let path = cache_path(config_dir, &host);
    if let Ok(meta) = std::fs::metadata(&path) {
        let cached = crate::chat::at_rest::read_to_string(&path).unwrap_or_default();
        if !cached.is_empty() {
            return Some(cached);
        }
        let fresh = meta
            .modified()
            .ok()
            .and_then(|t| SystemTime::now().duration_since(t).ok())
            .is_some_and(|age| age < MISS_TTL);
        if fresh {
            return None;
        }
    }
    // No source, or Privado: no request to the site, and no miss cached; the window keeps the neutral letter.
    let pass = crate::chat::egress::Pass::new(config_dir, crate::chat::egress::Purpose::SiteIcon)
        .outside();
    if !source || pass.check(&format!("https://{host}/")).is_err() {
        return None;
    }
    // The bare domain first; many sites answer only on www.
    let icon = match fetch(&pass, &format!("https://{host}")).await {
        Some(icon) => Some(icon),
        None => fetch(&pass, &format!("https://www.{host}")).await,
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = crate::chat::at_rest::write(&path, icon.as_deref().unwrap_or_default());
    icon
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::egress::{Pass, Purpose};
    use axum::response::IntoResponse;
    use std::sync::{Arc, Mutex};

    /// Privado: no icon is fetched and no miss is remembered; the window keeps the letter.
    #[tokio::test]
    async fn privado_fetches_no_site_icon() {
        let dir = crate::chat::egress::private_folder(true);
        assert_eq!(get(dir.path(), "example.org", true).await, None);
        assert!(!cache_path(dir.path(), "example.org").exists());
    }

    const PNG: &[u8] = &[0x89, b'P', b'N', b'G', 1];

    /// A site on this computer, which sends `/favicon.ico` on to `to` or answers it, and the paths
    /// it was asked for.
    async fn site(to: Option<String>) -> (u16, Arc<Mutex<Vec<String>>>) {
        let asked = Arc::new(Mutex::new(Vec::new()));
        let seen = asked.clone();
        let app = axum::Router::new().fallback(move |uri: axum::http::Uri| async move {
            seen.lock().unwrap().push(uri.path().to_string());
            match to {
                Some(to) => axum::response::Redirect::temporary(&to).into_response(),
                None => PNG.into_response(),
            }
        });
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        (port, asked)
    }

    fn icons(dir: &Path) -> Pass {
        Pass::new(dir, Purpose::SiteIcon)
    }

    #[tokio::test]
    async fn a_site_that_is_no_source_is_not_asked_and_shows_what_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        // The tests end if one looks up a name elsewhere (`support/stays_here_tests.rs`).
        assert_eq!(get(dir.path(), "example.org", false).await, None);
        let path = cache_path(dir.path(), "example.org");
        assert!(!path.exists());
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        crate::chat::at_rest::write(&path, "data:image/png;base64,AAAA").unwrap();
        let kept = get(dir.path(), "www.example.org", false).await;
        assert_eq!(kept.as_deref(), Some("data:image/png;base64,AAAA"));
    }

    /// The proxy comes from the environment, so the requests are made by a program of their own.
    #[tokio::test]
    async fn a_proxy_of_the_system_is_not_asked() {
        let (proxy, asked) = site(None).await;
        let name = format!(
            "{}::asks_behind_a_proxy",
            module_path!().split_once("::").unwrap().1
        );
        let run = tokio::process::Command::new(std::env::current_exe().unwrap())
            .args([name.as_str(), "--exact", "--ignored", "--nocapture"])
            .env("HTTPS_PROXY", format!("http://127.0.0.1:{proxy}"))
            .env_remove("NO_PROXY")
            .env_remove("no_proxy")
            .output()
            .await
            .unwrap();
        let said = String::from_utf8_lossy(&run.stdout);
        assert!(run.status.success() && said.contains("1 passed"), "{said}");
        // Only the request that was not to be checked went to it.
        assert_eq!(asked.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    #[ignore = "run by a_proxy_of_the_system_is_not_asked"]
    async fn asks_behind_a_proxy() {
        let dir = tempfile::tempdir().unwrap();
        let url = "https://example.org/a";
        let client = icons(dir.path()).browser(url, Duration::from_secs(5));
        assert!(client.unwrap().get(url).send().await.is_err());
        assert_eq!(get(dir.path(), "example.org", true).await, None);
        assert!(!cache_path(dir.path(), "example.org").exists());
        assert!(crate::chat::preview::get(dir.path(), url).await.is_err());
    }

    #[tokio::test]
    async fn an_address_of_this_computer_or_its_network_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let (port, asked) = site(None).await;
        let here = format!("http://127.0.0.1:{port}");
        assert!(fetch(&icons(dir.path()), &here).await.is_some());
        assert_eq!(asked.lock().unwrap().len(), 1);
        let pass = icons(dir.path()).outside();
        assert_eq!(fetch(&pass, &here).await, None);
        assert_eq!(asked.lock().unwrap().len(), 1);
        for address in ["localhost", "127.0.0.1", "192.168.1.1", "10.0.0.1", "[::1]"] {
            assert!(pass.check(&format!("https://{address}/")).is_err());
        }
        assert!(pass.check("https://example.org/").is_ok());
        assert_eq!(get(dir.path(), "192.168.1.1", true).await, None);
        assert!(!cache_path(dir.path(), "192.168.1.1").exists());
    }

    #[tokio::test]
    async fn a_redirect_to_a_local_address_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let (inside, asked) = site(None).await;
        // `0.0.0.0` reaches this computer too. The first site stands for one elsewhere.
        let (port, first) = site(Some(format!("http://0.0.0.0:{inside}/icon"))).await;
        let start = format!("http://127.0.0.1:{port}");
        assert!(fetch(&icons(dir.path()), &start).await.is_some());
        assert_eq!(asked.lock().unwrap().len(), 1);
        let pass = icons(dir.path()).reaching(Arc::new(|found| {
            found == [std::net::IpAddr::from([127, 0, 0, 1])]
                || cortex_machines::egress::check_addresses(found, &[]).is_ok()
        }));
        assert_eq!(fetch(&pass, &start).await, None);
        assert_eq!(asked.lock().unwrap().len(), 1);
        assert_eq!(
            *first.lock().unwrap(),
            ["/favicon.ico", "/favicon.ico", "/"]
        );
    }

    #[test]
    fn hosts_links_and_types() {
        assert!(valid_host("apnews.com") && valid_host("www.aljazeera.com"));
        assert!(
            !valid_host("localhost")
                && !valid_host("a/b.com")
                && !valid_host("../x.com")
                && !valid_host("")
        );
        let html = r#"<head><link rel="stylesheet" href="/a.css"><link rel="apple-touch-icon" href="/touch.png">
            <link href="/static/fav.svg?v=2&amp;x=1" rel="shortcut icon"></head>"#;
        assert_eq!(icon_link(html).as_deref(), Some("/static/fav.svg?v=2&x=1"));
        assert_eq!(
            icon_link(r#"<link rel="apple-touch-icon" href="/t.png">"#).as_deref(),
            Some("/t.png")
        );
        assert!(icon_link("<p>no icon</p>").is_none());
        assert_eq!(
            image_type(&[0x89, b'P', b'N', b'G', 1], ""),
            Some("image/png")
        );
        assert_eq!(image_type(&[0, 0, 1, 0, 1], ""), Some("image/x-icon"));
        assert_eq!(image_type(b"<?xml?><svg xmlns=", ""), Some("image/svg+xml"));
        assert_eq!(image_type(b"<html>not found</html>", "text/html"), None);
    }

    #[test]
    fn a_site_without_an_icon_is_remembered() {
        let dir = tempfile::tempdir().unwrap();
        let path = cache_path(dir.path(), "example.com");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        crate::chat::at_rest::write(&path, "").unwrap();
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        // A fresh miss answers from the cache without going to the network.
        assert_eq!(rt.block_on(get(dir.path(), "example.com", true)), None);
        crate::chat::at_rest::write(&path, "data:image/png;base64,AAAA").unwrap();
        assert_eq!(
            rt.block_on(get(dir.path(), "www.EXAMPLE.com", true))
                .as_deref(),
            Some("data:image/png;base64,AAAA")
        );
    }
}
