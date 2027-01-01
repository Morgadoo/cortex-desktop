//! Lockfiles: the files where a package tool writes the exact versions a project uses.
//!
//! [`read`] gives what one file says, or why it is not known. An empty list means that the file
//! was understood and names no package.

use std::collections::btree_map::{BTreeMap, Entry};
use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::name::Ecosystem;
use crate::tree::Node;
use crate::version::LONGEST;

mod cargo;
mod committed;
mod npm;
mod pnpm;
mod python;
mod requirements;
#[cfg(test)]
mod tests;
mod yarn;

pub use committed::Committed;

/// The largest file read. The largest found in public projects have about 10 MB.
pub const LARGEST: usize = 16 << 20;
/// The most packages one file may name.
pub const MOST_PACKAGES: usize = 50_000;
/// npm can write several checksums in one text; the longest found in real files has two, in 191.
const LONGEST_CHECKSUM: usize = 512;
/// The most looks for checksums that old layouts keep apart from the packages: 10,000 of each.
const MOST_LOOKS: usize = 100_000_000;

/// The files that are read, by their names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LockfileKind {
    Npm,
    Pnpm,
    Yarn,
    Uv,
    Poetry,
    Requirements,
    Cargo,
}

impl LockfileKind {
    /// Which one a file called `name` is.
    pub fn of(name: &str) -> Option<Self> {
        Some(match name {
            // The second is the first under another name, for a package that is published.
            "package-lock.json" | "npm-shrinkwrap.json" => Self::Npm,
            "pnpm-lock.yaml" => Self::Pnpm,
            "yarn.lock" => Self::Yarn,
            "uv.lock" => Self::Uv,
            "poetry.lock" => Self::Poetry,
            "Cargo.lock" => Self::Cargo,
            // Also `requirements-dev.txt` and `dev-requirements.txt`, which nothing names.
            _ if name.contains("requirements") && name.ends_with(".txt") => Self::Requirements,
            _ => return None,
        })
    }

    pub fn ecosystem(self) -> Ecosystem {
        match self {
            Self::Npm | Self::Pnpm | Self::Yarn => Ecosystem::Npm,
            Self::Uv | Self::Poetry | Self::Requirements => Ecosystem::PyPi,
            Self::Cargo => Ecosystem::CratesIo,
        }
    }
}

/// Why nothing is known from a file.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, thiserror::Error,
)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum Unread {
    #[error("the file is larger than is read")]
    TooLarge,
    #[error("the file names more than is read")]
    TooMany,
    #[error("the file is damaged")]
    Damaged,
    #[error("the file has a layout that is not known")]
    UnknownLayout,
}

/// Where a package comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum PackageOrigin {
    /// A registry: the official one, or another that the project names.
    Registry,
    Git,
    /// A file or a folder of a computer.
    Path,
    /// A file at an address that is no registry's.
    Address,
}

/// A package a project uses. Its own ones (the members of a workspace) are left out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct Package {
    pub ecosystem: Ecosystem,
    /// As the file writes it. Text from a stranger: only ever shown as text.
    pub name: String,
    /// `None` when the file does not say the exact one.
    pub version: Option<String>,
    pub origin: PackageOrigin,
    /// Whether the project chose it (true) or another package brought it (false); `None` when
    /// the file does not say.
    pub chosen: Option<bool>,
    /// The checksums of its files, as the file writes them; none when it has none that a registry
    /// announces too. One that is there and cannot be understood is empty, or no checksum.
    #[serde(skip)]
    pub checksums: Vec<String>,
}

/// Something a file leaves out, so that its list is not all the project uses.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum Gap {
    /// It sends to another file, by this name.
    OtherFile { name: String },
    /// This line says something that is not followed.
    Line { line: usize },
    /// It has what the project chose and not what those packages bring.
    WhatTheyBring,
}

/// The folders whose needs a lockfile has beside those of its own folder: a workspace's members.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Members {
    /// By folder, from the lockfile's and with `/`.
    Folders(Vec<String>),
    /// By the name each gives itself.
    Names(Vec<String>),
    /// The file does not say whether there are any.
    NotSaid,
}

impl Default for Members {
    fn default() -> Self {
        Self::Folders(Vec::new())
    }
}

/// What a file says.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Contents {
    /// By name, each version once.
    pub packages: Vec<Package>,
    pub gaps: Vec<Gap>,
    pub members: Members,
}

/// Reads a lockfile.
pub fn read(kind: LockfileKind, bytes: &[u8]) -> Result<Contents, Unread> {
    if bytes.len() > LARGEST {
        return Err(Unread::TooLarge);
    }
    let text = text(bytes)?;
    // Two versions of the file, left by a merge that was not finished.
    if text.lines().any(|line| line.starts_with("<<<<<<< ")) {
        return Err(Unread::Damaged);
    }
    let mut found = Found::new(kind.ecosystem());
    match kind {
        LockfileKind::Npm => npm::read(&text, &mut found),
        LockfileKind::Pnpm => pnpm::read(&text, &mut found),
        LockfileKind::Yarn => yarn::read(&text, &mut found),
        LockfileKind::Uv => python::uv(&text, &mut found),
        LockfileKind::Poetry => python::poetry(&text, &mut found),
        LockfileKind::Requirements => requirements::read(&text, &mut found),
        LockfileKind::Cargo => cargo::read(&text, &mut found),
    }?;
    Ok(Contents {
        packages: found.packages.into_values().collect(),
        gaps: found.gaps,
        members: found.members,
    })
}

