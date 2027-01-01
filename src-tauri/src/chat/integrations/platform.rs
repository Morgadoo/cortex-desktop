//! What the chat platforms (Slack, Discord, Telegram) share: one connection at a time, kept up
//! while the platform is turned on, and who may talk to the assistant through it.
//!
//! Each platform keeps what is its own: the wire protocol, the shape of its messages, and its
//! saved settings (whose formats are users' files and differ between platforms).

use std::future::Future;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use tauri::AppHandle;

use crate::chat::artifact_gate::Ask;
use crate::chat::egress::{self, Pass, Purpose};
use crate::chat::error::ChatError;

/// Allows one connection loop per platform. A platform is one account's bot, so the process holds
/// at most one connection to it; starting again while one runs does nothing.
pub struct OneAtATime(AtomicBool);

impl OneAtATime {
    pub const fn new() -> Self {
        Self(AtomicBool::new(false))
    }

    /// The right to run, or `None` while a loop already runs. Released when the claim drops.
    pub(crate) fn claim(&'static self) -> Option<Claim> {
        (!self.0.swap(true, Ordering::SeqCst)).then_some(Claim(&self.0))
    }
}

pub struct Claim(&'static AtomicBool);

impl Drop for Claim {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

/// When something may be sent to the platform `name`: by Private, and while `on` says that the user
/// has it on.
pub(in crate::chat::integrations) fn pass(
    config_dir: &Path,
    name: &'static str,
    on: fn(&Path) -> bool,
) -> Pass {
    let dir = config_dir.to_path_buf();
    Pass::new(config_dir, Purpose::Messaging).when(move |_| match on(&dir) {
        true => Ok(()),
        false => Err(ChatError::Invalid(format!("{name} is turned off."))),
    })
}

/// What a person who wrote to the assistant is told, and whether it stays on this computer.
pub(in crate::chat::integrations) struct Reply {
    pub text: String,
    pub stays: Ask,
}

impl From<String> for Reply {
    fn from(text: String) -> Self {
        let stays = Ask::new(|| false);
        Reply { text, stays }
    }
}

impl Reply {
    /// Gives it to `send`. When it stays here, or comes to while it is sent, the person is told where
    /// to read it instead.
    pub(in crate::chat::integrations) async fn deliver<Fut: Future<Output = ()>>(
        self,
        config_dir: &Path,
        send: impl Fn(String) -> Fut,
    ) {
        if !self.stays.stays() {
            egress::only_while(self.stays.open(), send(self.text)).await;
        }
        if self.stays.stays() {
            let ui_text = crate::chat::ui_language::shown_text(config_dir);
            send(ui_text("Cortex sends no more of this answer here, because it is confidential. Open the chat in Cortex to read it.")).await;
        }
    }
}

/// A platform reached through a long-lived connection that it closes now and then.
#[async_trait::async_trait]
pub trait Connection: 'static {
    /// The name in the log.
    const NAME: &'static str;
    type Credentials: Send + Sync;

    /// Whether the user has turned it on.
    fn enabled(config_dir: &Path) -> bool;
    /// The saved tokens, or `None` when there are none (the loop then stops).
    async fn credentials() -> Option<Self::Credentials>;
    /// One connection, until the platform closes it or it fails.
    async fn session(
        app: &AppHandle,
        config_dir: &Path,
        credentials: &Self::Credentials,
    ) -> Result<(), String>;
}

/// Connects while the platform is on, reconnecting after a pause whenever a session ends.
pub(in crate::chat::integrations) fn keep_connected<P: Connection>(
    app: &AppHandle,
    running: &'static OneAtATime,
) {
    let Some(claim) = running.claim() else {
        return;
    };
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let _claim = claim;
        while let Ok(config_dir) = crate::settings::get_config_dir(&app) {
            if !P::enabled(&config_dir) {
                break;
            }
            let Some(credentials) = P::credentials().await else {
                break;
            };
            if let Err(e) = P::session(&app, &config_dir, &credentials).await {
                log::warn!("{}: {e}", P::NAME);
            }
            // Platforms ask clients to reconnect from time to time; a failure waits a little first.
            tokio::time::sleep(Duration::from_secs(5)).await;
        }
    });
}

/// Who wrote a message, as far as answering goes.
#[derive(Debug, PartialEq)]
pub enum Gate<'a> {
    /// The pairing command with the right code: pair the sender.
    Pair,
    /// The pairing command with a wrong code, or while pairing is closed.
    WrongCode,
    /// Someone who is not paired.
    Stranger,
    /// A paired user, and what they wrote.
    Owner(&'a str),
}

