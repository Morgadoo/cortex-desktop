//! What the app keeps about packages: the format `packages` (`docs/data-formats.md`). It says what
//! a person's projects use, so it is under `chat/`, where encryption at rest covers it.
//!
//! ```text
//! chat/packages/state.json   the choices, and when the list was last looked for
//! chat/packages/list.gz      a list newer than the app's own; its first line has its layout and date
//! ```

#![cfg_attr(
    not(test),
    allow(
        dead_code,
        reason = "only the list is read so far; the choices are written by the rules of V1.10"
    )
)]

use std::io;
use std::path::Path;

use chrono::{DateTime, Utc};
use cortex_packages::Ecosystem;
use serde::{Deserialize, Serialize};

use crate::chat::at_rest;
use crate::support::settings_file::SettingsFile;

pub(super) const FORMAT_VERSION: u32 = 1;
const LIST: &str = "chat/packages/list.gz";
pub(in crate::chat) const STATE: SettingsFile<State> =
    SettingsFile::sealed("chat/packages/state.json");

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(in crate::chat) struct State {
    pub format_version: u32,
    /// When an update of the list last ended well.
    #[serde(default)]
    pub list_updated: Option<DateTime<Utc>>,
    #[serde(default)]
    pub choices: Vec<Choice>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            format_version: FORMAT_VERSION,
            list_updated: None,
            choices: Vec::new(),
        }
    }
}

/// "Use in this project": one version a person allowed in one repository.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(in crate::chat) struct Choice {
    /// The repository's id in `chat/repos.json`.
    pub repo_id: String,
    pub ecosystem: Ecosystem,
    pub name: String,
    pub version: String,
    pub at: DateTime<Utc>,
}

/// The compressed list kept here; `None` when there is none.
pub(super) fn list(config_dir: &Path) -> io::Result<Option<Vec<u8>>> {
    match at_rest::read(config_dir.join(LIST)) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cortex_store::data_folder::Format;

    #[test]
    fn what_is_kept_reads_back_and_has_the_version_of_its_format() {
        assert_eq!(FORMAT_VERSION, Format::Packages.current());
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(STATE.load(dir.path()), State::default());
        let state = State {
            list_updated: Some("2026-12-31T10:00:00Z".parse().unwrap()),
            choices: vec![Choice {
                repo_id: "r1".into(),
                ecosystem: Ecosystem::Npm,
                name: "left".into(),
                version: "1.2.0".into(),
                at: "2026-12-31T10:00:00Z".parse().unwrap(),
            }],
            ..State::default()
        };
        STATE.save(dir.path(), &state).unwrap();
        assert_eq!(STATE.load(dir.path()), state);
        let text = std::fs::read_to_string(STATE.path(dir.path())).unwrap();
        let json: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(json["formatVersion"], 1);
        assert_eq!(json["choices"][0]["ecosystem"], "npm");
    }
}
