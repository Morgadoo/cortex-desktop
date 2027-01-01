//! What a registry says of a package, and the same without the versions that are not let in
//! (design D3, D6 and D7 of `trusted-packages`).
//!
//! [`Answer::read`] takes the bytes of an answer: npm's packument, PyPI's Simple JSON or a file of
//! the crates.io index. Its [`files`](Answer::files) are the only ones that may be fetched, and
//! [`without`](Answer::without) gives what the tools are shown. What stays, stays as the registry
//! wrote it.

use std::collections::HashSet;

use chrono::{DateTime, Utc};

use crate::checksum::Checksum;
use crate::name::Ecosystem;
use crate::request::{self, Asked, AskedFile};

mod crates;
mod npm;
mod object;
mod pypi;

/// The largest answer read. The largest seen, of npm, has some 80 MB (`renovate`).
pub const LARGEST: usize = 128 << 20;
/// Things inside things; the registries' answers have some ten.
const DEEPEST: usize = 64;
/// The most versions, or files, one answer may have.
const MOST: usize = 200_000;

/// Why an answer is not used.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum BadAnswer {
    #[error("the registry's answer is larger than is read")]
    TooLarge,
    #[error("the registry's answer is not understood")]
    NotUnderstood,
    #[error("the registry answered about another package")]
    AnotherPackage,
}

/// A file that a registry announced.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Announced {
    pub version: String,
    /// The published file's name.
    pub file: String,
    /// Where it is, on one of [`request::HOSTS`].
    pub address: String,
    pub checksum: Checksum,
    /// Of the separate metadata of a Python file, which is at the same address with `.metadata`.
    pub metadata_checksum: Option<Checksum>,
    /// `None` when the registry does not say it, or not as a time.
    pub published: Option<DateTime<Utc>>,
}

impl Announced {
    /// The checksum of what a command asked for: the file, or its separate metadata.
    pub fn checksum_of(&self, asked: &AskedFile) -> Option<&Checksum> {
        match asked.only_metadata {
            true => self.metadata_checksum.as_ref(),
            false => Some(&self.checksum),
        }
    }
}

/// An answer that was understood.
pub struct Answer<'a> {
    files: Vec<Announced>,
    unusable: Vec<String>,
    only_old_files: Vec<String>,
    body: Body<'a>,
}

