mod account;
mod app;
mod chat;
mod dialog;
mod dictation;
mod feature_flags;
mod handlers;
pub mod inapp_browser;
mod main_window;
#[cfg(any(target_os = "macos", target_os = "linux", test))]
mod microphone;
mod notifications;
mod quick_ask;
mod rename_migration;
mod reporting;
mod reset;
mod schedules;
mod settings;
#[cfg(target_os = "macos")]
mod subframe_navigation;
mod support;
mod theme;
mod tools;
mod tray;
#[cfg(target_os = "macos")]
mod unhandled_keys;
mod updater;
mod webview;

#[doc(hidden)]
pub use tools::connectors::mcp::{
    CustomHeader, HttpAuth, McpConnector, McpServerConfig, McpTransport, NoToolCache,
};

#[doc(hidden)]
pub use tools::{
    auth::{keychain_secrets, CredentialState, Readiness, SecretStore, Secrets},
    error::ToolError,
    registry::{Connector, Session},
};

#[doc(hidden)]
pub use account::AccountId;

pub use app::run;
