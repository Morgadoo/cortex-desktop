//! Versions, in the order each ecosystem gives them, and the versions a report is about.
//!
//! npm and Cargo both follow Semantic Versioning, whose order says where a pre-release goes. The
//! rule by which an install range such as `^1.2` leaves pre-releases out is about choosing a
//! version, not about whether one is affected, so it has no place here.

use std::cmp::Ordering;

use crate::name::Ecosystem;

/// Longer than any published version.
pub const LONGEST: usize = 128;

/// A version that could be read, of one ecosystem.
#[derive(Clone, Debug)]
pub enum Version {
    Semantic(semver::Version),
    Python(pep440_rs::Version),
}

impl Version {
    /// `None` when `text` is no version there.
    pub fn read(ecosystem: Ecosystem, text: &str) -> Option<Self> {
        if text.len() > LONGEST {
            return None;
        }
        match ecosystem {
            Ecosystem::Npm | Ecosystem::CratesIo => text.parse().ok().map(Self::Semantic),
            Ecosystem::PyPi => text.parse().ok().map(Self::Python),
        }
    }

    /// Where this one is beside `end`, an end of a range or one exact version; `None` when they
    /// are of different kinds. Build metadata (`+…`) has no order. A Python version made locally
    /// (`2.1.0+cu118`) counts as the published one it was made from, unless `end` names one too.
    fn beside(&self, end: &Self) -> Option<Ordering> {
        match (self, end) {
            (Self::Semantic(this), Self::Semantic(end)) => Some(this.cmp_precedence(end)),
            (Self::Python(this), Self::Python(end)) if this.is_local() && !end.is_local() => {
                Some(this.clone().without_local().cmp(end))
            }
            (Self::Python(this), Self::Python(end)) => Some(this.cmp(end)),
            _ => None,
        }
    }

    /// The later of two texts, by their order; one that cannot be read loses.
    pub fn later<'a>(ecosystem: Ecosystem, one: &'a str, other: &'a str) -> &'a str {
        let read = |text| Self::read(ecosystem, text);
        match (read(one), read(other)) {
            (Some(a), Some(b)) if a.beside(&b) == Some(Ordering::Less) => other,
            (None, Some(_)) => other,
            _ => one,
        }
    }

    /// The newest of `texts`: a pre-release, or one that cannot be read, only when there is no other.
    pub fn newest<'a>(
        ecosystem: Ecosystem,
        texts: impl Iterator<Item = &'a str> + Clone,
    ) -> Option<&'a str> {
        let is_final = |text: &&str| match Self::read(ecosystem, text) {
            Some(Self::Semantic(version)) => version.pre.is_empty(),
            Some(Self::Python(version)) => !version.any_prerelease(),
            None => false,
        };
        let later = |one, other| Self::later(ecosystem, one, other);
        let newest = texts.clone().filter(is_final).reduce(later);
        newest.or_else(|| texts.reduce(later))
    }
}

/// The text of a version, and what was read of it.
pub type Written<'a> = (&'a str, Option<Version>);

/// Some versions a report is about, as the list writes them (`scripts/build-package-list.py`).
#[derive(Clone, Debug)]
pub enum Versions<'a> {
    Every,
    Exact(Written<'a>),
    Range {
        from: Option<Written<'a>>,
        end: Option<End<'a>>,
    },
}

