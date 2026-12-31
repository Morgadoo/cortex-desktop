//! Whether a version enters, by the rules of design D7 of `trusted-packages`, in their order.
//!
//! [`decide`] has all of them. Rules 1 and 2, [`refusal`], hold for every project, so they can be
//! asked before it is known which one a command is of.

use std::fmt;

use chrono::{DateTime, TimeDelta, Utc};

use crate::list::{Doubt, List, ReportKind};
use crate::lockfile::{Package, PackageOrigin};
use crate::name::Ecosystem;

/// How long a version waits, unless the person chose another time.
pub const WAIT: TimeDelta = TimeDelta::days(7);
/// A package whose first version is younger than this is new.
const NEW: TimeDelta = TimeDelta::days(30);

/// What is known of a version for one project, established by the caller.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Facts {
    pub reports: Reports,
    pub bytes: Bytes,
    /// It is in the project's committed lockfile, with the same checksum where that has one
    /// ([`Committed::has`](crate::lockfile::Committed::has)).
    pub is_locked: bool,
    /// The widely used package whose name is almost this one's.
    pub looks_like: Option<String>,
    /// When the package's first version was published; `None` when no time of it is known.
    pub first_published: Option<DateTime<Utc>>,
    /// When this version was. One that is not known counts as young.
    pub published: Option<DateTime<Utc>>,
    pub now: DateTime<Utc>,
    pub wait: TimeDelta,
}

impl Facts {
    fn is_younger(&self, time: Option<DateTime<Utc>>, than: TimeDelta) -> bool {
        time.is_none_or(|time| self.now - time < than)
    }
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
    /// `recent`: it still would wait, if the project did not have it already.
    Allowed {
        recent: bool,
    },
    Refused(Refusal),
    /// A person is asked before its first use in the project.
    Ask(Question),
    /// Left out of what the tools are shown, so that they take the one before it.
    Waits,
}

/// What is doubtful about a package.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Question {
    /// Its name is almost that of this one, which is widely used.
    LooksLike(String),
    /// It was first published a short time ago, or nobody says when.
    IsNew,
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
    if let Some(why) = refusal(&facts.reports, facts.bytes) {
        return Decision::Refused(why);
    }
    let is_young = facts.is_younger(facts.published, facts.wait);
    if facts.is_locked {
        return Decision::Allowed { recent: is_young };
    }
    if let Some(known) = &facts.looks_like {
        return Decision::Ask(Question::LooksLike(known.clone()));
    }
    if facts.is_younger(facts.first_published, NEW) {
        return Decision::Ask(Question::IsNew);
    }
    match is_young {
        true => Decision::Waits,
        false => Decision::Allowed { recent: false },
    }
}

