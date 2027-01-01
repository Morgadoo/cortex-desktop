//! npm's packument: all that the registry says of a package. The short form that `npm` prefers has
//! no times, so the store asks for the whole one and serves it.

use std::collections::{HashMap, HashSet};

use serde::Deserialize;
use serde_json::value::{RawValue, Value};

use super::object::{as_text, quoted, written, Object};
use super::{time, Announced, BadAnswer, Found};
use crate::checksum::Checksum;
use crate::name::Ecosystem;
use crate::version::Version;

pub(super) struct Packument<'a> {
    whole: Object<'a>,
    /// Those that can be served, in the order of the files.
    versions: Vec<(String, &'a RawValue)>,
    deprecated: HashSet<String>,
    times: Object<'a>,
    tags: Object<'a>,
}

/// What is needed of a version's entry.
#[derive(Deserialize)]
struct Manifest<'a> {
    name: String,
    version: String,
    dist: Dist,
    #[serde(borrow)]
    deprecated: Option<&'a RawValue>,
}

#[derive(Deserialize)]
struct Dist {
    tarball: String,
    integrity: Option<String>,
    shasum: Option<String>,
}

/// What a version needs. Another name for a package is written `npm:name@range`.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Needs {
    dependencies: Value,
    optional_dependencies: Value,
    peer_dependencies: Value,
}

pub(super) fn read<'a>(text: &'a str, found: &mut Found) -> Result<Packument<'a>, BadAnswer> {
    let whole = Object::read(text)?;
    let name = whole.text("name").ok_or(BadAnswer::NotUnderstood)?;
    if !found.is_about(&name) {
        return Err(BadAnswer::AnotherPackage);
    }
    let times = whole.object("time")?;
    let published: HashMap<&str, &RawValue> = times.entries().collect();
    let mut versions = Vec::new();
    let mut deprecated = HashSet::new();
    for (version, entry) in whole.object("versions")?.entries() {
        let manifest: Option<Manifest> = serde_json::from_str(entry.get()).ok();
        let manifest = manifest.filter(|m| m.version == version && found.is_about(&m.name));
        let announced = manifest.as_ref().and_then(|manifest| {
            let dist = &manifest.dist;
            let asked = found.at(&dist.tarball).filter(|f| f.version == version)?;
            let checksum = match (&dist.integrity, &dist.shasum) {
                (Some(integrity), _) => Checksum::integrity(integrity)?,
                (None, shasum) => Checksum::sha1(shasum.as_deref()?)?,
            };
            let at = published.get(version).and_then(|at| as_text(at));
            Some(Announced {
                version: version.to_owned(),
                file: asked.file,
                address: dist.tarball.clone(),
                checksum,
                metadata_checksum: None,
                published: at.and_then(|at| time(&at)),
            })
        });
        if found.add(version, announced) {
            versions.push((version.to_owned(), entry));
            let marked = manifest.and_then(|m| m.deprecated);
            if marked.is_some_and(|m| !matches!(m.get(), "null" | "false" | "\"\"")) {
                deprecated.insert(version.to_owned());
            }
        }
    }
    Ok(Packument {
        tags: whole.object("dist-tags")?,
        whole,
        versions,
        deprecated,
        times,
    })
}

impl Packument<'_> {
    pub fn needed(&self, shown: &[bool]) -> HashSet<String> {
        let shown = self.versions.iter().zip(shown).filter(|(_, shown)| **shown);
        let needs = shown.filter_map(|((_, e), _)| serde_json::from_str::<Needs>(e.get()).ok());
        let all =
            needs.flat_map(|n| [n.dependencies, n.optional_dependencies, n.peer_dependencies]);
        let name = |(name, range): (&String, &Value)| {
            let other = range.as_str().and_then(|range| range.strip_prefix("npm:"));
            let other = other.map(|o| o.rfind('@').filter(|at| *at > 0).map_or(o, |at| &o[..at]));
            other.unwrap_or(name).to_owned()
        };
        let mut names = HashSet::new();
        for needs in all {
            names.extend(needs.as_object().into_iter().flatten().map(name));
        }
        names
    }

    pub fn showing(&self, files: &[Announced], shown: &[bool]) -> String {
        let shown: HashSet<&str> = files
            .iter()
            .zip(shown)
            .filter(|(_, shown)| **shown)
            .map(|(file, _)| file.version.as_str())
            .collect();
        let versions = self.versions.iter();
        let versions = versions.filter(|(version, _)| shown.contains(version.as_str()));
        let versions = written(versions.map(|(version, entry)| (version.as_str(), entry.get())));
        let other = |key: &str| matches!(key, "created" | "modified");
        let times = self.times.entries();
        let times = times.filter(|(key, _)| other(key) || shown.contains(key));
        let times = written(times.map(|(key, at)| (key, at.get())));
        let tags = self.tags(&shown);
        let tags = written(tags.iter().map(|(tag, to)| (tag.as_str(), to.as_str())));
        written(self.whole.entries().map(|(key, value)| {
            let value = match key {
                "versions" => &versions,
                "time" => &times,
                "dist-tags" => &tags,
                _ => value.get(),
            };
            (key, value)
        }))
    }

    /// The tags for versions that are shown. `latest` is what `npm install name` takes, so it
    /// goes back to the newest one before it.
    fn tags(&self, shown: &HashSet<&str>) -> Vec<(String, String)> {
        let mut tags = Vec::new();
        for (tag, to) in self.tags.entries() {
            let Some(to) = as_text(to) else { continue };
            let to = match shown.contains(to.as_str()) {
                true => Some(to.as_str()),
                false if tag == "latest" => self.before(&to, shown),
                false => None,
            };
            tags.extend(to.map(|to| (tag.to_owned(), quoted(to))));
        }
        tags
    }

    /// The newest shown version before `version` that is no pre-release; one that its author
    /// marked as not to be used only when there is no other.
    fn before<'s>(&self, version: &str, shown: &HashSet<&'s str>) -> Option<&'s str> {
        let read = |text: &str| match Version::read(Ecosystem::Npm, text) {
            Some(Version::Semantic(version)) => Some(version),
            _ => None,
        };
        // One that cannot be read says nothing of which come before it.
        let limit = read(version)?;
        shown
            .iter()
            .filter_map(|text| Some((read(text)?, *text)))
            .filter(|(v, _)| v.pre.is_empty() && *v < limit)
            .max_by_key(|(v, text)| (!self.deprecated.contains(*text), v.clone()))
            .map(|(_, text)| text)
    }
}
