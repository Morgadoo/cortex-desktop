//! MCP Apps (extension `io.modelcontextprotocol/ui`, specification 2026-01-26) on the client
//! side: what a tool's `_meta.ui` says, the capability the client advertises, and reading the
//! HTML of a tool's `ui://` interface. Showing it, and the messages it sends, are the chat's.

use super::*;
use base64::Engine as _;
use cortex_tools::registry::ToolUi;

/// The extension's identifier in `capabilities.extensions`.
pub(super) const EXTENSION: &str = "io.modelcontextprotocol/ui";
/// The one kind of interface the host shows.
pub(super) const MIME_TYPE: &str = "text/html;profile=mcp-app";
/// The largest interface read, in bytes of HTML.
pub(super) const MAX_HTML: usize = 2 * 1024 * 1024;

/// What a tool's `_meta` says about its interface: `ui.resourceUri` (or the deprecated flat
/// `ui/resourceUri`) and `ui.visibility`. `None` when it says nothing, so the tool is an ordinary
/// one. A resource that is not a `ui://` address is ignored; a visibility list that names
/// neither caller is read as the default, both.
pub(super) fn tool_ui(meta: Option<&rmcp::model::MetaObject>) -> Option<ToolUi> {
    let meta = &meta?.0;
    let ui = meta.get("ui").and_then(Value::as_object);
    let resource_uri = ui
        .and_then(|ui| ui.get("resourceUri"))
        .or_else(|| meta.get("ui/resourceUri"))
        .and_then(Value::as_str)
        .filter(|uri| uri.starts_with("ui://") && uri.len() > "ui://".len())
        .map(str::to_string);
    let visibility: Option<Vec<&str>> = ui
        .and_then(|ui| ui.get("visibility"))
        .and_then(Value::as_array)
        .map(|list| list.iter().filter_map(Value::as_str).collect());
    let (model, app) = match visibility {
        Some(list) if list.contains(&"model") || list.contains(&"app") => {
            (list.contains(&"model"), list.contains(&"app"))
        }
        _ => (true, true),
    };
    if resource_uri.is_none() && model && app {
        return None;
    }
    Some(ToolUi {
        resource_uri,
        model,
        app,
    })
}

/// The client's `initialize`, saying it shows MCP Apps interfaces.
pub(super) fn advertise(mut config: ClientConfig) -> ClientConfig {
    let mut settings = serde_json::Map::new();
    settings.insert("mimeTypes".into(), serde_json::json!([MIME_TYPE]));
    config
        .capabilities
        .extensions
        .get_or_insert_with(Default::default)
        .insert(EXTENSION.into(), settings);
    config
}

/// Whether `mime` is the interface type, ignoring case and spaces around `;`.
fn is_interface(mime: &str) -> bool {
    let normal: String = mime
        .split(';')
        .map(|part| part.trim().to_ascii_lowercase())
        .collect::<Vec<_>>()
        .join(";");
    normal == MIME_TYPE
}

/// The HTML of `uri` in a `resources/read` answer: the part with that address and the
/// interface's MIME type, as text or base64. Anything else is refused, not guessed.
pub(super) fn interface_html(result: &Value, uri: &str) -> Result<String, ToolError> {
    let refused = |why: &str| ToolError::ExecutionFailed(format!("The interface at {uri} {why}."));
    let part = result
        .get("contents")
        .and_then(Value::as_array)
        .and_then(|parts| {
            parts
                .iter()
                .find(|p| p.get("uri").and_then(Value::as_str) == Some(uri))
        })
        .ok_or_else(|| refused("was not in the server's answer"))?;
    let mime = part.get("mimeType").and_then(Value::as_str).unwrap_or("");
    if !is_interface(mime) {
        return Err(refused("is not an MCP Apps page"));
    }
    let html = match (
        part.get("text").and_then(Value::as_str),
        part.get("blob").and_then(Value::as_str),
    ) {
        (Some(text), _) => text.to_string(),
        (None, Some(blob)) => {
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(blob.trim())
                .map_err(|_| refused("is not valid base64"))?;
            String::from_utf8(bytes).map_err(|_| refused("is not text"))?
        }
        (None, None) => return Err(refused("is empty")),
    };
    if html.len() > MAX_HTML {
        return Err(refused("is larger than 2 MB"));
    }
    Ok(html)
}

