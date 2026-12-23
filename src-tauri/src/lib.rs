mod about;
mod account;
mod app;
mod app_pages;
mod app_windows;
mod chat;
mod data_folder;
mod dialog;
mod dictation;
mod handlers;
pub mod inapp_browser;
mod main_window;
#[cfg(any(target_os = "macos", target_os = "linux", test))]
mod microphone;
#[cfg(target_os = "linux")]
mod pointer_lock;
mod quick_ask;
mod reporting;
mod reset;
mod schedules;
mod settings;
mod speech_service;
#[cfg(target_os = "macos")]
mod subframe_navigation;
mod support;
mod tools;
mod tray;
#[cfg(target_os = "macos")]
mod unhandled_keys;
mod updater;
mod webview;

// Linked before any code calls it, so the app's `typescript` feature can declare the artifact
// envelope for the window; the storage engine change will be its first real user.
use cortex_artifacts as _;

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
