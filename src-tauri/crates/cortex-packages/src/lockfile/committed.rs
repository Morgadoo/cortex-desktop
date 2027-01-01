//! What the lockfiles of a project's last commit have (rule 3 of design D7).

use std::collections::HashMap;

use super::{Contents, Package, PackageOrigin};
use crate::checksum::Checksum;
use crate::name::Ecosystem;
use crate::version::Version;

/// The packages of the committed lockfiles that come from a registry.
#[derive(Clone, Debug, Default)]
pub struct Committed(HashMap<(Ecosystem, String), Vec<Package>>);

impl Committed {
    /// Adds what one lockfile has.
    pub fn add(&mut self, contents: Contents) {
        let packages = contents.packages.into_iter();
        for package in packages.filter(|p| p.origin == PackageOrigin::Registry) {
            if let Some(name) = package.ecosystem.normal(&package.name) {
                let same = self.0.entry((package.ecosystem, name)).or_default();
                same.push(package);
            }
        }
    }

    /// Whether some version of the package is in them.
    pub fn names(&self, ecosystem: Ecosystem, name: &str) -> bool {
        let name = ecosystem.normal(name);
        name.is_some_and(|name| self.0.contains_key(&(ecosystem, name)))
    }

    /// Whether the project already had this version, with the checksum `announced` for its file
    /// where the lockfile has one. One that is not understood is not the same.
    pub fn has(
        &self,
        ecosystem: Ecosystem,
        name: &str,
        version: &str,
        announced: &Checksum,
    ) -> bool {
        let same = |package: &&Package| {
            let locked = package.version.as_deref();
            locked.is_some_and(|locked| is_same(ecosystem, locked, version))
        };
        let as_announced = |package: &Package| {
            let mut checksums = package.checksums.iter();
            package.checksums.is_empty()
                || checksums.any(|c| Checksum::written(c).is_some_and(|c| c.agrees(announced)))
        };
        let name = ecosystem.normal(name);
        let packages = name.and_then(|name| self.0.get(&(ecosystem, name)));
        let mut packages = packages.into_iter().flatten().filter(same);
        packages.any(as_announced)
    }
}

/// Whether two texts are one version: PyPI takes `1.0` and `1.0.0` as the same.
fn is_same(ecosystem: Ecosystem, one: &str, other: &str) -> bool {
    let read = |text| Version::read(ecosystem, text);
    one == other
        || matches!(
            (read(one), read(other)),
            (Some(Version::Python(one)), Some(Version::Python(other))) if one == other
        )
}
