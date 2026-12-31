//! Email through any IMAP/SMTP server: a self-hosted one, a provider's, or Proton Mail Bridge
//! on this machine.

use super::super::auth::{
    keychain_secrets, AuthMechanism, CredentialState, EmailAccountInfo, Interactive, Readiness,
    Secrets, Stored,
};
use super::super::connector_state::ToolPolicy;
use super::super::error::{AuthError, ToolError};
use super::super::icons::bundled_icon_data_uri;
use super::super::registry::{
    Connector, ConnectorDescriptor, Credentialed, Switch, ToolDefinition,
};
use crate::account::AccountId;
use crate::chat::egress::{Guarded, Pass};
use async_imap::types::Fetch;
use async_trait::async_trait;
use futures::TryStreamExt;
use log::warn;
use serde_json::{json, Value};
use std::sync::RwLock;
use std::time::Duration;
use tauri::AppHandle;
use tokio::time::timeout;
use tokio_rustls::client::TlsStream;

mod config;
mod message;
mod schema;
mod transport;

use config::{validate_config, BoundPassword, SetupInput};
use message::{
    build_outgoing_message, build_search_query, full_message, limit_arg, message_summary,
    read_format_arg, recent_days_arg, recent_since_query, string_arg,
};
use schema::{list_schema, read_schema, search_schema, send_schema, tool};
use transport::{connect_imap, connect_smtp, describe_connection_error, security_name};

pub use config::{AccountConfigFile, ConfigFile, EmailConfig};

/// The connector's id, and with it the keychain entry, the settings file and the tool names.
const CONNECTOR_ID: &str = "email";
pub(super) const SECRET_NAME: &str = "email:password";
/// The host when none is given: this machine, where a local bridge such as Proton Mail Bridge
/// listens.
const BRIDGE_HOST: &str = "127.0.0.1";
/// Said when the servers or the username changed and no password was typed.
const NEW_PLACE: &str = "Enter the password again: the server or the username changed.";
const IO_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_MESSAGES: usize = 50;
const DEFAULT_MESSAGES: usize = 20;
const DEFAULT_RECENT_DAYS: u64 = 30;
const MAX_RECENT_DAYS: u64 = 365;
const MAX_MESSAGE_BYTES: usize = 1024 * 1024;
const MAX_BODY_CHARS: usize = 100_000;
const MAX_HTML_CHARS: usize = 250_000;

type ImapSession = async_imap::Session<TlsStream<Guarded>>;

pub struct EmailConnector {
    secrets: Secrets,
    storage: Box<dyn ConfigFile>,
    config: RwLock<Option<EmailConfig>>,
    credentials: RwLock<CredentialState>,
    switch: Switch,
}

impl EmailConnector {
    pub fn new(
        storage: Box<dyn ConfigFile>,
        secrets: Secrets,
        credentials: CredentialState,
    ) -> Self {
        let config = storage
            .load()
            .map_err(|e| warn!("failed to load the email settings: {e}"))
            .ok()
            .flatten();
        Self {
            secrets,
            storage,
            config: RwLock::new(config),
            credentials: RwLock::new(credentials),
            switch: Switch::default(),
        }
    }

    /// Probes the keychain once, which is what keeps [`Connector::readiness`] synchronous.
    pub async fn from_account(app_handle: AppHandle, account: AccountId) -> Self {
        let secrets = keychain_secrets(account.clone());
        let credentials = CredentialState::of(secrets.load(SECRET_NAME).await);
        Self::new(
            Box::new(AccountConfigFile {
                app_handle,
                account,
            }),
            secrets,
            credentials,
        )
    }

