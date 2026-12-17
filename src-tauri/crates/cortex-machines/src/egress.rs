//! The rules of an agent machine's way out (roadmap R6.12, decision C8, report 07 §5.2 and §8),
//! without sockets: the network modes, which addresses are never reached, how a proxy request's
//! head is read and rewritten, and whether it may go. The app's proxy
//! (`toolkit/machines/proxy.rs`) reads a head, asks [`parse`] and [`check`], resolves the name,
//! asks [`check_addresses`] and connects to exactly the addresses that passed.
//!
//! TLS is never opened: a `CONNECT` tunnel is judged by its host and port alone. A forward
//! (plain HTTP) request is rewritten so it cannot name another site than its URL's
//! ([`Head::forward`]).

use std::net::IpAddr;
use std::time::Duration;

use serde::{Deserialize, Serialize};

/// The longest request head read, and how long it may take to arrive.
pub const HEAD_LIMIT: usize = 16 * 1024;
pub const HEAD_TIME: Duration = Duration::from_secs(10);
/// How long a name may take to resolve, and each address to connect.
pub const LOOKUP_TIME: Duration = Duration::from_secs(5);
pub const CONNECT_TIME: Duration = Duration::from_secs(10);
/// A connection with no bytes either way for this long is closed.
pub const IDLE_TIME: Duration = Duration::from_secs(120);
/// The longest life of one connection.
pub const LIFE_TIME: Duration = Duration::from_secs(60 * 60);
/// The most bytes one connection carries in each direction.
pub const BYTE_LIMIT: u64 = 1 << 30;
/// The most connections one agent's proxy holds open, idle ones included.
pub const CONNECTIONS: usize = 64;

/// The only port a tunnel may go to, and the only one plain HTTP may.
pub const HTTPS_PORT: u16 = 443;
pub const HTTP_PORT: u16 = 80;

/// How an agent's machine reaches the network. Whatever the mode, the machine itself has no
/// network: the app's proxy is its only way out.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum MachineNetwork {
    /// "Sem rede": no proxy at all.
    None,
    /// "Só domínios aprovados": only the agent's list, empty at first (C8).
    #[default]
    Approved,
    /// "Internet aberta": any public host, still never the local network or this computer.
    Open,
}

/// Addresses no machine and no written tool may reach, whatever name points at them: private,
/// loopback, link-local, shared, reserved, documentation and multicast ranges, and an IPv4
/// address carried inside an IPv6 one judged as that IPv4 address.
pub fn is_private(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let [a, b, ..] = v4.octets();
            v4.is_private()
                || v4.is_loopback()
                || v4.is_link_local()
                || v4.is_unspecified()
                || v4.is_broadcast()
                || v4.is_documentation()
                || v4.is_multicast()
                || a == 0 // "this network"
                || a == 100 && (b & 0xc0) == 64 // carrier-grade NAT
                || a == 192 && b == 0 && v4.octets()[2] == 0 // IETF protocol assignments
                || a == 198 && (b & 0xfe) == 18 // benchmarking
                || a >= 240 // reserved
        }
        IpAddr::V6(v6) => {
            let s = v6.segments();
            let embedded = |v4: [u8; 4]| is_private(IpAddr::V4(v4.into()));
            let low = [(s[6] >> 8) as u8, s[6] as u8, (s[7] >> 8) as u8, s[7] as u8];
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || (s[0] & 0xfe00) == 0xfc00 // unique local
                || (s[0] & 0xffc0) == 0xfe80 // link local
                || (s[0] & 0xffc0) == 0xfec0 // site local (deprecated)
                || v6.to_ipv4_mapped().is_some_and(|v4| is_private(IpAddr::V4(v4)))
                // IPv4-compatible ::a.b.c.d
                || (s[..6] == [0; 6] && embedded(low))
                // NAT64 64:ff9b::/96
                || (s[0] == 0x64 && s[1] == 0xff9b && s[2..6] == [0; 4] && embedded(low))
                // Local-use NAT64 64:ff9b:1::/48, and documentation 2001:db8::/32
                || (s[0] == 0x64 && s[1] == 0xff9b && s[2] == 1)
                || (s[0] == 0x2001 && s[1] == 0x0db8)
                // 6to4 2002:aabb:ccdd::/48
                || (s[0] == 0x2002
                    && embedded([
                        (s[1] >> 8) as u8,
                        s[1] as u8,
                        (s[2] >> 8) as u8,
                        s[2] as u8,
                    ]))
                // Teredo 2001::/32 hides the client's address; refuse it whole.
                || (s[0] == 0x2001 && s[1] == 0)
        }
    }
}

