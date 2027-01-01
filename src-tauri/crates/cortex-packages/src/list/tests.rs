//! Compared with the sample that `scripts/test_build_package_list.py` writes from made-up records.

use std::io::Write as _;

use super::*;
use Ecosystem::{Npm, PyPi};

const SAMPLE: &str = include_str!("../../tests/fixtures/package-list.txt");

fn packed(text: &str) -> Vec<u8> {
    let mut out = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    out.write_all(text.as_bytes()).unwrap();
    out.finish().unwrap()
}

/// A list of these lines, which must be in order.
fn list(lines: &[&str]) -> List {
    let head = format!(
        "{MARK}\t2\t2026-12-03T10:00:00Z\t{}\t9\tattacks\n",
        lines.len()
    );
    let rows: String = lines.iter().map(|line| format!("{line}\n")).collect();
    List::read(&packed(&(head + &rows))).unwrap()
}

fn package(ecosystem: Ecosystem, name: &str, version: Option<&str>) -> Package {
    Package {
        ecosystem,
        name: name.into(),
        version: version.map(str::to_owned),
        origin: PackageOrigin::Registry,
        chosen: None,
        checksums: Vec::new(),
    }
}

fn compare(list: &List, ecosystem: Ecosystem, name: &str, version: &str) -> Compared {
    list.compare(&package(ecosystem, name, Some(version)))
}

fn ids(compared: &Compared) -> Vec<&str> {
    let all = compared.findings.iter().flat_map(|f| &f.ids);
    all.map(String::as_str).collect()
}

fn not_understood(id: &str) -> Doubt {
    Doubt::ReportNotUnderstood { id: id.into() }
}

#[test]
fn every_kind_of_report_is_found() {
    let sample = List::read(&packed(SAMPLE)).unwrap();
    assert_eq!(sample.info().packages, 8);
    assert_eq!(sample.info().date.to_rfc3339(), "2026-12-03T10:00:00+00:00");
    // A whole package, also at a version made later.
    let evil = compare(&sample, Npm, "evil-pad", "7.0.0");
    assert_eq!(ids(&evil), ["MAL-2026-1"]);
    assert_eq!(evil.findings[0].kind, ReportKind::Malicious);
    // Exact versions, and one beside them.
    assert_eq!(ids(&compare(&sample, Npm, "left", "1.3.1")), ["MAL-2026-2"]);
    assert_eq!(compare(&sample, Npm, "left", "1.3.0"), Compared::default());
    // A range, with its words and its number.
    let slow = compare(&sample, Npm, "left", "2.0.0-beta.1");
    assert_eq!(ids(&slow), ["GHSA-aaaa-aaaa-aaaa", "CVE-2026-1001"]);
    assert_eq!(slow.findings[0].severity, Some(Severity::Medium));
    assert_eq!(slow.findings[0].summary, "Slow matching in left | ReDoS");
    assert_eq!(slow.corrected_by.as_deref(), Some("2.0.3"));
    // One nobody reported, and a report that was withdrawn.
    assert_eq!(compare(&sample, Npm, "right", "1.0.0"), Compared::default());
    assert_eq!(compare(&sample, Npm, "fine", "1.0.0"), Compared::default());
}

#[test]
fn the_same_name_elsewhere_is_another_package() {
    let sample = List::read(&packed(SAMPLE)).unwrap();
    assert_eq!(
        compare(&sample, PyPi, "evil-pad", "1.0.0"),
        Compared::default()
    );
    let snake = compare(&sample, PyPi, "Snake_Tool", "1.0");
    assert_eq!(snake.findings.len(), 1);
}

#[test]
fn two_reports_of_one_thing_make_one_finding() {
    let sample = List::read(&packed(SAMPLE)).unwrap();
    let snake = compare(&sample, PyPi, "snake-tool", "1.0");
    let expected = ["GHSA-dddd-dddd-dddd", "PYSEC-2026-7", "CVE-2026-2002"];
    assert_eq!(ids(&snake), expected);
    assert_eq!(snake.findings[0].severity, Some(Severity::High));
    // They name 2.0 and 2.0.1: the later one is good for both.
    let corrected = snake.findings[0].corrected_by.as_deref();
    assert_eq!(corrected, Some("2.0.1"));
    assert_eq!(snake.corrected_by.as_deref(), Some("2.0.1"));
}

#[test]
fn a_correction_that_is_reported_too_is_not_offered() {
    let sample = List::read(&packed(SAMPLE)).unwrap();
    // 1.2.5 corrects the first report and has the second, which 1.2.7 corrects.
    let old = compare(&sample, Npm, "left", "1.0.0");
    assert_eq!(old.findings[0].corrected_by.as_deref(), Some("1.2.5"));
    assert_eq!(old.corrected_by.as_deref(), Some("1.2.7"));
    let none = list(&["na\tV|A-1|<1.0.0\tM|M-1|*"]);
    assert_eq!(compare(&none, Npm, "a", "0.1.0").corrected_by, None);
    let round = list(&["na\tV|A-1|<2.0.0\tV|A-2|>=2.0.0<1.0.0 =2.0.0"]);
    assert_eq!(compare(&round, Npm, "a", "0.1.0").corrected_by, None);
    let doubtful = list(&["na\tV|A-1|<2.0.0\tV|A-2|?"]);
    assert_eq!(compare(&doubtful, Npm, "a", "0.1.0").corrected_by, None);
}

