//! `Cargo.lock`, layouts 1 to 4.

use super::{listed, Asked, Found, Members, PackageOrigin, Unread};
use crate::tree;

pub(super) fn read(text: &str, found: &mut Found) -> Result<(), Unread> {
    let file = tree::toml(text)?;
    // Layouts 1 and 2 have no number.
    let layout = file.text("version");
    if !matches!(layout, None | Some("3" | "4")) {
        return Err(Unread::UnknownLayout);
    }
    // A workspace with nothing in it has the number alone.
    if layout.is_some() && file.get("package").is_none() {
        return Ok(());
    }
    let packages = listed(&file)?;
    // The project's own crates have no source; so does one in a folder beside it.
    let own = packages.iter().filter(|p| p.get("source").is_none());
    let mut chosen = Asked::default();
    let mut members = Vec::new();
    // The oldest files have the project's crate apart.
    for own in own.chain(file.get("root")) {
        members.extend(own.text("name").map(str::to_owned));
        for asked in own.list("dependencies") {
            // `name`, `name 1.2.3` or `name 1.2.3 (source)`, as much as tells it apart.
            let mut words = asked.as_text().unwrap_or_default().split(' ');
            chosen.add(words.next().unwrap_or_default(), words.next());
        }
    }
    found.members = Members::Names(members);
    for package in packages {
        let name = package.text("name").ok_or(Unread::UnknownLayout)?;
        let version = package.text("version").ok_or(Unread::UnknownLayout)?;
        let Some(source) = package.get("source") else {
            continue;
        };
        let origin = match source.as_text().and_then(|s| s.split_once('+')) {
            Some(("registry" | "sparse", _)) => PackageOrigin::Registry,
            Some(("git", _)) => PackageOrigin::Git,
            _ => return Err(Unread::UnknownLayout),
        };
        let is_chosen = chosen.has(name, version);
        // Layout 1 has them apart.
        let apart = || {
            let key = format!("checksum {name} {version} ({})", source.as_text()?);
            file.get("metadata")?.text(&key)
        };
        let checksum = package.text("checksum").or_else(apart);
        let added = found.add(name, Some(version), origin, Some(is_chosen))?;
        added.checksums.extend(checksum.map(str::to_owned));
    }
    Ok(())
}