/// Why a request was not let through. Each has the status the machine gets and a short reason
/// for the activity log and the blocked page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// Not a proxy request this proxy understands, or one that could mean two things.
    BadRequest,
    /// An address instead of a name.
    Address,
    /// A port other than 443 for a tunnel or 80 for plain HTTP.
    Port,
    /// The agent's machine has no network ("Sem rede").
    NoNetwork,
    /// The host is not on the agent's list.
    NotListed,
    /// The name resolves to an address the machine may not reach.
    Private,
    /// The name did not resolve.
    Unresolved,
    /// Nothing answered at the addresses that passed.
    Unreachable,
}

impl Refusal {
    /// The HTTP status the machine gets.
    pub fn status(self) -> u16 {
        match self {
            Refusal::BadRequest => 400,
            Refusal::Unresolved | Refusal::Unreachable => 502,
            _ => 403,
        }
    }

    /// A few words for the activity log and the page.
    pub fn reason(self) -> &'static str {
        match self {
            Refusal::BadRequest => "not a request this proxy accepts",
            Refusal::Address => "an IP address, not a domain",
            Refusal::Port => "a port this proxy does not open",
            Refusal::NoNetwork => "this machine has no network",
            Refusal::NotListed => "not on this agent's approved domains",
            Refusal::Private => "resolves to a private or local address",
            Refusal::Unresolved => "the name did not resolve",
            Refusal::Unreachable => "could not connect",
        }
    }

    /// The whole answer the machine gets: a short page Chromium shows for plain HTTP (a refused
    /// tunnel shows as Chromium's own error).
    pub fn response(self, host: &str) -> Vec<u8> {
        let status = self.status();
        let title = match status {
            400 => "Bad Request",
            502 => "Bad Gateway",
            _ => "Forbidden",
        };
        let host: String = host
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':'))
            .take(253)
            .collect();
        let body = format!(
            "<!doctype html><title>Blocked</title><p>Cortex blocked this address: {host} is {}.</p>\n",
            self.reason()
        );
        format!(
            "HTTP/1.1 {status} {title}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\nX-Cortex-Proxy: blocked\r\n\r\n{body}",
            body.len()
        )
        .into_bytes()
    }
}

/// A tunnel or a plain HTTP request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    Tunnel,
    /// The head to send upstream: origin form, its own `Host`, no hop-by-hop headers,
    /// `Connection: close`.
    Forward {
        head: Vec<u8>,
    },
}

/// A request head as the proxy read it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Head {
    pub method: String,
    /// Lowercase, without brackets or a trailing dot. May still be an address: [`check`] says.
    pub host: String,
    pub port: u16,
    pub kind: Kind,
}

/// Where the head ends: the index just after its blank line, if it has arrived.
pub fn head_end(buf: &[u8]) -> Option<usize> {
    buf.windows(4).position(|w| w == b"\r\n\r\n").map(|i| i + 4)
}

/// Headers that belong to one hop and never go upstream.
const HOP: [&str; 8] = [
    "connection",
    "proxy-connection",
    "keep-alive",
    "proxy-authorization",
    "proxy-authenticate",
    "te",
    "trailer",
    "upgrade",
];

fn tchar(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b)
}