#[test]
fn the_most_serious_comes_first() {
    let sample = list(&["na\tA|A-1|*\tVl|A-2|*\tV|A-3|*\tVc|A-4|*\tM|A-5|*\tU|A-6|*"]);
    let all = compare(&sample, Npm, "a", "1.0.0");
    assert_eq!(ids(&all), ["A-5", "A-4", "A-2", "A-3", "A-6", "A-1"]);
}

#[test]
fn what_is_used_in_attacks_comes_before_what_is_only_more_serious() {
    use AttackSource::{Cisa, Enisa};
    let sample = List::read(&packed(SAMPLE)).unwrap();
    assert!(sample.info().attacks);
    // Two reports of one thing, of which only one may be marked.
    let snake = compare(&sample, PyPi, "snake-tool", "1.0");
    assert_eq!(snake.findings[0].used_in_attacks, [Enisa, Cisa]);
    let marked = list(&["na\tVc|A-1|*\tVl!e|A-2|*|CVE-1\tVm!c|A-3|*|CVE-1\tM|A-4|*\tA!c|A-5|*"]);
    let all = compare(&marked, Npm, "a", "1.0.0");
    assert_eq!(ids(&all), ["A-4", "A-3", "A-2", "CVE-1", "A-1", "A-5"]);
    assert_eq!(all.findings[1].used_in_attacks, [Enisa, Cisa]);
    assert_eq!(all.findings[2].used_in_attacks, []);
    // Another letter is a report that is not understood, also of malicious code.
    let odd = list(&["na\tVc!x|A-1|*", "nb\tM!x|A-2|*"]);
    assert_eq!(
        compare(&odd, Npm, "a", "1.0.0").doubts,
        [not_understood("A-1")]
    );
    let maybe = Doubt::MaybeMalicious { id: "A-2".into() };
    assert_eq!(compare(&odd, Npm, "b", "1.0.0").doubts, [maybe]);
    let without = SAMPLE.replacen("\tattacks\n", "\tno-attacks\n", 1);
    assert!(!List::read(&packed(&without)).unwrap().info().attacks);
}

#[test]
fn what_is_not_understood_is_not_known() {
    let sample = List::read(&packed(SAMPLE)).unwrap();
    for (ecosystem, name, version, doubt) in [
        (Npm, "nameless", "1.0.0", not_understood("GSD-2026-1")),
        (PyPi, "distro-tool", "0.9", not_understood("PYSEC-2026-10")),
    ] {
        let compared = compare(&sample, ecosystem, name, version);
        assert_eq!(compared.doubts, [doubt], "{name}");
        assert!(compared.findings.is_empty());
    }
    let compared = compare(&sample, Npm, "left", "main");
    let maybe = |id: &str| Doubt::MaybeMalicious { id: id.into() };
    assert_eq!(
        compared.doubts,
        [maybe("MAL-2026-2"), Doubt::VersionNotKnown]
    );
    assert!(compared.findings.is_empty());
    // A name in no order may be another spelling: that is said only of malicious code.
    let names = list(&["na\tV|A-1|=nightly", "nb\tM|MAL-1|=nightly"]);
    assert_eq!(compare(&names, Npm, "a", "1.0.0"), Compared::default());
    let after = list(&["na\tV|A-1|<x =nightly"]);
    let compared = compare(&after, Npm, "a", "1.0.0");
    assert_eq!(compared.doubts, [Doubt::VersionNotKnown]);
    let compared = compare(&names, Npm, "b", "1.0.0");
    assert_eq!(compared.doubts, [maybe("MAL-1")]);
    // What is certain is still said.
    let listed = compare(&sample, PyPi, "distro-tool", "0.7");
    assert_eq!(ids(&listed), ["PYSEC-2026-10"]);
    for odd in [
        "Z|A-1|*",
        "Vz|A-1|*",
        "V|A-1|1.0.0",
        "V|A-1|",
        "V|A-1",
        "V|A-1|<x",
        "V!ce|A-1|*",
        "V!ee|A-1|*",
        "V!x|A-1|*",
        &format!("V!{}|A-1|*", "ec".repeat(1000)),
    ] {
        let compared = compare(&list(&[&format!("na\t{odd}")]), Npm, "a", "1.0.0");
        assert!(!compared.doubts.is_empty(), "{odd}");
    }
}

#[test]
fn a_withdrawn_report_says_nothing() {
    let sample = list(&["na\tW|A-1|*"]);
    assert_eq!(compare(&sample, Npm, "a", "1.0.0"), Compared::default());
}

