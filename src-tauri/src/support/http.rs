//! HTTP clients: one place that decides how the app identifies itself and how long it waits.
//!
//! Callers choose only the timeout, which depends on the work (a two-second probe of a local
//! server, a ten-minute model download), and whether the request reads something public, which
//! may be redirected elsewhere, or carries a key or the person's words, which may not. Each client
//! is made for an address: what is on this computer is never asked through a proxy.

use reqwest::redirect::Policy;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::LazyLock;
use std::time::Duration;

/// How the app names itself to the services it calls.
pub const USER_AGENT: &str = concat!("Cortex/", env!("CARGO_PKG_VERSION"));

/// Sent when reading web pages, which often refuse or simplify pages for unknown clients.
pub const BROWSER_USER_AGENT: &str =
    "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Cortex";

/// How long reaching a model's service may take, the TLS greeting included. Only that: a reply
/// that is thinking, or a local server still loading its model, has already been reached.
pub const CONNECT_LIMIT: Duration = Duration::from_secs(if cfg!(test) { 2 } else { 12 });

/// As many as reqwest itself follows.
pub const MAX_REDIRECTS: usize = 10;

/// Whether `url` is on this computer: a loopback address or `localhost`. A LAN address is another
/// machine. The one test for it; the window's is `core/remote-services.ts`.
pub fn on_this_computer(url: &str) -> bool {
    let Ok(url) = url::Url::parse(url.trim()) else {
        return false;
    };
    match url.host() {
        Some(url::Host::Domain(name)) => name.eq_ignore_ascii_case("localhost"),
        Some(url::Host::Ipv4(ip)) => ip.is_loopback(),
        Some(url::Host::Ipv6(ip)) => ip.is_loopback(),
        None => false,
    }
}

/// The client every call to a model at `url` is sent with: a limit on connecting and none on the
/// reply. One for this computer and one for elsewhere, so that calls share their connections.
pub(crate) fn model_client(url: &str) -> Result<reqwest::Client, String> {
    type Shared = LazyLock<Result<reqwest::Client, String>>;
    fn made(url: &str) -> Result<reqwest::Client, String> {
        let builder = reqwest::Client::builder()
            .connect_timeout(CONNECT_LIMIT)
            .redirect(same_origin());
        build(url, builder).inspect_err(|e| log::warn!("{e}"))
    }
    static HERE: Shared = LazyLock::new(|| made("http://localhost"));
    static ELSEWHERE: Shared = LazyLock::new(|| made(""));
    match on_this_computer(url) {
        true => HERE.clone(),
        false => ELSEWHERE.clone(),
    }
}

/// A client for the API at `url`, giving up on a request after `timeout`. It follows a redirect on
/// the same origin only ([`same_origin`]).
pub fn client(url: &str, timeout: Duration) -> Result<reqwest::Client, String> {
    following(url, timeout, same_origin())
}

/// A client that follows `redirects`, for reading the public file at `url` (`egress::redirects`).
pub fn following(
    url: &str,
    timeout: Duration,
    redirects: Policy,
) -> Result<reqwest::Client, String> {
    named(USER_AGENT, url, timeout, redirects)
}

/// Keep authenticated discovery requests at the exact endpoint approved by the user.
pub fn direct_client(url: &str, timeout: Duration) -> Result<reqwest::Client, String> {
    following(url, timeout, Policy::none())
}

/// Drafts only go to the managed loopback sidecar, never a proxy or redirect target.
pub(crate) fn draft_client(timeout: Duration) -> Result<reqwest::Client, String> {
    loopback_client(timeout)
}

/// Local speech must never use a system proxy, even for the first request.
pub fn loopback_client(timeout: Duration) -> Result<reqwest::Client, String> {
    direct_client("http://localhost", timeout)
}

/// [`following`], for reading web pages.
pub fn browser_client(
    url: &str,
    timeout: Duration,
    redirects: Policy,
) -> Result<reqwest::Client, String> {
    named(BROWSER_USER_AGENT, url, timeout, redirects)
}

fn named(
    agent: &str,
    url: &str,
    timeout: Duration,
    redirects: Policy,
) -> Result<reqwest::Client, String> {
    let builder = reqwest::Client::builder()
        .redirect(redirects)
        .timeout(timeout)
        .user_agent(agent);
    build(url, builder)
}

/// Follows a redirect on the same origin (scheme, host and port) only. What was sent, and the
/// keys sent with it, reach no other server; the caller gets the redirect itself instead.
pub fn same_origin() -> Policy {
    Policy::custom(|attempt| {
        let start = attempt.previous().first().map(reqwest::Url::origin);
        if start != Some(attempt.url().origin()) {
            attempt.stop()
        } else if attempt.previous().len() > MAX_REDIRECTS {
            attempt.error("too many redirects")
        } else {
            attempt.follow()
        }
    })
}

/// What `localhost` is, whatever the system's names say. The address asked gives the port.
const LOOPBACK: [SocketAddr; 2] = [
    SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0),
    SocketAddr::new(IpAddr::V6(Ipv6Addr::LOCALHOST), 0),
];

/// `builder` for the address `url`: the system's proxy never sees what is for this computer.
pub(crate) fn build(url: &str, builder: reqwest::ClientBuilder) -> Result<reqwest::Client, String> {
    let builder = match on_this_computer(url) {
        true => builder.no_proxy(),
        false => builder,
    };
    builder
        .resolve_to_addrs("localhost", &LOOPBACK)
        .build()
        .map_err(|e| format!("could not start an HTTP client: {e}"))
}

#[cfg(test)]
mod proxy_tests;

#[cfg(test)]
mod redirect_tests;

#[cfg(test)]
mod tests {
    #[test]
    fn the_app_names_its_version() {
        assert!(super::USER_AGENT.starts_with("Cortex/0."));
        assert!(super::client("", std::time::Duration::from_secs(1)).is_ok());
        assert!(
            super::browser_client("", std::time::Duration::from_secs(1), super::same_origin())
                .is_ok()
        );
    }
}