    fn credentials(&self) -> CredentialState {
        *self
            .credentials
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn set_credentials(&self, state: CredentialState) {
        *self
            .credentials
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = state;
    }

    fn current_config(&self) -> Result<EmailConfig, ToolError> {
        self.config
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
            .ok_or(ToolError::NotAuthenticated)
    }

    async fn password_for(&self, config: &EmailConfig) -> Result<String, ToolError> {
        self.saved_password(config)
            .await
            .map_err(ToolError::ExecutionFailed)
            .and_then(|password| {
                // Turned off while the keychain was asked, no server is.
                self.switch.check()?;
                password.ok_or(ToolError::NotAuthenticated)
            })
    }

    /// The saved password, when it was given for what `config` signs in to: the settings are in a
    /// file of their own, which may hold others. One that an earlier version saved alone is taken
    /// to be for `config`, and is from then on.
    async fn saved_password(&self, config: &EmailConfig) -> Result<Option<String>, String> {
        let Some(saved) = self.secrets.load(SECRET_NAME).await? else {
            return Ok(None);
        };
        match BoundPassword::read(&saved) {
            Some(Ok(bound)) if bound.place == config.place() => Ok(Some(bound.password)),
            Some(_) => Err(NEW_PLACE.into()),
            None => {
                let bound = BoundPassword::new(config, &saved).written();
                if let Err(e) = self.secrets.store(SECRET_NAME, &bound).await {
                    warn!("could not keep what the email password is for: {e}");
                }
                Ok(Some(saved))
            }
        }
    }

    /// Proves the stored settings still reach the server, without changing them.
    async fn verify_stored(&self) -> Result<Stored, AuthError> {
        let config = self
            .config
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
            .ok_or(AuthError::RequiresSetup)?;
        let loaded = self.secrets.load(SECRET_NAME).await;
        self.set_credentials(CredentialState::of(loaded.clone()));
        match loaded {
            Ok(Some(password)) if !password.is_empty() => {}
            Ok(_) => return Err(AuthError::RequiresSetup),
            Err(_) => {
                return Err(AuthError::Failed(
                    "secure storage is unavailable, so the stored email password could not be read"
                        .into(),
                ))
            }
        }
        let password = self
            .saved_password(&config)
            .await
            .map_err(AuthError::Failed)?
            .ok_or(AuthError::RequiresSetup)?;
        Self::validate_credentials(&config, &password)
            .await
            .map_err(AuthError::Failed)?;
        Ok(Stored::Nothing)
    }

    /// Asked before each command to the servers, also in the middle of a call.
    fn pass(&self) -> Pass {
        super::pass(&self.switch)
    }

    /// Why a call to the server at `host` failed: that it was turned off, or Private on, meanwhile,
    /// when it was.
    fn explained(&self, host: Option<String>, error: ToolError) -> ToolError {
        let private = || self.pass().check(&host?).err();
        match (self.switch.check(), private()) {
            (Err(off), _) => off,
            (_, Some(why)) => ToolError::AccessDenied(why.to_string()),
            _ => error,
        }
    }

    /// Asked for by the person, so also while the connector is off: only Private refuses it.
    async fn validate_credentials(config: &EmailConfig, password: &str) -> Result<(), String> {
        let pass = &super::pass(&Switch::default());
        let mut session = connect_imap(pass, config, password).await?;
        timeout(IO_TIMEOUT, session.noop())
            .await
            .map_err(|_| "IMAP validation timed out".to_string())?
            .map_err(|e| describe_connection_error("IMAP", &e.to_string()))?;
        let _ = timeout(IO_TIMEOUT, session.logout()).await;

        let mut smtp = connect_smtp(pass, config, password).await?;
        let available = timeout(IO_TIMEOUT, smtp.test_connected())
            .await
            .map_err(|_| "SMTP validation timed out".to_string())?;
        if !available {
            return Err("SMTP connection did not respond successfully".into());
        }
        let _ = timeout(IO_TIMEOUT, smtp.abort()).await;
        Ok(())
    }

    async fn with_session(&self) -> Result<ImapSession, ToolError> {
        let config = self.current_config()?;
        let password = self.password_for(&config).await?;
        connect_imap(&self.pass(), &config, &password)
            .await
            .map_err(ToolError::Unreachable)
    }

    async fn message_uids(
        &self,
        mailbox: &str,
        query: &str,
        limit: usize,
    ) -> Result<(ImapSession, Vec<u32>), ToolError> {
        let mut session = self.with_session().await?;
        timeout(IO_TIMEOUT, session.select(mailbox))
            .await
            .map_err(|_| ToolError::ExecutionFailed("selecting mailbox timed out".into()))?
            .map_err(|e| ToolError::ExecutionFailed(format!("could not select mailbox: {e}")))?;
        let found = timeout(IO_TIMEOUT, session.uid_search(query))
            .await
            .map_err(|_| ToolError::ExecutionFailed("mail search timed out".into()))?
            .map_err(|e| ToolError::ExecutionFailed(format!("mail search failed: {e}")))?;
        let mut uids: Vec<u32> = found.into_iter().collect();
        uids.sort_unstable_by(|a, b| b.cmp(a));
        uids.truncate(limit);
        Ok((session, uids))
    }

    async fn fetch_summaries(
        mut session: ImapSession,
        mailbox: &str,
        uids: &[u32],
    ) -> Result<Value, ToolError> {
        if uids.is_empty() {
            let _ = timeout(IO_TIMEOUT, session.logout()).await;
            return Ok(json!({ "mailbox": mailbox, "messages": [] }));
        }
        let uid_set = uids
            .iter()
            .map(u32::to_string)
            .collect::<Vec<_>>()
            .join(",");
        let stream = timeout(
            IO_TIMEOUT,
            session.uid_fetch(
                uid_set,
                "(UID FLAGS RFC822.SIZE INTERNALDATE BODY.PEEK[HEADER])",
            ),
        )
        .await
        .map_err(|_| ToolError::ExecutionFailed("fetching message headers timed out".into()))?
        .map_err(|e| ToolError::ExecutionFailed(format!("fetching message headers failed: {e}")))?;
        let fetches: Vec<Fetch> = timeout(IO_TIMEOUT, stream.try_collect())
            .await
            .map_err(|_| ToolError::ExecutionFailed("reading message headers timed out".into()))?
            .map_err(|e| {
                ToolError::ExecutionFailed(format!("reading message headers failed: {e}"))
            })?;
        let mut messages = fetches
            .iter()
            .filter_map(message_summary)
            .collect::<Vec<_>>();
        messages.sort_by(|(a_time, a), (b_time, b)| {
            b_time.cmp(a_time).then_with(|| {
                b.get("uid")
                    .and_then(Value::as_u64)
                    .cmp(&a.get("uid").and_then(Value::as_u64))
            })
        });
        let messages = messages
            .into_iter()
            .map(|(_, message)| message)
            .collect::<Vec<_>>();
        let _ = timeout(IO_TIMEOUT, session.logout()).await;
        Ok(json!({ "mailbox": mailbox, "messages": messages }))
    }

    async fn list_messages(&self, input: Value) -> Result<Value, ToolError> {
        let mailbox = string_arg(&input, "mailbox").unwrap_or("INBOX");
        let limit = limit_arg(&input)?;
        let days = recent_days_arg(&input)?;
        let query = recent_since_query(days);
        let (session, uids) = self.message_uids(mailbox, &query, limit).await?;
        Self::fetch_summaries(session, mailbox, &uids).await
    }

    async fn search_messages(&self, input: Value) -> Result<Value, ToolError> {
        let mailbox = string_arg(&input, "mailbox").unwrap_or("INBOX");
        let limit = limit_arg(&input)?;
        let query = build_search_query(&input)?;
        let (session, uids) = self.message_uids(mailbox, &query, limit).await?;
        Self::fetch_summaries(session, mailbox, &uids).await
    }

    async fn read_message(&self, input: Value) -> Result<Value, ToolError> {
        let mailbox = string_arg(&input, "mailbox").unwrap_or("INBOX");
        let format = read_format_arg(&input)?;
        let uid = input
            .get("uid")
            .and_then(Value::as_u64)
            .filter(|uid| *uid > 0 && *uid <= u32::MAX as u64)
            .ok_or_else(|| ToolError::InvalidInput("uid must be a positive integer".into()))?;
        let mut session = self.with_session().await?;
        timeout(IO_TIMEOUT, session.select(mailbox))
            .await
            .map_err(|_| ToolError::ExecutionFailed("selecting mailbox timed out".into()))?
            .map_err(|e| ToolError::ExecutionFailed(format!("could not select mailbox: {e}")))?;
        let query =
            format!("(UID FLAGS RFC822.SIZE INTERNALDATE BODY.PEEK[]<0.{MAX_MESSAGE_BYTES}>)");
        let stream = timeout(IO_TIMEOUT, session.uid_fetch(uid.to_string(), query))
            .await
            .map_err(|_| ToolError::ExecutionFailed("reading message timed out".into()))?
            .map_err(|e| ToolError::ExecutionFailed(format!("reading message failed: {e}")))?;
        let fetches: Vec<Fetch> = timeout(IO_TIMEOUT, stream.try_collect())
            .await
            .map_err(|_| ToolError::ExecutionFailed("reading message timed out".into()))?
            .map_err(|e| ToolError::ExecutionFailed(format!("reading message failed: {e}")))?;
        let fetch = fetches.first();
        let result = fetch
            .and_then(|fetch| full_message(fetch, format))
            .ok_or_else(|| {
                let oversized = fetch
                    .and_then(Fetch::body)
                    .is_some_and(|body| body.len() >= MAX_MESSAGE_BYTES);
                if oversized {
                    ToolError::ExecutionFailed(format!(
                        "message is larger than {MAX_MESSAGE_BYTES} bytes and the retrieved part could not be parsed"
                    ))
                } else {
                    ToolError::ExecutionFailed("message not found or could not be parsed".into())
                }
            });
        let _ = timeout(IO_TIMEOUT, session.logout()).await;
        result
    }

    async fn send_email(&self, input: Value) -> Result<Value, ToolError> {
        let config = self.current_config()?;
        let password = self.password_for(&config).await?;
        let message = build_outgoing_message(config.sender(), &input)?;
        let mut smtp = connect_smtp(&self.pass(), &config, &password)
            .await
            .map_err(ToolError::Unreachable)?;
        let text = message.formatted();
        let sending = smtp.send(message.envelope(), &text);
        let response = timeout(IO_TIMEOUT, sending)
            .await
            .map_err(|_| ToolError::ExecutionFailed("sending email timed out".into()))?
            .map_err(|e| {
                ToolError::Unreachable(describe_connection_error("SMTP", &e.to_string()))
            })?;
        let _ = timeout(IO_TIMEOUT, smtp.abort()).await;
        Ok(json!({ "sent": response.is_positive() }))
    }
}

#[async_trait]
impl Connector for EmailConnector {
    fn id(&self) -> &str {
        CONNECTOR_ID
    }

