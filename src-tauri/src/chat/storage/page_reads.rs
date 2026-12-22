//! The page-read log: one line for every web page Cortex read, with where it came from, when,
//! how it was read and for which chat, agent or run, so a later Source (the personal Hub, R9)
//! can cite it with address, date and hash. Kept on this computer
//! (`chat/page-reads/<year-month>.jsonl`, encrypted at rest when that is on) for a year, and
//! cleared together with the activity log.
//!
//! The format is a promise: each line is a [`PageRead`] with English keys and a version number
//! `v`. Readers skip lines whose version they do not know and ignore keys they do not know, so a
//! later version can add fields without rewriting old files. Nothing of the page itself is kept
//! except a SHA-256 of the text that was handed on.

use crate::support::error::StoreError;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// The format version this code writes and reads.
pub(crate) const VERSION: u32 = 1;
/// Lines kept per month.
const MONTH_LIMIT: usize = 50_000;
/// Months kept.
const MONTHS: usize = 12;

/// How a page was read.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Via {
    /// The side-panel reader, opened by the user.
    Reader,
    /// The model's `browser` connector, `fetch` tool.
    BrowserFetch,
    /// The model's `browser` connector, `navigate` tool.
    BrowserNavigate,
    /// The model's `browser_view` tool (a headless browser's rendered text).
    BrowserView,
    /// Saving a page to a library.
    Library,
}

/// One page read, format version 1.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PageRead {
    /// The format version, [`VERSION`].
    pub v: u32,
    /// When the response arrived.
    pub at: DateTime<Utc>,
    /// The address asked for, without credentials.
    pub url: String,
    /// The address after redirects, without credentials; the asked one when not known.
    pub final_url: String,
    /// The HTTP status; absent when the path does not see it (a rendered page).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<u16>,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub content_type: String,
    /// The size of the body, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bytes: Option<u64>,
    /// Hex SHA-256 of the text handed on (to the model, the reader or the library).
    pub text_sha256: String,
    pub via: Via,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    /// The turn's run (its trace id).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<String>,
}

/// Who a page was read for. A temporary chat has none: its reads are not recorded.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Session {
    pub conversation: Option<String>,
    pub agent: Option<String>,
    pub run: Option<String>,
}

impl PageRead {
    /// A read made now, of `url`, handing on `text`; the other fields start empty.
    pub fn new(via: Via, url: &str, text: &str) -> Self {
        let url = without_credentials(url);
        PageRead {
            v: VERSION,
            at: Utc::now(),
            final_url: url.clone(),
            url,
            status: None,
            title: String::new(),
            content_type: String::new(),
            bytes: None,
            text_sha256: sha256_hex(text),
            via,
            conversation: None,
            agent: None,
            run: None,
        }
    }

    /// The same read, made for `session`.
    pub fn for_session(mut self, session: &Session) -> Self {
        self.conversation = session.conversation.clone();
        self.agent = session.agent.clone();
        self.run = session.run.clone();
        self
    }

    /// The same read, with the address after redirects.
    pub fn final_url(mut self, url: &str) -> Self {
        if !url.is_empty() {
            self.final_url = without_credentials(url);
        }
        self
    }
}

pub(crate) fn sha256_hex(text: &str) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// `url` without a user name or password; text that is not an address is kept as it is.
pub(crate) fn without_credentials(url: &str) -> String {
    match url::Url::parse(url) {
        Ok(mut parsed) if !parsed.username().is_empty() || parsed.password().is_some() => {
            let _ = parsed.set_username("");
            let _ = parsed.set_password(None);
            parsed.to_string()
        }
        _ => url.to_string(),
    }
}

fn dir(config_dir: &Path) -> PathBuf {
    crate::chat::store::chat_dir(config_dir).join("page-reads")
}

fn month_file(config_dir: &Path, at: DateTime<Utc>) -> PathBuf {
    dir(config_dir).join(format!("{}.jsonl", at.format("%Y-%m")))
}

