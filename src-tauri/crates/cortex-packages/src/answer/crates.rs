//! A file of the crates.io index: one line of JSON for each version.

use std::collections::HashSet;

use serde::Deserialize;

use super::{time, Announced, BadAnswer, Found, MOST};
use crate::checksum::Checksum;
use crate::ranges::{ask, Ask};
use crate::request;

pub(super) struct Index<'a> {
    /// Those that can be served, in the order of the files.
    lines: Vec<&'a str>,
}

/// What is needed of a line.
#[derive(Deserialize)]
struct Line {
    name: String,
    vers: String,
    cksum: String,
    pubtime: Option<String>,
}

#[derive(Deserialize)]
struct Needs {
    deps: Vec<Need>,
}

#[derive(Deserialize)]
struct Need {
    name: String,
    /// The crate's own name, where `name` is another for it.
    package: Option<String>,
    req: String,
}

pub(super) fn read<'a>(text: &'a str, found: &mut Found) -> Result<Index<'a>, BadAnswer> {
    let mut lines = Vec::new();
    let mut versions = HashSet::new();
    for (number, text) in text.lines().filter(|line| !line.is_empty()).enumerate() {
        if number >= MOST {
            return Err(BadAnswer::NotUnderstood);
        }
        let line: Line = serde_json::from_str(text).map_err(|_| BadAnswer::NotUnderstood)?;
        if !found.is_about(&line.name) {
            return Err(BadAnswer::AnotherPackage);
        }
        let (name, version) = (&line.name, &line.vers);
        let address = request::crate_address(name, version);
        // `1.0.0%2Babc` in an address is `1.0.0+abc`, and here it is no version.
        let asked = found.at(&address).filter(|f| f.version == *version);
        let announced = asked.and_then(|asked| {
            versions.insert(version.clone()).then_some(())?;
            Some(Announced {
                version: asked.version,
                file: asked.file,
                address,
                checksum: Checksum::sha256(&line.cksum)?,
                metadata_checksum: None,
                published: line.pubtime.as_deref().and_then(time),
            })
        });
        if found.add(version, announced) {
            lines.push(text);
        }
    }
    Ok(Index { lines })
}

impl Index<'_> {
    pub fn needed(&self, shown: &[bool]) -> HashSet<Ask> {
        let shown = self.lines.iter().zip(shown).filter(|(_, shown)| **shown);
        let needs = shown.filter_map(|(line, _)| serde_json::from_str::<Needs>(line).ok());
        let needs = needs.flat_map(|needs| needs.deps);
        let asked = |n: Need| ask(&n.package.unwrap_or(n.name), &n.req);
        needs.map(asked).collect()
    }

    pub fn showing(&self, shown: &[bool]) -> String {
        let lines = self.lines.iter().zip(shown).filter(|(_, shown)| **shown);
        lines.map(|(line, _)| format!("{line}\n")).collect()
    }
}