impl McpConnector {
    /// The HTML of an interface one of this server's own tools names. Any other address is
    /// refused before the server is asked: a page cannot make the app read the server's other
    /// resources.
    pub(super) async fn interface(&self, uri: &str) -> Result<String, ToolError> {
        if !self.tools().iter().any(|t| t.ui_resource() == Some(uri)) {
            return Err(ToolError::AccessDenied(format!(
                "No tool of {} shows {uri}.",
                self.config.display_name
            )));
        }
        self.ensure_connected().await?;
        // Discovery may have changed the tools; the address must still be one of theirs.
        if !self.tools().iter().any(|t| t.ui_resource() == Some(uri)) {
            return Err(ToolError::AccessDenied(format!(
                "No tool of {} shows {uri}.",
                self.config.display_name
            )));
        }
        let guard = self.client.lock().await;
        let service = guard
            .as_ref()
            .ok_or_else(|| ToolError::Unreachable(format!("{}: no session", self.id)))?;
        self.may_ask()?;
        let result = tokio::time::timeout(
            self.call_timeout,
            service.read_resource(rmcp::model::ReadResourceRequestParams::new(uri)),
        )
        .await
        .map_err(|_| ToolError::ExecutionFailed(format!("{}: reading {uri} timed out", self.id)))?
        .map_err(|e| self.describe_call_failure(e))?;
        let value =
            serde_json::to_value(result).map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;
        interface_html(&value, uri)
    }
}

/// The text parts of a `resources/read` answer, joined; binary parts are skipped.
pub fn resource_text(result: &Value) -> String {
    result
        .get("contents")
        .and_then(Value::as_array)
        .map(|parts| {
            parts
                .iter()
                .filter_map(|p| p.get("text").and_then(Value::as_str))
                .collect::<Vec<_>>()
                .join("\n\n")
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn meta(value: Value) -> rmcp::model::MetaObject {
        rmcp::model::MetaObject(value.as_object().unwrap().clone())
    }

    #[test]
    fn reads_the_resource_and_visibility() {
        let ui = tool_ui(Some(&meta(
            json!({"ui": {"resourceUri": "ui://weather/forecast", "visibility": ["app"]}}),
        )))
        .unwrap();
        assert_eq!(ui.resource_uri.as_deref(), Some("ui://weather/forecast"));
        assert!(!ui.model && ui.app);
    }

    #[test]
    fn the_deprecated_key_still_counts() {
        let ui = tool_ui(Some(&meta(json!({"ui/resourceUri": "ui://a/b"})))).unwrap();
        assert_eq!(ui.resource_uri.as_deref(), Some("ui://a/b"));
        assert!(ui.model && ui.app);
    }

    #[test]
    fn an_ordinary_tool_has_none() {
        assert_eq!(tool_ui(None), None);
        assert_eq!(tool_ui(Some(&meta(json!({"other": 1})))), None);
        // An address that is not a `ui://` one is not an interface.
        assert_eq!(
            tool_ui(Some(&meta(json!({"ui": {"resourceUri": "https://x/y"}})))),
            None
        );
    }

    #[test]
    fn a_model_only_tool_without_interface_is_kept() {
        let ui = tool_ui(Some(&meta(json!({"ui": {"visibility": ["model"]}})))).unwrap();
        assert_eq!(ui.resource_uri, None);
        assert!(ui.model && !ui.app);
    }

    #[test]
    fn advertises_the_extension() {
        let config = advertise(ClientConfig::default());
        let value = serde_json::to_value(&config.capabilities).unwrap();
        assert_eq!(
            value["extensions"][EXTENSION]["mimeTypes"],
            json!(["text/html;profile=mcp-app"])
        );
    }

    #[test]
    fn reads_text_and_blob_interfaces() {
        let text = json!({"contents": [{"uri": "ui://a", "mimeType": "text/html;profile=mcp-app", "text": "<p>hi</p>"}]});
        assert_eq!(interface_html(&text, "ui://a").unwrap(), "<p>hi</p>");
        let blob = json!({"contents": [{"uri": "ui://a", "mimeType": "text/html; profile=mcp-app", "blob": "PHA+aGk8L3A+"}]});
        assert_eq!(interface_html(&blob, "ui://a").unwrap(), "<p>hi</p>");
    }

    #[test]
    fn refuses_other_types_addresses_and_sizes() {
        let plain =
            json!({"contents": [{"uri": "ui://a", "mimeType": "text/html", "text": "<p>"}]});
        assert!(interface_html(&plain, "ui://a").is_err());
        let other = json!({"contents": [{"uri": "ui://b", "mimeType": MIME_TYPE, "text": "<p>"}]});
        assert!(interface_html(&other, "ui://a").is_err());
        let big = json!({"contents": [{"uri": "ui://a", "mimeType": MIME_TYPE, "text": "x".repeat(MAX_HTML + 1)}]});
        assert!(interface_html(&big, "ui://a").is_err());
    }
}