fn months(config_dir: &Path) -> Vec<PathBuf> {
    let Ok(read) = std::fs::read_dir(dir(config_dir)) else {
        return Vec::new();
    };
    let mut months: Vec<PathBuf> = read
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "jsonl"))
        .collect();
    months.sort();
    months
}

/// Adds a read. Failing to record never fails the read: it is reported in the app's log instead.
pub(crate) fn record(config_dir: &Path, read: PageRead) {
    let path = month_file(config_dir, read.at);
    let _one_writer = cortex_store::file_lock::hold(&path);
    let result = (|| -> Result<(), StoreError> {
        std::fs::create_dir_all(dir(config_dir))
            .map_err(|e| StoreError::write(&dir(config_dir), e))?;
        let mut text = crate::chat::at_rest::read_to_string(&path).unwrap_or_default();
        if text.lines().count() >= MONTH_LIMIT {
            return Ok(());
        }
        text.push_str(
            &serde_json::to_string(&read).map_err(|source| StoreError::Encode {
                path: path.clone(),
                source,
            })?,
        );
        text.push('\n');
        crate::chat::at_rest::write(&path, text).map_err(|e| StoreError::write(&path, e))?;
        // Older than a year: gone.
        let mut kept = months(config_dir);
        while kept.len() > MONTHS {
            let _ = std::fs::remove_file(kept.remove(0));
        }
        Ok(())
    })();
    if let Err(e) = result {
        log::warn!("could not add to the page-read log: {e}");
    }
}

/// Reads since `since` (all when `None`), oldest first. Lines of another format version, or
/// that do not parse, are skipped. Nothing in the app lists them yet: the personal Hub (R9) will
/// turn them into Sources; until then it is the format's reference reader, used by the tests.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn list(config_dir: &Path, since: Option<DateTime<Utc>>) -> Vec<PageRead> {
    months(config_dir)
        .into_iter()
        .flat_map(|p| {
            crate::chat::at_rest::read_to_string(p)
                .unwrap_or_default()
                .lines()
                .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
                .filter(|v| v.get("v").and_then(serde_json::Value::as_u64) == Some(VERSION.into()))
                .filter_map(|v| serde_json::from_value::<PageRead>(v).ok())
                .collect::<Vec<_>>()
        })
        .filter(|r| since.is_none_or(|s| r.at >= s))
        .collect()
}