/// Rules 1 and 2: why a version enters no project.
pub fn refusal(reports: &Reports, bytes: Bytes) -> Option<Refusal> {
    let Reports {
        about_it,
        not_understood,
    } = reports;
    if !about_it.is_empty() {
        return Some(Refusal::Malicious(about_it.clone()));
    }
    if !not_understood.is_empty() {
        return Some(Refusal::MaybeMalicious(not_understood.clone()));
    }
    match bytes {
        Bytes::NotAsAnnounced => Some(Refusal::NotAsAnnounced),
        Bytes::ChangedSinceFirst => Some(Refusal::ChangedSinceFirst),
        Bytes::NotSeen | Bytes::AsAnnounced => None,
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
        checksums: Vec::new(),
    });
    let findings = compared.findings.into_iter();
    let malicious = findings.filter(|finding| finding.kind == ReportKind::Malicious);
    let doubts = compared.doubts.into_iter();
    let not_understood = doubts.filter_map(|doubt| match doubt {
        Doubt::MaybeMalicious { id } => Some(id),
        Doubt::NotFromRegistry | Doubt::VersionNotKnown | Doubt::ReportNotUnderstood { .. } => None,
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
            is_locked: false,
            looks_like: None,
            first_published: ago(400),
            published: ago(100),
            now: now(),
            wait: WAIT,
        }
    }

    const LET_IN: Decision = Decision::Allowed { recent: false };

    fn now() -> DateTime<Utc> {
        "2026-12-31T10:00:00Z".parse().unwrap()
    }

    fn ago(days: i64) -> Option<DateTime<Utc>> {
        Some(now() - TimeDelta::days(days))
    }

    /// Of every mix of facts, the first rule that applies decides, whatever the later ones say.
    #[test]
    fn the_rules_decide_in_their_order() {
        let malicious = || Decision::Refused(Refusal::Malicious(vec!["MAL-1".into()]));
        let like = || Decision::Ask(Question::LooksLike("left".into()));
        for mix in 0..64 {
            let is = |rule: u32| mix & (1 << rule) != 0;
            let reports: &[&str] = if is(0) { &["MAL-1"] } else { &[] };
            let bytes = if is(1) {
                Bytes::NotAsAnnounced
            } else {
                Bytes::AsAnnounced
            };
            let facts = Facts {
                is_locked: is(2),
                looks_like: is(3).then(|| "left".into()),
                first_published: if is(4) { ago(29) } else { ago(400) },
                published: if is(5) { ago(6) } else { ago(100) },
                ..facts(reports, bytes)
            };
            let expected = match (0..6).find(|rule| is(*rule)) {
                Some(0) => malicious(),
                Some(1) => Decision::Refused(Refusal::NotAsAnnounced),
                Some(2) => Decision::Allowed { recent: is(5) },
                Some(3) => like(),
                Some(4) => Decision::Ask(Question::IsNew),
                Some(_) => Decision::Waits,
                None => LET_IN,
            };
            assert_eq!(decide(&facts), expected, "{facts:?}");
        }
    }

    #[test]
    fn a_version_waits_seven_days_and_a_package_is_new_for_thirty() {
        let with = |first: Option<DateTime<Utc>>, published, wait| {
            decide(&Facts {
                first_published: first,
                published,
                wait,
                ..facts(&[], Bytes::NotSeen)
            })
        };
        let second = TimeDelta::seconds(1);
        let almost = |days| ago(days).map(|time| time + second);
        assert_eq!(with(ago(400), ago(7), WAIT), LET_IN);
        assert_eq!(with(ago(400), almost(7), WAIT), Decision::Waits);
        assert_eq!(with(ago(30), ago(8), WAIT), LET_IN);
        let new = Decision::Ask(Question::IsNew);
        assert_eq!(with(almost(30), ago(8), WAIT), new);
        // Without a time, or with one that is still to come.
        assert_eq!(with(ago(400), None, WAIT), Decision::Waits);
        assert_eq!(with(ago(400), ago(-400), WAIT), Decision::Waits);
        assert_eq!(with(None, ago(100), WAIT), new);
        // Another number of days that the person chose.
        assert_eq!(with(ago(400), ago(7), TimeDelta::days(14)), Decision::Waits);
        assert_eq!(with(ago(400), ago(0), TimeDelta::zero()), LET_IN);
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
            LET_IN,
            LET_IN,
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

    fn listed(rows: &str) -> List {
        let head = "cortex-package-list\t2\t2026-12-31T10:00:00Z\t1\t1\tattacks\n";
        let mut packed = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        writeln!(packed, "{head}{rows}").unwrap();
        List::read(&packed.finish().unwrap()).unwrap()
    }

    #[test]
    fn a_report_of_malicious_code_with_a_part_that_cannot_be_read_lets_nothing_in() {
        let ecosystems = [
            (Ecosystem::Npm, 'n'),
            (Ecosystem::PyPi, 'p'),
            (Ecosystem::CratesIo, 'c'),
        ];
        for (ecosystem, letter) in ecosystems {
            let decided = |report: &str, version: &str| {
                let list = listed(&format!("{letter}left\t{report}"));
                let reports = malicious(&list, ecosystem, "left", version);
                decide(&Facts {
                    reports,
                    ..facts(&[], Bytes::AsAnnounced)
                })
            };
            let maybe = Decision::Refused(Refusal::MaybeMalicious(vec!["MAL-9".into()]));
            for versions in [
                "=not-a-version",
                "<not-a-version",
                ">=not-a-version",
                ">=0.1.0<=not-a-version",
                "?",
                "",
                "=3.0.0 =not-a-version",
                "<0.5.0 ?",
                "<0.5.0 >=not-a-version",
            ] {
                let report = format!("M|MAL-9|{versions}");
                assert_eq!(decided(&report, "1.0.0"), maybe, "{letter} {versions}");
            }
            // The version asked for is the one that cannot be read.
            for versions in ["=1.0.0", "<1.0.0", ">=1.0.0<2.0.0"] {
                let report = format!("M|MAL-9|{versions}");
                assert_eq!(decided(&report, "main"), maybe, "{letter} {versions}");
            }
            // The part that is understood still says it for certain, or that it is another one.
            let certain = Decision::Refused(Refusal::Malicious(vec!["MAL-9".into()]));
            assert_eq!(decided("M|MAL-9|=1.0.0 =not-a-version", "1.0.0"), certain);
            assert_eq!(decided("M|MAL-9|=not-a-version", "not-a-version"), certain);
            assert_eq!(decided("M|MAL-9|=1.0.0", "1.0.1"), LET_IN);
            // It is the report's kind that counts, where that can be read, and else its name.
            for odd in ["M|GHSA-9|=not-a-version", "Mz|GHSA-9|*", "Z|MAL-9|*"] {
                let refused = matches!(
                    decided(odd, "1.0.0"),
                    Decision::Refused(Refusal::MaybeMalicious(_))
                );
                assert!(refused, "{letter} {odd}");
            }
            for other in ["V|GHSA-9|=not-a-version", "V|GHSA-9|<not-a-version"] {
                assert_eq!(decided(other, "1.0.0"), LET_IN, "{other}");
            }
        }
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
