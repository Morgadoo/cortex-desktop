//! A real browser for the assistant (Onyx's sandboxed browser, Osaurus's browser session per
//! agent, OpenBot's browser profiles): the `browser_view` tool opens a page in the user's own
//! Chrome, Chromium, Edge or Brave, headless, after its scripts run, and returns a screenshot
//! and/or the rendered text. Each agent has a browser profile of its own (cookies, logins), kept
//! in `chat/browser-profiles/<agent>`; the user signs an agent in to sites by opening that
//! profile in a visible window from the agent's page.

use crate::chat::egress;
use crate::chat::error::ChatError;
use crate::chat::sandbox::Workspace;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use serde_json::{json, Value};

use cortex_kernel::tool::{ChatTool, Outcome};

mod payment;

pub(crate) use cortex_tools::exposure::outside::site;

pub const BROWSER_VIEW: &str = "browser_view";
const TIMEOUT_SECS: u64 = 45;
/// Characters of a page's text returned to the model.
const MAX_TEXT: usize = 20_000;

/// The browser to drive: `CORTEX_BROWSER`, else the first Chromium-family browser found.
pub(in crate::chat::toolkit) fn find_browser() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("CORTEX_BROWSER")
        .map(PathBuf::from)
        .filter(|p| p.is_file())
    {
        return Some(p);
    }
    let mut candidates: Vec<PathBuf> = Vec::new();
    if cfg!(target_os = "macos") {
        for app in [
            "Google Chrome",
            "Chromium",
            "Microsoft Edge",
            "Brave Browser",
        ] {
            candidates.push(PathBuf::from(format!(
                "/Applications/{app}.app/Contents/MacOS/{app}"
            )));
        }
    } else if cfg!(windows) {
        for base in [
            std::env::var("ProgramFiles").unwrap_or_default(),
            std::env::var("ProgramFiles(x86)").unwrap_or_default(),
            std::env::var("LocalAppData").unwrap_or_default(),
        ] {
            if base.is_empty() {
                continue;
            }
            for rel in [
                r"Google\Chrome\Application\chrome.exe",
                r"Microsoft\Edge\Application\msedge.exe",
                r"BraveSoftware\Brave-Browser\Application\brave.exe",
                r"Chromium\Application\chrome.exe",
            ] {
                candidates.push(Path::new(&base).join(rel));
            }
        }
    } else {
        for name in [
            "google-chrome",
            "google-chrome-stable",
            "chromium",
            "chromium-browser",
            "microsoft-edge",
            "microsoft-edge-stable",
            "brave-browser",
        ] {
            for dir in std::env::var("PATH").unwrap_or_default().split(':') {
                candidates.push(Path::new(dir).join(name));
            }
        }
    }
    candidates.into_iter().find(|p| p.is_file())
}

/// Whether an address the browser reports is a web page.
fn is_web(url: &str) -> bool {
    url::Url::parse(url).is_ok_and(|u| matches!(u.scheme(), "http" | "https"))
}

/// The web address the model asked for, as parsed: what was checked is what the browser opens.
/// Nothing else is opened (`file:`, `view-source:`, `data:`, `chrome:`…): the text of a page can
/// steer the model, and with a file open it could carry its content to a website.
fn web_address(raw: &str) -> Result<String, ChatError> {
    match url::Url::parse(raw) {
        Ok(url) if is_web(url.as_str()) => Ok(url.into()),
        Ok(url) => Err(ChatError::Invalid(format!(
            "Only full http:// and https:// addresses can be opened in the browser, not `{}:`.",
            url.scheme()
        ))),
        Err(_) => Err(ChatError::Invalid(
            "Only full http:// and https:// addresses can be opened in the browser.".into(),
        )),
    }
}

/// Every website a call names, where it starts and in its steps; `None` when an address is
/// missing or is not `http` or `https`, which nothing opens.
pub(in crate::chat) fn sites(args: &Value) -> Option<Vec<String>> {
    let steps = args["steps"].as_array().into_iter().flatten();
    let next = steps.filter_map(|s| s.get("goto"));
    let mut sites = Vec::new();
    for address in std::iter::once(&args["url"]).chain(next) {
        let site = site(address.as_str()?)?;
        if !sites.contains(&site) {
            sites.push(site);
        }
    }
    Some(sites)
}

/// Asks the egress gate whether the browser may be on `url`: with Privado on, only on a page of
/// this computer. A settings file that cannot be read counts as Privado on.
fn gate(config_dir: &Path, url: &str) -> Result<(), ChatError> {
    egress::Pass::new(config_dir, egress::Purpose::WebPage).check(url)
}

/// The address the model asked for, when it is a web page and the gate lets it through.
fn allowed_address(config_dir: &Path, raw: &str) -> Result<String, ChatError> {
    let url = web_address(raw)?;
    gate(config_dir, &url)?;
    Ok(url)
}

/// What keeps the browser itself on this computer with Privado on, whatever an open page asks
/// for. Names other than `localhost` are never looked up. Every connection except to this
/// computer goes to a proxy that does not exist (port 9, "discard"); `<-loopback>` drops the
/// browser's own exceptions, which include link-local addresses. WebRTC would send UDP past both,
/// so it may only use the proxy (the second name is the one older browsers know).
const PRIVADO_ARGS: [&str; 5] = [
    "--host-resolver-rules=MAP * ~NOTFOUND , EXCLUDE localhost , EXCLUDE 127.0.0.1 , EXCLUDE ::1",
    "--proxy-server=http://127.0.0.1:9",
    "--proxy-bypass-list=<-loopback>;localhost;127.0.0.0/8;[::1]",
    "--webrtc-ip-handling-policy=disable_non_proxied_udp",
    "--force-webrtc-ip-handling-policy=disable_non_proxied_udp",
];

/// The profile folder for pages opened with Privado on. A browser started on a profile that is
/// already open hands the page to the running one, which may be the sign-in window, without
/// [`PRIVADO_ARGS`]: so these runs never share a folder with it (nor its sign-ins).
fn privado_profile_dir(config_dir: &Path, agent: Option<&str>) -> PathBuf {
    // `profile_dir` leaves no dot in a name.
    profile_dir(config_dir, agent).with_extension("privado")
}

/// The profile of a browser that starts now.
fn profile_for(config_dir: &Path, agent: Option<&str>, private: bool) -> PathBuf {
    match private {
        true => privado_profile_dir(config_dir, agent),
        false => profile_dir(config_dir, agent),
    }
}

/// The profile folder of an agent (or of the assistant when `agent` is `None`).
pub(in crate::chat::toolkit) fn profile_dir(config_dir: &Path, agent: Option<&str>) -> PathBuf {
    let name: String = agent
        .unwrap_or("assistant")
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .take(64)
        .collect();
    crate::chat::store::chat_dir(config_dir)
        .join("browser-profiles")
        .join(if name.is_empty() {
            "assistant".to_string()
        } else {
            name
        })
}

/// The arguments for one headless run.
pub(in crate::chat::toolkit) fn headless_args(
    profile: &Path,
    url: &str,
    width: u32,
    height: u32,
    screenshot: Option<&Path>,
    private: bool,
) -> Vec<String> {
    let mut args = vec![
        "--headless=new".to_string(),
        "--disable-gpu".into(),
        "--hide-scrollbars".into(),
        "--no-first-run".into(),
        "--no-default-browser-check".into(),
        "--mute-audio".into(),
        // A new profile must not wait on the keyring or on Google's services to start.
        "--password-store=basic".into(),
        "--use-mock-keychain".into(),
        "--disable-background-networking".into(),
        "--disable-component-update".into(),
        "--disable-domain-reliability".into(),
        "--disable-sync".into(),
        "--disable-default-apps".into(),
        "--disable-extensions".into(),
        "--disable-client-side-phishing-detection".into(),
        "--disable-field-trial-config".into(),
        "--metrics-recording-only".into(),
        "--no-pings".into(),
        "--disable-features=OptimizationGuideModelDownloading,OptimizationHintsFetching,MediaRouter,Translate,InterestFeedContentSuggestions".into(),
        format!("--user-data-dir={}", profile.display()),
        format!("--window-size={width},{height}"),
        // Gives scripts a moment after load, so pages that render late still show.
        "--virtual-time-budget=5000".into(),
    ];
    if private {
        args.extend(PRIVADO_ARGS.map(String::from));
    }
    // Root (containers) cannot use Chromium's sandbox.
    #[cfg(unix)]
    if unsafe { libc_geteuid() } == 0 {
        args.push("--no-sandbox".into());
    }
    match screenshot {
        Some(path) => args.push(format!("--screenshot={}", path.display())),
        None => args.push("--dump-dom".into()),
    }
    args.push(url.to_string());
    args
}

