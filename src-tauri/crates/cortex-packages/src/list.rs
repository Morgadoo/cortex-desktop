//! The list of reported packages, and a package compared with it.
//!
//! `scripts/build-package-list.py` makes the list and says how it is written. Here it stays one
//! text in memory, sorted by package, and only the line of the package asked for is read. A line
//! that cannot be understood gives "not known", never "nothing reported".

use std::cmp::Ordering;
use std::io::Read as _;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::lockfile::{Package, PackageOrigin};
use crate::name::Ecosystem;
use crate::version::{Affects, Version, Versions, Written};

const MARK: &str = "cortex-package-list";
const LAYOUT: &str = "2";
/// The list has 14 MB today. More than this is no list, or one made to fill the memory.
const LARGEST: u64 = 128 << 20;
/// How many corrected versions are tried until one has nothing reported.
const MOST_STEPS: usize = 8;

/// Why there is no list to compare with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum NoList {
    #[error("there is no list of reports")]
    Missing,
    #[error("the list of reports is damaged")]
    Damaged,
    #[error("the list of reports has a layout that is not known")]
    UnknownLayout,
}

/// Which list it is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct ListInfo {
    /// When its newest record was changed: the list knows nothing later than this.
    #[cfg_attr(feature = "typescript", ts(type = "string"))]
    pub date: DateTime<Utc>,
    pub packages: usize,
    pub reports: usize,
    /// Whether it says what is already used in attacks: it can be made without that.
    pub attacks: bool,
}

/// Who lists a vulnerability as already used in attacks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum AttackSource {
    /// The European Union's agency for cybersecurity.
    Enisa,
    /// The United States' one.
    Cisa,
}

/// What a report says of a package, the most serious first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum ReportKind {
    /// It was made to do harm.
    Malicious,
    /// A mistake that others can use.
    Vulnerability,
    /// It can break the safety of a Rust program.
    Unsound,
    /// Nobody looks after it.
    Abandoned,
    Notice,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum Severity {
    Low,
    Medium,
    High,
    Critical,
}

/// One thing reported against a version. Two databases that report the same thing make one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct Finding {
    pub kind: ReportKind,
    /// `None` when no report says it.
    pub severity: Option<Severity>,
    /// Who says that it is already used in attacks; empty when nobody does.
    pub used_in_attacks: Vec<AttackSource>,
    /// The reports' ids (`GHSA-…`, `MAL-…`), then their CVE numbers.
    pub ids: Vec<String>,
    /// The report's own words, in English and short; empty for malicious code. Text from a
    /// stranger: only ever shown as text.
    pub summary: String,
    /// The first version without this, when the reports name one.
    pub corrected_by: Option<String>,
}

/// Why it is not known whether something is reported against a package.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "why")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum Doubt {
    /// It comes from Git, a folder or an address. The list is about what registries publish.
    NotFromRegistry,
    /// The lockfile does not say its version, or has one that cannot be compared.
    VersionNotKnown,
    /// A report about this package cannot be understood.
    ReportNotUnderstood { id: String },
    /// A report of malicious code about this package, and whether it means this version cannot be
    /// read. It comes before the others.
    MaybeMalicious { id: String },
}

/// A package compared with the list. With nothing in it, nothing is reported.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Compared {
    /// The most serious first.
    pub findings: Vec<Finding>,
    pub doubts: Vec<Doubt>,
    /// The version that corrects every finding that a version can correct, and has none itself.
    /// That nobody looks after a package, or a notice about it, is true of every version.
    pub corrected_by: Option<String>,
}

pub struct List {
    text: String,
    info: ListInfo,
}