    fn switch(&self) -> Option<&Switch> {
        Some(&self.switch)
    }

    fn descriptor(&self) -> ConnectorDescriptor {
        ConnectorDescriptor {
            id: CONNECTOR_ID.into(),
            display_name: "Email".into(),
            description: None,
            version: "1.0.0".into(),
            icon: bundled_icon_data_uri(CONNECTOR_ID),
            auth: AuthMechanism::Email {
                config: self
                    .config
                    .read()
                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                    .as_ref()
                    .map(|config| EmailAccountInfo {
                        imap_host: config.imap_host.clone(),
                        imap_port: config.imap_port,
                        smtp_host: config.smtp_host.clone(),
                        smtp_port: config.smtp_port,
                        username: config.username.clone(),
                        address: config.address.clone(),
                        imap_security: security_name(config.imap_security).into(),
                        smtp_security: security_name(config.smtp_security).into(),
                    }),
            },
        }
    }

    fn readiness(&self) -> Readiness {
        let has_config = self
            .config
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .is_some();
        if !has_config {
            return Readiness::blocked("Not connected");
        }
        match self.credentials().blocked_reason() {
            Some(reason) => Readiness::blocked(reason),
            None => Readiness::Ready,
        }
    }

    fn tools(&self) -> Vec<ToolDefinition> {
        vec![
            tool(
                "list_messages",
                "List messages",
                "List recently received messages in a mailbox, newest first. Defaults to the last 30 days.",
                list_schema(),
            ),
            tool(
                "search_messages",
                "Search messages",
                "Search messages using structured IMAP filters.",
                search_schema(),
            ),
            tool(
                "read_message",
                "Read message",
                "Read one message by mailbox and UID as plain text, HTML, or both.",
                read_schema(),
            ),
            ToolDefinition {
                policy: ToolPolicy::Ask,
                read_only: Some(false),
                ..tool(
                    "send_email",
                    "Send email",
                    "Send a plain-text email, optionally with an HTML alternative, through the account's SMTP server.",
                    send_schema(),
                )
            },
        ]
    }