#[cfg(unix)]
unsafe fn libc_geteuid() -> u32 {
    extern "C" {
        fn geteuid() -> u32;
    }
    unsafe { geteuid() }
}

async fn run(browser: &Path, args: Vec<String>) -> Result<Vec<u8>, ChatError> {
    let mut cmd = tokio::process::Command::new(browser);
    cmd.args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let child = cmd
        .spawn()
        .map_err(|e| ChatError::Invalid(format!("The browser could not start: {e}")))?;
    match tokio::time::timeout(
        std::time::Duration::from_secs(TIMEOUT_SECS),
        child.wait_with_output(),
    )
    .await
    {
        Ok(Ok(out)) => Ok(out.stdout),
        Ok(Err(e)) => Err(ChatError::Invalid(e.to_string())),
        Err(_) => Err(ChatError::Invalid(format!(
            "The page took more than {TIMEOUT_SECS} seconds."
        ))),
    }
}

/// Starts the browser on `url` once, for a picture in `shot` or for the page's HTML. The gate is
/// asked for each start: the one before it can take most of a minute.
async fn visit(
    browser: &Path,
    config_dir: &Path,
    agent: Option<&str>,
    url: &str,
    (width, height): (u32, u32),
    shot: Option<&Path>,
) -> Result<Vec<u8>, ChatError> {
    gate(config_dir, url)?;
    let private = egress::private_in(config_dir);
    let profile = profile_for(config_dir, agent, private);
    std::fs::create_dir_all(&profile).map_err(ChatError::internal)?;
    let args = headless_args(&profile, url, width, height, shot, private);
    run(browser, args).await
}

/// The page's title and readable text from its rendered HTML.
pub(in crate::chat::toolkit) fn page_text(html: &str) -> (String, String) {
    let doc = crate::support::html::document(html);
    let title = scraper::Selector::parse("title")
        .ok()
        .and_then(|s| doc.select(&s).next())
        .map(|t| t.text().collect::<String>().trim().to_string())
        .unwrap_or_default();
    let body = scraper::Selector::parse("body")
        .ok()
        .and_then(|s| doc.select(&s).next());
    let mut text = String::new();
    if let Some(body) = body {
        for node in body.descendants() {
            if let Some(el) = node.value().as_element() {
                if matches!(
                    el.name(),
                    "p" | "div"
                        | "li"
                        | "h1"
                        | "h2"
                        | "h3"
                        | "h4"
                        | "tr"
                        | "br"
                        | "section"
                        | "article"
                ) && !text.ends_with('\n')
                {
                    text.push('\n');
                }
            } else if let Some(t) = node.value().as_text() {
                let skip = node.ancestors().any(|a| {
                    a.value().as_element().is_some_and(|e| {
                        matches!(
                            e.name(),
                            "script" | "style" | "noscript" | "svg" | "template"
                        )
                    })
                });
                if !skip {
                    let raw: &str = t;
                    let words = raw.split_whitespace().collect::<Vec<_>>().join(" ");
                    // Space between pieces only where the page had some.
                    if raw.starts_with(char::is_whitespace)
                        && !text.is_empty()
                        && !text.ends_with(['\n', ' '])
                    {
                        text.push(' ');
                    }
                    text.push_str(&words);
                    if raw.ends_with(char::is_whitespace) && !words.is_empty() {
                        text.push(' ');
                    }
                }
            }
        }
    }
    let lines: Vec<String> = text
        .lines()
        .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|l| !l.is_empty())
        .collect();
    (title, lines.join("\n"))
}

pub(crate) fn definition() -> Option<ChatTool> {
    find_browser()?;
    Some(ChatTool {
        name: BROWSER_VIEW.into(),
        description: "Open a web page in a real browser (scripts run, the user's or this agent's saved logins apply) and \
                      get a screenshot, the rendered text, or both. Use it for pages that need JavaScript or a login, or \
                      when the user wants to see the page; use browser__fetch for plain pages. The screenshot is shown \
                      to the user and saved in this chat's workspace."
            .into(),
        parameters: json!({
            "type": "object",
            "properties": {
                "url": { "type": "string" },
                "capture": { "type": "string", "enum": ["screenshot", "text", "both"], "default": "both" },
                "full_page": { "type": "boolean", "description": "A tall screenshot of more of the page." },
                "mobile": { "type": "boolean", "description": "A phone-sized window." }
            },
            "required": ["url"]
        }),
        connector_id: None,
        tool_name: BROWSER_VIEW.into(),
        read_only: true,
    })
}

/// Where the pictures of pages for a chat go: the `images` folder of its workspace.
struct Pictures(Workspace);

impl Pictures {
    fn open(config_dir: &Path, conversation_id: &str) -> Result<Self, ChatError> {
        let workspace = Workspace::open(config_dir, conversation_id)?;
        workspace.make_folder("images")?;
        Ok(Self(workspace))
    }

    /// Saves a picture; returns its path in the workspace.
    fn keep(&self, png: &[u8]) -> Result<String, ChatError> {
        let file = format!(
            "images/page-{}.png",
            chrono::Local::now().format("%Y%m%d-%H%M%S-%3f")
        );
        self.0.save(&file, png)?;
        Ok(file)
    }
}

/// Runs `browser_view` for a chat (and its agent's profile).
pub(crate) async fn view(
    config_dir: &Path,
    conversation_id: &str,
    agent: Option<&str>,
    args: &Value,
) -> Outcome {
    let err = |text: String| Outcome {
        text,
        is_error: true,
    };
    let raw = args.get("url").and_then(Value::as_str).unwrap_or_default();
    let url = match allowed_address(config_dir, raw) {
        Ok(url) => url,
        Err(e) => return err(e.to_string()),
    };
    let Some(browser) = find_browser() else {
        return err("No Chrome, Chromium, Edge or Brave is installed.".into());
    };
    let capture = args
        .get("capture")
        .and_then(Value::as_str)
        .unwrap_or("both");
    let (width, height) = if args.get("mobile").and_then(Value::as_bool).unwrap_or(false) {
        (412, 915)
    } else {
        (1280, 900)
    };
    let height = if args
        .get("full_page")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        height * 4
    } else {
        height
    };
    let size = (width, height);
    let mut out = json!({ "url": url });
    if capture != "text" {
        let pictures = match Pictures::open(config_dir, conversation_id) {
            Ok(pictures) => pictures,
            Err(e) => return err(e.to_string()),
        };
        // The browser writes where it is told, so it is told the app's own folder.
        let place = profile_for(config_dir, agent, egress::private_in(config_dir));
        if let Err(e) = std::fs::create_dir_all(&place) {
            return err(e.to_string());
        }
        let scratch = match tempfile::Builder::new().prefix("page-").tempdir_in(&place) {
            Ok(scratch) => scratch,
            Err(e) => return err(e.to_string()),
        };
        let path = scratch.path().join("page.png");
        if let Err(e) = visit(&browser, config_dir, agent, &url, size, Some(&path)).await {
            return err(e.to_string());
        }
        let Ok(png) = std::fs::read(&path) else {
            return err(
                "The browser made no screenshot (the page may have refused to load).".into(),
            );
        };
        match pictures.keep(&png) {
            Ok(file) => out["file"] = json!(file),
            Err(e) => return err(e.to_string()),
        }
    }
    if capture != "screenshot" {
        match visit(&browser, config_dir, agent, &url, size, None).await {
            Ok(html) => {
                let (title, text) = page_text(&String::from_utf8_lossy(&html));
                out["title"] = json!(title);
                out["text"] = json!(crate::support::text::clip(&text, MAX_TEXT));
            }
            Err(e) => return err(e.to_string()),
        }
    }
    Outcome::ok(out.to_string())
}

/// Opens an agent's profile in a visible browser window, to sign in to sites for it. The person
/// opens and uses this window, so Privado does not stop it, like a link they click.
pub(in crate::chat) fn open_profile(
    config_dir: &Path,
    agent: Option<&str>,
    url: &str,
) -> Result<(), ChatError> {
    let browser = find_browser().ok_or_else(|| {
        ChatError::Invalid("No Chrome, Chromium, Edge or Brave is installed.".into())
    })?;
    let profile = profile_dir(config_dir, agent);
    std::fs::create_dir_all(&profile).map_err(ChatError::internal)?;
    let mut cmd = std::process::Command::new(browser);
    cmd.arg(format!("--user-data-dir={}", profile.display()))
        .arg("--no-first-run")
        .arg("--no-default-browser-check");
    #[cfg(unix)]
    if unsafe { libc_geteuid() } == 0 {
        cmd.arg("--no-sandbox");
    }
    cmd.arg(if url.starts_with("http") {
        url
    } else {
        "about:blank"
    });
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(ChatError::internal)
}

