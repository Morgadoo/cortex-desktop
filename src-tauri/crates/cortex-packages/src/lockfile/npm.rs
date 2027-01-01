//! `package-lock.json` and `npm-shrinkwrap.json`, layouts 1 to 3.

use std::collections::HashSet;

use super::{is_git, Found, Members, PackageOrigin, Unread};
use crate::tree::{self, Node};

const INSTALLED: &str = "node_modules/";
/// Levels of a folder of the project, and bytes of its name. Real lockfiles have up to 5 and 51.
const DEEPEST: usize = 32;
const LONGEST: usize = 1024;

pub(super) fn read(text: &str, found: &mut Found) -> Result<(), Unread> {
    let file = tree::json(text)?;
    match file.text("lockfileVersion") {
        Some("1") => nested(&file, found),
        Some("2" | "3") => by_place(&file, found),
        _ => Err(Unread::UnknownLayout),
    }
}

/// Layouts 2 and 3: one entry for each place in `node_modules`, and one for each folder of the
/// project itself, which says what it asks for.
fn by_place(file: &Node, found: &mut Found) -> Result<(), Unread> {
    let places = file
        .get("packages")
        .filter(|p| p.is_map())
        .ok_or(Unread::UnknownLayout)?;
    let known: HashSet<&str> = places.entries().map(|(place, _)| place).collect();
    let mut chosen = HashSet::new();
    let mut members = Vec::new();
    for (own, entry) in places
        .entries()
        .filter(|(place, _)| name_in(place).is_none())
    {
        if own.len() > LONGEST || own.split('/').count() > DEEPEST {
            return Err(Unread::TooMany);
        }
        members.push(own.to_owned());
        let asked = [
            "dependencies",
            "devDependencies",
            "optionalDependencies",
            "peerDependencies",
        ];
        for name in asked.iter().flat_map(|key| entry.names(key)) {
            chosen.extend(nearest(own, name, &known));
        }
    }
    found.members = Members::Folders(members);
    for (place, entry) in places.entries() {
        let Some(name) = name_in(place) else { continue };
        // A link to a folder of the project, which has its own entry.
        if entry.text("link") == Some("true") {
            continue;
        }
        if !entry.is_map() {
            return Err(Unread::UnknownLayout);
        }
        // A package installed under another name says its own.
        let name = entry.text("name").unwrap_or(name);
        let origin = entry
            .text("resolved")
            .map_or(PackageOrigin::Registry, origin);
        let is_chosen = Some(chosen.contains(place));
        let package = found.add(name, entry.text("version"), origin, is_chosen)?;
        let checksum = entry.checksum("integrity");
        package.checksums.extend(checksum);
    }
    Ok(())
}

/// The package name of a place, or `None` for a folder of the project.
fn name_in(place: &str) -> Option<&str> {
    let at = place.rfind(INSTALLED)?;
    let whole = at == 0 || place[..at].ends_with('/');
    whole.then(|| &place[at + INSTALLED.len()..])
}

/// Where the folder `own` finds the package `name`: in itself, else in the folders above it.
fn nearest(own: &str, name: &str, known: &HashSet<&str>) -> Option<String> {
    let mut folder = Some(own);
    while let Some(at) = folder {
        let place = match at {
            "" => format!("{INSTALLED}{name}"),
            at => format!("{at}/{INSTALLED}{name}"),
        };
        if known.contains(place.as_str()) {
            return Some(place);
        }
        folder = match at {
            "" => None,
            at => Some(at.rsplit_once('/').map_or("", |(above, _)| above)),
        };
    }
    None
}

/// Layout 1: packages inside the ones that brought them. At the top, those the project chose are
/// not told apart from those that were moved up.
fn nested(file: &Node, found: &mut Found) -> Result<(), Unread> {
    let mut waiting = vec![(file, None)];
    while let Some((holder, chosen)) = waiting.pop() {
        let Some(inside) = holder.get("dependencies") else {
            continue;
        };
        if !inside.is_map() {
            return Err(Unread::UnknownLayout);
        }
        for (name, entry) in inside.entries() {
            let version = entry.text("version").ok_or(Unread::UnknownLayout)?;
            waiting.push((entry, Some(false)));
            let checksum = entry.checksum("integrity");
            // `npm:name@1.2.3`: a package installed under another name.
            if let Some((name, version)) = version.strip_prefix("npm:").and_then(split) {
                let package = found.add(name, Some(version), PackageOrigin::Registry, chosen)?;
                package.checksums.extend(checksum);
            } else if semver::Version::parse(version).is_ok() {
                let origin = entry
                    .text("resolved")
                    .map_or(PackageOrigin::Registry, origin);
                let package = found.add(name, Some(version), origin, chosen)?;
                package.checksums.extend(checksum);
            } else {
                found.add(name, None, origin(version), chosen)?;
            }
        }
    }
    Ok(())
}

/// `name@rest`, where the name may start with a scope: `@scope/name@rest`.
pub(super) fn split(text: &str) -> Option<(&str, &str)> {
    let at = text.char_indices().skip(1).find(|(_, c)| *c == '@')?.0;
    Some((&text[..at], &text[at + 1..]))
}

/// Where the package at `address` comes from. A registry's files have `/-/` before their name.
pub(super) fn origin(address: &str) -> PackageOrigin {
    let on_web = address.starts_with("https://") || address.starts_with("http://");
    let of_registry = address
        .split_once("/-/")
        .is_some_and(|(_, file)| !file.starts_with("archive/"))
        // GitHub's registry has files of another form.
        || address
            .split_once("://")
            .is_some_and(|(_, place)| place.starts_with("npm.pkg.github.com/"));
    if on_web && of_registry {
        PackageOrigin::Registry
    } else if is_git(address) {
        PackageOrigin::Git
    } else if on_web {
        PackageOrigin::Address
    } else if address.starts_with("file:") || address.starts_with(['.', '/']) {
        PackageOrigin::Path
    } else {
        // Such as `owner/repository`, GitHub's short form.
        PackageOrigin::Git
    }
}