/// Sorts a message: `pair_command` followed by `pairing_code` pairs the sender; only paired users
/// get answers.
pub(in crate::chat::integrations) fn gate<'a, U: PartialEq>(
    text: &'a str,
    pair_command: &str,
    pairing_code: Option<&str>,
    paired: &[U],
    user: &U,
) -> Gate<'a> {
    if let Some(code) = text.strip_prefix(pair_command).map(str::trim) {
        return match pairing_code {
            Some(expected) if expected == code => Gate::Pair,
            _ => Gate::WrongCode,
        };
    }
    if !paired.contains(user) {
        return Gate::Stranger;
    }
    Gate::Owner(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_right_code_pairs_and_only_paired_users_are_answered() {
        let paired = ["u1".to_string()];
        let me = "u1".to_string();
        let other = "u2".to_string();
        assert_eq!(
            gate("pair 123", "pair", Some("123"), &paired, &other),
            Gate::Pair
        );
        assert_eq!(
            gate("pair 999", "pair", Some("123"), &paired, &other),
            Gate::WrongCode
        );
        assert_eq!(
            gate("pair 123", "pair", None, &paired, &other),
            Gate::WrongCode
        );
        assert_eq!(
            gate("hello", "pair", Some("123"), &paired, &other),
            Gate::Stranger
        );
        assert_eq!(
            gate("hello", "pair", None, &paired, &me),
            Gate::Owner("hello")
        );
        assert_eq!(
            gate("/pair 7", "/pair", Some("7"), &[1_i64], &2),
            Gate::Pair
        );
    }

    /// The switch of each platform, also for what is said over a connection that is open.
    #[tokio::test]
    async fn a_platform_that_was_turned_off_is_sent_nothing_more() {
        use crate::chat::egress::send::tests::{listener, open, say};
        use crate::chat::integrations::{discord, slack};
        type Turn = fn(&Path, bool);
        type Platform = (fn(&Path) -> Pass, Turn, &'static str);
        let platforms: [Platform; 2] = [
            (
                slack::pass,
                |dir, enabled| {
                    let settings = slack::Settings {
                        enabled,
                        ..Default::default()
                    };
                    slack::save(dir, &settings).unwrap()
                },
                "Slack is turned off.",
            ),
            (
                discord::pass,
                |dir, enabled| {
                    let settings = discord::Settings {
                        enabled,
                        ..Default::default()
                    };
                    discord::save(dir, &settings).unwrap()
                },
                "Discord is turned off.",
            ),
        ];
        for (pass, turn, off) in platforms {
            let dir = tempfile::tempdir().unwrap();
            let (port, got) = listener().await;
            turn(dir.path(), true);
            let mut socket = open(&pass(dir.path()), port).await;
            say(&mut socket, "on").await.unwrap();
            turn(dir.path(), false);
            assert_eq!(say(&mut socket, "off").await, Err(off.to_string()));
            assert_eq!(*got.lock().unwrap(), ["on"]);
        }
    }

    #[test]
    fn one_loop_at_a_time() {
        static RUNNING: OneAtATime = OneAtATime::new();
        let first = RUNNING.claim();
        assert!(first.is_some());
        assert!(RUNNING.claim().is_none());
        drop(first);
        assert!(RUNNING.claim().is_some());
    }

    /// Nothing of an answer that stays is sent, also when it comes to stay between two messages.
    #[tokio::test]
    async fn an_answer_that_stays_is_replaced_by_where_to_read_it() {
        use std::sync::{Arc, Mutex};
        let dir = tempfile::tempdir().unwrap();
        let sent = |stays_after: usize| {
            let got = Arc::new(Mutex::new(Vec::new()));
            let (dir, seen) = (dir.path().to_path_buf(), got.clone());
            let reply = Reply {
                text: "one two three".into(),
                stays: Ask::new(move || seen.lock().unwrap().len() >= stays_after),
            };
            async move {
                let send = |text: String| {
                    let (pass, got) = (pass(&dir, "X", |_| true), got.clone());
                    async move {
                        let words = match text.starts_with("one") {
                            true => text.split(' ').map(String::from).collect(),
                            false => vec![text],
                        };
                        for word in words {
                            if pass.check("https://example.org").is_ok() {
                                got.lock().unwrap().push(word);
                            }
                        }
                    }
                };
                reply.deliver(&dir, send).await;
                let got = got.lock().unwrap().clone();
                got
            }
        };
        let place = "Cortex sends no more of this answer here, because it is confidential. Open the chat in Cortex to read it.";
        assert_eq!(sent(9).await, ["one", "two", "three"]);
        assert_eq!(sent(0).await, [place]);
        assert_eq!(sent(2).await, ["one", "two", place]);
    }
}