/// Forgets an agent's browser session (its cookies and logins).
pub(in crate::chat) fn clear_profile(
    config_dir: &Path,
    agent: Option<&str>,
) -> Result<(), ChatError> {
    for dir in [
        profile_dir(config_dir, agent),
        privado_profile_dir(config_dir, agent),
    ] {
        match std::fs::remove_dir_all(dir) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                return Err(ChatError::Invalid(e.to_string()))
            }
            _ => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_read_as_text_and_profiles_stay_apart() {
        let (title, text) = page_text("<html><head><title> Shop </title><style>.x{}</style></head><body><h1>Prices</h1><script>var a=1</script><p>Pi 5 <b>4GB</b>: 64 EUR</p><ul><li>One</li><li>Two</li></ul></body></html>");
        assert_eq!(title, "Shop");
        assert_eq!(text, "Prices\nPi 5 4GB: 64 EUR\nOne\nTwo");
        let dir = Path::new("/cfg");
        assert_ne!(profile_dir(dir, Some("a1")), profile_dir(dir, Some("a2")));
        assert!(
            profile_dir(dir, Some("../../etc")).ends_with("etc"),
            "no path tricks"
        );
        assert!(profile_dir(dir, None).ends_with("assistant"));
        let args = headless_args(
            Path::new("/p"),
            "https://x.test",
            1280,
            900,
            Some(Path::new("/o.png")),
            false,
        );
        assert!(
            args.contains(&"--screenshot=/o.png".to_string())
                && args.contains(&"--user-data-dir=/p".to_string())
                && args.last().unwrap() == "https://x.test"
        );
        assert!(
            !args.iter().any(|a| a.contains("proxy")),
            "Privado off changes nothing"
        );
        let kept_here = headless_args(Path::new("/p"), "http://localhost/", 1, 1, None, true);
        assert!(PRIVADO_ARGS
            .iter()
            .all(|a| kept_here.contains(&a.to_string())));
        assert_eq!(kept_here.last().unwrap(), "http://localhost/");
        let forget = tempfile::tempdir().unwrap();
        for profile in [
            profile_dir(forget.path(), Some("a1")),
            privado_profile_dir(forget.path(), Some("a1")),
        ] {
            std::fs::create_dir_all(profile).unwrap();
        }
        clear_profile(forget.path(), Some("a1")).unwrap();
        clear_profile(forget.path(), Some("a1")).unwrap();
        let left = std::fs::read_dir(profile_dir(forget.path(), None).parent().unwrap());
        assert_eq!(left.unwrap().count(), 0, "both sessions are forgotten");
        assert!(
            headless_args(Path::new("/p"), "https://x.test", 1, 1, None, false)
                .contains(&"--dump-dom".to_string())
        );
    }

    /// Turned on while the picture was taken: the page is not opened again for its text.
    #[cfg(unix)]
    #[tokio::test]
    async fn the_browser_is_not_started_again_once_private_is_on() {
        let dir = tempfile::tempdir().unwrap();
        let (place, on) = (
            dir.path().join("chat/providers.json"),
            dir.path().join("on"),
        );
        egress::set_private(dir.path(), true);
        std::fs::rename(&place, &on).unwrap();
        let (fake, log) = (dir.path().join("browser"), dir.path().join("log"));
        let starts = || std::fs::read_to_string(&log).unwrap().lines().count();
        let (from, to, noted) = (on.display(), place.display(), log.display());
        let script = format!("#!/bin/sh\necho start >> '{noted}'\ncp '{from}' '{to}'\n");
        cortex_machines::testing::program(&fake, &script);
        let visit = |url| visit(&fake, dir.path(), None, url, (800, 600), None);
        visit("https://example.org/").await.unwrap();
        let why = visit("https://example.org/").await.unwrap_err();
        assert!(why.to_string().starts_with("[privado-blocked:web-page]"));
        assert_eq!(starts(), 1);
        visit("http://127.0.0.1:9/").await.unwrap();
        assert_eq!(starts(), 2);
    }

    /// Runs only where a browser is installed.
    #[tokio::test]
    async fn a_real_browser_screenshots_and_reads_a_page() {
        if find_browser().is_none() {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let page = dir.path().join("p.html");
        std::fs::write(&page, "<title>T</title><body><p id=x>static</p><script>document.getElementById('x').textContent='made by script'</script></body>").unwrap();
        // A file URL stands in for a site: the same browser path runs.
        let browser = find_browser().unwrap();
        let profile = profile_dir(dir.path(), Some("a1"));
        std::fs::create_dir_all(&profile).unwrap();
        let url = format!("file://{}", page.display());
        let html = run(
            &browser,
            headless_args(&profile, &url, 800, 600, None, false),
        )
        .await
        .unwrap();
        let (_, text) = page_text(&String::from_utf8_lossy(&html));
        assert_eq!(text, "made by script", "scripts ran");
        let shot = dir.path().join("s.png");
        run(
            &browser,
            headless_args(&profile, &url, 800, 600, Some(&shot), false),
        )
        .await
        .unwrap();
        assert!(std::fs::read(&shot).unwrap().starts_with(b"\x89PNG"));
    }
}

// ---------------------------------------------------------------------------------------------
// Driving a page (OpenBot's browser control): `browser_act` opens a page with the agent's
// profile and runs a list of steps (click, type, press a key, wait, go to another page) through
// the browser's DevTools protocol, then returns a screenshot and the page's text.

pub const BROWSER_ACT: &str = "browser_act";
const MAX_STEPS: usize = 20;

pub(in crate::chat) fn act_definition() -> Option<ChatTool> {
    find_browser()?;
    Some(ChatTool {
        name: BROWSER_ACT.into(),
        description: "Use a web page like a person: open `url` (http or https) in a real browser (with this agent's logins) and run \
                      `steps` in order, then get a screenshot and the page's text. Steps: {\"click\": target}, \
                      {\"type\": text, \"into\": target}, {\"press\": \"Enter\"|\"Tab\"|\"Escape\"}, {\"wait\": ms}, \
                      {\"goto\": url}. A target is a CSS selector, or `text=Sign in` for the element whose text, placeholder or label \
                      says that. Every result lists the page's `controls` with targets that find them; with an unknown page, \
                      start with no steps to see them. \
                      Do not buy, send, delete or publish anything unless the user asked for exactly that."
            .into(),
        parameters: json!({
            "type": "object",
            "properties": {
                "url": { "type": "string" },
                "steps": { "type": "array", "maxItems": MAX_STEPS, "items": { "type": "object" } }
            },
            "required": ["url", "steps"]
        }),
        connector_id: None,
        tool_name: BROWSER_ACT.into(),
        read_only: false,
    })
}

/// JavaScript that finds a target (CSS selector or `text=…`) and returns it, or null.
fn find_js(target: &str) -> String {
    let t = serde_json::to_string(target).unwrap_or_default();
    format!(
        "(() => {{ const t = {t}; if (t.startsWith('text=')) {{ const want = t.slice(5).trim().toLowerCase(); \
         const all = [...document.querySelectorAll('input,textarea,select,a,button,[role=button],label,summary,li,span,div')]; \
         const name = e => [e.innerText, e.value, e.placeholder, e.getAttribute('aria-label'), e.title].filter(Boolean).join(' ').trim().toLowerCase(); \
         return all.find(e => name(e) === want) || all.find(e => name(e).includes(want)) || null; }} \
         try {{ return document.querySelector(t); }} catch (e) {{ return null; }} }})()"
    )
}

/// What can be used on the page, each with a target that finds it: what the model picks from.
const CONTROLS_JS: &str = "JSON.stringify([...document.querySelectorAll('input:not([type=hidden]),textarea,select,button,a[href],[role=button]')].filter(e => e.offsetParent !== null).slice(0, 40).map(e => { \
  const label = (e.innerText || e.value || e.placeholder || e.getAttribute('aria-label') || e.name || '').trim().replace(/\\s+/g, ' ').slice(0, 60); \
  const target = e.id ? '#' + e.id : e.name ? e.tagName.toLowerCase() + '[name=\"' + e.name + '\"]' : label ? 'text=' + label : e.tagName.toLowerCase(); \
  return e.tagName.toLowerCase() + (e.type && e.tagName === 'INPUT' ? '[' + e.type + ']' : '') + ' \"' + label + '\" → ' + target; }))";

/// The script for one step; it returns a short report, or throws when the target is missing.
pub(in crate::chat::toolkit) fn step_js(step: &Value) -> Result<String, ChatError> {
    let s = |k: &str| step.get(k).and_then(Value::as_str).map(str::to_string);
    if let Some(target) = s("click") {
        return Ok(format!("(() => {{ const el = {}; if (!el) throw new Error('nothing matches {}'); el.scrollIntoView({{block:'center'}}); el.click(); return 'clicked'; }})()", find_js(&target), target.replace('\'', "")));
    }
    if let Some(text) = s("type") {
        let target = s("into").unwrap_or_else(|| ":focus".into());
        let value = serde_json::to_string(&text).unwrap_or_default();
        return Ok(format!(
            "(() => {{ const el = {}; if (!el) throw new Error('nothing matches {}'); el.focus(); \
             const proto = el instanceof HTMLTextAreaElement ? HTMLTextAreaElement.prototype : HTMLInputElement.prototype; \
             const set = Object.getOwnPropertyDescriptor(proto, 'value'); if (set && 'value' in el) set.set.call(el, {value}); else el.textContent = {value}; \
             el.dispatchEvent(new Event('input', {{bubbles:true}})); el.dispatchEvent(new Event('change', {{bubbles:true}})); return 'typed'; }})()",
            find_js(&target),
            target.replace('\'', "")
        ));
    }
    if let Some(key) = s("press") {
        if !matches!(key.as_str(), "Enter" | "Tab" | "Escape") {
            return Err(ChatError::Invalid(format!(
                "Only Enter, Tab and Escape can be pressed, not {key}."
            )));
        }
        // Enter on a field submits its form, as a person's would.
        return Ok(format!(
            "(() => {{ const el = document.activeElement || document.body; const k = '{key}'; \
             for (const type of ['keydown','keypress','keyup']) el.dispatchEvent(new KeyboardEvent(type, {{key:k, code:k, bubbles:true}})); \
             if (k === 'Enter' && el.form) {{ el.form.requestSubmit ? el.form.requestSubmit() : el.form.submit(); }} return 'pressed ' + k; }})()"
        ));
    }
    Err(ChatError::Invalid(format!("Unknown step {step}.")))
}

/// `script` for a step, run only while the page is still on one of `sites`: a page can move
/// between the look at its address and the step.
fn on_sites(script: &str, sites: &[String]) -> String {
    let here: Vec<String> = sites
        .iter()
        .flat_map(|site| [site.clone(), format!("www.{site}")])
        .map(|host| format!("location.host === {}", json!(host)))
        .collect();
    format!(
        "(() => {{ if (!({})) throw new Error('the page moved to another website'); return {script}; }})()",
        if here.is_empty() { "false".into() } else { here.join(" || ") }
    )
}

struct Cdp {
    ws: tokio_tungstenite::WebSocketStream<
        tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
    >,
    next: u64,
    session: Option<String>,
}

impl Cdp {
    async fn call(&mut self, method: &str, params: Value) -> Result<Value, ChatError> {
        use futures::{SinkExt as _, StreamExt as _};
        self.next += 1;
        let id = self.next;
        let mut msg = json!({ "id": id, "method": method, "params": params });
        if let Some(s) = &self.session {
            msg["sessionId"] = json!(s);
        }
        self.ws
            .send(tokio_tungstenite::tungstenite::Message::Text(
                msg.to_string().into(),
            ))
            .await
            .map_err(ChatError::internal)?;
        loop {
            let frame = tokio::time::timeout(std::time::Duration::from_secs(30), self.ws.next())
                .await
                .map_err(|_| ChatError::Invalid(format!("The browser did not answer {method}.")))?;
            let Some(Ok(tokio_tungstenite::tungstenite::Message::Text(text))) = frame else {
                if frame.is_none() {
                    return Err(ChatError::Invalid("The browser closed.".into()));
                }
                continue;
            };
            let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
            if v["id"].as_u64() == Some(id) {
                if let Some(e) = v.get("error") {
                    return Err(ChatError::Invalid(
                        e["message"].as_str().unwrap_or("browser error").to_string(),
                    ));
                }
                return Ok(v["result"].clone());
            }
        }
    }

    async fn eval(&mut self, script: &str) -> Result<Value, ChatError> {
        let r = self.call("Runtime.evaluate", json!({ "expression": script, "returnByValue": true, "awaitPromise": true, "userGesture": true })).await?;
        if let Some(ex) = r.get("exceptionDetails") {
            let text = ex["exception"]["description"]
                .as_str()
                .or(ex["text"].as_str())
                .unwrap_or("the step failed");
            return Err(ChatError::Invalid(
                text.lines()
                    .next()
                    .unwrap_or(text)
                    .trim_start_matches("Error: ")
                    .to_string(),
            ));
        }
        Ok(r["result"]["value"].clone())
    }

    /// Does a step in the page and says what it did; `None` for one that `careful` stops, because
    /// it would press a payment. The gate is asked for `here`, the page it is on.
    async fn press(
        &mut self,
        (config_dir, here): (&Path, &str),
        step: &Value,
        sites: &[String],
        careful: bool,
    ) -> Result<Option<String>, ChatError> {
        gate(config_dir, here)?;
        let mut script = step_js(step)?;
        if let Some(look) = payment::look(step).filter(|_| careful) {
            let saw = self.eval(&on_sites(&look, sites)).await?;
            if payment::is_payment(&saw) {
                return Ok(None);
            }
            script = payment::unchanged(&look, &saw, &script);
            gate(config_dir, here)?;
        }
        let done = self.eval(&on_sites(&script, sites)).await?;
        Ok(Some(done.as_str().unwrap_or("done").to_string()))
    }

    /// Goes to `url`, when the gate lets it through now.
    async fn open(&mut self, config_dir: &Path, url: &str) -> Result<(), ChatError> {
        gate(config_dir, url)?;
        let opened = self.call("Page.navigate", json!({ "url": url })).await;
        opened.map(|_| ())
    }

    /// The page's address. Fails unless it is a web page the gate lets through: a click, a script
    /// or a redirect can leave the browser on something else, which is neither used nor read.
    async fn on_web_page(&mut self, config_dir: &Path) -> Result<String, ChatError> {
        let tree = self.call("Page.getFrameTree", json!({})).await?;
        let frame = &tree["frameTree"]["frame"];
        // Set when what shows is the browser's own error page.
        if let Some(address) = frame["unreachableUrl"].as_str() {
            if is_web(address) {
                gate(config_dir, address)?;
            }
            return Err(ChatError::Invalid(format!(
                "{address} could not be opened."
            )));
        }
        let address = frame["url"].as_str().unwrap_or_default();
        if is_web(address) {
            gate(config_dir, address)?;
            return Ok(address.to_string());
        }
        let scheme = address.split(':').next().unwrap_or_default();
        Err(ChatError::Invalid(format!(
            "The browser is on a `{scheme}:` address, not a web page, so it was not read."
        )))
    }

    /// Waits until the page has loaded (or a few seconds pass), then a moment for scripts.
    async fn settle(&mut self) {
        for _ in 0..30 {
            if self
                .eval("document.readyState")
                .await
                .ok()
                .and_then(|v| v.as_str().map(str::to_string))
                .as_deref()
                == Some("complete")
            {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        }
        tokio::time::sleep(std::time::Duration::from_millis(600)).await;
    }
}

/// Starts the browser with a DevTools port and returns it with its WebSocket address.
async fn launch(
    browser: &Path,
    profile: &Path,
    private: bool,
) -> Result<(tokio::process::Child, String), ChatError> {
    use tokio::io::AsyncBufReadExt as _;
    let mut args = headless_args(profile, "about:blank", 1280, 900, None, private);
    args.retain(|a| {
        a != "--dump-dom" && a != "about:blank" && !a.starts_with("--virtual-time-budget")
    });
    args.push("--remote-debugging-port=0".into());
    args.push("about:blank".into());
    let mut child = tokio::process::Command::new(browser)
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| ChatError::Invalid(format!("The browser could not start: {e}")))?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| ChatError::Invalid("no browser output".into()))?;
    let mut lines = tokio::io::BufReader::new(stderr).lines();
    // What the browser said, to explain a start that fails.
    let mut said: Vec<String> = Vec::new();
    // A cold start on a busy computer can take a while.
    let waited = tokio::time::timeout(std::time::Duration::from_secs(60), async {
        while let Ok(Some(line)) = lines.next_line().await {
            if let Some(url) = line.split("DevTools listening on ").nth(1) {
                return Some(url.trim().to_string());
            }
            said.push(line);
            if said.len() > 8 {
                said.remove(0);
            }
        }
        // The browser closed its output: it exited.
        None
    })
    .await;
    let found = match waited {
        Ok(Some(url)) => url,
        outcome => {
            let why = if outcome.is_err() {
                "within a minute"
            } else {
                "before it exited"
            };
            let tail = said.join(" | ");
            return Err(ChatError::Invalid(format!(
                "The browser did not open its DevTools port {why}.{}",
                if tail.is_empty() {
                    String::new()
                } else {
                    format!(" It said: {tail}")
                }
            )));
        }
    };
    // Keep reading its output so it never blocks on a full pipe.
    tokio::spawn(async move { while let Ok(Some(_)) = lines.next_line().await {} });
    Ok((child, found))
}