impl List {
    /// Reads the compressed list and checks that all of it is there and in its order: a package
    /// missed by a search would read as "nothing reported".
    pub fn read(compressed: &[u8]) -> Result<Self, NoList> {
        let mut text = String::new();
        flate2::read::GzDecoder::new(compressed)
            .take(LARGEST)
            .read_to_string(&mut text)
            .map_err(|_| NoList::Damaged)?;
        let (head, rows) = text.split_once('\n').ok_or(NoList::Damaged)?;
        let head: Vec<&str> = head.split('\t').collect();
        let info = match head[..] {
            [MARK, LAYOUT, date, packages, reports, attacks @ ("attacks" | "no-attacks")] => {
                ListInfo {
                    attacks: attacks == "attacks",
                    date: date.parse().map_err(|_| NoList::Damaged)?,
                    packages: packages.parse().map_err(|_| NoList::Damaged)?,
                    reports: reports.parse().map_err(|_| NoList::Damaged)?,
                }
            }
            [MARK, layout, ..] if layout != LAYOUT => return Err(NoList::UnknownLayout),
            _ => return Err(NoList::Damaged),
        };
        let mut before = "";
        let mut found = 0;
        for key in rows.lines().map(key) {
            if key <= before {
                return Err(NoList::Damaged);
            }
            before = key;
            found += 1;
        }
        if found != info.packages || !text.ends_with('\n') {
            return Err(NoList::Damaged);
        }
        Ok(Self { text, info })
    }

    pub fn info(&self) -> &ListInfo {
        &self.info
    }

    /// What is reported against a package, and what is not known.
    pub fn compare(&self, package: &Package) -> Compared {
        self.comparing()(package)
    }

    /// The same for many: the reports of a package are read once while its versions come together.
    pub fn comparing(&self) -> impl FnMut(&Package) -> Compared + '_ {
        let (mut last, mut rows) = (None, Vec::new());
        move |package| {
            let ecosystem = package.ecosystem;
            // The readers give no other name.
            let this = Some((
                ecosystem,
                ecosystem.normal(&package.name).unwrap_or_default(),
            ));
            if last != this {
                last = this;
                let texts = self.row(ecosystem, last.as_ref().map_or("", |(_, name)| name));
                let texts = texts.split('\t').filter(|text| !text.is_empty());
                rows = texts.map(|text| row(ecosystem, text)).collect();
            }
            Self::against(&rows, package)
        }
    }

    fn against(rows: &[Row], package: &Package) -> Compared {
        if package.origin != PackageOrigin::Registry {
            return Compared {
                doubts: vec![Doubt::NotFromRegistry],
                ..Compared::default()
            };
        }
        let mut compared = Compared::default();
        let version = package.version.as_deref();
        let version = version.map(|text| (text, Version::read(package.ecosystem, text)));
        let (findings, mut doubts) = judge(package.ecosystem, rows, version.as_ref());
        if version.is_none() {
            doubts.push(Doubt::VersionNotKnown);
        }
        for doubt in doubts {
            if !compared.doubts.contains(&doubt) {
                compared.doubts.push(doubt);
            }
        }
        compared.corrected_by = corrected(package.ecosystem, rows, &findings);
        compared.findings = findings;
        compared
    }

    /// What the list has after the name of a package; empty when it is not there.
    fn row(&self, ecosystem: Ecosystem, name: &str) -> &str {
        let letter = match ecosystem {
            Ecosystem::Npm => 'n',
            Ecosystem::PyPi => 'p',
            Ecosystem::CratesIo => 'c',
        };
        let wanted = format!("{letter}{name}");
        let rows = self.text.split_once('\n').map_or("", |(_, rows)| rows);
        // Lines from `low` on and before `high`, both at the start of a line.
        let (mut low, mut high) = (0, rows.len());
        while low < high {
            let middle = low + (high - low) / 2;
            // Only `\n` is looked for, so a cut inside a letter does no harm.
            let bytes = rows.as_bytes();
            let start = bytes[low..middle].iter().rposition(|b| *b == b'\n');
            let start = start.map_or(low, |at| low + at + 1);
            let end = bytes[start..].iter().position(|b| *b == b'\n');
            let end = end.map_or(rows.len(), |at| start + at);
            let line = &rows[start..end];
            match key(line).cmp(&wanted) {
                Ordering::Equal => return line.get(wanted.len() + 1..).unwrap_or(""),
                Ordering::Less => low = end + 1,
                Ordering::Greater => high = start,
            }
        }
        ""
    }
}

fn key(line: &str) -> &str {
    line.split('\t').next().unwrap_or(line)
}