/// The file's text. PowerShell writes `pip freeze > requirements.txt` as UTF-16.
fn text(bytes: &[u8]) -> Result<String, Unread> {
    let wide = |rest: &[u8], unit: fn([u8; 2]) -> u16| {
        let (pairs, []) = rest.as_chunks::<2>() else {
            return Err(Unread::Damaged);
        };
        let units: Vec<u16> = pairs.iter().map(|pair| unit(*pair)).collect();
        String::from_utf16(&units).map_err(|_| Unread::Damaged)
    };
    let text = match bytes {
        [0xff, 0xfe, rest @ ..] => wide(rest, u16::from_le_bytes)?,
        [0xfe, 0xff, rest @ ..] => wide(rest, u16::from_be_bytes)?,
        [0xef, 0xbb, 0xbf, rest @ ..] | rest => std::str::from_utf8(rest)
            .map_err(|_| Unread::Damaged)?
            .to_owned(),
    };
    match text.contains('\0') {
        true => Err(Unread::Damaged),
        false => Ok(text),
    }
}

/// Whether the project chose a package that is in two places: chosen in one is chosen.
pub fn chosen_in_either(one: Option<bool>, other: Option<bool>) -> Option<bool> {
    match (one, other) {
        (Some(true), _) | (_, Some(true)) => Some(true),
        (Some(false), Some(false)) => Some(false),
        _ => None,
    }
}

/// What is found while a file is read.
struct Found {
    ecosystem: Ecosystem,
    packages: BTreeMap<(String, Option<String>, PackageOrigin), Package>,
    gaps: Vec<Gap>,
    members: Members,
}

impl Found {
    fn new(ecosystem: Ecosystem) -> Self {
        Self {
            ecosystem,
            packages: BTreeMap::new(),
            gaps: Vec::new(),
            members: Members::default(),
        }
    }

    /// Adds a package, and gives it for its checksums. A name no package can have means that the file is not what it seems; a
    /// version that is no text for one is not known.
    fn add(
        &mut self,
        name: &str,
        version: Option<&str>,
        origin: PackageOrigin,
        chosen: Option<bool>,
    ) -> Result<&mut Package, Unread> {
        let normal = self.ecosystem.normal(name).ok_or(Unread::Damaged)?;
        let odd = |c: char| c.is_whitespace() || c.is_control();
        let version = version
            .filter(|v| !v.is_empty() && v.len() <= LONGEST && !v.contains(odd))
            .map(str::to_owned);
        let full = self.packages.len() >= MOST_PACKAGES;
        match self.packages.entry((normal, version.clone(), origin)) {
            Entry::Occupied(entry) => {
                let known = entry.into_mut();
                known.chosen = chosen_in_either(known.chosen, chosen);
                Ok(known)
            }
            Entry::Vacant(_) if full => Err(Unread::TooMany),
            Entry::Vacant(entry) => Ok(entry.insert(Package {
                ecosystem: self.ecosystem,
                name: name.to_owned(),
                version,
                origin,
                chosen,
                checksums: Vec::new(),
            })),
        }
    }
}

/// A checksum as it is kept: empty when it is longer than any.
pub(crate) fn kept(checksum: &str) -> String {
    let fits = |text: &&str| text.len() <= LONGEST_CHECKSUM;
    Some(checksum).filter(fits).unwrap_or_default().to_owned()
}

/// The packages of a file that has them as a list. Without one, or with anything else in it, the
/// file is not what it seems.
fn listed<'n, 'a>(file: &'n Node<'a>) -> Result<&'n [Node<'a>], Unread> {
    let apart = file.get("metadata");
    let apart = apart
        .into_iter()
        .chain(apart.and_then(|all| all.get("files")));
    let apart: usize = apart.map(|all| all.entries().count()).sum();
    match file.get("package") {
        Some(Node::List(all)) if all.len() * apart > MOST_LOOKS => Err(Unread::TooMany),
        Some(Node::List(packages)) if packages.iter().all(Node::is_map) => Ok(packages),
        _ => Err(Unread::UnknownLayout),
    }
}

/// What a project asks for by name, with the version only where a name alone would not do.
#[derive(Default)]
struct Asked(HashMap<String, HashSet<Option<String>>>);

impl Asked {
    fn add(&mut self, name: &str, version: Option<&str>) {
        let versions = self.0.entry(name.to_owned()).or_default();
        versions.insert(version.map(str::to_owned));
    }

    fn has(&self, name: &str, version: &str) -> bool {
        self.0
            .get(name)
            .is_some_and(|v| v.contains(&None) || v.contains(&Some(version.to_owned())))
    }
}

/// Whether an address is a git repository, or the archive a git host makes of one.
fn is_git(address: &str) -> bool {
    let hosts = ["codeload.github.com/", "gitlab.com/api/", "bitbucket.org/"];
    let place = address.split_once("://").map_or(address, |(_, rest)| rest);
    [
        "git+",
        "git:",
        "git@",
        "github:",
        "gitlab:",
        "bitbucket:",
        "gist:",
    ]
    .iter()
    .any(|start| address.starts_with(start))
        || address
            .split(['#', '?'])
            .next()
            .is_some_and(|a| a.ends_with(".git"))
        || hosts.iter().any(|host| place.starts_with(host))
}
