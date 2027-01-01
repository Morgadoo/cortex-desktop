//! What a package tool asks the store for (design D4 of `trusted-packages`).
//!
//! A command's request is never forwarded. Its method, host and path are read here, by the grammar
//! of each registry, into the few things the store knows how to ask for itself. All else is
//! refused, also what a registry would answer: a path can carry a message out.

use crate::answer::{self, Announced};
use crate::files;
use crate::name::Ecosystem;
use crate::version::Version;

/// The only hosts the store answers for, and the only ones it may contact.
pub const HOSTS: [&str; 5] = [NPM, PYPI, PYPI_FILES, CRATES_INDEX, CRATES_FILES];

const NPM: &str = "registry.npmjs.org";
const PYPI: &str = "pypi.org";
const PYPI_FILES: &str = "files.pythonhosted.org";
const CRATES_INDEX: &str = "index.crates.io";
const CRATES_FILES: &str = "static.crates.io";

/// Longer than any address of a package.
const LONGEST: usize = 1024;

/// What a request is for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asked {
    /// What a registry says of a package: its versions and their files.
    Metadata { ecosystem: Ecosystem, name: String },
    /// The file of a version, which has to be among those its registry announced.
    File(AskedFile),
    /// The settings of the crates.io index, always the same ([`crates_config`]).
    CratesConfig,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AskedFile {
    pub ecosystem: Ecosystem,
    /// As the registry writes it. For Python, where the file's name can write it in another way,
    /// in the one form of [`Ecosystem::normal`].
    pub name: String,
    pub version: String,
    /// The published file's name.
    pub file: String,
    /// The separate metadata of a Python file (PEP 658), and not the file.
    pub only_metadata: bool,
}

/// Why nothing is served. The text is for the assistant, in the command's result.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Refused {
    #[error("packages can only be read here, with GET")]
    Method,
    #[error("only the registries of npm, PyPI and crates.io can be reached here")]
    Host,
    #[error("this address is not one of a package's metadata or files")]
    Address,
}

/// What crates.io says of its index. Without `api`, as nothing can be published from here.
pub fn crates_config() -> String {
    format!(r#"{{"dl":"https://{CRATES_FILES}/crates"}}"#)
}

/// The host in `CONNECT host:443`, which is how a tool asks a proxy for a connection.
pub fn connects_to(target: &str) -> Result<&'static str, Refused> {
    let host = target.strip_suffix(":443").ok_or(Refused::Host)?;
    let listed = HOSTS.into_iter().find(|listed| *listed == host);
    listed.ok_or(Refused::Host)
}

/// Where the file of a crate is.
pub(crate) fn crate_address(name: &str, version: &str) -> String {
    format!("https://{CRATES_FILES}/crates/{name}/{version}/download")
}

/// What the store asks a registry for, made here from what was understood and from nothing that a
/// command wrote. It is all that a request may have.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fetch {
    pub address: String,
    pub accept: &'static str,
    /// More bytes than this are not read.
    pub most: u64,
}

impl Fetch {
    /// The metadata of a package. `name` is as the registry writes it.
    pub fn metadata(ecosystem: Ecosystem, name: &str) -> Self {
        let (host, path, accept) = match ecosystem {
            // The short form has no times.
            Ecosystem::Npm => (NPM, name.replace('/', "%2f"), "application/json"),
            Ecosystem::PyPi => {
                let accept = "application/vnd.pypi.simple.v1+json";
                (PYPI, format!("simple/{name}/"), accept)
            }
            Ecosystem::CratesIo => {
                let name = name.to_ascii_lowercase();
                let folders = index_folders(&name).join("/");
                (CRATES_INDEX, format!("{folders}/{name}"), "text/plain")
            }
        };
        Self {
            address: format!("https://{host}/{path}"),
            accept,
            most: answer::LARGEST as u64,
        }
    }

    /// Whether it is for a file, whose bytes alone say what it is.
    pub fn is_file(&self) -> bool {
        self.accept == "*/*"
    }

    /// The same at `address`, where its registry sent it on to: only for the same package, or the
    /// same file.
    pub fn gone_on_to(self, address: String) -> Option<Self> {
        let same = at(&address).is_some_and(|there| Some(there) == at(&self.address));
        same.then_some(Self { address, ..self })
    }