/// One report of a row.
struct Report<'a> {
    kind: ReportKind,
    severity: Option<Severity>,
    attacks: Vec<AttackSource>,
    id: &'a str,
    versions: Vec<Option<Versions<'a>>>,
    aliases: Vec<&'a str>,
    summary: &'a str,
}

/// What a report's text is.
enum Row<'a> {
    Report(Report<'a>),
    /// Taken back by who made it. The script leaves these out; an update to the list may have one.
    Withdrawn,
    NotUnderstood(Doubt),
}

fn row(ecosystem: Ecosystem, text: &str) -> Row<'_> {
    #[cfg(test)]
    tests::READ.set(tests::READ.get() + 1);
    let mut fields = text.splitn(5, '|');
    let mut next = || fields.next().unwrap_or("");
    let (kind, id) = (next(), next());
    let malicious = kind.starts_with('M') || id.starts_with("MAL-");
    let not_understood = || Row::NotUnderstood(not_understood(id, malicious));
    let (kind, attacks) = kind.split_once('!').unwrap_or((kind, ""));
    let attacks = matches!(attacks, "" | "e" | "c" | "ec").then_some(attacks);
    let by = |letter| match letter {
        'e' => Some(AttackSource::Enisa),
        'c' => Some(AttackSource::Cisa),
        _ => None,
    };
    let Some(attacks) = attacks.and_then(|a| a.chars().map(by).collect()) else {
        return not_understood();
    };
    let mut letters = kind.chars();
    let kind = match letters.next() {
        Some('W') => return Row::Withdrawn,
        Some('M') => ReportKind::Malicious,
        Some('V') => ReportKind::Vulnerability,
        Some('U') => ReportKind::Unsound,
        Some('A') => ReportKind::Abandoned,
        Some('N') => ReportKind::Notice,
        _ => return not_understood(),
    };
    let severity = match letters.as_str() {
        "" => None,
        "l" => Some(Severity::Low),
        "m" => Some(Severity::Medium),
        "h" => Some(Severity::High),
        "c" => Some(Severity::Critical),
        _ => return not_understood(),
    };
    if id.is_empty() {
        return not_understood();
    }
    let versions = next().split(' ');
    let versions = versions.map(|word| Versions::read(ecosystem, word));
    Row::Report(Report {
        kind,
        severity,
        attacks,
        id,
        versions: versions.collect(),
        aliases: next().split(',').filter(|a| !a.is_empty()).collect(),
        summary: next(),
    })
}

fn not_understood(id: &str, malicious: bool) -> Doubt {
    let id = id.to_owned();
    match malicious {
        true => Doubt::MaybeMalicious { id },
        false => Doubt::ReportNotUnderstood { id },
    }
}

/// Whether a report is about `version`. One part of it that is not understood leaves it not
/// known, unless another part is about the version.
fn affects<'a>(report: &Report<'a>, version: Option<&Written>) -> Result<Affects<'a>, ()> {
    let mut answer = Ok(Affects::No);
    for some in &report.versions {
        match some.as_ref().map(|some| some.affect(version)) {
            Some(yes @ Affects::Yes(_)) => return Ok(yes),
            Some(Affects::NotKnown) => answer = answer.and(Ok(Affects::NotKnown)),
            Some(other @ Affects::OtherText) if answer == Ok(Affects::No) => answer = Ok(other),
            Some(Affects::OtherText) => {}
            Some(Affects::No) => {}
            None => answer = Err(()),
        }
    }
    answer
}

