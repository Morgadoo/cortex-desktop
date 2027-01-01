//! The mail server settings and the per-account file that keeps them.

use super::BRIDGE_HOST;
use crate::account::AccountId;
use crate::reporting::config_failure;
use crate::support::error::StoreError;
use crate::support::settings_file::{self, Storage};
use rustls::pki_types::ServerName;
use serde::{Deserialize, Serialize};
use std::net::IpAddr;
use std::path::PathBuf;
use tauri::AppHandle;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectionSecurity {
    StartTls,
    Tls,
}

/// Where the account's server is and how to sign in to it. Never carries the password.
///
/// Both hosts default to this machine (`127.0.0.1`), where a local bridge such as Proton Mail
/// Bridge listens.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EmailConfig {
    #[serde(default = "bridge_host")]
    pub imap_host: String,
    pub imap_port: u16,
    #[serde(default = "bridge_host")]
    pub smtp_host: String,
    pub smtp_port: u16,
    pub username: String,
    /// The sender address, when the username is not one (common on self-hosted servers).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
    pub imap_security: ConnectionSecurity,
    pub smtp_security: ConnectionSecurity,
}

impl EmailConfig {
    /// The servers, how they are signed in to and as whom: what a saved password was given for.
    pub(super) fn place(&self) -> Place {
        (
            (self.imap_host.to_ascii_lowercase(), self.imap_port),
            (self.smtp_host.to_ascii_lowercase(), self.smtp_port),
            (self.imap_security, self.smtp_security),
            self.username.clone(),
        )
    }

    /// Whether `other` signs in to the same place.
    pub(super) fn signs_in_as(&self, other: &Self) -> bool {
        self.place() == other.place()
    }

    /// The address mail is sent from.
    pub fn sender(&self) -> &str {
        self.address.as_deref().unwrap_or(&self.username)
    }
}

pub(super) type Place = (
    (String, u16),
    (String, u16),
    (ConnectionSecurity, ConnectionSecurity),
    String,
);

/// The password as the keychain has it, with what it was given for.
#[derive(Serialize, Deserialize)]
pub(super) struct BoundPassword {
    pub(super) place: Place,
    pub(super) password: String,
}

/// Tells a [`BoundPassword`] from a password saved alone.
const BOUND: &str = "cortex-email-v2:";

impl BoundPassword {
    pub(super) fn new(config: &EmailConfig, password: &str) -> Self {
        Self {
            place: config.place(),
            password: password.into(),
        }
    }

    /// `None` for a password saved alone.
    pub(super) fn read(saved: &str) -> Option<serde_json::Result<Self>> {
        saved.strip_prefix(BOUND).map(serde_json::from_str)
    }

    pub(super) fn written(&self) -> String {
        format!("{BOUND}{}", serde_json::json!(self))
    }
}

fn bridge_host() -> String {
    BRIDGE_HOST.into()
}

#[derive(Debug, Deserialize)]
pub(super) struct SetupInput {
    #[serde(default = "bridge_host")]
    pub(super) imap_host: String,
    pub(super) imap_port: u16,
    #[serde(default = "bridge_host")]
    pub(super) smtp_host: String,
    pub(super) smtp_port: u16,
    pub(super) username: String,
    #[serde(default)]
    pub(super) address: Option<String>,
    #[serde(default)]
    pub(super) password: String,
    pub(super) imap_security: ConnectionSecurity,
    pub(super) smtp_security: ConnectionSecurity,
}

impl SetupInput {
    /// The settings to keep, trimmed; a blank sender address means the username.
    pub(super) fn config(&self) -> EmailConfig {
        EmailConfig {
            imap_host: self.imap_host.trim().to_string(),
            imap_port: self.imap_port,
            smtp_host: self.smtp_host.trim().to_string(),
            smtp_port: self.smtp_port,
            username: self.username.trim().to_string(),
            address: self
                .address
                .as_deref()
                .map(str::trim)
                .filter(|a| !a.is_empty())
                .map(String::from),
            imap_security: self.imap_security,
            smtp_security: self.smtp_security,
        }
    }
}

/// Where the connection settings are kept between launches.
pub trait ConfigFile: Send + Sync {
    fn load(&self) -> Result<Option<EmailConfig>, String>;
    fn save(&self, config: &EmailConfig) -> Result<(), String>;
    fn delete(&self) -> Result<(), String>;
}

pub struct AccountConfigFile {
    pub(super) app_handle: AppHandle,
    pub(super) account: AccountId,
}

impl ConfigFile for AccountConfigFile {
    fn load(&self) -> Result<Option<EmailConfig>, String> {
        load_config(&self.app_handle, &self.account)
    }

    fn save(&self, config: &EmailConfig) -> Result<(), String> {
        save_config(&self.app_handle, &self.account, config)
    }

    fn delete(&self) -> Result<(), String> {
        let path = config_path(&self.app_handle, &self.account)?;
        match std::fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e.to_string()),
        }
    }
}

pub(super) fn validate_config(config: &EmailConfig) -> Result<(), String> {
    if config.username.is_empty() {
        return Err("username is required".into());
    }
    if config.imap_port == 0 || config.smtp_port == 0 {
        return Err("IMAP and SMTP ports must be between 1 and 65535".into());
    }
    validate_host("IMAP", &config.imap_host)?;
    validate_host("SMTP", &config.smtp_host)?;
    if let Some(address) = &config.address {
        address
            .parse::<lettre::Address>()
            .map_err(|e| format!("sender address is not a valid email address: {e}"))?;
    }
    Ok(())
}

/// A bare host name or IP address: no scheme, port or path, which go in their own fields.
fn validate_host(service: &str, host: &str) -> Result<(), String> {
    if host.is_empty() {
        return Err(format!("{service} server is required"));
    }
    if host.len() > 253 || ServerName::try_from(host).is_err() {
        return Err(format!(
            "{service} server must be a host name or IP address, without a scheme or port"
        ));
    }
    Ok(())
}

/// Whether `host` is this machine, written as an IP address. Only such a host may present a
/// certificate the system does not trust (Proton Mail Bridge's is self-signed): the connection
/// never leaves the machine. A name such as `localhost` is resolved, so it does not count.
pub(super) fn is_loopback(host: &str) -> bool {
    host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

pub(super) fn config_path(app_handle: &AppHandle, account: &AccountId) -> Result<PathBuf, String> {
    crate::settings::account_config_dir(app_handle, account).map(|dir| dir.join("email.json"))
}

pub(super) fn load_config(
    app_handle: &AppHandle,
    account: &AccountId,
) -> Result<Option<EmailConfig>, String> {
    let path = config_path(app_handle, account)?;
    let Some(config): Option<EmailConfig> = settings_file::read_json(&path, Storage::Plain)
        .inspect_err(|e| {
            if matches!(e, StoreError::Parse { .. }) {
                config_failure("Mail configuration load failed");
            }
        })?
    else {
        return Ok(None);
    };
    validate_config(&config).inspect_err(|_| config_failure("Mail configuration load failed"))?;
    Ok(Some(config))
}

pub(super) fn save_config(
    app_handle: &AppHandle,
    account: &AccountId,
    config: &EmailConfig,
) -> Result<(), String> {
    let path = config_path(app_handle, account)?;
    settings_file::write_json(&path, Storage::Plain, config)
        .inspect_err(|e| {
            if matches!(e, StoreError::Encode { .. }) {
                config_failure("Mail configuration save failed");
            }
        })
        .map_err(String::from)
}