/// `host[:port]` or `[v6][:port]` as (host, port).
fn authority(text: &str, default: Option<u16>) -> Result<(String, u16), Refusal> {
    let (host, port) = if let Some(rest) = text.strip_prefix('[') {
        let (inside, after) = rest.split_once(']').ok_or(Refusal::BadRequest)?;
        (inside.to_string(), after.strip_prefix(':'))
    } else if text.matches(':').count() > 1 {
        // An IPv6 address without brackets: an address either way.
        return Err(Refusal::Address);
    } else {
        match text.split_once(':') {
            Some((h, p)) => (h.to_string(), Some(p)),
            None => (text.to_string(), None),
        }
    };
    let port = match port {
        Some(p) if !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) => {
            p.parse().map_err(|_| Refusal::BadRequest)?
        }
        Some(_) => return Err(Refusal::BadRequest),
        None => default.ok_or(Refusal::BadRequest)?,
    };
    let host = host.to_ascii_lowercase();
    let host = host.strip_suffix('.').unwrap_or(&host).to_string();
    if host.is_empty() || host.contains('@') {
        return Err(Refusal::BadRequest);
    }
    Ok((host, port))
}

/// The head's lines, refused when one ends in a bare `\n` or holds a lone `\r`, a NUL or
/// another control byte: a proxy and a server that split it differently would see two requests.
fn lines(head: &[u8]) -> Result<Vec<&str>, Refusal> {
    let body = head.strip_suffix(b"\r\n\r\n").ok_or(Refusal::BadRequest)?;
    let text = std::str::from_utf8(body).map_err(|_| Refusal::BadRequest)?;
    let lines: Vec<&str> = text.split("\r\n").collect();
    let clean = |l: &&str| l.bytes().all(|b| b == b'\t' || (b >= 0x20 && b != 0x7f));
    if !lines.iter().all(clean) {
        return Err(Refusal::BadRequest);
    }
    Ok(lines)
}

/// Reads a complete head (up to and including its blank line).
pub fn parse(head: &[u8]) -> Result<Head, Refusal> {
    if head.len() > HEAD_LIMIT {
        return Err(Refusal::BadRequest);
    }
    let lines = lines(head)?;
    let mut parts = lines[0].split(' ');
    let (Some(method), Some(target), Some(version), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(Refusal::BadRequest);
    };
    if method.is_empty() || !method.bytes().all(tchar) || !version.starts_with("HTTP/1.") {
        return Err(Refusal::BadRequest);
    }
    let headers = headers(&lines[1..])?;
    if method == "CONNECT" {
        let (host, port) = authority(target, None)?;
        return Ok(Head {
            method: method.into(),
            host,
            port,
            kind: Kind::Tunnel,
        });
    }
    let lower = target.to_ascii_lowercase();
    let rest = lower
        .strip_prefix("http://")
        .map(|_| &target["http://".len()..])
        .ok_or(Refusal::BadRequest)?;
    let split = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (auth, path) = rest.split_at(split);
    if path.starts_with('#') {
        return Err(Refusal::BadRequest);
    }
    let (host, port) = authority(auth, Some(HTTP_PORT))?;
    let head = forward_head(method, &host, port, path, &headers)?;
    Ok(Head {
        method: method.into(),
        host,
        port,
        kind: Kind::Forward { head },
    })
}

/// Header lines as (name, value), refused when folded or nameless.
fn headers<'a>(lines: &[&'a str]) -> Result<Vec<(&'a str, &'a str)>, Refusal> {
    lines
        .iter()
        .map(|line| {
            let (name, value) = line.split_once(':').ok_or(Refusal::BadRequest)?;
            if name.is_empty() || !name.bytes().all(tchar) {
                return Err(Refusal::BadRequest);
            }
            Ok((name, value.trim_matches([' ', '\t'])))
        })
        .collect()
}