#[test]
fn a_package_from_elsewhere_or_without_a_version_is_not_known() {
    let sample = List::read(&packed(SAMPLE)).unwrap();
    for origin in [
        PackageOrigin::Git,
        PackageOrigin::Path,
        PackageOrigin::Address,
    ] {
        let mut from = package(Npm, "evil-pad", Some("1.0.0"));
        from.origin = origin;
        let compared = sample.compare(&from);
        assert_eq!(compared.doubts, [Doubt::NotFromRegistry]);
        assert!(compared.findings.is_empty());
    }
    let id = "MAL-2026-2".to_owned();
    let maybe = vec![Doubt::MaybeMalicious { id }, Doubt::VersionNotKnown];
    for (name, doubts) in [("left", maybe), ("right", vec![Doubt::VersionNotKnown])] {
        let compared = sample.compare(&package(Npm, name, None));
        assert_eq!(compared.doubts, doubts);
    }
    // Every version of it is reported, so the version does not matter.
    let evil = sample.compare(&package(Npm, "evil-pad", None));
    assert_eq!(ids(&evil), ["MAL-2026-1"]);
}

#[test]
fn every_package_of_a_list_is_found_in_it() {
    let names: Vec<String> = (0..500).map(|n| format!("p{n:03}é")).collect();
    let lines: Vec<String> = names.iter().map(|n| format!("n{n}\tM|M-{n}|*")).collect();
    let all = list(&lines.iter().map(String::as_str).collect::<Vec<_>>());
    for name in &names {
        assert_eq!(
            ids(&compare(&all, Npm, name, "1.0.0")),
            [format!("M-{name}")]
        );
    }
    for absent in ["a", "p000", "p250", "z"] {
        assert_eq!(compare(&all, Npm, absent, "1.0.0"), Compared::default());
    }
}

#[test]
fn a_list_that_is_not_whole_is_refused() {
    let read = |text: &str| List::read(&packed(text)).err();
    let whole = packed(SAMPLE);
    assert_eq!(
        List::read(&whole[..whole.len() / 2]).err(),
        Some(NoList::Damaged)
    );
    assert_eq!(List::read(b"").err(), Some(NoList::Damaged));
    assert_eq!(read("a page about a list\n"), Some(NoList::Damaged));
    for layout in ["1", "3"] {
        let other = SAMPLE.replacen("\t2\t", &format!("\t{layout}\t"), 1);
        assert_eq!(read(&other), Some(NoList::UnknownLayout));
    }
    let unsaid = SAMPLE.replacen("\tattacks\n", "\n", 1);
    assert_eq!(read(&unsaid), Some(NoList::Damaged));
    let lines: Vec<&str> = SAMPLE.lines().collect();
    assert_eq!(read(&(lines[..8].join("\n") + "\n")), Some(NoList::Damaged));
    let mut turned = lines.clone();
    turned.swap(2, 5);
    assert_eq!(read(&(turned.join("\n") + "\n")), Some(NoList::Damaged));
}

/// An update still helps where nobody looks after the package any more.
#[test]
fn a_package_that_nobody_looks_after_can_have_a_correction() {
    let both = list(&["na\tA|A-1|*\tN|A-2|*\tV|A-3|<2.0.0"]);
    let old = compare(&both, Npm, "a", "1.0.0");
    assert_eq!(old.findings.len(), 3);
    assert_eq!(old.corrected_by.as_deref(), Some("2.0.0"));
    // With nothing but the notices there is no version to go to.
    let new = compare(&both, Npm, "a", "2.0.0");
    assert_eq!((new.findings.len(), new.corrected_by), (2, None));
    // What has no correction yet still counts.
    let open = list(&["na\tA|A-1|*\tV|A-3|<2.0.0\tV|A-4|*"]);
    assert_eq!(compare(&open, Npm, "a", "1.0.0").corrected_by, None);
}

thread_local! {
    /// Times that a report was read from its text.
    pub(super) static READ: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[test]
fn the_reports_of_a_package_are_read_once_for_all_its_versions() {
    let all = list(&[
        "nleft\tV|A-1|<1.5.0\tV|A-2|=1.0.0\tM|MAL-1|=1.5.0",
        "pleft\tV|A-3|*",
    ]);
    let mut comparing = all.comparing();
    let mut read = |ecosystem, version: &str| {
        let before = READ.get();
        let package = package(ecosystem, "left", Some(version));
        let compared = comparing(&package);
        let read = READ.get() - before;
        // By itself it says the same.
        assert_eq!(compared, all.compare(&package), "{version}");
        read
    };
    assert_eq!(read(Npm, "1.0.0"), 3);
    for version in ["1.4.0", "1.5.0", "1.6.0", "main"] {
        assert_eq!(read(Npm, version), 0, "{version}");
    }
    // Another package, of another registry, by the same name.
    assert_eq!((read(PyPi, "1.0"), read(PyPi, "2.0")), (1, 0));
    assert_eq!(read(Npm, "1.0.0"), 3);
}
