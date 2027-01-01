//! PyPI's Simple JSON (PEP 691 and 700). Each file has a time of its own, as one can be added to an
//! old version, so files are let in one by one.

use std::collections::HashSet;

use serde::Deserialize;
use serde_json::value::RawValue;

use super::object::{as_text, list, written, Object};
use super::{time, Announced, BadAnswer, Found, MOST};
use crate::checksum::Checksum;
use crate::name::Ecosystem;
use crate::request::python_file;
use crate::version::Version;

pub(super) struct Project<'a> {
    whole: Object<'a>,
    /// Those that can be served, in the order of the files.
    entries: Vec<&'a RawValue>,
    versions: Vec<&'a RawValue>,
}

/// What is needed of a file's entry.
#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
struct Entry<'a> {
    filename: String,
    url: String,
    hashes: Hashes,
    upload_time: Option<String>,
    /// Whether there is separate metadata: a yes or no, or its checksums.
    #[serde(borrow)]
    core_metadata: Option<&'a RawValue>,
    #[serde(borrow)]
    data_dist_info_metadata: Option<&'a RawValue>,
}

#[derive(Deserialize)]
struct Hashes {
    sha256: String,
}

pub(super) fn read<'a>(text: &'a str, found: &mut Found) -> Result<Project<'a>, BadAnswer> {
    let whole = Object::read(text)?;
    let name = whole.text("name").ok_or(BadAnswer::NotUnderstood)?;
    if !found.is_about(&name) {
        return Err(BadAnswer::AnotherPackage);
    }
    let all = |key: &str| -> Result<Vec<&'a RawValue>, BadAnswer> {
        let items: Vec<&RawValue> = match whole.get(key) {
            Some(value) => {
                serde_json::from_str(value.get()).map_err(|_| BadAnswer::NotUnderstood)?
            }
            None => Vec::new(),
        };
        match items.len() > MOST {
            true => Err(BadAnswer::NotUnderstood),
            false => Ok(items),
        }
    };
    let mut entries = Vec::new();
    let mut names = HashSet::new();
    for raw in all("files")? {
        let entry: Option<Entry> = serde_json::from_str(raw.get()).ok();
        let label = entry.as_ref().map_or("?", |entry| entry.filename.as_str());
        let announced = entry.as_ref().and_then(|entry| {
            let asked = found.at(&entry.url).filter(|f| f.file == entry.filename)?;
            // Which of two entries for one name a tool takes is not known.
            names.insert(entry.filename.clone()).then_some(())?;
            let metadata = entry.core_metadata.or(entry.data_dist_info_metadata);
            let metadata = metadata.and_then(|m| serde_json::from_str::<Hashes>(m.get()).ok());
            Some(Announced {
                version: asked.version,
                file: asked.file,
                address: entry.url.clone(),
                checksum: Checksum::sha256(&entry.hashes.sha256)?,
                metadata_checksum: metadata.and_then(|m| Checksum::sha256(&m.sha256)),
                published: entry.upload_time.as_deref().and_then(time),
            })
        });
        if found.add(label, announced) {
            entries.push(raw);
        }
    }
    let versions = all("versions")?;
    let of_files: HashSet<_> = found
        .files
        .iter()
        .filter_map(|f| known(&f.version))
        .collect();
    let old: Vec<&String> = found
        .unusable
        .iter()
        .filter(|file| python_file(file).is_none())
        .collect();
    for version in versions.iter().filter_map(|version| as_text(version)) {
        let served = known(&version).is_some_and(|version| of_files.contains(&version));
        // `name-1.2.zip`, `name-1.2.win32.exe` or `name-1.2-py2.7.egg`.
        let mark = format!("-{version}");
        let is_of = |file: &&String| {
            let mut after = file.split(mark.as_str()).skip(1);
            after.any(|rest| rest.starts_with(['.', '-']))
        };
        if !served && old.iter().any(is_of) {
            found
                .only_old_files
                .push(version.chars().take(200).collect());
        }
    }
    Ok(Project {
        versions,
        whole,
        entries,
    })
}

/// A version, which can be written in more than one way.
fn known(text: &str) -> Option<pep440_rs::Version> {
    match Version::read(Ecosystem::PyPi, text) {
        Some(Version::Python(version)) => Some(version),
        _ => None,
    }
}

/// A file's entry that says nothing of separate metadata, which the store would not serve.
fn without_metadata(entry: &str) -> String {
    let said = |key: &str| matches!(key, "core-metadata" | "data-dist-info-metadata");
    match Object::read(entry) {
        Ok(whole) => {
            let kept = whole.entries().map(|(key, value)| (key, value.get()));
            written(kept.filter(|(key, value)| !said(key) || *value == "false"))
        }
        // Never written by a registry: a key twice.
        Err(_) => "{}".to_owned(),
    }
}

impl Project<'_> {
    pub fn showing(&self, files: &[Announced], shown: &[bool]) -> String {
        let of_shown = files.iter().zip(shown).filter(|(_, shown)| **shown);
        let with_file: HashSet<_> = of_shown.filter_map(|(f, _)| known(&f.version)).collect();
        let entries = self.entries.iter().zip(files).zip(shown);
        let entries = entries.filter(|(_, shown)| **shown);
        let entries = entries.map(|((entry, file), _)| match file.metadata_checksum {
            Some(_) => entry.get().to_owned(),
            None => without_metadata(entry.get()),
        });
        let entries: Vec<String> = entries.collect();
        let entries = list(entries.iter().map(String::as_str));
        let versions = self.versions.iter();
        let versions = versions.filter(|version| {
            let version = as_text(version).and_then(|text| known(&text));
            version.is_some_and(|version| with_file.contains(&version))
        });
        let versions = list(versions.map(|version| version.get()));
        written(self.whole.entries().map(|(key, value)| {
            let value = match key {
                "files" => &entries,
                "versions" => &versions,
                _ => value.get(),
            };
            (key, value)
        }))
    }
}
