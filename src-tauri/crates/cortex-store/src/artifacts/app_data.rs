//! What a mini app stored with `localStorage` (change `app-storage`): one file per app beside its
//! manifest, sealed like its versions, so it is deleted and exported with the app.

use std::collections::BTreeMap;

use cortex_artifacts::Uuid7;
use serde::{Deserialize, Serialize};

use super::{not_found, ArtifactStore, MANIFEST};
use crate::error::StoreError;
use crate::settings_file;

/// The file's name. Sync leaves it out: what an app stored stays on this computer.
pub const APP_DATA: &str = "app-data.json";

/// What one app stored. A copy of the app may replace it only if it saw the latest save.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppData {
    #[serde(rename = "formatVersion", default = "format_version")]
    pub format_version: u32,
    pub revision: u64,
    /// The copy that made the latest save: it may go on saving without loading again.
    #[serde(default)]
    pub writer: String,
    /// The writer's count of its saves, which may arrive out of order.
    #[serde(default)]
    pub sequence: u64,
    #[serde(default)]
    pub values: BTreeMap<String, String>,
}

fn format_version() -> u32 {
    1
}

impl Default for AppData {
    fn default() -> Self {
        Self {
            format_version: format_version(),
            revision: 0,
            writer: String::new(),
            sequence: 0,
            values: BTreeMap::new(),
        }
    }
}

impl AppData {
    /// The characters of keys and values, as the app's limit counts them.
    pub fn size(&self) -> usize {
        self.values
            .iter()
            .map(|(k, v)| k.encode_utf16().count() + v.encode_utf16().count())
            .sum()
    }

    /// Takes `values` from `copy`, which loaded `revision`; false when another save came between.
    /// A save older than the writer's latest changes nothing.
    pub fn replace(
        &mut self,
        copy: &str,
        revision: u64,
        sequence: u64,
        values: BTreeMap<String, String>,
    ) -> bool {
        if self.writer == copy {
            if sequence <= self.sequence {
                return true;
            }
        } else if self.revision != revision {
            return false;
        }
        self.revision += 1;
        self.writer = copy.to_string();
        self.sequence = sequence;
        self.values = values;
        true
    }

    /// Empties it; a copy that is open may not bring the old values back.
    pub fn clear(&mut self) {
        self.revision += 1;
        self.writer.clear();
        self.sequence = 0;
        self.values.clear();
    }
}

impl ArtifactStore {
    /// What the app stored; empty when it stored nothing.
    pub fn app_data(&self, id: &Uuid7) -> Result<AppData, StoreError> {
        let path = self.folder(id).ok_or_else(|| not_found(id))?.join(APP_DATA);
        Ok(settings_file::read_json(&path, self.storage())?.unwrap_or_default())
    }

    /// Reads, changes and writes the app's data with no other writer in between. `change` says
    /// whether to keep what it did.
    pub fn change_app_data(
        &self,
        id: &Uuid7,
        change: impl FnOnce(&mut AppData) -> bool,
    ) -> Result<Option<AppData>, StoreError> {
        let folder = self.folder(id).ok_or_else(|| not_found(id))?;
        let _one_writer = crate::file_lock::hold(&folder.join(MANIFEST));
        let path = folder.join(APP_DATA);
        let mut data: AppData =
            settings_file::read_json(&path, self.storage())?.unwrap_or_default();
        if !change(&mut data) {
            return Ok(None);
        }
        settings_file::write_json(&path, self.storage(), &data)?;
        Ok(Some(data))
    }

    /// The bytes all apps' data take on disk, without the one of `except`.
    pub fn app_data_bytes(&self, except: &Uuid7) -> u64 {
        let skip = self.folder(except);
        self.years()
            .iter()
            .flat_map(|year| std::fs::read_dir(year).into_iter().flatten().flatten())
            .map(|entry| entry.path())
            .filter(|folder| Some(folder) != skip.as_ref())
            .filter_map(|folder| std::fs::metadata(folder.join(APP_DATA)).ok())
            .map(|file| file.len())
            .sum()
    }
}