/// Where `browser_act` starts and its steps, with every address in them checked, so that a call
/// that cannot be made is refused before the person is asked and before the first step.
pub(crate) fn checked(config_dir: &Path, args: &Value) -> Result<(String, Vec<Value>), ChatError> {
    let raw = args.get("url").and_then(Value::as_str).unwrap_or_default();
    let url = allowed_address(config_dir, raw)?;
    let mut steps: Vec<Value> = args
        .get("steps")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if steps.len() > MAX_STEPS {
        let most = format!("At most {MAX_STEPS} steps at once.");
        return Err(ChatError::Invalid(most));
    }
    for (i, step) in steps.iter_mut().enumerate() {
        if let Some(next) = step.get("goto").and_then(Value::as_str) {
            let next = allowed_address(config_dir, next)
                .map_err(|e| ChatError::Invalid(format!("Step {}: {e}", i + 1)))?;
            step["goto"] = json!(next);
        }
    }
    Ok((url, steps))
}

/// Runs `browser_act`, whose steps act only on `sites` (see [`site`]): where a page leads
/// anywhere else, the steps left are not done. A run that acts by itself stops before a payment,
/// and `on_payment` hears of it.
pub(crate) async fn act(
    config_dir: &Path,
    conversation_id: &str,
    agent: Option<&str>,
    args: &Value,
    sites: &[String],
    on_payment: Option<&(dyn Fn() + Sync)>,
) -> Outcome {
    let err = |text: String| Outcome {
        text,
        is_error: true,
    };
    // Again here: Privado may have been switched on while a card waited.
    let (url, steps) = match checked(config_dir, args) {
        Ok(checked) => checked,
        Err(e) => return err(e.to_string()),
    };
    let Some(browser) = find_browser() else {
        return err("No Chrome, Chromium, Edge or Brave is installed.".into());
    };
    let pictures = match Pictures::open(config_dir, conversation_id) {
        Ok(pictures) => pictures,
        Err(e) => return err(e.to_string()),
    };
    // The browser keeps the network it started with; each address and page asks the gate again.
    let private = egress::private_in(config_dir);
    let profile = profile_for(config_dir, agent, private);
    let _ = std::fs::create_dir_all(&profile);
    let (mut child, ws_url) = match launch(&browser, &profile, private).await {
        Ok(x) => x,
        Err(e) => return err(e.to_string()),
    };
    let mut log: Vec<String> = Vec::new();
    let mut stopped = false;
    let result = async {
        let (ws, _) = tokio_tungstenite::connect_async(ws_url.as_str()).await.map_err(ChatError::internal)?;
        let mut cdp = Cdp { ws, next: 0, session: None };
        let target = cdp.call("Target.createTarget", json!({ "url": "about:blank" })).await?;
        let target_id = target["targetId"].as_str().ok_or_else(|| ChatError::Invalid("no page".into()))?.to_string();
        let attached = cdp.call("Target.attachToTarget", json!({ "targetId": target_id, "flatten": true })).await?;
        cdp.session = attached["sessionId"].as_str().map(str::to_string);
        cdp.call("Page.enable", json!({})).await?;
        cdp.call("Emulation.setDeviceMetricsOverride", json!({ "width": 1280, "height": 900, "deviceScaleFactor": 1, "mobile": false })).await?;
        cdp.open(config_dir, &url).await?;
        cdp.settle().await;
        let mut here = cdp.on_web_page(config_dir).await?;
        for (i, step) in steps.iter().enumerate() {
            let done = if let Some(ms) = step.get("wait").and_then(Value::as_u64) {
                tokio::time::sleep(std::time::Duration::from_millis(ms.min(10_000))).await;
                Ok(format!("waited {ms} ms"))
            } else if let Some(next) = step.get("goto").and_then(Value::as_str) {
                cdp.open(config_dir, next).await?;
                Ok(format!("went to {next}"))
            } else {
                if !site(&here).is_some_and(|s| sites.contains(&s)) {
                    return Err(format!(
                        "Step {} was not done: the page is now {here}, a website this call does \
                         not name. To act there, call {BROWSER_ACT} again with that address.",
                        i + 1
                    ));
                }
                match cdp.press((config_dir, &here), step, sites, on_payment.is_some()).await {
                    Ok(Some(what)) => Ok(what),
                    Ok(None) => {
                        if let Some(tell) = on_payment {
                            tell();
                        }
                        log.push(format!("{}. not done: {}", i + 1, payment::STOPPED));
                        stopped = true;
                        break;
                    }
                    Err(e) => Err(e),
                }
            };
            match done {
                Ok(what) => log.push(format!("{}. {what}", i + 1)),
                Err(e) => {
                    log.push(format!("{}. failed: {e}", i + 1));
                    break;
                }
            }
            cdp.settle().await;
            here = cdp.on_web_page(config_dir).await?;
        }
        let shot = cdp.call("Page.captureScreenshot", json!({ "format": "png" })).await?;
        let png = base64::Engine::decode(&base64::engine::general_purpose::STANDARD, shot["data"].as_str().unwrap_or_default()).map_err(ChatError::internal)?;
        let page = cdp.eval("JSON.stringify({ title: document.title, text: document.body ? document.body.innerText : '' })").await?;
        let mut page: Value = serde_json::from_str(page.as_str().unwrap_or("{}")).unwrap_or_else(|_| json!({}));
        if let Ok(controls) = cdp.eval(CONTROLS_JS).await {
            page["controls"] = serde_json::from_str(controls.as_str().unwrap_or("[]")).unwrap_or(Value::Null);
        }
        // The page may have moved while it was read, and the browser says where it is, not the page.
        page["url"] = json!(cdp.on_web_page(config_dir).await?);
        let _ = cdp.call("Browser.close", json!({})).await;
        Ok::<_, String>((png, page))
    }
    .await;
    let _ = child.kill().await;
    let (png, page) = match result {
        Ok(r) => r,
        Err(e) if log.is_empty() => return err(e),
        Err(e) => return err(format!("{e} Steps done: {}", log.join("; "))),
    };
    let file = match pictures.keep(&png) {
        Ok(file) => file,
        Err(e) => return err(e.to_string()),
    };
    let text: String = page["text"]
        .as_str()
        .unwrap_or_default()
        .chars()
        .take(MAX_TEXT)
        .collect();
    let failed = log.iter().any(|l| l.contains("failed:"));
    let hint = match (stopped, failed) {
        (true, _) => payment::STOPPED,
        (_, true) => "A step failed: pick a target from `controls` and try again.",
        _ => "",
    };
    Outcome {
        text: json!({ "file": file, "url": page["url"], "title": page["title"], "steps": log, "text": text, "controls": page["controls"], "hint": hint }).to_string(),
        is_error: stopped || (failed && steps.len() == 1),
    }
}

