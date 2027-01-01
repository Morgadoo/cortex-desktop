//! What the app keeps about packages: the format `packages` (`docs/data-formats.md`). It says what
//! a person's projects use, so it is under `chat/`, where encryption at rest covers it.
//!
//! ```text
//! chat/packages/state.json   the switch, what a person allowed, and when the list was last looked for
//! chat/packages/list.gz      a list newer than the app's own; its first line has its layout and date
//! ```

#![cfg_attr(
    not(any(test, target_os = "linux")),
    allow(dead_code, reason = "only Linux has the package store")
)]

use std::io;
use std::path::Path;

use chrono::{DateTime, Utc};
use cortex_packages::answer::Announced;
use cortex_packages::Ecosystem;
use cortex_store::file_lock::one_at_a_time;
use serde::{Deserialize, Serialize};

use crate::chat::at_rest;
use crate::support::error::StoreError;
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
    /// `None`: nobody has touched it, and package protection is on where the app has it.
    #[serde(default)]
    pub switch: Option<Switch>,
    /// When a person said that Cortex may fetch packages at all.
    #[serde(default)]
    pub may_fetch: Option<DateTime<Utc>>,
    #[serde(default)]
    pub choices: Vec<Choice>,
}

/// Turned on or off, and when: an answer to a card from before that time is not kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(in crate::chat) struct Switch {
    pub on: bool,
    pub at: DateTime<Utc>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            format_version: FORMAT_VERSION,
            list_updated: None,
            switch: None,
            may_fetch: None,
            choices: Vec::new(),
        }
    }
}

impl State {
    pub fn is_on(&self) -> bool {
        self.switch.is_none_or(|switch| switch.on)
    }
}

/// "Use in this project": one version that a person allowed in one project, with the bytes it then
/// had.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(in crate::chat) struct Choice {
    /// The key of the project, made from its folder's path and the mark of that very folder.
    pub project: String,
    /// The folder, to name it in Settings.
    pub folder: String,
    pub ecosystem: Ecosystem,
    /// In its registry's one form.
    pub name: String,
    pub version: String,
    /// Of each file that the version had, as [`Checksum`](cortex_packages::checksum::Checksum)
    /// writes them.
    pub checksums: Vec<String>,
    pub at: DateTime<Utc>,
}

impl Choice {
    /// Whether both are for the same version in the same project.
    pub fn is_like(&self, other: &Self) -> bool {
        let of = |c: &Self| {
            (
                c.project.clone(),
                c.ecosystem,
                c.name.clone(),
                c.version.clone(),
            )
        };
        of(self) == of(other)
    }

    /// Whether it is for `file` of the package `name`. Every checksum announced for the file has to
    /// be as it was: one more would let in other bytes.
    pub fn is_for(&self, (ecosystem, name): (Ecosystem, &str), file: &Announced) -> bool {
        self.ecosystem == ecosystem
            && ecosystem.normal(name).as_ref() == Some(&self.name)
            && self.version == file.version
            && self.checksums.contains(&file.checksum.to_string())
    }
}

/// What a person allowed in `project`. Nothing when the file cannot be read.
pub(super) fn allowed(config_dir: &Path, project: &str) -> Vec<Choice> {
    let mut choices = STATE.load(config_dir).choices;
    choices.retain(|choice| choice.project == project);
    choices
}

/// Changes what is kept, one at a time, also among several copies of the app. One that cannot be
/// read is not written over.
#[cfg_attr(not(test), allow(dead_code, reason = "the cards write what is kept"))]
pub(super) fn change<T>(
    config_dir: &Path,
    change: impl FnOnce(&mut State) -> T,
) -> Result<T, StoreError> {
    let path = STATE.path(config_dir);
    let changed = one_at_a_time(&path, || {
        let before = STATE.try_load(config_dir)?;
        let mut state = before.clone();
        let answer = change(&mut state);
        if state != before {
            STATE.save(config_dir, &state)?;
        }
        Ok(answer)
    });
    changed.map_err(|why| StoreError::write(&path, why))?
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
                project: "p1".into(),
                folder: "/home/person/shop".into(),
                ecosystem: Ecosystem::Npm,
                name: "left".into(),
                version: "1.2.0".into(),
                checksums: vec!["sha1-AAAA".into()],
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
        // As it was written before there was a switch.
        let old = "{\"formatVersion\":1}";
        std::fs::write(STATE.path(dir.path()), old).unwrap();
        let state = STATE.load(dir.path());
        assert!(state.is_on() && state.may_fetch.is_none() && state.choices.is_empty());
    }
}
