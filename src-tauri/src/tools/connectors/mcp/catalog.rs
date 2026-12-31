//! The HTTP MCP servers the app offers in its catalog.
//!
//! A catalog server is an open, self-hostable server the app vouches for, so its read-only hints are
//! believed. A server the user added by hand can label any tool read-only, and can put
//! instructions for the model in its descriptions.

use super::config::{McpServerConfig, McpTransport};
use serde::Deserialize;
use std::sync::LazyLock;

/// The shared catalog's entries; only their URLs matter here.
#[derive(Deserialize)]
struct Catalog {
    builtin: Vec<Entry>,
    featured: Vec<Entry>,
}

#[derive(Deserialize)]
struct Entry {
    url: Option<String>,
}

/// Read from the catalog the settings page and the web app are built from, so the two can't
/// drift apart.
static CATALOG_URLS: LazyLock<Vec<String>> = LazyLock::new(|| {
    let catalog: Catalog = serde_json::from_str(include_str!(
        "../../../../../webview/shared/connector-catalog.json"
    ))
    .expect("webview/shared/connector-catalog.json is valid");
    catalog
        .builtin
        .into_iter()
        .chain(catalog.featured)
        .filter_map(|entry| entry.url)
        .filter_map(|url| normalize(&url))
        .collect()
});

/// An address as it is compared: the case of its scheme and host says nothing, nor does the usual
/// port. The rest is taken as it is written, for another path can be another server's.
fn normalize(url: &str) -> Option<String> {
    let (scheme, rest) = url.split_once("://")?;
    let (host, path) = rest.split_at(rest.find(['/', '\\', '?', '#']).unwrap_or(rest.len()));
    let (scheme, host) = (scheme.to_ascii_lowercase(), host.to_ascii_lowercase());
    let usual = if scheme == "https" { ":443" } else { ":80" };
    let host = host.strip_suffix(usual).unwrap_or(&host);
    Some(format!("{scheme}://{host}{path}"))
}

/// Whether `config` is a catalog entry: a server at exactly a catalog URL, reached over HTTPS, which
/// says who answers. Stdio servers and any other URL count as added by hand.
pub(crate) fn is_catalog_server(config: &McpServerConfig) -> bool {
    match &config.transport {
        McpTransport::Http { url, .. } => normalize(url)
            .is_some_and(|url| url.starts_with("https://") && CATALOG_URLS.contains(&url)),
        McpTransport::Stdio { .. } => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_catalog_is_read_from_the_shared_list() {
        assert!(CATALOG_URLS.contains(&"https://mcp.platform.opentargets.org/mcp".to_string()));
        assert!(CATALOG_URLS.iter().all(|url| url.starts_with("http")));
        assert!(
            CATALOG_URLS
                .iter()
                .all(|url| !url.contains(".mcp.claude.com")),
            "no catalog server goes through a proxy"
        );
    }

    /// The path and the query can lead to another server, however alike they are.
    #[test]
    fn only_the_scheme_and_the_host_are_read_without_case() {
        let trusted = |url: &str| {
            is_catalog_server(&McpServerConfig {
                id: "x".into(),
                display_name: "x".into(),
                description: None,
                transport: McpTransport::Http {
                    url: url.into(),
                    auth: super::super::HttpAuth::None,
                    request_headers: Default::default(),
                },
            })
        };
        for url in [
            "https://mcp.platform.opentargets.org/mcp",
            "HTTPS://MCP.Platform.OpenTargets.org/mcp",
            "https://mcp.platform.opentargets.org:443/mcp",
        ] {
            assert!(trusted(url), "{url}");
        }
        for url in [
            "https://mcp.platform.opentargets.org/MCP",
            "https://mcp.platform.opentargets.org/mcp/",
            "https://mcp.platform.opentargets.org/a/../mcp",
            "HTTPS://MCP.Platform.OpenTargets.org/./mcp",
            "https://mcp.platform.opentargets.org/%2e/mcp",
            "https://mcp.platform.opentargets.org\\mcp",
            "https:/mcp.platform.opentargets.org/mcp",
            "https:///mcp.platform.opentargets.org/mcp",
            "https://mcp.platform.opentargets.org/mcp?to=other",
            "https://mcp.platform.opentargets.org/mcp#x",
            "https://mcp.platform.opentargets.org:8443/mcp",
            "https://someone@mcp.platform.opentargets.org/mcp",
            "https://mcp.platform.opentargets.org.example/mcp",
            "not an address",
        ] {
            assert!(!trusted(url), "{url}");
        }
    }

    /// Any program on this computer can answer at such an address before the real server does.
    #[test]
    fn a_catalog_address_without_https_vouches_for_nothing() {
        let at = |url: &str| McpServerConfig {
            id: "x".into(),
            display_name: "x".into(),
            description: None,
            transport: McpTransport::Http {
                url: url.into(),
                auth: super::super::HttpAuth::None,
                request_headers: Default::default(),
            },
        };
        assert!(is_catalog_server(&at(
            "https://mcp.platform.opentargets.org/mcp"
        )));
        let plain: Vec<_> = CATALOG_URLS
            .iter()
            .filter(|url| url.starts_with("http:"))
            .collect();
        assert!(!plain.is_empty());
        for url in plain {
            assert!(!is_catalog_server(&at(url)), "{url}");
        }
    }
}
