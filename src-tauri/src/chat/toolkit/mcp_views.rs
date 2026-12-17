//! MCP Apps interfaces in the chat (R6.10, decision B12): a tool whose MCP server names a
//! `ui://` resource shows that page under its step, in the same sandboxed frame as a mini app.
//!
//! - A view is opened for a tool, never for an address the window names: the registry says which
//!   resource the tool shows and reads it only from that tool's server
//!   ([`ToolRegistry::ui_resource`]).
//! - Its HTML is kept for the session under a random token and served at
//!   `cortexapp://localhost/_mcp/<token>/` under [`MCP_VIEW_CSP`]: no remote origin at all, so
//!   a server's page can neither load nor send anything (its `_meta.ui.csp` is not honoured).
//! - The page's own calls (`tools/call`) go back to that same server through the model's gate
//!   (`turn/app_calls.rs`); the token is what names the server, so a page cannot reach another.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::chat::error::ChatError;
use crate::tools::registry::ToolRegistry;

/// The address prefix, under the app protocol, of the interfaces.
pub(crate) const PREFIX: &str = "/_mcp/";

/// An interface's policy: the mini apps' (`canvas::APP_CSP`) without any remote host, so nothing
/// loads from, or is sent to, anywhere. `sandbox` repeats the frame's flags in the page itself:
/// opened anywhere but its frame (a navigation of the window, say), it still has an opaque origin
/// and no IPC (security review, design.md).
pub(crate) const MCP_VIEW_CSP: &str = "default-src 'none'; \
    script-src 'unsafe-inline' 'unsafe-eval'; style-src 'unsafe-inline'; \
    img-src data: blob:; font-src data:; media-src data: blob:; \
    connect-src 'none'; form-action 'none'; base-uri 'none'; frame-src 'none'; worker-src blob:; \
    sandbox allow-scripts allow-forms allow-modals";

/// Interfaces kept at once; the oldest is dropped (its card reads it again when drawn).
const KEPT: usize = 32;

/// Calls one interface may make in a minute.
pub(crate) const CALLS_PER_MINUTE: usize = 30;

/// One interface: which tool of which server it belongs to, and its page.
pub(crate) struct View {
    pub(crate) connector_id: String,
    pub(crate) tool_name: String,
    pub(crate) resource_uri: String,
    html: String,
    calls: Mutex<VecDeque<Instant>>,
}

impl View {
    /// Counts one call, or says no when the view made [`CALLS_PER_MINUTE`] in the last minute.
    pub(crate) fn take_call(&self) -> bool {
        let mut calls = self.calls.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        while calls
            .front()
            .is_some_and(|t| now.duration_since(*t) > Duration::from_secs(60))
        {
            calls.pop_front();
        }
        if calls.len() >= CALLS_PER_MINUTE {
            return false;
        }
        calls.push_back(now);
        true
    }
}

/// What the window gets when it opens a view.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Opened {
    pub(crate) token: String,
    pub(crate) resource_uri: String,
}

/// A tool that has an interface, as the window recognises its steps.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ViewTool {
    /// The step's tool name (`<connector>__<tool>`, made safe as the model saw it).
    pub(crate) name: String,
    pub(crate) connector_id: String,
    pub(crate) tool_name: String,
    /// The server's name, for the card.
    pub(crate) server: String,
}

/// The interfaces opened this session, by token, newest last.
#[derive(Default)]
pub(crate) struct McpViews(Mutex<VecDeque<(String, Arc<View>)>>);

impl McpViews {
    fn views(&self) -> std::sync::MutexGuard<'_, VecDeque<(String, Arc<View>)>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The view behind `token`, if it is still kept.
    pub(crate) fn get(&self, token: &str) -> Option<Arc<View>> {
        self.views()
            .iter()
            .find(|(t, _)| t == token)
            .map(|(_, v)| v.clone())
    }

    /// Opens tool `tool_name`'s interface: the one already read this session for the same server
    /// and address, or the page read now from the server.
    pub(crate) async fn open(
        &self,
        registry: &ToolRegistry,
        connector_id: &str,
        tool_name: &str,
    ) -> Result<Opened, ChatError> {
        let uri = registry
            .tool(connector_id, tool_name)
            .and_then(|t| t.ui_resource().map(str::to_string))
            .ok_or_else(|| ChatError::Invalid("This tool has no interface.".into()))?;
        let kept = self.views().iter().find_map(|(token, v)| {
            (v.connector_id == connector_id && v.resource_uri == uri)
                .then(|| (token.clone(), v.clone()))
        });
        if let Some((token, view)) = kept {
            if view.tool_name == tool_name {
                return Ok(Opened {
                    token,
                    resource_uri: uri,
                });
            }
            // Another tool of the server shows the same page: it gets its own token, so the
            // page's calls are counted for the tool that opened it.
            return Ok(self.keep(connector_id, tool_name, &uri, view.html.clone()));
        }
        let html = registry
            .ui_resource(connector_id, &uri)
            .await
            .map_err(|e| ChatError::Invalid(e.to_string()))?;
        Ok(self.keep(connector_id, tool_name, &uri, html))
    }

