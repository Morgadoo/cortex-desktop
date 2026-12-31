//! `pnpm-lock.yaml`, layouts 5, 6 and 9 (pnpm 12 also wrote 9 as 12). The layout that pnpm 12 can
//! write as an experiment, 13, is not known here.

use std::collections::HashSet;

use super::{is_git, npm, Found, Members, PackageOrigin, Unread};
use crate::tree::{self, Node};

/// What a project asks for. The last two are in the file's first document: what pnpm itself needs
/// to run in the project.
const ASKED: [&str; 5] = [
    "dependencies",
    "devDependencies",
    "optionalDependencies",
    "configDependencies",
    "packageManagerDependencies",
];

pub(super) fn read(text: &str, found: &mut Found) -> Result<(), Unread> {
    let documents = tree::yaml(text)?;
    if documents.is_empty() {
        return Err(Unread::UnknownLayout);
    }
    for document in &documents {
        let layout = document.text("lockfileVersion");
        let layout = layout.and_then(|v| v.split('.').next());
        let slashes = match layout {
            Some("5") => true,
            Some("6" | "9" | "12") => false,
            _ => return Err(Unread::UnknownLayout),
        };
        read_document(document, slashes, found)?;
        // The last document is the project's.
        let members = document.names("importers").map(str::to_owned);
        found.members = Members::Folders(members.collect());
    }
    Ok(())
}

fn read_document(file: &Node, slashes: bool, found: &mut Found) -> Result<(), Unread> {
    let chosen = chosen(file);
    let Some(packages) = file.get("packages") else {
        // A project that asks for something has packages, or only folders of its own.
        return match chosen.is_empty() {
            true => Ok(()),
            false => Err(Unread::UnknownLayout),
        };
    };
    if !packages.is_map() && *packages != Node::Nothing {
        return Err(Unread::UnknownLayout);
    }
    for (key, entry) in packages.entries() {
        let is_chosen = Some(chosen.contains(without_peers(key)));
        let given = entry.text("version");
        let (name, version) = match slashes {
            true => with_slashes(key),
            false => npm::split(without_peers(key.strip_prefix('/').unwrap_or(key))),
        }
        // Layouts 5 and 6 name what is from no registry by its address, and its name inside.
        .filter(|_| entry.text("name").is_none())
        .or_else(|| Some((entry.text("name")?, key)))
        .ok_or(Unread::UnknownLayout)?;
        let version = version.split("/variants/").next().unwrap_or(version);
        let package = if semver::Version::parse(version).is_ok() {
            found.add(name, Some(version), PackageOrigin::Registry, is_chosen)?
        } else if let Some(version) = of_named_registry(version) {
            found.add(name, Some(version), PackageOrigin::Registry, is_chosen)?
        } else {
            found.add(name, given, origin(version, entry), is_chosen)?
        };
        let from = entry.get("resolution");
        let checksum = from.and_then(|from| from.checksum("integrity"));
        package.checksums.extend(checksum);
    }
    Ok(())
}

/// The keys, without peers, of what the projects ask for, in every way the layouts write them.
fn chosen(file: &Node) -> HashSet<String> {
    // A file of one project has no `importers`: what it asks for is at the top.
    let projects = file.get("importers").into_iter();
    let projects = projects.flat_map(|all| all.entries().map(|(_, project)| project));
    let mut keys = HashSet::new();
    for project in projects.chain([file]) {
        for asked in ASKED.iter().filter_map(|key| project.get(key)) {
            for (name, given) in asked.entries() {
                let Some(version) = given.as_text().or_else(|| given.text("version")) else {
                    continue;
                };
                if version.starts_with("link:") {
                    continue;
                }
                let version = without_peers(version);
                keys.extend([
                    version.to_owned(),
                    format!("{name}@{version}"),
                    format!("/{name}@{version}"),
                    format!("/{name}/{version}"),
                ]);
            }
        }
    }
    keys
}

/// Without the packages it was installed beside, which layouts 6 and later write in brackets.
fn without_peers(key: &str) -> &str {
    key.split_once('(').map_or(key, |(package, _)| package)
}

/// Layout 5: `/name/1.2.3_beside` or `/@scope/name/1.2.3`.
fn with_slashes(key: &str) -> Option<(&str, &str)> {
    let key = key.strip_prefix('/')?;
    let scope = match key.starts_with('@') {
        true => key.find('/')? + 1,
        false => 0,
    };
    let end = scope + key[scope..].find('/')?;
    let version = key[end + 1..].split(['_', '/']).next()?;
    Some((&key[..end], version))
}

/// The version in `registry:1.2.3`, a registry the project gave a name to. A tool built from a
/// crate and a copy of Node.js are written like it and are no package of npm.
fn of_named_registry(version: &str) -> Option<&str> {
    let (registry, version) = version.split_once(':')?;
    let named = !matches!(registry, "runtime" | "crate");
    (named && semver::Version::parse(version).is_ok()).then_some(version)
}

fn origin(address: &str, entry: &Node) -> PackageOrigin {
    let from = entry.get("resolution");
    let says = |key: &str| from.and_then(|from| from.text(key));
    match says("type") {
        Some("git") => return PackageOrigin::Git,
        Some("directory") => return PackageOrigin::Path,
        _ => {}
    }
    let address = says("tarball").unwrap_or(address);
    if says("gitHosted") == Some("true") || is_git(address) {
        PackageOrigin::Git
    } else if address.contains("file:") {
        PackageOrigin::Path
    } else {
        PackageOrigin::Address
    }
}
