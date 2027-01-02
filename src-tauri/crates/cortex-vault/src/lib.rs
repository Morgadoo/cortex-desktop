//! Local Markdown folders shared with Obsidian.
mod files;
pub use files::{Changes, Save, Snapshot};
mod parse;
mod resolve;
pub mod rules;
#[cfg(test)]
mod tests;
pub use parse::{parse, Link, Note, Span};
pub use resolve::Resolution;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

#[derive(Default, Debug)]
pub struct Settings {
    pub app: Value,
    pub daily_notes: Value,
    pub templates: Value,
    pub types: Value,
}

fn regular(path: &Path) -> bool {
    path.symlink_metadata().is_ok_and(|m| m.is_file())
}

impl Settings {
    fn read(root: &Path) -> Self {
        let dir = root.join(".obsidian");
        if !dir.symlink_metadata().is_ok_and(|m| m.is_dir()) {
            return Self::default();
        }
        let read = |name: &str| {
            let path = dir.join(name);
            if !regular(&path) {
                return Value::Null;
            }
            fs::read(path)
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok())
                .unwrap_or_default()
        };
        Self {
            app: read("app.json"),
            daily_notes: read("daily-notes.json"),
            templates: read("templates.json"),
            types: read("types.json"),
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Entry {
    pub hash: Option<String>,
    pub note: Option<Note>,
}

type Index = BTreeMap<String, Entry>;

pub struct Vault {
    root: PathBuf,
    cache: PathBuf,
    pub settings: Settings,
    entries: Index,
    names: resolve::Names,
}

fn digest(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}
fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, "invalid notes path")
}
fn markdown(name: &str) -> bool {
    name.get(name.len().saturating_sub(3)..)
        .is_some_and(|s| s.eq_ignore_ascii_case(".md"))
}

impl Vault {
    /// Both directories must already exist. `data` is private application storage.
    pub fn open(root: &Path, data: &Path) -> io::Result<Self> {
        let root = root.canonicalize()?;
        let data = data.canonicalize()?;
        if !root.is_dir()
            || !data.is_dir()
            || data.starts_with(&root)
            || [&root, &data].iter().any(|p| {
                p.components()
                    .any(|c| c.as_os_str().eq_ignore_ascii_case(".obsidian"))
            })
        {
            return Err(invalid());
        }
        let id = digest(root.as_os_str().as_encoded_bytes());
        let cache = data.join(format!("notes-v1-{id}.json"));
        let entries = if regular(&cache) {
            serde_json::from_slice(&fs::read(&cache)?).unwrap_or_default()
        } else {
            Index::new()
        };
        let mut vault = Self {
            root,
            cache,
            names: resolve::Names::build(&entries),
            entries,
            settings: Settings::default(),
        };
        vault.refresh()?;
        Ok(vault)
    }

    pub fn files(&self) -> &BTreeMap<String, Entry> {
        &self.entries
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Goes on as if the files that `hidden` names by their place and text were not there, until the
    /// next refresh.
    pub fn hide(&mut self, hidden: impl Fn(&str, &str) -> bool) {
        let mut entries = std::mem::take(&mut self.entries);
        entries.retain(|name, _| {
            let text = self.read(name).map(|note| note.text);
            !hidden(name, &text.unwrap_or_default())
        });
        self.names = resolve::Names::build(&entries);
        self.entries = entries;
    }

    fn persist(&self) -> io::Result<()> {
        let mut tmp = NamedTempFile::new_in(self.cache.parent().ok_or_else(invalid)?)?;
        {
            use std::io::Write;
            let mut writer = io::BufWriter::new(&mut tmp);
            serde_json::to_writer(&mut writer, &self.entries)?;
            // Report delayed write errors before replacing the previous index.
            writer.flush()?;
        }
        tmp.persist(&self.cache)?;
        Ok(())
    }

    /// Reconcile even same-size edits with unchanged timestamps. Return changed paths.
    pub fn refresh(&mut self) -> io::Result<Vec<String>> {
        self.reconcile(None)
    }

    fn reconcile(&mut self, dirty: Option<&BTreeSet<PathBuf>>) -> io::Result<Vec<String>> {
        self.settings = Settings::read(&self.root);
        let mut pending = vec![self.root.clone()];
        let mut updates = Index::new();
        let mut seen = BTreeSet::new();
        while let Some(dir) = pending.pop() {
            for item in fs::read_dir(dir)? {
                let item = item?;
                if item.file_name().as_encoded_bytes().starts_with(b".") {
                    continue;
                }
                let path = item.path();
                let kind = item.file_type()?;
                if kind.is_dir() {
                    pending.push(path);
                    continue;
                }
                if !kind.is_file() {
                    continue;
                }
                let Some(rel) = path
                    .strip_prefix(&self.root)
                    .map_err(io::Error::other)?
                    .to_str()
                else {
                    continue;
                };
                let name = rel.replace(std::path::MAIN_SEPARATOR, "/");
                seen.insert(name.clone());
                if self.entries.contains_key(&name)
                    && dirty.is_some_and(|paths| !path.ancestors().any(|p| paths.contains(p)))
                {
                    continue;
                }
                let bytes = if markdown(&name) {
                    Some(fs::read(path)?)
                } else {
                    None
                };
                let hash = bytes.as_deref().map(digest);
                if self.entries.get(&name).is_some_and(|old| old.hash == hash) {
                    continue;
                }
                let note = bytes
                    .as_deref()
                    .and_then(|b| std::str::from_utf8(b).ok())
                    .map(parse);
                updates.insert(name, Entry { hash, note });
            }
        }
        let mut changed: Vec<_> = updates.keys().cloned().collect();
        self.entries.retain(|name, _| {
            if seen.contains(name) {
                return true;
            }
            changed.push(name.clone());
            false
        });
        self.entries.append(&mut updates);
        if !changed.is_empty() {
            self.names = resolve::Names::build(&self.entries);
        }
        if !changed.is_empty() || !regular(&self.cache) {
            self.persist()?;
        }
        Ok(changed)
    }
}