    /// A file that its registry announced, or the separate metadata of a Python one.
    pub fn file(announced: &Announced, only_metadata: bool) -> Self {
        let end = if only_metadata { ".metadata" } else { "" };
        Self {
            address: format!("{}{end}", announced.address),
            accept: "*/*",
            most: files::LARGEST,
        }
    }
}

/// What is at `address`, read as a command's request is: a listed host alone, without a port or a
/// user's name, and a path without a query.
fn at(address: &str) -> Option<Asked> {
    let (host, path) = address.strip_prefix("https://")?.split_once('/')?;
    asked("GET", host, &format!("/{path}")).ok()
}

/// Reads a request. `host` is the one the connection was opened for and `path` what the request
/// line has after it, as it was written.
pub fn asked(method: &str, host: &str, path: &str) -> Result<Asked, Refused> {
    if method != "GET" {
        return Err(Refused::Method);
    }
    if !HOSTS.contains(&host) {
        return Err(Refused::Host);
    }
    let parts = parts(path).ok_or(Refused::Address)?;
    let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
    let asked = match host {
        NPM => npm(&parts),
        PYPI => pypi(&parts),
        PYPI_FILES => pypi_file(&parts),
        CRATES_INDEX => crates_index(&parts),
        _ => crates_file(&parts),
    };
    asked.ok_or(Refused::Address)
}

/// The parts of a path between its slashes. The only encodings are the two that the tools use, in
/// the only place they use them: `%2f` in npm's names with a scope, and `%2B` for a `+`.
fn parts(path: &str) -> Option<Vec<String>> {
    let plain = |c: char| c.is_ascii_alphanumeric() || "/%@+!~._-".contains(c);
    let rest = path.strip_prefix('/')?;
    if path.len() > LONGEST || !path.chars().all(plain) {
        return None;
    }
    let mut found = Vec::new();
    for (at, part) in rest.split('/').enumerate() {
        let part = part.replace("%2B", "+").replace("%2b", "+");
        let scoped = part.replace("%2F", "/").replace("%2f", "/");
        if at == 0 && part.starts_with('@') && scoped != part {
            let (scope, name) = scoped.split_once('/')?;
            found.extend([scope.to_owned(), name.to_owned()]);
        } else {
            found.push(part);
        }
    }
    let odd = |part: &String| part.contains(['%', '/']) || part == "." || part == "..";
    (!found.iter().any(odd)).then_some(found)
}

/// `/name`, `/@scope/name`, `/name/-/name-1.2.3.tgz` or `/@scope/name/-/name-1.2.3.tgz`.
fn npm(parts: &[&str]) -> Option<Asked> {
    let ecosystem = Ecosystem::Npm;
    let (name, last, rest) = match parts {
        [scope, name, rest @ ..] if scope.starts_with('@') => {
            if !is_npm_name(&scope[1..]) || !is_npm_name(name) {
                return None;
            }
            (format!("{scope}/{name}"), *name, rest)
        }
        [name, rest @ ..] if is_npm_name(name) => ((*name).to_owned(), *name, rest),
        _ => return None,
    };
    if name.len() > 214 {
        return None;
    }
    match rest {
        [] => Some(Asked::Metadata { ecosystem, name }),
        ["-", file] => {
            let version = file.strip_suffix(".tgz")?.strip_prefix(last)?;
            let version = version.strip_prefix('-')?;
            Version::read(ecosystem, version)?;
            Some(Asked::File(AskedFile {
                ecosystem,
                name,
                version: version.to_owned(),
                file: (*file).to_owned(),
                only_metadata: false,
            }))
        }
        _ => None,
    }
}

/// Capitals, `~` and `!` are in old names. The rest of what npm once took is not served.
fn is_npm_name(name: &str) -> bool {
    let of_name = |c: char| c.is_ascii_alphanumeric() || "-_.~!".contains(c);
    name.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        && name != "-"
        && name.chars().all(of_name)
}

/// `/simple/name/`, with the name in any form: PyPI sends the others on to the normal one.
fn pypi(parts: &[&str]) -> Option<Asked> {
    let (["simple", name] | ["simple", name, ""]) = parts else {
        return None;
    };
    let ecosystem = Ecosystem::PyPi;
    is_word(name, "-_.").then_some(())?;
    let name = ecosystem.normal(name)?;
    Some(Asked::Metadata { ecosystem, name })
}