pub(crate) fn clear(config_dir: &Path) -> Result<(), StoreError> {
    match std::fs::remove_dir_all(dir(config_dir)) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(StoreError::write(&dir(config_dir), e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(url: &str) -> PageRead {
        PageRead {
            status: Some(200),
            title: "Rail strike ends".into(),
            content_type: "text/html; charset=utf-8".into(),
            bytes: Some(5120),
            ..PageRead::new(Via::BrowserFetch, url, "The strike ended.")
                .final_url("https://news.test/a/rail-strike")
                .for_session(&Session {
                    conversation: Some("c1".into()),
                    agent: Some("a1".into()),
                    run: Some("r1".into()),
                })
        }
    }

    #[test]
    fn a_read_is_appended_as_one_line() {
        let dir = tempfile::tempdir().unwrap();
        record(dir.path(), read("https://news.test/a"));
        record(dir.path(), read("https://news.test/b"));
        let file = month_file(dir.path(), Utc::now());
        let text = std::fs::read_to_string(file).unwrap();
        assert_eq!(text.lines().count(), 2);
        assert!(text.lines().all(|l| l.starts_with("{\"v\":1,")), "{text}");
    }

    #[test]
    fn records_survive_a_round_trip_in_format_1() {
        let dir = tempfile::tempdir().unwrap();
        let written = read("https://news.test/a");
        record(dir.path(), written.clone());
        assert_eq!(list(dir.path(), None), vec![written.clone()]);
        // The keys on disk are the documented ones.
        let line: serde_json::Value = serde_json::from_str(
            std::fs::read_to_string(month_file(dir.path(), written.at))
                .unwrap()
                .trim(),
        )
        .unwrap();
        for key in [
            "v",
            "at",
            "url",
            "finalUrl",
            "status",
            "title",
            "contentType",
            "bytes",
            "textSha256",
            "via",
            "conversation",
            "agent",
            "run",
        ] {
            assert!(line.get(key).is_some(), "{key} missing from {line}");
        }
        assert_eq!(line["via"], "browser_fetch");
        assert_eq!(written.text_sha256, sha256_hex("The strike ended."));
        assert_eq!(written.text_sha256.len(), 64);
        assert!(list(dir.path(), Some(Utc::now() + chrono::Duration::minutes(1))).is_empty());
    }

    #[test]
    fn unknown_keys_and_versions_are_skipped() {
        let dir = tempfile::tempdir().unwrap();
        record(dir.path(), read("https://news.test/a"));
        let file = month_file(dir.path(), Utc::now());
        let mut text = std::fs::read_to_string(&file).unwrap();
        let mut newer: serde_json::Value = serde_json::from_str(text.trim()).unwrap();
        newer["v"] = 2.into();
        let mut extra: serde_json::Value = serde_json::from_str(text.trim()).unwrap();
        extra["sourceId"] = "s-1".into();
        text.push_str(&format!("{newer}\n{extra}\nnot json\n"));
        std::fs::write(&file, text).unwrap();
        // The original and the one with an extra key; version 2 and the broken line are skipped.
        assert_eq!(list(dir.path(), None).len(), 2);
    }

    #[test]
    fn credentials_are_removed_from_addresses() {
        assert_eq!(
            without_credentials("https://ana:s3cret@example.com/p?q=1#top"),
            "https://example.com/p?q=1#top"
        );
        assert_eq!(
            without_credentials("https://token@example.com/"),
            "https://example.com/"
        );
        assert_eq!(
            without_credentials("https://example.com/a"),
            "https://example.com/a"
        );
        let r = PageRead::new(Via::Reader, "https://u:p@example.com/", "x")
            .final_url("https://u:p@www.example.com/");
        assert!(
            !r.url.contains("u:p") && !r.final_url.contains("u:p"),
            "{r:?}"
        );
    }

    #[test]
    fn files_older_than_twelve_months_are_removed() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(super::dir(dir.path())).unwrap();
        for month in 1..=12 {
            std::fs::write(
                super::dir(dir.path()).join(format!("2000-{month:02}.jsonl")),
                "",
            )
            .unwrap();
        }
        record(dir.path(), read("https://news.test/a"));
        let kept = months(dir.path());
        assert_eq!(kept.len(), 12);
        assert!(!kept[0].ends_with("2000-01.jsonl"));
        assert!(kept
            .last()
            .unwrap()
            .ends_with(format!("{}.jsonl", Utc::now().format("%Y-%m"))));
    }

    #[test]
    fn records_are_sealed_when_encryption_is_on() {
        if !crate::chat::audit::isolated("records_are_sealed_when_encryption_is_on") {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_path_buf();
        crate::chat::at_rest::enable_with(&root, [9u8; 32]).unwrap();
        record(&root, read("https://news.test/secret-page"));
        let raw = std::fs::read(month_file(&root, Utc::now())).unwrap();
        let sealed = raw.starts_with(crate::chat::at_rest::MAGIC)
            && !String::from_utf8_lossy(&raw).contains("secret-page");
        let back = list(&root, None);
        crate::chat::at_rest::disable_files(&root).unwrap();
        assert!(sealed, "the file is sealed on disk");
        assert_eq!(back.len(), 1, "and read back with the key");
    }

    #[test]
    fn clear_removes_every_month() {
        let dir = tempfile::tempdir().unwrap();
        record(dir.path(), read("https://news.test/a"));
        std::fs::write(super::dir(dir.path()).join("2020-01.jsonl"), "").unwrap();
        clear(dir.path()).unwrap();
        assert!(!super::dir(dir.path()).exists());
        assert!(list(dir.path(), None).is_empty());
        clear(dir.path()).unwrap();
    }
}