#[cfg(test)]
mod act_tests {
    use super::*;

    /// [`super::act`] with every website the call names allowed.
    async fn act(dir: &Path, chat: &str, agent: Option<&str>, args: &Value) -> Outcome {
        let sites = sites(args).unwrap_or_default();
        super::act(dir, chat, agent, args, &sites, None).await
    }

    /// Runs only where a browser is installed: a run that acts by itself presses what an ordinary
    /// form sends, and stops before what pays, in any language. In a person's own chat, whose card
    /// they answered, nothing is stopped.
    #[tokio::test]
    async fn a_real_browser_stops_before_a_payment() {
        if find_browser().is_none() {
            return;
        }
        let sent = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counted = sent.clone();
        let button = |words: &str| format!("<input id=q name=q><button id=go>{words}</button>");
        let card = "<label>Card<input name=n autocomplete='section-a cc-number'></label>";
        let mut pages: Vec<(String, bool, bool)> = Vec::new();
        for (words, pays) in [
            ("Send", false),
            ("Enviar pedido", false),
            ("Pay €20", true),
            ("Finalizar compra", true),
            ("Realizar pedido", true),
            ("Passer la commande", true),
            ("Zahlungspflichtig bestellen", true),
            ("ادفع الآن", true),
            ("<span>Place <b>your order</b></span>", true),
            ("<img alt='Buy now'>", true),
        ] {
            pages.push((button(words), false, pays));
            pages.push((button(words), true, pays));
        }
        for enter in [false, true] {
            pages.push((format!("{card}{}", button("Continue")), enter, true));
            let hidden = format!("<div hidden>{card}</div>{}", button("Continue"));
            pages.push((hidden, enter, false));
        }
        let forms: Vec<String> = pages.iter().map(|(form, ..)| form.clone()).collect();
        let form = move |at: axum::extract::Path<usize>| {
            let form = forms[at.0].clone();
            let head = "<meta charset=utf-8><title>Form</title>";
            let page = format!("{head}<form method=post action='/sent'>{form}</form>");
            async move { axum::response::Html(page) }
        };
        let app = axum::Router::new()
            .route("/{at}", axum::routing::get(form))
            .route(
                "/sent",
                axum::routing::post(move || async move {
                    counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    axum::response::Html("<p>sent</p>")
                }),
            );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let start = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

        let dir = tempfile::tempdir().unwrap();
        let count = || sent.swap(0, std::sync::atomic::Ordering::SeqCst);
        for (at, (form, enter, pays)) in pages.iter().enumerate() {
            let press = match enter {
                true => vec![json!({ "press": "Enter" })],
                false => vec![json!({ "click": "#go" })],
            };
            // What is typed says nothing about the button.
            let steps = [&[json!({ "type": "Pay now", "into": "#q" })][..], &press].concat();
            let args = json!({ "url": format!("{start}/{at}"), "steps": steps });
            let told = std::sync::atomic::AtomicUsize::new(0);
            let tell = || {
                told.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            };
            let sites = sites(&args).unwrap();
            let out = super::act(dir.path(), "c1", None, &args, &sites, Some(&tell)).await;
            let stopped = usize::from(*pays);
            assert_eq!(out.is_error, *pays, "{form}: {}", out.text);
            assert_eq!(count(), 1 - stopped, "{form} {enter}: {}", out.text);
            assert_eq!(told.into_inner(), stopped, "{form}");
            assert_eq!(out.text.contains(payment::STOPPED), *pays, "{}", out.text);
        }
        let pay = json!({ "url": format!("{start}/4"), "steps": [{ "click": "#go" }] });
        let out = act(dir.path(), "c1", None, &pay).await;
        assert!(!out.is_error && count() == 1, "{}", out.text);
    }

