//! What a sync did, for the window and the log.

use std::path::Path;

use serde::{Deserialize, Serialize};

/// What one sync did.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub sent: usize,
    pub received: usize,
    pub deleted: usize,
    /// Files that changed on two devices: both versions were kept.
    pub conflicts: Vec<String>,
    /// Where the person finds the version of each that is not in its place: the title of a chat,
    /// or a path in the data folder.
    pub kept: Vec<String>,
    pub errors: Vec<String>,
    /// Links in the data folder: sync does not follow them.
    pub links: Vec<String>,
    /// Files among the items that Cortex did not name, by their names: left alone.
    pub extra: Vec<String>,
    /// The folders of artifacts whose manifest is damaged, which is not sent, or that could not be
    /// read whole while deletions of stored content wait for them.
    pub unread: Vec<String>,
    /// Files here that are damaged, with no good copy in the shared folder: left and not sent.
    pub damaged: Vec<String>,
    /// Where the damaged files are whose place a good copy took.
    pub mended: Vec<String>,
}

/// How much a sync did, for the window, which says it in its language.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", default)]
#[cfg_attr(
    feature = "typescript",
    derive(ts_rs::TS),
    ts(export, rename = "SyncTotals")
)]
pub struct Totals {
    pub sent: usize,
    pub received: usize,
    pub deleted: usize,
    pub conflicts: usize,
    pub errors: usize,
}

impl Report {
    /// Notes the link at `path`, unless it is in a folder already noted. They are kept by name, as
    /// each disk gives them in an order of its own.
    pub(super) fn leave_link(&mut self, path: &str) {
        let noted = |link: &String| Path::new(path).starts_with(link);
        if !self.links.iter().any(noted) {
            let at = self.links.partition_point(|link| link.as_str() < path);
            self.links.insert(at, path.into());
        }
    }

    /// For the log.
    pub(super) fn summary(&self) -> String {
        let mut parts = Vec::new();
        if self.sent > 0 {
            parts.push(format!("{} sent", self.sent));
        }
        if self.received > 0 {
            parts.push(format!("{} received", self.received));
        }
        if self.deleted > 0 {
            parts.push(format!("{} deleted", self.deleted));
        }
        if !self.conflicts.is_empty() {
            parts.push(format!("{} kept in two versions", self.conflicts.len()));
        }
        if !self.errors.is_empty() {
            parts.push(format!(
                "{} error{}",
                self.errors.len(),
                if self.errors.len() == 1 { "" } else { "s" }
            ));
        }
        if parts.is_empty() {
            "Everything was already in sync.".into()
        } else {
            format!("{}.", parts.join(", "))
        }
    }

    pub(crate) fn totals(&self) -> Totals {
        Totals {
            sent: self.sent,
            received: self.received,
            deleted: self.deleted,
            conflicts: self.conflicts.len(),
            errors: self.errors.len() + self.damaged.len(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{settings, settings_path};
    use super::*;

    #[test]
    fn the_window_gets_counts() {
        let report = Report {
            sent: 2,
            received: 1,
            conflicts: vec!["a".into()],
            errors: vec!["b: gone".into()],
            ..Default::default()
        };
        let counts = serde_json::json!({ "sent": 2, "received": 1, "deleted": 0, "conflicts": 1, "errors": 1 });
        assert_eq!(serde_json::to_value(report.totals()).unwrap(), counts);
    }

    /// Before the counts there was a sentence in English, `lastReport`.
    #[test]
    fn settings_from_before_the_counts_open_with_the_time_alone() {
        let dir = tempfile::tempdir().unwrap();
        let path = settings_path(dir.path());
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let before = r#"{"folder":"/sync","everyMinutes":5,"lastSync":"2026-12-31T10:00:00Z","lastReport":"2 sent, 1 received."}"#;
        std::fs::write(path, before).unwrap();
        let read = settings(dir.path());
        assert_eq!(
            (read.folder.as_deref(), read.every_minutes),
            (Some("/sync"), 5)
        );
        assert!(read.last_sync.is_some());
        assert_eq!(read.last_totals, None);
    }
}
