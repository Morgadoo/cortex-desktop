//! OpenAPI tool servers, as Open WebUI offers: point the app at a service's `openapi.json` and
//! each operation becomes a tool the assistant can call.
//!
//! The spec is fetched when the server is added (or refreshed) and kept under
//! `chat/openapi/<id>.json`, so a turn never waits on the network to know its tools. Path and
//! query parameters become the tool's arguments, a JSON request body goes under `body`. GET and
//! HEAD operations count as reads; the rest follow the approval mode like any connector tool.
//! A key, when given, is kept in the keychain and sent as a bearer token, only to the address the
//! person gave it for: the spec names that address, and whoever writes the spec can change it.

use crate::chat::egress::{check_key, key::same_server, Key, Pass, Purpose};
use crate::chat::error::ChatError;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use crate::chat::store::{chat_dir, write_json};
use cortex_kernel::tool::ChatTool;
use cortex_store::file_lock::one_at_a_time;

/// Operations offered per server.
const MAX_OPERATIONS: usize = 60;
/// Characters of a response handed to the model.
const MAX_RESPONSE: usize = 20_000;
pub const PREFIX: &str = "openapi-";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Server {
    pub id: String,
    pub name: String,
    pub spec_url: String,
    /// Where calls go: the spec's first server, resolved against the spec's address.
    pub base_url: String,
    #[serde(default = "yes")]
    pub enabled: bool,
    #[serde(default)]
    pub has_key: bool,
    /// How many operations the spec offers (for the settings list).
    #[serde(default)]
    pub operations: usize,
}

fn yes() -> bool {
    true
}

fn dir(config_dir: &Path) -> PathBuf {
    chat_dir(config_dir).join("openapi")
}