enum Body<'a> {
    Npm(npm::Packument<'a>),
    PyPi(pypi::Project<'a>),
    Crates(crates::Index<'a>),
}

impl<'a> Answer<'a> {
    /// Reads the answer about the package `name`.
    pub fn read(ecosystem: Ecosystem, name: &str, bytes: &'a [u8]) -> Result<Self, BadAnswer> {
        if bytes.len() > LARGEST {
            return Err(BadAnswer::TooLarge);
        }
        let text = std::str::from_utf8(bytes).map_err(|_| BadAnswer::NotUnderstood)?;
        if is_deep(text) {
            return Err(BadAnswer::NotUnderstood);
        }
        let mut found = Found {
            ecosystem,
            name,
            files: Vec::new(),
            unusable: Vec::new(),
            only_old_files: Vec::new(),
        };
        let body = match ecosystem {
            Ecosystem::Npm => Body::Npm(npm::read(text, &mut found)?),
            Ecosystem::PyPi => Body::PyPi(pypi::read(text, &mut found)?),
            Ecosystem::CratesIo => Body::Crates(crates::read(text, &mut found)?),
        };
        Ok(Self {
            files: found.files,
            unusable: found.unusable,
            only_old_files: found.only_old_files,
            body,
        })
    }

    /// Every file that may be fetched: one for each version, and for Python several.
    pub fn files(&self) -> &[Announced] {
        &self.files
    }

    /// When the first of them was published: how old the package is. One without a time does not
    /// make an old package new.
    pub fn first_published(&self) -> Option<DateTime<Utc>> {
        self.files.iter().filter_map(|file| file.published).min()
    }

    /// The versions, or files of Python, that are never shown: their entry says no checksum, or an
    /// address that the store does not serve, or is about something else.
    pub fn unusable(&self) -> &[String] {
        &self.unusable
    }

    /// The versions of a Python package that are not shown because all their files are of old kinds
    /// that are not served. A tool only says that it did not find them.
    pub fn only_old_files(&self) -> &[String] {
        &self.only_old_files
    }

    /// The names of the packages that the files that are `shown` need. PyPI's answers say none: they
    /// are in each file's metadata ([`required`]).
    pub fn needed(&self, shown: &[bool]) -> HashSet<String> {
        match &self.body {
            Body::Npm(packument) => packument.needed(shown),
            Body::PyPi(_) => HashSet::new(),
            Body::Crates(index) => index.needed(shown),
        }
    }

    /// The file a command asked for, when the registry announced it.
    pub fn file(&self, asked: &AskedFile) -> Option<&Announced> {
        self.files.iter().find(|f| f.file == asked.file)
    }

    /// Announces no separate metadata for the files that `has` does not accept.
    pub fn only_metadata_of(&mut self, has: impl Fn(&Announced) -> bool) {
        let without = self.files.iter_mut().filter(|file| !has(file));
        without.for_each(|file| file.metadata_checksum = None);
    }

    /// The answer with only the files that `let_in` accepts, and what follows from it: versions
    /// without a file, and npm's tags for a version that is not there. When `latest` is one of
    /// those, it becomes the newest one before it.
    pub fn without(&self, let_in: impl FnMut(&Announced) -> bool) -> Vec<u8> {
        let shown: Vec<bool> = self.files.iter().map(let_in).collect();
        match &self.body {
            Body::Npm(packument) => packument.showing(&self.files, &shown),
            Body::PyPi(project) => project.showing(&self.files, &shown),
            Body::Crates(index) => index.showing(&shown),
        }
        .into_bytes()
    }
}

/// What is found while an answer is read.
struct Found<'n> {
    ecosystem: Ecosystem,
    name: &'n str,
    files: Vec<Announced>,
    unusable: Vec<String>,
    only_old_files: Vec<String>,
}

impl Found<'_> {
    /// Whether `name` is the package that was asked about.
    fn is_about(&self, name: &str) -> bool {
        let normal = |name| self.ecosystem.normal(name);
        normal(name).is_some() && normal(name) == normal(self.name)
    }

    /// The file at `address`, when a command could ask for it: on a listed host, in the
    /// registry's own form, and of this package.
    fn at(&self, address: &str) -> Option<AskedFile> {
        let (host, path) = address.strip_prefix("https://")?.split_once('/')?;
        match request::asked("GET", host, &format!("/{path}")) {
            Ok(Asked::File(file)) => {
                let here = file.ecosystem == self.ecosystem && !file.only_metadata;
                (here && self.is_about(&file.name)).then_some(file)
            }
            _ => None,
        }
    }

    /// Adds what an entry announces, or its label to those that are unusable; false for these.
    fn add(&mut self, label: &str, announced: Option<Announced>) -> bool {
        let usable = announced.is_some();
        match announced {
            Some(announced) => self.files.push(announced),
            None => self.unusable.push(label.chars().take(200).collect()),
        }
        usable
    }
}

/// The names that the separate metadata of a Python file says it needs.
pub fn required(metadata: &str) -> HashSet<String> {
    let head = metadata.lines().take_while(|line| !line.is_empty());
    let needs = head.filter_map(|line| line.strip_prefix("Requires-Dist:"));
    let of_name = |c: char| c.is_ascii_alphanumeric() || "-_.".contains(c);
    let name = |need: &str| need.trim().split(|c| !of_name(c)).next().map(str::to_owned);
    needs.filter_map(name).collect()
}

fn time(text: &str) -> Option<DateTime<Utc>> {
    text.parse().ok()
}

/// Whether there are more things inside things than any answer has. The JSON reader passes over
/// what is kept as it is without a limit of its own.
fn is_deep(text: &str) -> bool {
    let (mut depth, mut in_text, mut escaped) = (0_usize, false, false);
    for byte in text.bytes() {
        match byte {
            _ if escaped => escaped = false,
            b'\\' if in_text => escaped = true,
            b'"' => in_text = !in_text,
            _ if in_text => {}
            b'[' | b'{' => depth += 1,
            b']' | b'}' => depth = depth.saturating_sub(1),
            _ => {}
        }
        if depth > DEEPEST {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests;
