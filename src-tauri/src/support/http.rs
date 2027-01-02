//! HTTP clients: one place that decides how the app identifies itself and how long it waits.
//!
//! Nothing here is sent from: `chat::egress` makes the requests, each with a pass that says when it
//! may leave, and is asked again before a redirect is followed. Each client is made for an address:
//! what is on this computer is never asked through a proxy.

use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use reqwest::{redirect::Policy, Response};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::{Arc, LazyLock};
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

/// A client for the address `url`, named `agent`, giving up on a request after `wait`, or only on
/// connecting with none. With `reach`, a name leads only to the addresses it lets through.
/// `chat::egress` is its one user: what leaves goes through a pass there.
pub(crate) fn client(
    url: &str,
    agent: &str,
    wait: Option<Duration>,
    reach: Option<Reach>,
) -> Result<reqwest::Client, String> {
    let builder = reqwest::Client::builder().user_agent(agent);
    let builder = match wait {
        Some(wait) => builder.timeout(wait),
        None => builder.connect_timeout(CONNECT_LIMIT),
    };
    let builder = match reach {
        Some(reach) => builder.dns_resolver(Checked(reach)),
        None => builder,
    };
    build(url, builder)
}

/// Whether what has these addresses may be reached.
pub(crate) type Reach = Arc<dyn Fn(&[IpAddr]) -> bool + Send + Sync>;

/// Looks a name up as the system does and connects to the addresses that were checked, so that it
/// cannot lead elsewhere in between. `localhost` and an address in numbers are not looked up.
struct Checked(Reach);

impl Resolve for Checked {
    fn resolve(&self, name: Name) -> Resolving {
        let reach = self.0.clone();
        Box::pin(async move {
            let found: Vec<_> = tokio::net::lookup_host((name.as_str(), 0)).await?.collect();
            match reach(&found.iter().map(SocketAddr::ip).collect::<Vec<_>>()) {
                true => Ok(Box::new(found.into_iter()) as Addrs),
                false => Err("the name leads to an address that may not be reached".into()),
            }
        })
    }
}

/// The body of `response`, of which no more than the first `most` bytes are read.
pub(crate) async fn read_up_to(mut response: Response, most: usize) -> reqwest::Result<Vec<u8>> {
    let mut body = Vec::new();
    while body.len() < most {
        let Some(chunk) = response.chunk().await? else {
            break;
        };
        body.extend_from_slice(&chunk[..chunk.len().min(most - body.len())]);
    }
    Ok(body)
}

/// The client every call to a model at `url` is sent with: a limit on connecting and none on the
/// reply. One for this computer and one for elsewhere, so that calls share their connections.
pub(crate) fn model_client(url: &str) -> Result<reqwest::Client, String> {
    type Shared = LazyLock<Result<reqwest::Client, String>>;
    fn made(url: &str) -> Result<reqwest::Client, String> {
        let builder = reqwest::Client::builder().connect_timeout(CONNECT_LIMIT);
        build(url, builder).inspect_err(|e| log::warn!("{e}"))
    }
    static HERE: Shared = LazyLock::new(|| made("http://localhost"));
    static ELSEWHERE: Shared = LazyLock::new(|| made(""));
    match on_this_computer(url) {
        true => HERE.clone(),
        false => ELSEWHERE.clone(),
    }
}

type Refusal = Box<dyn std::error::Error + Send + Sync>;
type Gate = Arc<dyn Fn(&str) -> Result<(), Refusal> + Send + Sync>;

/// What a request under way asks before it follows a redirect.
#[derive(Clone)]
pub(crate) struct Redirects {
    /// Whether the address it leads to may be asked now.
    pub gate: Gate,
    /// Whether it may go on to another origin (scheme, host and port).
    pub roams: bool,
}

tokio::task_local! {
    /// The answer for the request being sent, set around the sending of it.
    static REDIRECTS: Redirects;
}

/// Sends with `sending`, whose redirects ask `redirects`.
pub(crate) async fn asking<F: std::future::Future>(redirects: Redirects, sending: F) -> F::Output {
    REDIRECTS.scope(redirects, sending).await
}

/// Follows a redirect as the request under way says ([`Redirects`]): the gate is asked for each
/// address, and one that may not leave its origin gets the redirect itself as the answer. Nothing
/// is followed for a request that was sent some other way.
fn asked() -> Policy {
    Policy::custom(|attempt| {
        let Ok(redirects) = REDIRECTS.try_with(Clone::clone) else {
            return attempt.stop();
        };
        let start = attempt.previous().first().map(reqwest::Url::origin);
        let to = attempt.url();
        // A user name in it would be sent as a header. Its query is the server's own words: a
        // download is often sent on to a signed address.
        let named = !to.username().is_empty() || to.password().is_some();
        if named || (!redirects.roams && start != Some(to.origin())) {
            return attempt.stop();
        }
        if attempt.previous().len() > MAX_REDIRECTS {
            return attempt.error("too many redirects");
        }
        match (redirects.gate)(attempt.url().as_str()) {
            Ok(()) => attempt.follow(),
            Err(why) => attempt.error(why),
        }
    })
}

/// What `localhost` is, whatever the system's names say. The address asked gives the port.
const LOOPBACK: [SocketAddr; 2] = [
    SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0),
    SocketAddr::new(IpAddr::V6(Ipv6Addr::LOCALHOST), 0),
];

/// A connection to `host`, for what does not speak HTTP. As for [`build`], `localhost` is this
/// computer whatever the system's names say.
pub(crate) async fn connect(host: &str, port: u16) -> std::io::Result<tokio::net::TcpStream> {
    let host = host.trim_start_matches('[').trim_end_matches(']');
    if !host.eq_ignore_ascii_case("localhost") {
        return tokio::net::TcpStream::connect((host, port)).await;
    }
    let here = LOOPBACK.map(|at| SocketAddr::new(at.ip(), port));
    tokio::net::TcpStream::connect(&here[..]).await
}

/// `builder` for the address `url`: the system's proxy never sees what is for this computer, a
/// redirect is followed as [`asked`], and no server is told the address asked before it.
pub(crate) fn build(url: &str, builder: reqwest::ClientBuilder) -> Result<reqwest::Client, String> {
    let builder = match on_this_computer(url) {
        true => builder.no_proxy(),
        false => builder,
    };
    builder
        .redirect(asked())
        .referer(false)
        .resolve_to_addrs("localhost", &LOOPBACK)
        .build()
        .map_err(|e| format!("could not start an HTTP client: {e}"))
}

#[cfg(test)]
mod proxy_tests;

#[cfg(test)]
mod tests {
    #[tokio::test]
    async fn a_name_leads_only_to_addresses_that_were_let_through() {
        use reqwest::dns::Resolve;
        for may in [true, false] {
            let checked = super::Checked(std::sync::Arc::new(move |found| {
                assert_eq!(found, [std::net::IpAddr::from([127, 0, 0, 1])]);
                may
            }));
            // Looked up without asking anyone.
            let found = checked.resolve("127.0.0.1".parse().unwrap()).await;
            assert_eq!(found.is_ok(), may);
        }
    }

    #[test]
    fn the_app_names_its_version() {
        let version = super::USER_AGENT.strip_prefix("Cortex/").unwrap();
        assert_eq!(version, env!("CARGO_PKG_VERSION"));
        let wait = std::time::Duration::from_secs(1);
        assert!(super::client("", super::USER_AGENT, Some(wait), None).is_ok());
        assert!(super::client("", super::BROWSER_USER_AGENT, None, None).is_ok());
    }
}