    async fn invoke(&self, tool_name: &str, input: Value) -> Result<Value, ToolError> {
        let done = match tool_name {
            "list_messages" => self.list_messages(input).await,
            "search_messages" => self.search_messages(input).await,
            "read_message" => self.read_message(input).await,
            "send_email" => self.send_email(input).await,
            _ => Err(ToolError::UnknownTool(tool_name.into())),
        };
        done.map_err(|error| {
            let config = self.current_config().ok();
            let host = config.map(|c| match tool_name {
                "send_email" => c.smtp_host,
                _ => c.imap_host,
            });
            self.explained(host, error)
        })
    }

    fn as_credentialed(&self) -> Option<&dyn Credentialed> {
        Some(self)
    }
}

#[async_trait]
impl Credentialed for EmailConnector {
    async fn authenticate(
        &self,
        input: Option<Value>,
        _mode: Interactive,
    ) -> Result<Stored, AuthError> {
        let Some(input) = input else {
            return self.verify_stored().await;
        };
        let setup: SetupInput = serde_json::from_value(input)
            .map_err(|e| AuthError::Failed(format!("invalid email settings: {e}")))?;
        let config = setup.config();
        validate_config(&config).map_err(AuthError::Failed)?;
        let previous = self
            .config
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone();
        let password = if setup.password.is_empty() {
            // The saved password was given for one account on one pair of servers. Testing it
            // anywhere else would hand it to whoever runs that server.
            if !previous.as_ref().is_some_and(|p| p.signs_in_as(&config)) {
                return Err(AuthError::Failed(NEW_PLACE.into()));
            }
            self.saved_password(&config)
                .await
                .map_err(AuthError::Failed)?
                .ok_or_else(|| AuthError::Failed("password is required".into()))?
        } else {
            setup.password.clone()
        };
        Self::validate_credentials(&config, &password)
            .await
            .map_err(AuthError::Failed)?;
        self.storage.save(&config).map_err(AuthError::Failed)?;
        let wrote = if setup.password.is_empty() {
            Stored::Nothing
        } else {
            let bound = BoundPassword::new(&config, &setup.password).written();
            if let Err(e) = self.secrets.store(SECRET_NAME, &bound).await {
                // The old password stays, so the old servers do too.
                let back = match &previous {
                    Some(previous) => self.storage.save(previous),
                    None => self.storage.delete(),
                };
                if let Err(e) = back {
                    warn!("could not put the previous email settings back: {e}");
                }
                return Err(AuthError::Failed(e));
            }
            Stored::Something
        };
        *self
            .config
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(config);
        self.set_credentials(CredentialState::Present);
        Ok(wrote)
    }

    async fn forget(&self) -> Result<(), String> {
        self.secrets.delete(SECRET_NAME).await?;
        self.storage.delete()?;
        *self
            .config
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
        self.set_credentials(CredentialState::Absent);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
pub(crate) use tests::without_account;