    fn keep(&self, connector_id: &str, tool_name: &str, uri: &str, html: String) -> Opened {
        let token = uuid::Uuid::new_v4().simple().to_string();
        let view = Arc::new(View {
            connector_id: connector_id.to_string(),
            tool_name: tool_name.to_string(),
            resource_uri: uri.to_string(),
            html,
            calls: Mutex::new(VecDeque::new()),
        });
        let mut views = self.views();
        views.push_back((token.clone(), view));
        while views.len() > KEPT {
            views.pop_front();
        }
        Opened {
            token,
            resource_uri: uri.to_string(),
        }
    }
}

/// Every tool of an enabled connector that shows an interface.
pub(crate) fn view_tools(registry: &ToolRegistry) -> Vec<ViewTool> {
    registry
        .all_manifests()
        .into_iter()
        .filter(|m| m.enabled)
        .flat_map(|m| {
            let (id, server) = (m.id.clone(), m.display_name.clone());
            m.tools
                .into_iter()
                .filter(|t| t.ui_resource().is_some())
                .map(move |t| ViewTool {
                    name: cortex_kernel::tool::safe_name(&format!("{id}__{}", t.name)),
                    connector_id: id.clone(),
                    tool_name: t.name,
                    server: server.clone(),
                })
        })
        .collect()
}

/// Serves `rest` (`<token>/…`) of the interfaces' address: the page of a kept view, or "not
/// found". Only the page itself: an interface is one document.
pub(crate) fn serve(views: &McpViews, rest: &str) -> tauri::http::Response<Vec<u8>> {
    let builder = tauri::http::Response::builder();
    let token = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let file = rest
        .split_once('/')
        .map(|(_, f)| f.split(['?', '#']).next().unwrap_or_default())
        .unwrap_or_default();
    match views
        .get(token)
        .filter(|_| file.is_empty() || file == "index.html")
    {
        Some(view) => builder
            .status(200)
            .header("Content-Type", "text/html; charset=utf-8")
            .header("Content-Security-Policy", MCP_VIEW_CSP)
            .header("Cache-Control", "no-store")
            .body(view.html.clone().into_bytes())
            .unwrap_or_default(),
        None => builder
            .status(404)
            .header("Content-Type", "text/plain")
            .body(b"No such interface".to_vec())
            .unwrap_or_default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::registry::testing::FakeConnector;
    use crate::tools::registry::ToolUi;

    fn registry() -> ToolRegistry {
        let registry = ToolRegistry::new();
        let shown = ToolUi {
            resource_uri: Some("ui://news/panel".into()),
            model: true,
            app: true,
        };
        registry.register(
            FakeConnector::new("mcp-news")
                .listing(&["headlines", "plain"])
                .with_ui("headlines", shown, "<p>news</p>"),
        );
        registry
    }

    #[tokio::test]
    async fn opens_and_serves_a_tool_s_interface_under_the_closed_policy() {
        let (registry, views) = (registry(), McpViews::default());
        let opened = views
            .open(&registry, "mcp-news", "headlines")
            .await
            .unwrap();
        assert_eq!(opened.resource_uri, "ui://news/panel");
        assert_eq!(opened.token.len(), 32);
        let page = serve(&views, &format!("{}/", opened.token));
        assert_eq!(page.status(), 200);
        assert_eq!(page.body(), b"<p>news</p>");
        let csp = page.headers()["Content-Security-Policy"].to_str().unwrap();
        assert!(
            csp.contains("connect-src 'none'") && !csp.contains("http"),
            "{csp}"
        );
        // Sandboxed by its own policy too, with no flag that would give it an origin or a way out.
        assert!(csp.contains("sandbox allow-scripts"), "{csp}");
        for flag in ["allow-same-origin", "allow-top-navigation", "allow-popups"] {
            assert!(!csp.contains(flag), "{csp}");
        }
        // Its view is the same one the next time.
        let again = views
            .open(&registry, "mcp-news", "headlines")
            .await
            .unwrap();
        assert_eq!(again.token, opened.token);
    }

    #[tokio::test]
    async fn a_tool_without_interface_or_an_unknown_token_gets_nothing() {
        let (registry, views) = (registry(), McpViews::default());
        assert!(views.open(&registry, "mcp-news", "plain").await.is_err());
        assert!(views
            .open(&registry, "mcp-other", "headlines")
            .await
            .is_err());
        assert_eq!(serve(&views, "0123/").status(), 404);
        let opened = views
            .open(&registry, "mcp-news", "headlines")
            .await
            .unwrap();
        assert_eq!(
            serve(&views, &format!("{}/app.js", opened.token)).status(),
            404
        );
    }

    #[test]
    fn lists_the_tools_with_an_interface() {
        let tools = view_tools(&registry());
        assert_eq!(tools.len(), 1);
        assert_eq!(tools[0].name, "mcp-news__headlines");
        assert_eq!(tools[0].tool_name, "headlines");
    }

    #[tokio::test]
    async fn a_view_makes_thirty_calls_a_minute() {
        let (registry, views) = (registry(), McpViews::default());
        let opened = views
            .open(&registry, "mcp-news", "headlines")
            .await
            .unwrap();
        let view = views.get(&opened.token).unwrap();
        for _ in 0..CALLS_PER_MINUTE {
            assert!(view.take_call());
        }
        assert!(!view.take_call());
    }
}