/// The head that goes upstream for a plain HTTP request.
fn forward_head(
    method: &str,
    host: &str,
    port: u16,
    path: &str,
    headers: &[(&str, &str)],
) -> Result<Vec<u8>, Refusal> {
    let shown = if port == HTTP_PORT {
        host.to_string()
    } else {
        format!("{host}:{port}")
    };
    fn named<'h, 'a>(
        headers: &'h [(&'a str, &'a str)],
        name: &'static str,
    ) -> impl Iterator<Item = &'h (&'a str, &'a str)> {
        headers
            .iter()
            .filter(move |(k, _)| k.eq_ignore_ascii_case(name))
    }
    // One Host, and the URL's: another would send this request to another site on the server.
    let hosts: Vec<_> = named(headers, "host").collect();
    if hosts.len() > 1
        || hosts.first().is_some_and(|(_, v)| {
            authority(v, Some(HTTP_PORT)).map_or(true, |(h, p)| h != host || p != port)
        })
    {
        return Err(Refusal::BadRequest);
    }
    // Length and chunking at once, or two lengths: the server and this proxy could disagree on
    // where the body ends.
    let lengths = named(headers, "content-length").count();
    let chunked = named(headers, "transfer-encoding").count();
    if lengths > 1 || (lengths == 1 && chunked > 0) {
        return Err(Refusal::BadRequest);
    }
    let listed: Vec<String> = named(headers, "connection")
        .flat_map(|(_, v)| v.split(','))
        .map(|n| n.trim().to_ascii_lowercase())
        .collect();
    let path = match path {
        "" => "/".to_string(),
        p if p.starts_with('?') => format!("/{p}"),
        p => p.to_string(),
    };
    let mut out = format!("{method} {path} HTTP/1.1\r\nHost: {shown}\r\n");
    for (name, value) in headers {
        let lower = name.to_ascii_lowercase();
        if lower == "host" || HOP.contains(&lower.as_str()) || listed.contains(&lower) {
            continue;
        }
        out.push_str(&format!("{name}: {value}\r\n"));
    }
    out.push_str("Connection: close\r\n\r\n");
    Ok(out.into_bytes())
}

/// Whether `host` may be asked for in `mode`, before it is resolved. `listed` says whether the
/// agent's list (or this run's allowances) approves it.
pub fn check(
    head: &Head,
    mode: MachineNetwork,
    listed: impl Fn(&str) -> bool,
) -> Result<(), Refusal> {
    if head.host.parse::<IpAddr>().is_ok() || crate::allowlist::numeric(&head.host) {
        return Err(Refusal::Address);
    }
    if !crate::allowlist::domain_ok(&head.host) {
        return Err(Refusal::BadRequest);
    }
    let port = match head.kind {
        Kind::Tunnel => HTTPS_PORT,
        Kind::Forward { .. } => HTTP_PORT,
    };
    if head.port != port {
        return Err(Refusal::Port);
    }
    match mode {
        MachineNetwork::None => Err(Refusal::NoNetwork),
        MachineNetwork::Approved if !listed(&head.host) => Err(Refusal::NotListed),
        _ => Ok(()),
    }
}

/// Whether every address a name resolved to may be reached: none private, none this computer's
/// own, and none on the same IPv6 network (/64) as one of this computer's addresses, where the
/// person's other devices have public addresses too. One bad answer refuses the name, so a
/// resolver that mixes a public and a private answer (DNS rebinding) gets nothing.
pub fn check_addresses(addresses: &[IpAddr], own: &[IpAddr]) -> Result<(), Refusal> {
    if addresses.is_empty() {
        return Err(Refusal::Unresolved);
    }
    if addresses
        .iter()
        .any(|ip| is_private(*ip) || own.iter().any(|o| near(canonical(*ip), canonical(*o))))
    {
        return Err(Refusal::Private);
    }
    Ok(())
}

/// The same IPv4 address, or the same IPv6 /64 network.
fn near(ip: IpAddr, own: IpAddr) -> bool {
    match (ip, own) {
        (IpAddr::V4(a), IpAddr::V4(b)) => a == b,
        (IpAddr::V6(a), IpAddr::V6(b)) => a.segments()[..4] == b.segments()[..4],
        _ => false,
    }
}

/// An IPv4-mapped IPv6 address as its IPv4 address; any other as it is.
fn canonical(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map_or(ip, IpAddr::V4),
        IpAddr::V4(_) => ip,
    }
}

/// The status a forward response starts with (`HTTP/1.1 302 Found` → 302), for the log.
pub fn response_status(first: &[u8]) -> Option<u16> {
    let line = first.split(|b| *b == b'\r').next()?;
    let text = std::str::from_utf8(line).ok()?;
    let mut parts = text.split(' ');
    parts.next().filter(|v| v.starts_with("HTTP/"))?;
    parts.next()?.parse().ok()
}

#[cfg(test)]
mod tests;
