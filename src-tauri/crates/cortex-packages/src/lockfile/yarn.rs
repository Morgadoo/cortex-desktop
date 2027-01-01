//! `yarn.lock`: the classic layout of Yarn 1, and the YAML of Yarn 2 to 4 (Berry). Yarn 6, still
//! being made, writes JSON, which is not known here.

use std::collections::HashSet;

use super::{is_git, npm, Found, Members, PackageOrigin, Unread};
use crate::tree::{self, Node};

pub(super) fn read(text: &str, found: &mut Found) -> Result<(), Unread> {
    if text.lines().any(|line| line.starts_with("__metadata:")) {
        berry(text, found)
    } else if text
        .lines()
        .any(|line| line.trim_end() == "# yarn lockfile v1")
    {
        classic(text, found)
    } else {
        Err(Unread::UnknownLayout)
    }
}

/// An entry of the classic layout, as far as it has been read.
#[derive(Default)]
struct Classic<'a> {
    /// What asked for it, such as `name@^1.2.0`: the first is enough to name it.
    asked: &'a str,
    version: Option<&'a str>,
    resolved: Option<&'a str>,
    integrity: Option<&'a str>,
}

/// The classic layout: a line for what was asked, then its facts, two spaces in. It does not say
/// which packages the project chose.
fn classic(text: &str, found: &mut Found) -> Result<(), Unread> {
    found.members = Members::NotSaid;
    let mut open: Option<Classic> = None;
    for line in text.lines() {
        let line = line.trim_end();
        let said = line.trim_start_matches(' ');
        if said.is_empty() || said.starts_with('#') {
            continue;
        }
        match line.len() - said.len() {
            0 => {
                if let Some(entry) = open.take() {
                    add_classic(&entry, found)?;
                }
                let asked = said.strip_suffix(':').ok_or(Unread::Damaged)?;
                let first = match asked.strip_prefix('"') {
                    Some(quoted) => quoted.split('"').next(),
                    None => asked.split(", ").next(),
                };
                open = Some(Classic {
                    asked: first.unwrap_or(asked),
                    ..Classic::default()
                });
            }
            2 => {
                let entry = open.as_mut().ok_or(Unread::Damaged)?;
                match said.split_once(' ') {
                    Some(("version", value)) => entry.version = Some(value.trim_matches('"')),
                    Some(("integrity", value)) => entry.integrity = Some(value.trim_matches('"')),
                    Some(("resolved", value)) => entry.resolved = Some(value.trim_matches('"')),
                    _ if said.contains("integrity") => entry.integrity = Some(""),
                    _ => {}
                }
            }
            // What this package asks for: each has an entry of its own.
            4 => {}
            _ => return Err(Unread::Damaged),
        }
    }
    match open {
        Some(entry) => add_classic(&entry, found),
        None => Ok(()),
    }
}

fn add_classic(entry: &Classic, found: &mut Found) -> Result<(), Unread> {
    let version = entry.version.ok_or(Unread::Damaged)?;
    let (name, range) = npm::split(entry.asked).unwrap_or((entry.asked, ""));
    // `other@npm:name@^1.2.0`: a package installed under another name.
    let real = range.strip_prefix("npm:");
    let name = real.map_or(name, |real| npm::split(real).map_or(real, |(name, _)| name));
    let origin = match entry.resolved {
        _ if range.starts_with("file:") => PackageOrigin::Path,
        // A copy kept beside the project is written as a file name alone.
        Some(address) if address.contains("://") || is_git(address) => npm::origin(address),
        _ => PackageOrigin::Registry,
    };
    // Before Yarn 1.10 it is only after the address.
    let after = || Some(entry.resolved?.split_once('#')?.1);
    let checksum = entry.integrity.or_else(after);
    let package = found.add(name, Some(version), origin, None)?;
    package.checksums.extend(checksum.map(super::kept));
    Ok(())
}

/// Berry: an entry for each package, and one for each folder of the project, which says what it
/// asks for. Its checksums are of the archives Yarn makes itself, which no registry announces.
fn berry(text: &str, found: &mut Found) -> Result<(), Unread> {
    let documents = tree::yaml(text)?;
    let [file] = documents.as_slice() else {
        return Err(Unread::UnknownLayout);
    };
    let layout = file.get("__metadata").and_then(|m| m.text("version"));
    let layout = layout.and_then(|v| v.parse::<u8>().ok());
    if !layout.is_some_and(|v| (4..=10).contains(&v)) {
        return Err(Unread::UnknownLayout);
    }
    let entries = || file.entries().filter(|(key, _)| *key != "__metadata");
    let mut chosen = HashSet::new();
    let mut members = Vec::new();
    for (_, own) in entries().filter(|(_, entry)| is_own(entry)) {
        members.extend(own_folder(own).map(str::to_owned));
        for (name, range) in own.get("dependencies").iter().flat_map(|d| d.entries()) {
            let range = range.as_text().unwrap_or_default();
            // Before layout 7, `npm:` is left out.
            chosen.insert(format!("{name}@{range}"));
            chosen.insert(format!("{name}@npm:{range}"));
        }
    }
    found.members = Members::Folders(members);
    for (asked, entry) in entries().filter(|(_, entry)| !is_own(entry)) {
        let resolution = entry.text("resolution").ok_or(Unread::UnknownLayout)?;
        let (name, from) = npm::split(resolution).ok_or(Unread::UnknownLayout)?;
        let origin = match from.split_once(':') {
            // With changes of the project's own, which leave the version as it is.
            Some(("npm" | "patch", _)) => PackageOrigin::Registry,
            Some(("file" | "portal" | "link" | "exec", _)) => PackageOrigin::Path,
            _ if is_git(from) || from.contains("#commit=") => PackageOrigin::Git,
            _ => PackageOrigin::Address,
        };
        let is_chosen = asked.split(", ").any(|asked| chosen.contains(asked));
        found.add(name, entry.text("version"), origin, Some(is_chosen))?;
    }
    Ok(())
}

/// Whether an entry is a folder of the project.
fn is_own(entry: &Node) -> bool {
    own_folder(entry).is_some()
}

fn own_folder<'n>(entry: &'n Node) -> Option<&'n str> {
    let (_, from) = npm::split(entry.text("resolution")?)?;
    from.strip_prefix("workspace:")
}
