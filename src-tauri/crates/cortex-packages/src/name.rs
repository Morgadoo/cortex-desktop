//! The registries packages come from, and a package's name as each compares it.

use serde::{Deserialize, Serialize};

/// Where a language's packages are published.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum Ecosystem {
    /// JavaScript.
    #[serde(rename = "npm")]
    Npm,
    /// Python.
    #[serde(rename = "pypi")]
    PyPi,
    /// Rust.
    #[serde(rename = "crates")]
    CratesIo,
}

/// The longest name npm takes; the others stop well before.
const LONGEST: usize = 214;

impl Ecosystem {
    /// `name` in the one form its registry sees as that package, or `None` when no package can
    /// have it. `normal_name` in `scripts/build-package-list.py` does the same for the list.
    pub fn normal(self, name: &str) -> Option<String> {
        let odd = |c: char| c.is_whitespace() || c.is_control() || c == '|';
        if name.is_empty() || name.chars().count() > LONGEST || name.contains(odd) {
            return None;
        }
        Some(match self {
            // Old packages have capitals, and `Foo` is not `foo`.
            Ecosystem::Npm => name.to_owned(),
            Ecosystem::PyPi => {
                let mut normal = String::with_capacity(name.len());
                for c in name.chars() {
                    if !matches!(c, '-' | '_' | '.') {
                        normal.extend(c.to_lowercase());
                    } else if !normal.ends_with('-') {
                        normal.push('-');
                    }
                }
                normal
            }
            Ecosystem::CratesIo => name.replace('_', "-").to_lowercase(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_compared_as_its_registry_does() {
        let normal = |e: Ecosystem, name| e.normal(name).unwrap();
        assert_eq!(normal(Ecosystem::PyPi, "Zope.Interface"), "zope-interface");
        assert_eq!(normal(Ecosystem::PyPi, "a-_.b"), "a-b");
        assert_eq!(normal(Ecosystem::CratesIo, "Serde_JSON"), "serde-json");
        assert_eq!(normal(Ecosystem::Npm, "@types/node"), "@types/node");
        assert_eq!(normal(Ecosystem::Npm, "JSONStream"), "JSONStream");
    }

    #[test]
    fn what_no_package_can_be_called_is_no_name() {
        let long = "a".repeat(215);
        for name in ["", "a b", "a\nb", "a\tb", "a|b", "\u{0}", &long] {
            assert_eq!(Ecosystem::Npm.normal(name), None, "{name:?}");
        }
    }
}