fn judge(by: Ecosystem, rows: &[Row], version: Option<&Written>) -> (Vec<Finding>, Vec<Doubt>) {
    let mut doubts = Vec::new();
    let mut about: Vec<(&Report, Option<&str>)> = Vec::new();
    for row in rows {
        match row {
            Row::Withdrawn => {}
            Row::NotUnderstood(doubt) => doubts.push(doubt.clone()),
            Row::Report(report) => match affects(report, version) {
                Ok(Affects::Yes(corrected)) => about.push((report, corrected)),
                Ok(Affects::No) => {}
                _ if report.kind == ReportKind::Malicious => {
                    doubts.push(not_understood(report.id, true));
                }
                // Of a mistake, a name that no version is written as says nothing of the others.
                Ok(Affects::OtherText) => {}
                Ok(Affects::NotKnown) => doubts.push(Doubt::VersionNotKnown),
                Err(()) => doubts.push(not_understood(report.id, false)),
            },
        }
    }
    doubts.sort_by_key(|doubt| !matches!(doubt, Doubt::MaybeMalicious { .. }));
    let mut findings: Vec<Finding> = Vec::new();
    while let Some(first) = about.pop() {
        let mut same = vec![first];
        // Those that name one already found, or are named by it, until there are no more.
        while let Some(at) = about
            .iter()
            .position(|(other, _)| same.iter().any(|(one, _)| linked(one, other)))
        {
            same.push(about.swap_remove(at));
        }
        findings.push(merged(by, same));
    }
    findings.sort_by(|a, b| {
        let weight = |f: &Finding| {
            (
                f.kind,
                f.used_in_attacks.is_empty(),
                std::cmp::Reverse(f.severity),
            )
        };
        weight(a).cmp(&weight(b)).then_with(|| a.ids.cmp(&b.ids))
    });
    (findings, doubts)
}

/// Whether two reports are about the same thing.
fn linked(one: &Report, other: &Report) -> bool {
    one.aliases.contains(&other.id)
        || other.aliases.contains(&one.id)
        || one.aliases.iter().any(|a| other.aliases.contains(a))
}

/// One finding of the reports about the same thing.
fn merged(ecosystem: Ecosystem, mut same: Vec<(&Report, Option<&str>)>) -> Finding {
    // The words come from the report that says most.
    same.sort_by_key(|(r, _)| (r.kind, std::cmp::Reverse(r.severity), r.id.to_owned()));
    let mut ids: Vec<String> = same.iter().map(|(r, _)| r.id.to_owned()).collect();
    let mut cves: Vec<&str> = same.iter().flat_map(|(r, _)| r.aliases.clone()).collect();
    cves.retain(|a| a.starts_with("CVE-"));
    cves.sort_unstable();
    cves.dedup();
    ids.extend(cves.into_iter().map(str::to_owned));
    let mut attacks: Vec<_> = same.iter().flat_map(|(r, _)| r.attacks.clone()).collect();
    attacks.sort_unstable();
    attacks.dedup();
    // Where they disagree, the later version is good for all of them.
    let corrected = same.iter().filter_map(|(_, corrected)| *corrected);
    let corrected = corrected.reduce(|a, b| Version::later(ecosystem, a, b));
    let summary = same.iter().map(|(r, _)| r.summary).find(|s| !s.is_empty());
    Finding {
        kind: same[0].0.kind,
        severity: same.iter().filter_map(|(r, _)| r.severity).max(),
        used_in_attacks: attacks,
        ids,
        summary: summary.unwrap_or_default().to_owned(),
        corrected_by: corrected.map(str::to_owned),
    }
}

/// The version that corrects all of `findings` but those that no version corrects. It can have a
/// report of its own, so it is compared too, until one has none.
fn corrected(ecosystem: Ecosystem, rows: &[Row], findings: &[Finding]) -> Option<String> {
    let of_a_version = |f: &&Finding| !matches!(f.kind, ReportKind::Abandoned | ReportKind::Notice);
    let latest = |findings: &[Finding]| {
        let mut latest: Option<String> = None;
        for finding in findings.iter().filter(of_a_version) {
            let this = finding.corrected_by.as_deref()?;
            latest = Some(match &latest {
                Some(other) => Version::later(ecosystem, this, other).to_owned(),
                None => this.to_owned(),
            });
        }
        latest
    };
    let mut version = latest(findings)?;
    for _ in 0..MOST_STEPS {
        let this = (version.as_str(), Version::read(ecosystem, &version));
        let (against, doubts) = judge(ecosystem, rows, Some(&this));
        if !against.iter().any(|f| of_a_version(&f)) {
            return doubts.is_empty().then_some(version);
        }
        version = latest(&against)?;
    }
    None
}

#[cfg(test)]
mod tests;