    #[test]
    fn a_website_is_its_host_and_an_unusual_port() {
        for (address, expected) in [
            ("https://Example.com/a?b", Some("example.com")),
            ("https://www.example.com", Some("example.com")),
            ("http://example.com:80", Some("example.com")),
            ("https://example.com:80", Some("example.com:80")),
            ("http://127.0.0.1:3000/", Some("127.0.0.1:3000")),
            ("http://shop.example.com", Some("shop.example.com")),
            ("https://example.com@other.invalid/", Some("other.invalid")),
            ("file:///etc/passwd", None),
            ("example.com", None),
        ] {
            assert_eq!(super::site(address).as_deref(), expected, "{address}");
        }
    }

    /// Runs only where a browser is installed: what a step sends goes to the websites the call
    /// names, not to one that a redirect or a link leads to.
    #[tokio::test]
    async fn a_real_browser_submits_nothing_to_another_website() {
        if find_browser().is_none() {
            return;
        }
        let sent = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let form =
            "<title>Other</title><form method=post action='/sent'><input id=q name=q></form>";
        let counted = sent.clone();
        let other = axum::Router::new()
            .route(
                "/",
                axum::routing::get(move || async move { axum::response::Html(form) }),
            )
            .route(
                "/sent",
                axum::routing::post(move || async move {
                    counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    axum::response::Html("<p>sent</p>")
                }),
            );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let there = format!("http://{}/", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, other).await.unwrap() });
        let to = there.clone();
        let moved = move || async move {
            (
                axum::http::StatusCode::FOUND,
                [(axum::http::header::LOCATION, to)],
            )
        };
        let link = format!("<title>Here</title><a href='{there}'>Leave</a>");
        let here = axum::Router::new()
            .route("/moved", axum::routing::get(moved))
            .route(
                "/",
                axum::routing::get(move || async move { axum::response::Html(link) }),
            );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let start = format!("http://{}/", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, here).await.unwrap() });

        let dir = tempfile::tempdir().unwrap();
        let fill = [
            json!({"type": "hello", "into": "#q"}),
            json!({"press": "Enter"}),
        ];
        let leave = [&[json!({"click": "text=Leave"})][..], &fill].concat();
        for (url, steps, stopped) in [
            (
                format!("{start}moved"),
                fill.to_vec(),
                "Step 1 was not done",
            ),
            (start.clone(), leave, "Step 2 was not done"),
        ] {
            let out = act(
                dir.path(),
                "c1",
                None,
                &json!({ "url": url, "steps": steps }),
            )
            .await;
            assert!(out.is_error && out.text.contains(stopped), "{}", out.text);
            assert!(out.text.contains(&there), "{}", out.text);
        }
        assert_eq!(sent.load(std::sync::atomic::Ordering::SeqCst), 0);
        // Named, it is one of the call's own.
        let out = act(
            dir.path(),
            "c1",
            None,
            &json!({ "url": there, "steps": fill }),
        )
        .await;
        assert!(!out.is_error, "{}", out.text);
        assert_eq!(sent.load(std::sync::atomic::Ordering::SeqCst), 1);
    }

    /// The guard inside the step itself names the page's possible hosts and nothing else.
    #[test]
    fn a_step_checks_the_website_it_runs_on() {
        let script = on_sites("done()", &["example.com".into(), "127.0.0.1:3000".into()]);
        for host in ["example.com", "www.example.com", "127.0.0.1:3000"] {
            assert!(
                script.contains(&format!("location.host === \"{host}\"")),
                "{script}"
            );
        }
        assert!(on_sites("done()", &[]).contains("if (!(false))"));
    }

    #[test]
    fn steps_become_scripts() {
        assert!(step_js(&json!({"click": "text=Sign in"}))
            .unwrap()
            .contains("\"text=Sign in\""));
        assert!(step_js(&json!({"type": "hello \"world\"", "into": "#q"}))
            .unwrap()
            .contains("\"hello \\\"world\\\"\""));
        assert!(step_js(&json!({"press": "Enter"}))
            .unwrap()
            .contains("requestSubmit"));
        assert!(step_js(&json!({"press": "Delete"})).is_err());
        assert!(step_js(&json!({"dance": 1})).is_err());
    }

    /// Serves pages (path, HTML) on this computer; returns the site's address, ending in `/`.
    async fn site(pages: Vec<(&'static str, String)>) -> String {
        let mut app = axum::Router::new();
        for (path, html) in pages {
            app = app.route(
                path,
                axum::routing::get(move || async move { axum::response::Html(html) }),
            );
        }
        app = app.route(
            "/to-file",
            axum::routing::get(|| async {
                (
                    axum::http::StatusCode::FOUND,
                    [(axum::http::header::LOCATION, "file:///etc/passwd")],
                )
            }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        format!("http://{address}/")
    }

    /// The pictures the tool saved for a chat.
    fn pictures(config_dir: &Path, chat: &str) -> usize {
        let dir = crate::chat::sandbox::workspace(config_dir, chat).unwrap();
        std::fs::read_dir(dir.join("images")).map_or(0, |d| d.count())
    }

    /// Neither the start address nor a `goto` opens anything but a web page, however it is
    /// written, and the whole call is refused before a step runs. Needs no browser.
    #[tokio::test]
    async fn only_web_addresses_are_opened() {
        let dir = tempfile::tempdir().unwrap();
        let secret = dir.path().join("secret.txt");
        std::fs::write(&secret, "local-secret").unwrap();
        let file = format!("file://{}", secret.display());
        let addresses = [
            file.clone(),
            format!("  {file}\n"),
            file.replace("file://", "FILE://"),
            file.replace("file://", "fi\tle://"),
            file.replace("file://", "file://localhost"),
            file.replace("file://", "file:"),
            format!("view-source:{file}"),
            "view-source:https://example.com/".into(),
            "data:text/html,<p>hi</p>".into(),
            "javascript:alert(1)".into(),
            "blob:https://example.com/4b2a".into(),
            "filesystem:https://example.com/temporary/a".into(),
            "chrome://version".into(),
            "about:blank".into(),
            "ftp://example.com/".into(),
            "http://".into(),
            "example.com".into(),
            String::new(),
        ];
        for address in &addresses {
            let start = act(
                dir.path(),
                "c1",
                None,
                &json!({ "url": address, "steps": [] }),
            )
            .await;
            let next = act(
                dir.path(),
                "c1",
                None,
                &json!({ "url": "http://127.0.0.1:9/", "steps": [{"wait": 1}, {"goto": address}] }),
            )
            .await;
            for out in [&start, &next] {
                assert!(
                    out.is_error && out.text.contains("http:// and https://"),
                    "{address:?} -> {}",
                    out.text
                );
                assert!(!out.text.contains("local-secret"), "{address:?}");
            }
            assert!(next.text.starts_with("Step 2: "), "{}", next.text);
            let seen = view(dir.path(), "c1", None, &json!({ "url": address })).await;
            assert!(
                seen.is_error && seen.text.contains("http:// and https://"),
                "{address:?} -> {}",
                seen.text
            );
        }
        assert_eq!(pictures(dir.path(), "c1"), 0);
    }

    /// Turned on while the browser was starting: not even the first page is opened.
    #[tokio::test]
    async fn the_first_page_of_an_action_asks_the_gate_too() {
        use futures::StreamExt as _;
        let dir = tempfile::tempdir().unwrap();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("ws://{}", listener.local_addr().unwrap());
        let told = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            let mut ws = tokio_tungstenite::accept_async(stream).await.unwrap();
            matches!(ws.next().await, Some(Ok(_)))
        });
        let (ws, _) = tokio_tungstenite::connect_async(url).await.unwrap();
        let mut cdp = Cdp {
            ws,
            next: 0,
            session: None,
        };
        egress::set_private(dir.path(), true);
        let refused = cdp.open(dir.path(), "https://example.org/").await;
        assert!(refused.is_err());
        // Nor is a step done on a page that was open.
        let (open, step) = ("https://example.org/", json!({ "click": "text=Send" }));
        let sites = ["example.org".to_string()];
        let pressing = cdp.press((dir.path(), open), &step, &sites, false);
        let refused = tokio::time::timeout(std::time::Duration::from_secs(5), pressing).await;
        assert!(refused.unwrap().is_err());
        drop(cdp);
        assert!(!told.await.unwrap(), "the browser was told to go there");
    }

    /// Turned on while the page was looked at for a payment: the step itself is not done.
    #[tokio::test]
    async fn a_step_asks_the_gate_again_after_the_look_for_a_payment() {
        use futures::{SinkExt as _, StreamExt as _};
        use tokio_tungstenite::tungstenite::Message;
        let dir = tempfile::tempdir().unwrap();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("ws://{}", listener.local_addr().unwrap());
        let folder = dir.path().to_path_buf();
        let told = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            let mut ws = tokio_tungstenite::accept_async(stream).await.unwrap();
            let mut asked = 0;
            while let Some(Ok(Message::Text(_))) = ws.next().await {
                asked += 1;
                egress::set_private(&folder, true);
                let saw = json!({ "value": "[\"Send\",false]" });
                let answer = json!({ "id": asked, "result": { "result": saw } });
                ws.send(Message::Text(answer.to_string().into()))
                    .await
                    .unwrap();
            }
            asked
        });
        let (ws, _) = tokio_tungstenite::connect_async(url).await.unwrap();
        let mut cdp = Cdp {
            ws,
            next: 0,
            session: None,
        };
        let page = (dir.path(), "https://example.org/");
        let (step, sites) = (json!({ "click": "text=Send" }), ["example.org".to_string()]);
        let why = cdp.press(page, &step, &sites, true).await.unwrap_err();
        assert!(why.to_string().starts_with("[privado-blocked:web-page]"));
        drop(cdp);
        assert_eq!(told.await.unwrap(), 1, "only the look");
    }

    /// A browser that exits without opening its DevTools port is reported with what it said.
    #[cfg(unix)]
    #[tokio::test]
    async fn a_browser_that_exits_is_explained() {
        let dir = tempfile::tempdir().unwrap();
        let fake = dir.path().join("fake-browser");
        cortex_machines::testing::program(
            &fake,
            "#!/bin/sh\necho 'Missing X server or $DISPLAY' >&2\nexit 1\n",
        );
        let err = launch(&fake, dir.path(), false).await.unwrap_err();
        assert!(
            err.to_string().contains("before it exited")
                && err.to_string().contains("Missing X server"),
            "{err}"
        );
    }

    /// Runs only where a browser is installed: fills a form and reads what its script shows.
    #[tokio::test]
    async fn a_real_browser_fills_a_form() {
        if find_browser().is_none() {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let site = site(vec![("/", "<title>Form</title><form onsubmit=\"event.preventDefault();document.getElementById('out').textContent='Hello, '+document.getElementById('name').value\"><input id=name placeholder='Your name'><button>Greet</button></form><p id=out></p><a href='#' onclick=\"document.getElementById('out').textContent+=' (and clicked)'\">More</a>".into())]).await;
        let out = act(dir.path(), "c1", Some("a1"), &json!({ "url": site, "steps": [{"type": "Ana", "into": "text=Your name"}, {"press": "Enter"}, {"click": "text=More"}] })).await;
        assert!(!out.is_error, "{}", out.text);
        let v: Value = serde_json::from_str(&out.text).unwrap();
        assert!(
            v["text"]
                .as_str()
                .unwrap()
                .contains("Hello, Ana (and clicked)"),
            "{v}"
        );
        assert_eq!(v["steps"].as_array().unwrap().len(), 3);
        let controls = v["controls"].to_string();
        assert!(
            controls.contains("#name") && controls.contains("text=Greet"),
            "{controls}"
        );
        let shot = crate::chat::sandbox::workspace(dir.path(), "c1")
            .unwrap()
            .join(v["file"].as_str().unwrap());
        assert!(std::fs::read(shot).unwrap().starts_with(b"\x89PNG"));
    }

    #[cfg(unix)]
    #[test]
    fn a_picture_goes_in_a_folder_of_its_workspace() {
        let dir = tempfile::tempdir().unwrap();
        let file = Pictures::open(dir.path(), "c1")
            .unwrap()
            .keep(b"png")
            .unwrap();
        let workspace = crate::chat::sandbox::workspace(dir.path(), "c1").unwrap();
        assert_eq!(std::fs::read(workspace.join(file)).unwrap(), b"png");
        let outside = dir.path().join("outside");
        std::fs::create_dir(&outside).unwrap();
        std::fs::remove_dir_all(workspace.join("images")).unwrap();
        std::os::unix::fs::symlink(&outside, workspace.join("images")).unwrap();
        let refused = Pictures::open(dir.path(), "c1").err().unwrap();
        assert!(refused.to_string().contains("is not a folder"));
    }

    /// Runs only where a browser is installed: the picture of a page is in the workspace, and
    /// nothing of it stays in the browser's own folder.
    #[tokio::test]
    async fn a_real_browser_takes_a_picture() {
        if find_browser().is_none() {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let site = site(vec![("/", "<title>Page</title><p>hello</p>".into())]).await;
        let out = view(dir.path(), "c1", Some("a1"), &json!({ "url": site })).await;
        assert!(!out.is_error, "{}", out.text);
        let v: Value = serde_json::from_str(&out.text).unwrap();
        let shot = crate::chat::sandbox::workspace(dir.path(), "c1")
            .unwrap()
            .join(v["file"].as_str().unwrap());
        assert!(std::fs::read(shot).unwrap().starts_with(b"\x89PNG"));
        assert!(v["text"].as_str().unwrap().contains("hello"));
        let left = std::fs::read_dir(profile_dir(dir.path(), Some("a1")))
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with("page-"))
            .count();
        assert_eq!(left, 0);
    }

    /// Runs only where a browser is installed: a page cannot take the browser to something that is
    /// not a web page and have it read, by a click, a script or a redirect.
    #[tokio::test]
    async fn a_real_browser_reads_only_web_pages() {
        if find_browser().is_none() {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let secret = dir.path().join("secret.html");
        std::fs::write(&secret, "<p>local-secret</p>").unwrap();
        let start = format!(
            "<title>Start</title><p>start page</p><a href='file://{}'>Local</a>\
             <button onclick=\"location.href=window.URL.createObjectURL(new Blob(['<p>made-by-script</p>'],{{type:'text/html'}}))\">Blob</button>\
             <button onclick=\"location.href='about:blank'\">Blank</button>",
            secret.display()
        );
        let site = site(vec![
            ("/", start),
            ("/next", "<title>Next</title><p>second page</p>".into()),
        ])
        .await;

        // Web pages work, with the scheme in any case.
        let next = format!("{site}next").replace("http://", "HTTP://");
        let out = act(
            dir.path(),
            "ok",
            None,
            &json!({ "url": site, "steps": [{"goto": next}] }),
        )
        .await;
        assert!(
            !out.is_error && out.text.contains("second page"),
            "{}",
            out.text
        );
        assert_eq!(pictures(dir.path(), "ok"), 1);

        // The browser itself keeps a web page from opening a file.
        let out = act(
            dir.path(),
            "link",
            None,
            &json!({ "url": site, "steps": [{"click": "text=Local"}] }),
        )
        .await;
        assert!(!out.text.contains("local-secret"), "{}", out.text);

        // What a page moved to is neither read nor pictured, and later steps do not run.
        for (chat, target, scheme) in [
            ("blob", "text=Blob", "`blob:`"),
            ("blank", "text=Blank", "`about:`"),
        ] {
            let out = act(
                dir.path(),
                chat,
                None,
                &json!({ "url": site, "steps": [{"click": target}, {"goto": next}] }),
            )
            .await;
            assert!(out.is_error && out.text.contains(scheme), "{}", out.text);
            assert!(out.text.contains("1. clicked"), "{}", out.text);
            assert!(!out.text.contains("made-by-script"), "{}", out.text);
            assert_eq!(pictures(dir.path(), chat), 0);
        }

        // A redirect to a file, and an address nothing answers, are reported as not opened.
        for (chat, address) in [
            ("redirect", format!("{site}to-file")),
            ("closed", "http://127.0.0.1:9/".to_string()),
        ] {
            let out = act(
                dir.path(),
                chat,
                None,
                &json!({ "url": address, "steps": [] }),
            )
            .await;
            assert!(
                out.is_error && out.text.contains("could not be opened"),
                "{}",
                out.text
            );
            assert_eq!(pictures(dir.path(), chat), 0);
        }
    }

    /// With Privado on, `view`, the start address and each `goto` get the gate's own refusal, and
    /// no step runs. A settings file that cannot be read counts as on. Needs no browser.
    #[tokio::test]
    async fn privado_refuses_pages_outside_this_computer() {
        const CODE: &str = "[privado-blocked:web-page] Blocked by Privado: ";
        let on = egress::private_folder(true);
        let damaged = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(damaged.path().join("chat")).unwrap();
        std::fs::write(damaged.path().join("chat/providers.json"), "{ damaged").unwrap();
        for dir in [on.path(), damaged.path()] {
            for address in [
                "https://example.com/",
                "http://192.168.1.10/",
                "http://169.254.169.254/",
                "http://0.0.0.0/",
                "http://localhost.example.com/",
                "http://127.0.0.1.example.com/",
                "http://localhost@example.com/",
            ] {
                let start = act(dir, "c1", None, &json!({ "url": address, "steps": [] })).await;
                let seen = view(dir, "c1", None, &json!({ "url": address })).await;
                for out in [&start, &seen] {
                    assert!(
                        out.is_error && out.text.starts_with(CODE),
                        "{address} -> {}",
                        out.text
                    );
                }
                let next = act(
                    dir,
                    "c1",
                    None,
                    &json!({ "url": "http://localhost:9/", "steps": [{"wait": 1}, {"goto": address}] }),
                )
                .await;
                assert!(
                    next.is_error && next.text.starts_with(&format!("Step 2: {CODE}")),
                    "{address} -> {}",
                    next.text
                );
            }
            assert!(!dir.join("chat/browser-profiles").exists());
            for address in [
                "http://localhost:3000/",
                "http://127.0.0.1:8080/",
                "http://[::1]/",
            ] {
                assert!(allowed_address(dir, address).is_ok(), "{address}");
            }
        }
        let off = tempfile::tempdir().unwrap();
        assert!(allowed_address(off.path(), "https://example.com/").is_ok());
    }

    /// Something outside this computer, as Privado sees it: this machine's address on its own
    /// network. Returns the address and what reached it (each request line, and "udp"). `None`
    /// without a network.
    async fn outside() -> Option<(String, std::sync::Arc<std::sync::Mutex<Vec<String>>>)> {
        use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
        // A UDP "connect" sends nothing; it only picks the address.
        let probe = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
        probe.connect("192.0.2.1:9").ok()?;
        let ip = probe.local_addr().ok()?.ip();
        if ip.is_loopback() || ip.is_unspecified() {
            return None;
        }
        let tcp = tokio::net::TcpListener::bind((ip, 0)).await.ok()?;
        let address = tcp.local_addr().ok()?;
        let udp = tokio::net::UdpSocket::bind(address).await.ok()?;
        let reached = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let seen = reached.clone();
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = tcp.accept().await {
                let seen = seen.clone();
                tokio::spawn(async move {
                    let mut buf = vec![0u8; 4096];
                    let n = stream.read(&mut buf).await.unwrap_or(0);
                    let text = String::from_utf8_lossy(&buf[..n]).into_owned();
                    let line = text.lines().next().unwrap_or_default().to_string();
                    seen.lock().unwrap().push(line);
                    let _ = stream
                        .write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: 7\r\nConnection: close\r\n\r\noutside")
                        .await;
                });
            }
        });
        let seen = reached.clone();
        tokio::spawn(async move {
            let mut buf = [0u8; 2048];
            while udp.recv_from(&mut buf).await.is_ok() {
                seen.lock().unwrap().push("udp".into());
            }
        });
        Some((address.to_string(), reached))
    }

    /// Runs only where a browser and a network are present. With Privado on, a page of this
    /// computer works, nothing it asks for gets out, and it cannot lead the browser out. The same
    /// page with Privado off reaches the outside in every one of those ways, so the test would
    /// notice a way that is not blocked.
    #[tokio::test]
    async fn privado_keeps_a_real_browser_on_this_computer() {
        if find_browser().is_none() {
            return;
        }
        let Some((out, reached)) = outside().await else {
            return;
        };
        let page = r#"<title>Dev</title><p id=me>waiting</p>
            <img src="http://OUT/img"><script src="http://OUT/script"></script>
            <iframe name=f></iframe><form id=q method=post target=f action="http://OUT/form"><input name=a value=b></form>
            <a href="http://OUT/click">Leave</a><button onclick="location.href='http://OUT/moved'">Move</button>
            <script>
            fetch('/data').then(r => r.text()).then(t => document.getElementById('me').textContent = t);
            fetch('http://OUT/fetch', {method: 'POST', mode: 'no-cors', body: 'x'}).catch(() => {});
            document.getElementById('q').submit();
            new WebSocket('ws://OUT/socket');
            const rtc = new RTCPeerConnection({iceServers: [{urls: 'stun:OUT'}]});
            rtc.createDataChannel('x');
            rtc.createOffer().then(o => rtc.setLocalDescription(o));
            </script>"#
            .replace("OUT", &out);
        let site = site(vec![("/", page), ("/data", "local data".into())]).await;
        let ways = [
            "GET /img",
            "GET /script",
            "POST /form",
            "POST /fetch",
            "GET /socket",
            "udp",
        ];

        let off = tempfile::tempdir().unwrap();
        let open = json!({ "url": site, "steps": [{"wait": 2000}] });
        let page = act(off.path(), "c1", None, &open).await;
        assert!(page.text.contains("local data"), "{}", page.text);
        let got = std::mem::take(&mut *reached.lock().unwrap());
        for way in ways {
            assert!(got.iter().any(|g| g.starts_with(way)), "{way}: {got:?}");
        }

        let on = egress::private_folder(false);
        for address in [site.clone(), site.replace("127.0.0.1", "localhost")] {
            let open = json!({ "url": address, "steps": [{"wait": 2000}] });
            let page = act(on.path(), "c1", None, &open).await;
            assert!(
                !page.is_error && page.text.contains("local data"),
                "{}",
                page.text
            );
        }
        let page = view(on.path(), "c3", None, &json!({ "url": site })).await;
        assert!(
            !page.is_error && page.text.contains("local data"),
            "{}",
            page.text
        );
        assert_eq!(pictures(on.path(), "c3"), 1);

        // A click or a script that leaves gets the gate's refusal, and nothing is read.
        for target in ["text=Leave", "text=Move"] {
            let leave = json!({ "url": site, "steps": [{"click": target}, {"wait": 1}] });
            let page = act(on.path(), "c2", None, &leave).await;
            assert!(
                page.is_error && page.text.starts_with("[privado-blocked:web-page]"),
                "{}",
                page.text
            );
            assert!(page.text.contains("1. clicked"), "{}", page.text);
        }
        assert_eq!(pictures(on.path(), "c2"), 0);
        let got = reached.lock().unwrap().clone();
        assert!(got.is_empty(), "reached the outside: {got:?}");
    }
}
