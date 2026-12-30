//! HTTP clients: one place that decides how the app identifies itself and how long it waits.
//!
//! Callers choose only the timeout, which depends on the work (a two-second probe of a local
//! server, a ten-minute model download), and whether the request reads something public, which
//! may be redirected elsewhere, or carries a key or the person's words, which may not.

use reqwest::redirect::Policy;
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

/// The client every model call is sent with: a limit on connecting and none on the reply.
/// `None` when reqwest cannot build one, and the caller keeps rig's own.
pub(crate) fn model_client() -> Option<reqwest::Client> {
    // One for the app, so that calls share their connections.
    static CLIENT: std::sync::LazyLock<Option<reqwest::Client>> = std::sync::LazyLock::new(|| {
        build(
            reqwest::Client::builder()
                .connect_timeout(CONNECT_LIMIT)
                .redirect(same_origin()),
        )
        .map_err(|e| log::warn!("{e}"))
        .ok()
    });
    CLIENT.clone()
}

/// [`model_client`], for rig's own clients (embeddings, speech, images, checking a key).
pub(crate) fn rig_client() -> rig_reqwest::ReqwestClient {
    model_client().map(Into::into).unwrap_or_default()
}

/// A client for an API, giving up on a request after `timeout`. It follows a redirect on the same
/// origin only ([`same_origin`]).
pub fn client(timeout: Duration) -> Result<reqwest::Client, String> {
    following(timeout, same_origin())
}

/// A client that follows `redirects`, for reading a public file (`egress::redirects`).
pub fn following(timeout: Duration, redirects: Policy) -> Result<reqwest::Client, String> {
    build(
        reqwest::Client::builder()
            .redirect(redirects)
            .timeout(timeout)
            .user_agent(USER_AGENT),
    )
}

/// Keep authenticated discovery requests at the exact endpoint approved by the user.
pub fn direct_client(timeout: Duration) -> Result<reqwest::Client, String> {
    build(
        reqwest::Client::builder()
            .redirect(Policy::none())
            .timeout(timeout)
            .user_agent(USER_AGENT),
    )
}

/// Drafts only go to the managed loopback sidecar, never a proxy or redirect target.
pub(crate) fn draft_client(timeout: Duration) -> Result<reqwest::Client, String> {
    loopback_client(timeout)
}

/// Local speech must never use a system proxy, even for the first request.
pub fn loopback_client(timeout: Duration) -> Result<reqwest::Client, String> {
    build(
        reqwest::Client::builder()
            .no_proxy()
            .redirect(Policy::none())
            .timeout(timeout)
            .user_agent(USER_AGENT),
    )
}

/// [`following`], for reading web pages.
pub fn browser_client(timeout: Duration, redirects: Policy) -> Result<reqwest::Client, String> {
    build(
        reqwest::Client::builder()
            .redirect(redirects)
            .timeout(timeout)
            .user_agent(BROWSER_USER_AGENT),
    )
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

fn build(builder: reqwest::ClientBuilder) -> Result<reqwest::Client, String> {
    builder
        .build()
        .map_err(|e| format!("could not start an HTTP client: {e}"))
}

#[cfg(test)]
mod redirect_tests;

#[cfg(test)]
mod tests {
    #[test]
    fn the_app_names_its_version() {
        assert!(super::USER_AGENT.starts_with("Cortex/0."));
        assert!(super::client(std::time::Duration::from_secs(1)).is_ok());
        assert!(
            super::browser_client(std::time::Duration::from_secs(1), super::same_origin()).is_ok()
        );
    }
}
