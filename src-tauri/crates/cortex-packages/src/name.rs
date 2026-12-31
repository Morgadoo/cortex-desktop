//! The registries packages come from, a package's name as each compares it, and names that are
//! almost those of widely used packages.

use std::collections::BTreeSet;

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

/// The widely used packages of one ecosystem, by their names in its one form.
#[derive(Clone, Debug, Default)]
pub struct WidelyUsed(BTreeSet<String>);

impl WidelyUsed {
    pub fn new(ecosystem: Ecosystem, names: impl IntoIterator<Item = impl AsRef<str>>) -> Self {
        let names = names.into_iter();
        Self(names.filter_map(|n| ecosystem.normal(n.as_ref())).collect())
    }

    /// The one whose name is one edit away from `name`, which is in the one form too; `None` for
    /// a widely used package itself.
    pub fn almost(&self, name: &str) -> Option<&str> {
        if self.0.contains(name) {
            return None;
        }
        let known = self.0.iter().map(String::as_str);
        known.into_iter().find(|known| is_one_edit(known, name))
    }
}

/// Whether one letter more, less or another, or two neighbours in each other's place, is all that
/// tells two names apart.
fn is_one_edit(one: &str, other: &str) -> bool {
    if one.len().abs_diff(other.len()) > 4 {
        return false;
    }
    let letters = |name: &str| name.chars().collect::<Vec<_>>();
    let (mut short, mut long) = (letters(one), letters(other));
    if short.len() > long.len() {
        std::mem::swap(&mut short, &mut long);
    }
    let same = short.iter().zip(&long).take_while(|(a, b)| a == b).count();
    match (&short[same..], &long[same..]) {
        (rest, [_, after @ ..]) if rest == after => true,
        ([a, b, rest @ ..], [c, d, after @ ..]) if (a, b) == (d, c) => rest == after,
        ([_, rest @ ..], [_, after @ ..]) => rest == after,
        _ => false,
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
    fn a_name_one_edit_from_a_widely_used_one_is_told() {
        let known = WidelyUsed::new(Ecosystem::PyPi, ["Requests", "ruamel.yaml", "six", "sax"]);
        for almost in [
            "request",
            "requestss",
            "rrequests",
            "reqests",
            "requezts",
            "requets",
            "reqeusts",
            "requesst",
        ] {
            assert_eq!(known.almost(almost), Some("requests"), "{almost}");
        }
        assert_eq!(known.almost("ruamel-yam1"), Some("ruamel-yaml"));
        assert_eq!(known.almost("réquests"), Some("requests"));
        // Itself, one beside another widely used one, and those further away.
        for other in [
            "requests",
            "six",
            "sax",
            "reqest",
            "requests-oauth",
            "stseuqer",
            "",
        ] {
            assert_eq!(known.almost(other), None, "{other}");
        }
        assert_eq!(WidelyUsed::default().almost("requests"), None);
    }

    #[test]
    fn what_no_package_can_be_called_is_no_name() {
        let long = "a".repeat(215);
        for name in ["", "a b", "a\nb", "a\tb", "a|b", "\u{0}", &long] {
            assert_eq!(Ecosystem::Npm.normal(name), None, "{name:?}");
        }
    }
}