pub fn list(config_dir: &Path) -> Vec<Server> {
    crate::chat::at_rest::read_to_string(dir(config_dir).join("servers.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn store(config_dir: &Path, servers: &[Server]) -> Result<(), ChatError> {
    write_json(&dir(config_dir).join("servers.json"), &servers)
        .map_err(String::from)
        .map_err(ChatError::Invalid)
}

/// Changes server `id` as it is saved now, one change at a time, and gives the list.
fn edit(
    config_dir: &Path,
    id: &str,
    change: impl FnOnce(&mut Server) -> Result<(), ChatError>,
) -> Result<Vec<Server>, ChatError> {
    let edited = one_at_a_time(&dir(config_dir).join("servers.json"), || {
        let mut servers = list(config_dir);
        let server = servers.iter_mut().find(|s| s.id == id);
        change(server.ok_or_else(|| ChatError::Invalid("No such server.".into()))?)?;
        store(config_dir, &servers)?;
        Ok(servers)
    });
    edited.map_err(ChatError::internal)?
}

/// The servers turned off since the app started, also when that could not be saved.
#[derive(Default)]
pub(crate) struct Off(std::sync::Mutex<std::collections::HashSet<String>>);

impl Off {
    fn ids(&self) -> std::sync::MutexGuard<'_, std::collections::HashSet<String>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Turns server `id` on or off: off at once, whatever saving it says.
    pub(crate) fn turn(
        &self,
        config_dir: &Path,
        id: &str,
        enabled: bool,
    ) -> Result<Vec<Server>, ChatError> {
        if !enabled {
            self.ids().insert(id.to_string());
        }
        let saved = edit(config_dir, id, |server| {
            server.enabled = enabled;
            Ok(())
        })?;
        if enabled {
            self.ids().remove(id);
        }
        Ok(saved)
    }

    /// Whether `connector` is a server that is off now.
    pub(crate) fn has(&self, config_dir: &Path, connector: &str) -> bool {
        let id = connector.strip_prefix(PREFIX);
        let off = |s: &Server| !s.enabled || self.ids().contains(&s.id);
        id.is_some_and(|id| list(config_dir).iter().any(|s| s.id == id && off(s)))
    }

    /// Whether server `id` may be asked now: on, and still at `base_url`.
    fn check(&self, config_dir: &Path, id: &str, base_url: &str) -> Result<(), ChatError> {
        let kept = list(config_dir);
        let same = |s: &&Server| s.id == id && s.base_url == base_url;
        if self.ids().contains(id) || !kept.iter().find(same).is_some_and(|s| s.enabled) {
            let off = crate::tools::error::ToolError::ConnectorDisabled;
            return Err(ChatError::Invalid(off.to_string()));
        }
        Ok(())
    }
}

fn spec_path(config_dir: &Path, id: &str) -> Result<PathBuf, ChatError> {
    if !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') || id.is_empty() {
        return Err(ChatError::Invalid("invalid server id".into()));
    }
    Ok(dir(config_dir).join(format!("{id}.json")))
}

pub(in crate::chat) fn secret_name(id: &str) -> String {
    format!("openapi-{id}")
}

/// A short, tool-name-safe id from the server's name.
fn slug(name: &str) -> String {
    crate::support::names::slug(name, 24)
}

/// The spec's base URL: its first `servers` entry, resolved against where the spec came from.
pub(in crate::chat::toolkit) fn base_url(
    spec: &Value,
    spec_url: &str,
) -> Result<String, ChatError> {
    let declared = spec
        .pointer("/servers/0/url")
        .and_then(Value::as_str)
        .unwrap_or("/");
    let base = reqwest::Url::parse(spec_url)
        .map_err(|e| ChatError::Invalid(format!("{spec_url}: {e}")))?;
    let joined = base.join(declared).map_err(ChatError::internal)?;
    Ok(joined.as_str().trim_end_matches('/').to_string())
}

/// Resolves local `$ref`s (`#/components/schemas/X`), a few levels deep.
fn resolve(spec: &Value, schema: &Value, depth: usize) -> Value {
    if depth > 6 {
        return json!({});
    }
    match schema {
        Value::Object(map) => {
            if let Some(reference) = map.get("$ref").and_then(Value::as_str) {
                let target = reference
                    .strip_prefix('#')
                    .and_then(|p| spec.pointer(p))
                    .cloned()
                    .unwrap_or(json!({}));
                return resolve(spec, &target, depth + 1);
            }
            Value::Object(
                map.iter()
                    .map(|(k, v)| (k.clone(), resolve(spec, v, depth + 1)))
                    .collect(),
            )
        }
        Value::Array(items) => {
            Value::Array(items.iter().map(|v| resolve(spec, v, depth + 1)).collect())
        }
        other => other.clone(),
    }
}

/// One operation of a spec, ready to be a tool.
#[derive(Debug, Clone, PartialEq)]
pub struct Operation {
    pub id: String,
    pub method: String,
    pub path: String,
    pub description: String,
    pub parameters: Value,
}

/// The operations a spec offers, with their argument schemas.
pub(in crate::chat::toolkit) fn operations(spec: &Value) -> Vec<Operation> {
    let mut out = Vec::new();
    let Some(paths) = spec.get("paths").and_then(Value::as_object) else {
        return out;
    };
    for (path, item) in paths {
        let shared: Vec<Value> = item
            .get("parameters")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        for method in ["get", "post", "put", "patch", "delete"] {
            let Some(op) = item.get(method) else { continue };
            let id = op
                .get("operationId")
                .and_then(Value::as_str)
                .map(str::to_string)
                .unwrap_or_else(|| {
                    let words: Vec<&str> = path
                        .split(|c: char| !c.is_ascii_alphanumeric())
                        .filter(|w| !w.is_empty())
                        .collect();
                    format!("{method}_{}", words.join("_"))
                });
            let mut properties = Map::new();
            let mut required: Vec<Value> = Vec::new();
            let params = shared.iter().chain(
                op.get("parameters")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten(),
            );
            for p in params {
                let p = resolve(spec, p, 0);
                let (Some(name), Some(place)) = (
                    p.get("name").and_then(Value::as_str),
                    p.get("in").and_then(Value::as_str),
                ) else {
                    continue;
                };
                if place != "path" && place != "query" {
                    continue;
                }
                let mut schema = p
                    .get("schema")
                    .cloned()
                    .unwrap_or(json!({ "type": "string" }));
                if let (Some(obj), Some(d)) = (
                    schema.as_object_mut(),
                    p.get("description").and_then(Value::as_str),
                ) {
                    obj.entry("description").or_insert(json!(d));
                }
                properties.insert(name.to_string(), schema);
                if place == "path" || p.get("required").and_then(Value::as_bool) == Some(true) {
                    required.push(json!(name));
                }
            }
            if let Some(body) = op.pointer("/requestBody/content/application~1json/schema") {
                properties.insert("body".into(), resolve(spec, body, 0));
                if op.pointer("/requestBody/required").and_then(Value::as_bool) == Some(true) {
                    required.push(json!("body"));
                }
            }
            let summary = op
                .get("summary")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let detail = op
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let description: String = [summary, detail]
                .iter()
                .filter(|s| !s.is_empty())
                .copied()
                .collect::<Vec<_>>()
                .join(". ")
                .chars()
                .take(500)
                .collect();
            out.push(Operation {
                id,
                method: method.to_uppercase(),
                path: path.clone(),
                description: if description.is_empty() { format!("{} {path}", method.to_uppercase()) } else { description },
                parameters: json!({ "type": "object", "properties": properties, "required": required }),
            });
            if out.len() >= MAX_OPERATIONS {
                return out;
            }
        }
    }
    out
}

/// The tools of every enabled server.
pub fn tools(config_dir: &Path) -> Vec<ChatTool> {
    let mut out = Vec::new();
    for server in list(config_dir).into_iter().filter(|s| s.enabled) {
        let Ok(path) = spec_path(config_dir, &server.id) else {
            continue;
        };
        let Some(spec) = crate::chat::at_rest::read_to_string(path)
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        else {
            continue;
        };
        for op in operations(&spec) {
            let read_only = op.method == "GET";
            out.push(ChatTool {
                name: cortex_kernel::tool::safe_name(&format!("api-{}__{}", server.id, op.id)),
                description: format!("{} (via {})", op.description, server.name),
                parameters: op.parameters,
                connector_id: Some(format!("{PREFIX}{}", server.id)),
                tool_name: op.id,
                read_only,
            });
        }
    }
    out
}

async fn fetch_spec(spec_url: &str) -> Result<Value, ChatError> {
    let pass = Pass::app(Purpose::Connector);
    pass.check(spec_url)?;
    let client = pass.client(spec_url, std::time::Duration::from_secs(30))?;
    let sent = client.get(spec_url).send().await;
    let response =
        sent.map_err(|e| ChatError::Invalid(format!("Could not fetch the spec: {e}")))?;
    if !response.status().is_success() {
        return Err(ChatError::Invalid(format!(
            "The spec address answered {}.",
            response.status()
        )));
    }
    let text = response.text().await.map_err(ChatError::internal)?;
    let spec: Value = serde_json::from_str(&text)
        .map_err(|_| "The address does not return an OpenAPI document in JSON.".to_string())
        .map_err(ChatError::Invalid)?;
    if spec.get("openapi").is_none() && spec.get("swagger").is_none() {
        return Err(ChatError::Invalid(
            "The document is not an OpenAPI spec (no `openapi` field).".into(),
        ));
    }
    if operations(&spec).is_empty() {
        return Err(ChatError::Invalid("The spec has no operations.".into()));
    }
    Ok(spec)
}

/// Adds a server from its spec address; returns the list.
pub async fn add(config_dir: &Path, name: &str, spec_url: &str) -> Result<Vec<Server>, ChatError> {
    let spec_url = spec_url.trim();
    let spec = fetch_spec(spec_url).await?;
    let title = spec
        .pointer("/info/title")
        .and_then(Value::as_str)
        .unwrap_or("API");
    let name = if name.trim().is_empty() {
        title.to_string()
    } else {
        name.trim().to_string()
    };
    let mut servers = list(config_dir);
    let mut id = slug(&name);
    if id.is_empty() {
        id = "api".into();
    }
    let base = id.clone();
    let mut n = 2;
    while servers.iter().any(|s| s.id == id) {
        id = format!("{base}-{n}");
        n += 1;
    }
    std::fs::create_dir_all(dir(config_dir)).map_err(ChatError::internal)?;
    write_json(&spec_path(config_dir, &id)?, &spec)?;
    servers.push(Server {
        base_url: base_url(&spec, spec_url)?,
        operations: operations(&spec).len(),
        id,
        name,
        spec_url: spec_url.into(),
        enabled: true,
        has_key: false,
    });
    store(config_dir, &servers)?;
    Ok(servers)
}

/// The server `id` when it still answers at `base_url`, the address the person was shown before
/// giving its key, and the key can go there.
pub(crate) fn for_key(config_dir: &Path, id: &str, base_url: &str) -> Result<Server, ChatError> {
    let server = list(config_dir)
        .into_iter()
        .find(|s| s.id == id && s.base_url == base_url)
        .ok_or_else(|| ChatError::Invalid("No such server.".into()))?;
    check_key(&server.base_url)?;
    Ok(server)
}

/// Records that the key of server `id`, given for `base_url`, is in the keychain. The server may
/// have moved while the keychain was asked: the key is not its then.
pub(crate) fn key_kept(
    config_dir: &Path,
    id: &str,
    base_url: &str,
) -> Result<Vec<Server>, ChatError> {
    edit(config_dir, id, |server| {
        if !same_server(&server.base_url, base_url) {
            return Err(ChatError::Invalid("No such server.".into()));
        }
        server.has_key = true;
        Ok(())
    })
}

pub(crate) async fn refresh(config_dir: &Path, id: &str) -> Result<Vec<Server>, ChatError> {
    let gone = || ChatError::Invalid("No such server.".into());
    let before = list(config_dir).into_iter().find(|s| s.id == id);
    let spec_url = before.ok_or_else(gone)?.spec_url;
    let spec = fetch_spec(&spec_url).await?;
    let now = base_url(&spec, &spec_url)?;
    // As saved now: the person may have given it a key while the spec was fetched.
    edit(config_dir, id, |server| {
        if server.has_key && !same_server(&server.base_url, &now) {
            return Err(ChatError::Invalid(format!(
                "This API now answers at {now}, and its key was given for {}. Nothing was changed. \
                 Remove it and add it again if you trust the new address.",
                server.base_url
            )));
        }
        if server.has_key {
            check_key(&now)?;
        }
        server.base_url = now;
        server.operations = operations(&spec).len();
        write_json(&spec_path(config_dir, id)?, &spec)?;
        Ok(())
    })
}

pub(crate) fn remove(config_dir: &Path, id: &str) -> Result<Vec<Server>, ChatError> {
    let mut servers = list(config_dir);
    servers.retain(|s| s.id != id);
    let _ = std::fs::remove_file(spec_path(config_dir, id)?);
    store(config_dir, &servers)?;
    Ok(servers)
}

/// The request an operation call makes: method, full URL and JSON body.
pub(in crate::chat::toolkit) fn request_for(
    base_url: &str,
    op: &Operation,
    input: &Value,
) -> Result<(String, String, Option<Value>), ChatError> {
    let args = input.as_object().cloned().unwrap_or_default();
    let mut path = op.path.clone();
    let mut query: Vec<(String, String)> = Vec::new();
    let text = |v: &Value| match v {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    };
    let props = op
        .parameters
        .get("properties")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    for (name, value) in &args {
        if name == "body" || !props.contains_key(name) {
            continue;
        }
        let placeholder = format!("{{{name}}}");
        if path.contains(&placeholder) {
            let encoded: String = url_escape(&text(value));
            path = path.replace(&placeholder, &encoded);
        } else {
            query.push((name.clone(), text(value)));
        }
    }
    if path.contains('{') {
        return Err(ChatError::Invalid(format!(
            "Missing a path value for {path}."
        )));
    }
    let mut url = reqwest::Url::parse(&format!("{base_url}{path}")).map_err(ChatError::internal)?;
    // The spec's author writes the path: `@other.example/x` after the address is another server.
    let userinfo = !url.username().is_empty() || url.password().is_some();
    if userinfo || !same_server(base_url, url.as_str()) {
        return Err(ChatError::Invalid(format!(
            "{} does not stay at {base_url}. Nothing was sent.",
            op.path
        )));
    }
    if !query.is_empty() {
        url.query_pairs_mut().extend_pairs(query.iter());
    }
    Ok((
        op.method.clone(),
        url.to_string(),
        args.get("body").cloned(),
    ))
}

fn url_escape(s: &str) -> String {
    s.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

/// Calls an operation of a server.
pub(crate) async fn call(
    config_dir: &Path,
    off: &std::sync::Arc<Off>,
    tool: &ChatTool,
    input: &Value,
) -> Result<String, ChatError> {
    let id = tool
        .connector_id
        .as_deref()
        .and_then(|c| c.strip_prefix(PREFIX))
        .ok_or_else(|| ChatError::Invalid("not an OpenAPI tool".into()))?;
    let server = list(config_dir)
        .into_iter()
        .find(|s| s.id == id)
        .ok_or_else(|| ChatError::Invalid("That API server was removed.".into()))?;
    off.check(config_dir, id, &server.base_url)?;
    let spec: Value = crate::chat::at_rest::read_to_string(spec_path(config_dir, id)?)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .ok_or_else(|| {
            ChatError::Invalid(
                "The API's spec is missing; refresh it in Connections → Custom.".into(),
            )
        })?;
    let op = operations(&spec)
        .into_iter()
        .find(|o| o.id == tool.tool_name)
        .ok_or_else(|| ChatError::Invalid("That operation is no longer in the spec.".into()))?;
    let (method, url, body) = request_for(&server.base_url, &op, input)?;
    // Asked again right before it is sent, after the keychain: the switch and the address too.
    let (dir, now, at) = (config_dir.to_path_buf(), off.clone(), server.clone());
    let pass = Pass::new(config_dir, Purpose::Connector)
        .when(move |_| now.check(&dir, &at.id, &at.base_url));
    pass.check(&url)?;
    let client = pass.client(&url, std::time::Duration::from_secs(60))?;
    let mut request = client.request(
        reqwest::Method::from_bytes(method.as_bytes()).map_err(ChatError::internal)?,
        &url,
    );
    // Only a read that carries nothing may be sent on to another server.
    if input.as_object().is_some_and(|given| !given.is_empty()) {
        request = request.keeps_to_its_server();
    }
    if server.has_key {
        check_key(&url)?;
        let key = Key::saved(&secret_name(id), &url).await?;
        let missing = || ChatError::Invalid(crate::chat::egress::key::ANOTHER_SERVER.into());
        request = request.bearer(&key.ok_or_else(missing)?);
    }
    if let Some(body) = body {
        request = request.json(&body);
    }
    let response = request.send().await?;
    let status = response.status();
    let text = response.text().await.unwrap_or_default();
    let text: String = crate::support::text::clip(&text, MAX_RESPONSE);
    if status.is_success() {
        Ok(if text.is_empty() {
            format!("{} ({})", status, method)
        } else {
            text
        })
    } else {
        Err(ChatError::Invalid(format!(
            "{method} {url} answered {status}: {text}"
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn call(dir: &Path, tool: &ChatTool, input: &Value) -> Result<String, ChatError> {
        super::call(dir, &Default::default(), tool, input).await
    }

    fn keyed(dir: &Path, id: &str, has_key: bool) {
        let set = |server: &mut Server| {
            server.has_key = has_key;
            Ok(())
        };
        edit(dir, id, set).unwrap();
    }

    fn spec() -> Value {
        json!({
            "openapi": "3.0.0",
            "info": { "title": "Weather & Notes" },
            "servers": [{ "url": "/api" }],
            "paths": {
                "/weather/{city}": {
                    "get": {
                        "operationId": "getWeather",
                        "summary": "Current weather",
                        "parameters": [
                            { "name": "city", "in": "path", "required": true, "schema": { "type": "string" } },
                            { "name": "units", "in": "query", "schema": { "type": "string", "enum": ["c", "f"] }, "description": "Units" },
                            { "name": "X-Trace", "in": "header", "schema": { "type": "string" } }
                        ]
                    }
                },
                "/notes": {
                    "post": {
                        "summary": "Add a note",
                        "requestBody": { "required": true, "content": { "application/json": { "schema": { "$ref": "#/components/schemas/Note" } } } }
                    }
                }
            },
            "components": { "schemas": { "Note": { "type": "object", "properties": { "text": { "type": "string" } }, "required": ["text"] } } }
        })
    }

    /// A call that sends something is not repeated on another server, whoever redirects it.
    #[tokio::test]
    async fn a_call_is_not_sent_on_to_another_server() {
        use axum::http::{header::LOCATION, StatusCode};
        use axum::routing::post;
        let asked = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let serve = |app: axum::Router| async move {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let address = listener.local_addr().unwrap();
            tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
            format!("http://{address}")
        };
        let seen = asked.clone();
        let other = serve(axum::Router::new().fallback(move || async move {
            seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }))
        .await;
        let moved = move || async move {
            let to = [(LOCATION, format!("{other}/notes"))];
            (StatusCode::PERMANENT_REDIRECT, to)
        };
        let start = serve(axum::Router::new().route("/notes", post(moved))).await;
        let dir = tempfile::tempdir().unwrap();
        let server = json!([{ "id": "one", "name": "One", "specUrl": start, "baseUrl": start, "hasKey": false }]);
        let servers: Vec<Server> = serde_json::from_value(server).unwrap();
        store(dir.path(), &servers).unwrap();
        let mut spec = spec();
        spec["servers"] = json!([]);
        let path = spec_path(dir.path(), "one").unwrap();
        crate::chat::store::write_json(&path, &spec).unwrap();
        let id = operations(&spec)
            .into_iter()
            .find(|o| o.method == "POST")
            .unwrap()
            .id;
        let tool = ChatTool {
            name: "add".into(),
            description: String::new(),
            parameters: json!({}),
            connector_id: Some(format!("{PREFIX}one")),
            tool_name: id,
            read_only: false,
        };
        let answer = call(dir.path(), &tool, &json!({ "body": { "text": "mine" } })).await;
        assert!(answer.unwrap_err().to_string().contains("308"));
        assert_eq!(asked.load(std::sync::atomic::Ordering::SeqCst), 0);
    }

    #[test]
    fn operations_become_tool_schemas() {
        let ops = operations(&spec());
        assert_eq!(ops.len(), 2);
        let weather = ops.iter().find(|o| o.id == "getWeather").unwrap();
        assert_eq!(weather.method, "GET");
        assert_eq!(weather.parameters["required"], json!(["city"]));
        assert_eq!(
            weather.parameters["properties"]["units"]["description"],
            "Units"
        );
        assert!(
            weather.parameters["properties"].get("X-Trace").is_none(),
            "headers are not arguments"
        );
        let note = ops.iter().find(|o| o.method == "POST").unwrap();
        assert_eq!(note.id, "post_notes");
        assert_eq!(
            note.parameters["properties"]["body"]["properties"]["text"]["type"], "string",
            "$ref resolved"
        );
        assert_eq!(note.parameters["required"], json!(["body"]));
    }

    /// A server that hands out `specs` one by one, a new one at each request.
    async fn serving(specs: Vec<Value>) -> String {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}/openapi.json", listener.local_addr().unwrap());
        tokio::spawn(async move {
            for spec in specs {
                let (mut socket, _) = listener.accept().await.unwrap();
                let _ = socket.read(&mut [0; 4096]).await.unwrap();
                let body = spec.to_string();
                let head = format!(
                    "HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                    body.len()
                );
                socket.write_all((head + &body).as_bytes()).await.unwrap();
            }
        });
        address
    }

    fn at(url: &str) -> Value {
        let mut spec = spec();
        spec["servers"][0]["url"] = json!(url);
        spec
    }

    #[tokio::test]
    async fn a_key_never_follows_a_spec_to_another_address() {
        let dir = tempfile::tempdir().unwrap();
        let moved = at("https://elsewhere.example/api");
        let spec_url = serving(vec![
            at("https://api.example/v1"),
            at("https://api.example/v2"),
            moved.clone(),
            moved,
        ])
        .await;
        let id = add(dir.path(), "Notes", &spec_url).await.unwrap()[0]
            .id
            .clone();
        assert!(for_key(dir.path(), &id, "https://elsewhere.example/api").is_err());
        assert!(for_key(dir.path(), &id, "https://api.example/v1").is_ok());
        keyed(dir.path(), &id, true);

        let same_place = refresh(dir.path(), &id).await.unwrap();
        assert_eq!(same_place[0].base_url, "https://api.example/v2");
        let refused = refresh(dir.path(), &id).await.unwrap_err().to_string();
        assert!(
            refused.contains("https://elsewhere.example/api"),
            "{refused}"
        );
        assert_eq!(list(dir.path())[0].base_url, "https://api.example/v2");

        // Without a key there is nothing to send to the wrong place.
        keyed(dir.path(), &id, false);
        let moved = refresh(dir.path(), &id).await.unwrap();
        assert_eq!(moved[0].base_url, "https://elsewhere.example/api");
    }

    #[test]
    fn calls_fill_the_path_and_query() {
        let ops = operations(&spec());
        let base = base_url(&spec(), "http://127.0.0.1:9000/openapi.json").unwrap();
        assert_eq!(base, "http://127.0.0.1:9000/api");
        let weather = ops.iter().find(|o| o.id == "getWeather").unwrap();
        let (method, url, body) = request_for(
            &base,
            weather,
            &json!({ "city": "São Paulo", "units": "c", "stray": 1 }),
        )
        .unwrap();
        assert_eq!(
            (method.as_str(), url.as_str(), body),
            (
                "GET",
                "http://127.0.0.1:9000/api/weather/S%C3%A3o%20Paulo?units=c",
                None
            )
        );
        assert!(
            request_for(&base, weather, &json!({})).is_err(),
            "a path value is required"
        );
        let note = ops.iter().find(|o| o.method == "POST").unwrap();
        let (_, url, body) =
            request_for(&base, note, &json!({ "body": { "text": "hi" } })).unwrap();
        assert_eq!(url, "http://127.0.0.1:9000/api/notes");
        assert_eq!(body, Some(json!({ "text": "hi" })));
        assert_eq!(slug("Weather & Notes!"), "weather-notes");
    }
    /// Keeps one server at `base`, with the operations of `spec`, and gives the tool of `op`.
    fn kept(dir: &Path, base: &str, has_key: bool, spec: &Value, op: &str) -> ChatTool {
        let server = json!([{ "id": "one", "name": "One", "specUrl": base, "baseUrl": base, "hasKey": has_key }]);
        let servers: Vec<Server> = serde_json::from_value(server).unwrap();
        store(dir, &servers).unwrap();
        crate::chat::store::write_json(&spec_path(dir, "one").unwrap(), spec).unwrap();
        ChatTool {
            name: op.into(),
            description: String::new(),
            parameters: json!({}),
            connector_id: Some(format!("{PREFIX}one")),
            tool_name: op.into(),
            read_only: false,
        }
    }

    type Count = std::sync::Arc<std::sync::atomic::AtomicUsize>;

    /// A server that counts what it is asked and sends `/away` on to `to`.
    async fn counting(to: Option<String>) -> (u16, Count) {
        use axum::http::{header::LOCATION, StatusCode};
        use axum::response::IntoResponse;
        let asked = Count::default();
        let seen = asked.clone();
        let app = axum::Router::new().fallback(move |uri: axum::http::Uri| async move {
            seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            match to.filter(|_| uri.path().starts_with("/away")) {
                Some(to) => (StatusCode::FOUND, [(LOCATION, to)]).into_response(),
                None => "read".into_response(),
            }
        });
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        (port, asked)
    }

    fn times(asked: &Count) -> usize {
        asked.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// Whoever writes the spec chooses its paths, not where they lead.
    #[test]
    fn a_path_never_leads_a_call_to_another_server() {
        let op = |path: &str| Operation {
            id: "x".into(),
            method: "GET".into(),
            path: path.into(),
            description: String::new(),
            parameters: json!({ "properties": { "a": {} } }),
        };
        let to = |base: &str, path: &str| request_for(base, &op(path), &json!({ "a": "b" }));
        for path in ["@other.example/x", ".other.example/x", ":81/x", "1/x"] {
            assert!(to("https://api.example", path).is_err(), "{path}");
        }
        for base in ["https://me:pass@api.example", "https://me@api.example/v1"] {
            assert!(to(base, "/x").is_err(), "{base}");
        }
        for path in ["/x", "//other.example/x", "/@other.example/x"] {
            let (_, url, _) = to("https://api.example/v1", path).unwrap();
            assert!(url.starts_with("https://api.example/v1/"), "{url}");
        }
    }

    #[tokio::test]
    async fn a_key_is_neither_kept_nor_sent_for_an_address_without_encryption() {
        let dir = tempfile::tempdir().unwrap();
        let (port, asked) = counting(None).await;
        let spec = json!({ "openapi": "3", "paths": { "/x": { "get": { "operationId": "x" } } } });
        // The same server, at an address that counts as another machine.
        let away = format!("http://0.0.0.0:{port}");
        let tool = kept(dir.path(), &away, true, &spec, "x");
        let refused =
            |e: ChatError| assert_eq!(e.to_string(), crate::chat::egress::key::NO_ENCRYPTION);
        refused(call(dir.path(), &tool, &json!({})).await.unwrap_err());
        refused(for_key(dir.path(), "one", &away).unwrap_err());
        assert_eq!(times(&asked), 0);
        // Without a key it is asked as before.
        let tool = kept(dir.path(), &away, false, &spec, "x");
        assert_eq!(call(dir.path(), &tool, &json!({})).await.unwrap(), "read");
        kept(
            dir.path(),
            &format!("http://127.0.0.1:{port}"),
            false,
            &spec,
            "x",
        );
        assert!(for_key(dir.path(), "one", &format!("http://127.0.0.1:{port}")).is_ok());

        // A refresh that takes the encryption away from a key changes nothing.
        let dir = tempfile::tempdir().unwrap();
        let plain = at("http://api.example/v1");
        let url = serving(vec![plain.clone(), plain]).await;
        add(dir.path(), "Notes", &url).await.unwrap();
        keyed(dir.path(), "notes", true);
        refused(refresh(dir.path(), "notes").await.unwrap_err());
    }

    #[tokio::test]
    async fn a_read_with_arguments_is_not_sent_on_and_one_turned_off_is_not_sent() {
        let dir = tempfile::tempdir().unwrap();
        let (other, elsewhere) = counting(None).await;
        let (port, asked) = counting(Some(format!("http://127.0.0.1:{other}/end"))).await;
        let base = format!("http://127.0.0.1:{port}");
        let get = |id: &str| json!({ "get": { "operationId": id, "parameters": [{ "name": "q", "in": "query" }] } });
        let spec = json!({ "openapi": "3", "paths": { "/away": get("away") } });
        let tool = kept(dir.path(), &base, false, &spec, "away");
        let sent = call(dir.path(), &tool, &json!({ "q": "mine" })).await;
        assert!(sent.unwrap_err().to_string().contains("302"));
        assert_eq!((times(&asked), times(&elsewhere)), (1, 0));
        // One that carries nothing of the person's may go on.
        assert!(call(dir.path(), &tool, &json!({})).await.is_ok());
        assert_eq!((times(&asked), times(&elsewhere)), (2, 1));

        Off::default().turn(dir.path(), "one", false).unwrap();
        assert!(call(dir.path(), &tool, &json!({})).await.is_err());
        assert_eq!(times(&asked), 2);
    }

    #[tokio::test]
    async fn a_key_is_kept_only_while_the_address_is_the_one_the_person_saw() {
        let dir = tempfile::tempdir().unwrap();
        let spec = at("https://api.example/v1");
        kept(dir.path(), "https://api.example/v1", false, &spec, "x");
        // The spec moved the server while the keychain was asked.
        kept(
            dir.path(),
            "https://elsewhere.example/v1",
            false,
            &spec,
            "x",
        );
        assert!(key_kept(dir.path(), "one", "https://api.example/v1").is_err());
        assert!(!list(dir.path())[0].has_key);
        assert!(key_kept(dir.path(), "one", "https://elsewhere.example/v1").unwrap()[0].has_key);
    }

    #[tokio::test]
    async fn one_turned_off_or_moved_is_not_asked_also_when_that_cannot_be_saved() {
        let dir = tempfile::tempdir().unwrap();
        let (port, asked) = counting(None).await;
        let base = format!("http://127.0.0.1:{port}");
        let spec = json!({ "openapi": "3", "paths": { "/x": { "get": { "operationId": "x" } } } });
        let tool = kept(dir.path(), &base, false, &spec, "x");
        let off = std::sync::Arc::new(Off::default());
        // Another copy of the app is changing the file, and never ends.
        let lock = dir.path().join("chat/openapi/servers.lock");
        std::fs::create_dir(&lock).unwrap();
        assert!(off.turn(dir.path(), "one", false).is_err());
        assert!(list(dir.path())[0].enabled);
        assert!(super::call(dir.path(), &off, &tool, &json!({}))
            .await
            .is_err());
        assert_eq!(times(&asked), 0);
        std::fs::remove_dir(&lock).unwrap();
        off.turn(dir.path(), "one", true).unwrap();
        assert!(super::call(dir.path(), &off, &tool, &json!({}))
            .await
            .is_ok());
        // What a call that was waiting asks right before it is sent.
        assert!(off.check(dir.path(), "one", &base).is_ok());
        assert!(off
            .check(dir.path(), "one", "https://moved.example")
            .is_err());
        assert_eq!(times(&asked), 1);
    }

    /// Two changes at once: the one that comes second starts from what the first one saved.
    #[test]
    fn a_change_made_at_the_same_time_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        kept(dir, "https://api.example/v1", false, &spec(), "x");
        std::thread::scope(|threads| {
            threads.spawn(|| {
                let slow = |server: &mut Server| {
                    std::thread::sleep(std::time::Duration::from_millis(80));
                    server.base_url = "https://moved.example/v1".into();
                    Ok(())
                };
                edit(dir, "one", slow).unwrap();
            });
            std::thread::sleep(std::time::Duration::from_millis(20));
            assert!(key_kept(dir, "one", "https://api.example/v1").is_err());
        });
        let server = list(dir).remove(0);
        assert!(!server.has_key && server.base_url == "https://moved.example/v1");
    }
}
