//! An agent's approved domains (roadmap R6.12, decision C8): what an entry may be, its one
//! written form, and whether a host matches. Empty for a new machine, so nothing is reachable
//! until the person approves a domain.
//!
//! An entry is a host (`example.com`, that host only) or a wildcard (`*.example.com`, every name
//! below it but not `example.com` itself). Entries are ASCII: the app turns an international
//! name into its `xn--` form before it gets here. Anything that names an address rather than a
//! domain (an IP literal, a single label that a resolver's search list would complete, a wildcard
//! over a whole top-level domain) is refused, with the reason the page shows.

use serde::Serialize;

/// The most entries one agent may have.
pub const MAX_ENTRIES: usize = 200;

/// The longest name DNS allows.
const MAX_NAME: usize = 253;

/// Why an entry was refused, for the page to say in the person's language.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum EntryError {
    /// Nothing was typed.
    Empty,
    /// An IP address, not a domain: addresses are never approved.
    Address,
    /// `*`, `*.com`, or a name without a dot: it would let in far more than one site.
    TooBroad,
    /// Not a domain name (spaces, other characters, a `*` in the middle, credentials).
    Invalid,
    /// The list already has [`MAX_ENTRIES`].
    Full,
}

/// Whether `label` is one DNS label of letters, digits and inner hyphens.
fn label_ok(label: &str) -> bool {
    !label.is_empty()
        && label.len() <= 63
        && !label.starts_with('-')
        && !label.ends_with('-')
        && label
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// Whether a lowercase name reads as an address rather than a domain: a top label of digits
/// (`127.0.0.1`, `2130706433`) or in hex (`0x7f`), which `inet_aton` would take as a number.
pub fn numeric(name: &str) -> bool {
    let last = name.rsplit('.').next().unwrap_or(name);
    !last.is_empty()
        && (last.bytes().all(|b| b.is_ascii_digit())
            || (last.starts_with("0x") && last[2..].bytes().all(|b| b.is_ascii_hexdigit())))
}

/// A lowercase host name of two or more valid labels that is not numeric: what a request's host
/// and an entry's domain must be.
pub fn domain_ok(name: &str) -> bool {
    name.len() <= MAX_NAME && name.contains('.') && !numeric(name) && name.split('.').all(label_ok)
}

/// What the person typed, in its one written form: lowercase, without a scheme, path, port or
/// trailing dot. `https://Example.com/a` and `example.com.` both give `example.com`.
pub fn entry(raw: &str) -> Result<String, EntryError> {
    let mut text = raw.trim().to_ascii_lowercase();
    if text.is_empty() {
        return Err(EntryError::Empty);
    }
    for scheme in ["https://", "http://"] {
        if let Some(rest) = text.strip_prefix(scheme) {
            text = rest.to_string();
        }
    }
    let end = text.find(['/', '?', '#']).unwrap_or(text.len());
    text.truncate(end);
    if text.contains('@') || text.chars().any(char::is_whitespace) {
        return Err(EntryError::Invalid);
    }
    // `[::1]`, `::1`, or more than one colon: an IPv6 address.
    if text.starts_with('[') || text.matches(':').count() > 1 {
        return Err(EntryError::Address);
    }
    if let Some((host, port)) = text.split_once(':') {
        if port.is_empty() || !port.bytes().all(|b| b.is_ascii_digit()) {
            return Err(EntryError::Invalid);
        }
        text = host.to_string();
    }
    let text = text.trim_end_matches('.').to_string();
    let (wild, name) = match text.strip_prefix("*.") {
        Some(rest) => (true, rest),
        None => (false, text.as_str()),
    };
    if name.is_empty() || name == "*" {
        return Err(EntryError::TooBroad);
    }
    if name.contains('*') {
        return Err(EntryError::Invalid);
    }
    if numeric(name) {
        return Err(EntryError::Address);
    }
    if !name.split('.').all(label_ok) || name.len() > MAX_NAME {
        return Err(EntryError::Invalid);
    }
    if !name.contains('.') {
        return Err(EntryError::TooBroad);
    }
    Ok(if wild {
        format!("*.{name}")
    } else {
        name.to_string()
    })
}

/// Whether `host` (already lowercase, without a trailing dot) is what `entry` approves.
pub fn matches(entry: &str, host: &str) -> bool {
    match entry.strip_prefix("*.") {
        Some(domain) => host
            .strip_suffix(domain)
            .is_some_and(|below| below.len() > 1 && below.ends_with('.')),
        None => entry == host,
    }
}

/// Whether any entry approves `host`.
pub fn listed<S: AsRef<str>>(entries: &[S], host: &str) -> bool {
    entries.iter().any(|e| matches(e.as_ref(), host))
}

/// `entries` with `raw` added in its written form, unless it is there already.
pub fn add(entries: &[String], raw: &str) -> Result<(String, Vec<String>), EntryError> {
    let written = entry(raw)?;
    let mut out = entries.to_vec();
    if !out.contains(&written) {
        if out.len() >= MAX_ENTRIES {
            return Err(EntryError::Full);
        }
        out.push(written.clone());
    }
    Ok((written, out))
}

#[cfg(test)]
mod tests;
