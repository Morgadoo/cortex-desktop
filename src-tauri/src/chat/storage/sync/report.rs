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

    pub(crate) fn summary(&self) -> String {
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
}