#[derive(Clone, Debug)]
pub enum End<'a> {
    /// The first version that is good again.
    Corrected(Written<'a>),
    /// The last version known to be affected.
    Last(Written<'a>),
}

/// Whether a report is about a version.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Affects<'a> {
    No,
    /// With the version that corrects it, when the report names one.
    Yes(Option<&'a str>),
    /// One of the two versions cannot be read.
    NotKnown,
    /// It names one version, and this text is another. One of them is in no order, so they could
    /// still be one version in two spellings, as PyPI takes them.
    OtherText,
}

impl<'a> Versions<'a> {
    /// `None` when `word` is not one of the list's.
    pub fn read(ecosystem: Ecosystem, word: &'a str) -> Option<Self> {
        if word == "*" {
            return Some(Self::Every);
        }
        let some =
            |text: &'a str| (!text.is_empty()).then(|| (text, Version::read(ecosystem, text)));
        if let Some(exact) = word.strip_prefix('=') {
            return some(exact).map(Self::Exact);
        }
        let (from, end) = match word.find('<') {
            Some(at) => (&word[..at], Some(&word[at + 1..])),
            None => (word, None),
        };
        let from = match from {
            "" => None,
            from => Some(some(from.strip_prefix(">=")?)?),
        };
        let end = match end {
            None => None,
            Some(end) => Some(match end.strip_prefix('=') {
                Some(last) => End::Last(some(last)?),
                None => End::Corrected(some(end)?),
            }),
        };
        (from.is_some() || end.is_some()).then_some(Self::Range { from, end })
    }

    /// Whether `version` is one of them; `None` for a version that is not known.
    pub fn affect(&self, version: Option<&Written>) -> Affects<'a> {
        if matches!(self, Self::Every) {
            return Affects::Yes(None);
        }
        let Some((text, known)) = version else {
            return Affects::NotKnown;
        };
        match self {
            Self::Every => Affects::Yes(None),
            // Some old versions are in no order and are still names: the same text is the same one.
            Self::Exact((exact, _)) if exact == text => Affects::Yes(None),
            Self::Exact((_, exact)) => match (known, exact) {
                (Some(this), Some(exact)) => match this.beside(exact) {
                    Some(Ordering::Equal) => Affects::Yes(None),
                    _ => Affects::No,
                },
                _ => Affects::OtherText,
            },
            Self::Range { from, end } => match known {
                Some(this) => {
                    within(this, from.as_ref(), end.as_ref()).unwrap_or(Affects::NotKnown)
                }
                None => Affects::NotKnown,
            },
        }
    }
}

