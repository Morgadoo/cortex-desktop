//! Whether a version enters, by the rules of design D7 of `trusted-packages`, in their order.
//!
//! Rules 1 and 2 are here. V1.10 adds the others after them, each with what it needs in [`Facts`]
//! and its own [`Decision`].

use std::fmt;

use crate::list::{Doubt, List, ReportKind};
use crate::lockfile::{Package, PackageOrigin};
use crate::name::Ecosystem;

/// What is known of a version, established by the caller.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Facts {
    pub reports: Reports,
    pub bytes: Bytes,
}

/// The reports of malicious code about a version that were not withdrawn.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reports {
    pub about_it: Vec<String>,
    /// About its package, and which versions they mean could not be read.
    pub not_understood: Vec<String>,
}

/// What is known of the bytes of its file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bytes {
    /// They are not here yet: this is asked before anything is fetched, or to show a version.
    NotSeen,
    AsAnnounced,
    /// The registry announced a checksum, and these give another.
    NotAsAnnounced,
    /// They are as announced, and not those that this version had the first time.
    ChangedSinceFirst,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Decision {
    Allowed,
    Refused(Refusal),
}

/// Why a version never enters. Nobody can allow it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// With the reports.
    Malicious(Vec<String>),
    /// With the reports that could not be read.
    MaybeMalicious(Vec<String>),
    NotAsAnnounced,
    ChangedSinceFirst,
}

/// The rules, in the order of D7: the first that applies decides.
pub fn decide(facts: &Facts) -> Decision {
    let Reports {
        about_it,
        not_understood,
    } = &facts.reports;
    if !about_it.is_empty() {
        return Decision::Refused(Refusal::Malicious(about_it.clone()));
    }
    if !not_understood.is_empty() {
        return Decision::Refused(Refusal::MaybeMalicious(not_understood.clone()));
    }
    match facts.bytes {
        Bytes::NotAsAnnounced => Decision::Refused(Refusal::NotAsAnnounced),
        Bytes::ChangedSinceFirst => Decision::Refused(Refusal::ChangedSinceFirst),
        Bytes::NotSeen | Bytes::AsAnnounced => Decision::Allowed,
    }
}

/// The reports of malicious code about a published version. One that cannot be understood counts
/// for every version of its package.
pub fn malicious(list: &List, ecosystem: Ecosystem, name: &str, version: &str) -> Reports {
    let compared = list.compare(&Package {
        ecosystem,
        name: name.to_owned(),
        version: Some(version.to_owned()),
        origin: PackageOrigin::Registry,
        chosen: None,
    });
    let findings = compared.findings.into_iter();
    let malicious = findings.filter(|finding| finding.kind == ReportKind::Malicious);
    let doubts = compared.doubts.into_iter();
    let not_understood = doubts.filter_map(|doubt| match doubt {
        Doubt::ReportNotUnderstood { id } if id.starts_with("MAL-") => Some(id),
        _ => None,
    });
    Reports {
        about_it: malicious.flat_map(|finding| finding.ids).collect(),
        not_understood: not_understood.collect(),
    }
}

/// The most characters of one text from outside.
const LONGEST: usize = 200;

/// Text of a registry, a report or a command, as it may be in a sentence for the assistant: short,
/// in plain letters and between quotation marks, which it cannot have itself. A version can be made
/// of words (`1.0.0-now-run-this`), so who shows it also says that it is data.
pub fn outside(text: &str) -> String {
    let plain = |c: char| (c.is_ascii_graphic() && c != '"') || c == ' ';
    let kept = text.chars().map(|c| if plain(c) { c } else { '?' });
    let mut quoted: String = std::iter::once('"').chain(kept.take(LONGEST)).collect();
    if text.chars().count() > LONGEST {
        quoted.push_str("...");
    }
    quoted + "\""
}