/// `/packages/ab/cd/<60 digits>/name-1.2.3.tar.gz`, and the same with `.metadata`.
fn pypi_file(parts: &[&str]) -> Option<Asked> {
    let ["packages", a, b, rest, asked] = parts else {
        return None;
    };
    let lower_hex = |text: &str| text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    if (a.len(), b.len(), rest.len()) != (2, 2, 60) || ![a, b, rest].iter().all(|p| lower_hex(p)) {
        return None;
    }
    let file = asked.strip_suffix(".metadata").unwrap_or(asked);
    let (name, version) = python_file(file)?;
    Some(Asked::File(AskedFile {
        ecosystem: Ecosystem::PyPi,
        name,
        version,
        file: file.to_owned(),
        only_metadata: file != *asked,
    }))
}

/// The name, in its normal form, and the version of a file of PyPI. `None` for the old kinds, which
/// are not served.
pub(crate) fn python_file(file: &str) -> Option<(String, String)> {
    let ecosystem = Ecosystem::PyPi;
    if !is_word(file, "-_.+!") {
        return None;
    }
    let known = |name: &str, version: &str| {
        Version::read(ecosystem, version)?;
        is_word(name, "-_.").then_some(())?;
        Some((ecosystem.normal(name)?, version.to_owned()))
    };
    if let Some(stem) = file.strip_suffix(".whl") {
        // name-version(-build)?-python-abi-platform
        let fields: Vec<&str> = stem.split('-').collect();
        return match fields[..] {
            [name, version, _, _, _] | [name, version, _, _, _, _] => known(name, version),
            _ => None,
        };
    }
    let packed = [
        ".tar.gz", ".zip", ".tar.bz2", ".tgz", ".tar.xz", ".tar.Z", ".tar",
    ];
    let stem = packed.iter().find_map(|end| file.strip_suffix(end))?;
    // Old files write `-` in names too: the version is after the first one that leaves one.
    let mut cuts = stem.match_indices('-').map(|(at, _)| at);
    cuts.find_map(|at| known(&stem[..at], &stem[at + 1..]))
}

/// `/config.json`, or a name behind the folders that its first letters give: `/se/rd/serde`.
fn crates_index(parts: &[&str]) -> Option<Asked> {
    if let ["config.json"] = parts {
        return Some(Asked::CratesConfig);
    }
    let (name, folders) = parts.split_last()?;
    if !is_crate_name(name) || name.chars().any(|c| c.is_ascii_uppercase()) {
        return None;
    }
    (folders == index_folders(name)).then(|| Asked::Metadata {
        ecosystem: Ecosystem::CratesIo,
        name: (*name).to_owned(),
    })
}

/// The folders of the index that a name is in; the name has only ASCII.
fn index_folders(name: &str) -> Vec<&str> {
    match name.len() {
        0 | 1 => vec!["1"],
        2 => vec!["2"],
        3 => vec!["3", &name[..1]],
        _ => vec![&name[..2], &name[2..4]],
    }
}

/// `/crates/name/1.2.3/download`.
fn crates_file(parts: &[&str]) -> Option<Asked> {
    let ["crates", name, version, "download"] = parts else {
        return None;
    };
    let ecosystem = Ecosystem::CratesIo;
    is_crate_name(name).then_some(())?;
    Version::read(ecosystem, version)?;
    Some(Asked::File(AskedFile {
        ecosystem,
        name: (*name).to_owned(),
        version: (*version).to_owned(),
        file: format!("{name}-{version}.crate"),
        only_metadata: false,
    }))
}

fn is_crate_name(name: &str) -> bool {
    let of_name = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    name.len() <= 64
        && name.starts_with(|c: char| c.is_ascii_alphabetic())
        && name.chars().all(of_name)
}

/// Letters, numbers and `also`, starting with a letter or a number.
fn is_word(text: &str, also: &str) -> bool {
    text.starts_with(|c: char| c.is_ascii_alphanumeric())
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || also.contains(c))
}

#[cfg(test)]
mod tests;
