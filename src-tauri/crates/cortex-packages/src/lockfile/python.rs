//! `uv.lock` and `poetry.lock`.

use super::{listed, Asked, Found, Members, PackageOrigin, Unread};
use crate::tree::{self, Node};

/// `uv.lock`, layout 1.
pub(super) fn uv(text: &str, found: &mut Found) -> Result<(), Unread> {
    let file = tree::toml(text)?;
    if file.text("version") != Some("1") {
        return Err(Unread::UnknownLayout);
    }
    let packages = listed(&file)?;
    let mut chosen = Asked::default();
    let mut members = Vec::new();
    for own in packages.iter().filter(|p| is_own(p)) {
        let folders = own.get("source").into_iter().flat_map(|s| s.entries());
        members.extend(folders.filter_map(|(_, folder)| folder.as_text().map(str::to_owned)));
        let groups = ["optional-dependencies", "dev-dependencies"];
        let groups = groups.iter().filter_map(|key| own.get(key));
        let grouped = groups.flat_map(|g| g.entries().map(|(_, asked)| asked));
        for asked in own.get("dependencies").into_iter().chain(grouped) {
            let Node::List(asked) = asked else { continue };
            for one in asked {
                chosen.add(one.text("name").unwrap_or_default(), one.text("version"));
            }
        }
    }
    found.members = Members::Folders(members);
    for package in packages.iter().filter(|p| !is_own(p)) {
        let name = package.text("name").ok_or(Unread::UnknownLayout)?;
        let source = package.get("source").ok_or(Unread::UnknownLayout)?;
        let origin = match source.entries().next() {
            Some(("registry", _)) => PackageOrigin::Registry,
            Some(("git", _)) => PackageOrigin::Git,
            Some(("url", _)) => PackageOrigin::Address,
            Some(("path" | "directory", _)) => PackageOrigin::Path,
            _ => return Err(Unread::UnknownLayout),
        };
        let version = package.text("version");
        let is_chosen = chosen.has(name, version.unwrap_or_default());
        let files = package.list("wheels").iter().chain(package.get("sdist"));
        let checksums = files.filter_map(|file| file.checksum("hash"));
        let added = found.add(name, version, origin, Some(is_chosen))?;
        added.checksums.extend(checksums);
    }
    Ok(())
}

/// Whether a package of `uv.lock` is the project itself, or a member of it.
fn is_own(package: &Node) -> bool {
    let mut source = package.names("source");
    source.any(|kind| matches!(kind, "editable" | "virtual"))
}

/// `poetry.lock`, from Poetry 1 and 2. It does not say which packages the project chose.
pub(super) fn poetry(text: &str, found: &mut Found) -> Result<(), Unread> {
    let file = tree::toml(text)?;
    let metadata = file.get("metadata").ok_or(Unread::UnknownLayout)?;
    let layout = metadata.text("lock-version").unwrap_or("1.0");
    if !matches!(layout.split('.').next(), Some("1" | "2")) {
        return Err(Unread::UnknownLayout);
    }
    // Entries looked at in the lists of all the versions.
    let mut left = 4 * super::MOST_PACKAGES;
    for package in listed(&file)? {
        let name = package.text("name").ok_or(Unread::UnknownLayout)?;
        let version = package.text("version").ok_or(Unread::UnknownLayout)?;
        let source = package.get("source").map(|source| source.text("type"));
        let origin = match source {
            // `legacy` is a registry the project names.
            None | Some(Some("legacy")) => PackageOrigin::Registry,
            Some(Some("git")) => PackageOrigin::Git,
            Some(Some("url")) => PackageOrigin::Address,
            Some(Some("file" | "directory")) => PackageOrigin::Path,
            _ => return Err(Unread::UnknownLayout),
        };
        // Before Poetry 1.5 all are together, by name.
        let together = metadata.get("files").map_or(&[][..], |all| all.list(name));
        left = left.checked_sub(together.len()).ok_or(Unread::TooMany)?;
        let files = package.list("files").iter().chain(together);
        let checksums = files.filter_map(|file| file.checksum("hash"));
        let added = found.add(name, Some(version), origin, None)?;
        added.checksums.extend(checksums);
    }
    Ok(())
}