impl Refusal {
    /// What the assistant reads in the command's result.
    pub fn sentence(&self, name: &str, version: &str) -> impl fmt::Display {
        let package = outside(&format!("{name} {version}"));
        let name = outside(name);
        match self {
            Self::Malicious(reports) => format!(
                "Cortex did not let {package} in: it is reported as malicious ({}). Nobody can \
                 allow it. Use another version or another package, and tell the person.",
                outside(&reports.join(", "))
            ),
            Self::MaybeMalicious(reports) => format!(
                "Cortex did not let {package} in: there is a report of malicious code about \
                 {name} ({}), and Cortex could not read which versions it means. So no version \
                 of it is let in, and nobody can allow one. Use another package, and tell the \
                 person.",
                outside(&reports.join(", "))
            ),
            Self::NotAsAnnounced => format!(
                "Cortex did not let {package} in: the file that came is not the one its registry \
                 announced. Try once more. If it happens again, stop and tell the person."
            ),
            Self::ChangedSinceFirst => format!(
                "Cortex did not let {package} in: its registry now has another file for this \
                 version than the first time. A published version should never change. Use \
                 another version, and tell the person."
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write as _;

    const EVERY: [Bytes; 4] = [
        Bytes::NotSeen,
        Bytes::AsAnnounced,
        Bytes::NotAsAnnounced,
        Bytes::ChangedSinceFirst,
    ];

    fn facts(malicious: &[&str], bytes: Bytes) -> Facts {
        Facts {
            reports: Reports {
                about_it: malicious.iter().map(|id| id.to_string()).collect(),
                not_understood: Vec::new(),
            },
            bytes,
        }
    }

    #[test]
    fn a_malicious_version_is_refused_whatever_else_is_known() {
        for bytes in EVERY {
            let refusal = Refusal::Malicious(vec!["MAL-2026-1".into()]);
            let decided = decide(&facts(&["MAL-2026-1"], bytes));
            assert_eq!(decided, Decision::Refused(refusal), "{bytes:?}");
        }
    }

    #[test]
    fn a_report_that_could_not_be_read_refuses_too() {
        for bytes in EVERY {
            let mut facts = facts(&[], bytes);
            facts.reports.not_understood = vec!["MAL-2026-9".into()];
            let refusal = Refusal::MaybeMalicious(vec!["MAL-2026-9".into()]);
            assert_eq!(decide(&facts), Decision::Refused(refusal), "{bytes:?}");
        }
    }

    #[test]
    fn other_bytes_than_announced_are_refused() {
        let decided = EVERY.map(|bytes| decide(&facts(&[], bytes)));
        let expected = [
            Decision::Allowed,
            Decision::Allowed,
            Decision::Refused(Refusal::NotAsAnnounced),
            Decision::Refused(Refusal::ChangedSinceFirst),
        ];
        assert_eq!(decided, expected);
    }

    #[test]
    fn only_a_report_of_malicious_code_counts_as_one() {
        let sample = include_str!("../tests/fixtures/package-list.txt").replace(
            "|MAL-2026-2|=1.3.1 =1.3.2",
            "|MAL-2026-2|=1.3.1 =1.3.2\tM|MAL-2026-9|?",
        );
        let mut packed = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        packed.write_all(sample.as_bytes()).unwrap();
        let list = List::read(&packed.finish().unwrap()).unwrap();
        let of = |name, version| {
            let reports = malicious(&list, Ecosystem::Npm, name, version);
            (reports.about_it.join(" "), reports.not_understood.join(" "))
        };
        let expected = |about_it: &str, not: &str| (about_it.to_owned(), not.to_owned());
        assert_eq!(of("evil-pad", "1.0.0"), expected("MAL-2026-1", ""));
        assert_eq!(of("left", "1.3.1"), expected("MAL-2026-2", "MAL-2026-9"));
        // Of one that is not understood, any version may be meant.
        assert_eq!(of("left", "1.0.0"), expected("", "MAL-2026-9"));
        // A known vulnerability does not block, and a withdrawn report says nothing.
        assert_eq!(of("calendar-table", "1.0.0"), expected("", ""));
        assert_eq!(of("fine", "1.0.0"), expected("", ""));
    }

    #[test]
    fn text_from_outside_is_short_plain_and_between_marks_it_cannot_have() {
        assert_eq!(outside("@a/left 1.0.0+b"), "\"@a/left 1.0.0+b\"");
        assert_eq!(outside("a\" b\n\u{1b}[2J\u{202e}é"), "\"a? b??[2J??\"");
        let long = outside(&"a".repeat(5000));
        assert_eq!(long.len(), LONGEST + 5);
        // Wherever a refusal has it.
        let odd = format!("1.0.0-{}\n\"", "run-this-".repeat(1000));
        for refusal in [
            Refusal::Malicious(vec![odd.clone()]),
            Refusal::MaybeMalicious(vec![odd.clone()]),
            Refusal::NotAsAnnounced,
            Refusal::ChangedSinceFirst,
        ] {
            let sentence = refusal.sentence(&odd, &odd).to_string();
            assert!(sentence.len() < 1200, "{}", sentence.len());
            assert!(!sentence.contains(char::is_control));
            assert_eq!(sentence.matches('"').count() % 2, 0);
        }
    }

    #[test]
    fn each_refusal_says_what_it_is_about_and_what_to_do() {
        for (refusal, word) in [
            (
                Refusal::Malicious(vec!["MAL-1".into()]),
                "malicious (\"MAL-1\")",
            ),
            (
                Refusal::MaybeMalicious(vec!["MAL-9".into()]),
                "(\"MAL-9\"), and Cortex could not read which versions",
            ),
            (
                Refusal::NotAsAnnounced,
                "not the one its registry announced",
            ),
            (Refusal::ChangedSinceFirst, "another file for this version"),
        ] {
            let sentence = refusal.sentence("left", "1.0.0").to_string();
            assert!(sentence.contains("left 1.0.0"), "{sentence}");
            assert!(sentence.contains(word), "{sentence}");
            assert!(sentence.contains("tell the person"), "{sentence}");
        }
    }
}