/// `None` when an end of the range cannot be read.
fn within<'a>(
    this: &Version,
    from: Option<&Written>,
    end: Option<&End<'a>>,
) -> Option<Affects<'a>> {
    let beside = |end: &Written| this.beside(end.1.as_ref()?);
    let after_start = match from {
        Some(from) => beside(from)? != Ordering::Less,
        None => true,
    };
    let (before_end, corrected) = match end {
        Some(End::Corrected(end)) => (beside(end)? == Ordering::Less, Some(end.0)),
        Some(End::Last(end)) => (beside(end)? != Ordering::Greater, None),
        None => (true, None),
    };
    Some(match after_start && before_end {
        true => Affects::Yes(corrected),
        false => Affects::No,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use Ecosystem::{CratesIo, Npm, PyPi};

    fn affects<'a>(ecosystem: Ecosystem, word: &'a str, version: &str) -> Affects<'a> {
        let version = (version, Version::read(ecosystem, version));
        let versions = Versions::read(ecosystem, word).unwrap();
        versions.affect(Some(&version))
    }

    #[test]
    fn the_newest_is_a_pre_release_only_when_there_is_no_other() {
        for (ecosystem, texts, newest) in [
            (
                Npm,
                &["1.2.0", "1.10.0", "1.9.0", "2.0.0-beta"][..],
                Some("1.10.0"),
            ),
            (Npm, &["1.0.0-a", "1.0.0-b"], Some("1.0.0-b")),
            (Npm, &["what", "1.0.0"], Some("1.0.0")),
            (PyPi, &["1.9", "1.10", "2.0rc1", "2.0.dev1"], Some("1.10")),
            (CratesIo, &["0.1.0"], Some("0.1.0")),
            (Npm, &["what"], Some("what")),
            (Npm, &[], None),
        ] {
            assert_eq!(Version::newest(ecosystem, texts.iter().copied()), newest);
        }
    }

    fn in_order(ecosystem: Ecosystem, versions: &[&str]) {
        for pair in versions.windows(2) {
            let read = |text| Version::read(ecosystem, text).unwrap();
            let found = read(pair[0]).beside(&read(pair[1]));
            assert_eq!(found, Some(Ordering::Less), "{pair:?}");
        }
    }

    #[test]
    fn versions_follow_the_order_of_their_ecosystem() {
        let semantic = [
            "0.9.10",
            "1.0.0-0",
            "1.0.0-2",
            "1.0.0-10",
            "1.0.0-alpha",
            "1.0.0-alpha.1",
            "1.0.0-beta.2",
            "1.0.0-beta.11",
            "1.0.0",
            "1.0.10",
            "1.10.0",
        ];
        in_order(Npm, &semantic);
        in_order(CratesIo, &semantic);
        let python = [
            "1.0.dev1",
            "1.0a1.dev1",
            "1.0a1",
            "1.0b2",
            "1.0rc1",
            "1.0",
            "1.0.post1",
            "1.1",
            "1.10",
            "2024.1",
            "1!0.1",
        ];
        in_order(PyPi, &python);
    }

    #[test]
    fn a_range_starts_with_its_first_version_and_ends_before_the_corrected_one() {
        let range = ">=1.2.0<1.4.2";
        for (version, inside) in [
            ("1.1.9", false),
            ("1.2.0-rc.1", false),
            ("1.2.0", true),
            ("1.4.2-beta.1", true),
            ("1.4.2", false),
        ] {
            let expected = match inside {
                true => Affects::Yes(Some("1.4.2")),
                false => Affects::No,
            };
            assert_eq!(affects(Npm, range, version), expected, "{version}");
        }
        assert_eq!(affects(CratesIo, "<=1.0.0", "1.0.0"), Affects::Yes(None));
        assert_eq!(affects(CratesIo, "<=1.0.0", "1.0.1"), Affects::No);
        assert_eq!(affects(PyPi, ">=2.0", "3.1"), Affects::Yes(None));
        assert_eq!(affects(PyPi, ">=2.0", "2.0rc1"), Affects::No);
    }

    #[test]
    fn one_version_written_in_two_ways_is_the_same() {
        assert_eq!(affects(PyPi, "=1.0", "1.0.0"), Affects::Yes(None));
        assert_eq!(affects(PyPi, "=1.0rc1", "1.0-RC.1"), Affects::Yes(None));
        assert_eq!(affects(Npm, "=1.0.0", "1.0.0+build.5"), Affects::Yes(None));
        assert_eq!(affects(Npm, "=1.0.0", "1.0.1"), Affects::No);
        let odd = "2013-09-11T19-27-10";
        assert_eq!(
            affects(PyPi, "=2013-09-11T19-27-10", odd),
            Affects::Yes(None)
        );
        // One version can be written in several ways, so of a text in no order it is not known.
        for (exact, version) in [("=2013-09-11T19-27-10", "1.0"), ("=1.0", odd)] {
            assert_eq!(affects(PyPi, exact, version), Affects::OtherText);
        }
    }

    #[test]
    fn a_local_build_is_the_version_it_was_made_from() {
        assert_eq!(affects(PyPi, "=2.1.0", "2.1.0+cu118"), Affects::Yes(None));
        assert_eq!(affects(PyPi, "<=2.1.0", "2.1.0+cu118"), Affects::Yes(None));
        assert_eq!(affects(PyPi, "<2.1.0", "2.1.0+cu118"), Affects::No);
    }

    #[test]
    fn what_cannot_be_compared_is_not_known() {
        assert_eq!(affects(Npm, "<1.0.0", "main"), Affects::NotKnown);
        assert_eq!(affects(Npm, "<1.0", "1.0.0"), Affects::NotKnown);
        let every = Versions::read(Npm, "*").unwrap();
        assert_eq!(every.affect(None), Affects::Yes(None));
        assert_eq!(affects(Npm, "*", "main"), Affects::Yes(None));
        let range = Versions::read(Npm, "<1.0.0").unwrap();
        assert_eq!(range.affect(None), Affects::NotKnown);
        for word in ["", "?", "1.0.0", "=", ">=", "<", "<=", ">1.0.0", ">=<1.0.0"] {
            assert!(Versions::read(Npm, word).is_none(), "{word:?}");
        }
    }
}
