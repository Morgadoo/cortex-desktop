//! Which versions a project's own files or a package ask for. The files can come from anyone: they
//! are only read, with the limits of [`tree`], and what is not understood here gives nothing. Each
//! range takes what npm, pip, uv, Poetry or Cargo take for it.

use pep440_rs::{Operator, VersionSpecifiers};
use semver::VersionReq;

use crate::manifest::{ManifestKind, LARGEST};
use crate::name::Ecosystem;
use crate::tree::{self, Node};
use crate::version::Version;

/// The name of a package, and the versions asked for as they are written.
pub type Ask = (String, String);

/// Longer than any range or name found; a longer one is not understood.
const LONGEST: usize = 512;

/// One of them is enough.
pub enum Range {
    Semantic(Vec<VersionReq>),
    Python(Vec<VersionSpecifiers>),
}

impl Range {
    /// `None` for what is no range of versions: a tag, an address, or one that is not understood.
    /// Of several, those that are not are passed over, as npm does.
    pub fn read(ecosystem: Ecosystem, text: &str) -> Option<Self> {
        if text.len() > LONGEST {
            return None;
        }
        let range = match ecosystem {
            Ecosystem::Npm => Self::Semantic(text.split("||").filter_map(npm).collect()),
            Ecosystem::CratesIo => Self::Semantic(VersionReq::parse(text).into_iter().collect()),
            // Only Poetry has several, with one line or two.
            Ecosystem::PyPi => {
                let several = text.replace("||", "|");
                Self::Python(several.split('|').filter_map(python).collect())
            }
        };
        match &range {
            Self::Semantic(any) if any.is_empty() => None,
            Self::Python(any) if any.is_empty() => None,
            _ => Some(range),
        }
    }

    /// Whether a tool takes `version` for it. Those of Python take a pre-release only where the
    /// range names one, or where nothing else fits: that is `or_early`.
    pub fn takes(&self, version: &Version, or_early: bool) -> bool {
        match (self, version) {
            (Self::Semantic(any), Version::Semantic(version)) => {
                any.iter().any(|range| range.matches(version))
            }
            (Self::Python(any), Version::Python(version)) => any.iter().any(|all| {
                let named = || all.iter().any(|one| one.any_prerelease());
                let is_early = version.any_prerelease() && !or_early;
                all.iter().all(|one| fits(one, version)) && (!is_early || named())
            }),
            _ => false,
        }
    }
}

/// `1` is `1.0` for the tools, and the crate compares only as many numbers as both have.
fn fits(one: &pep440_rs::VersionSpecifier, version: &pep440_rs::Version) -> bool {
    if !matches!(one.operator(), Operator::EqualStar | Operator::NotEqualStar) {
        return one.contains(version);
    }
    let zeros = std::iter::repeat_n(0, one.version().release().len());
    let numbers = version.release().iter().copied().chain(zeros);
    one.contains(&version.clone().with_release(numbers))
}

/// Each sign with its version, which can be apart: `>= 1.2`, `<2`.
fn signed(text: &str) -> Option<Vec<(String, &str)>> {
    let apart = |c: char| c == ',' || c.is_whitespace();
    let (mut all, mut sign) = (Vec::new(), String::new());
    for word in text.split(apart).filter(|word| !word.is_empty()) {
        let version = word.trim_start_matches(['<', '>', '=', '~', '^', '!']);
        sign += &word[..word.len() - version.len()];
        if !version.is_empty() {
            all.push((std::mem::take(&mut sign), version));
        }
    }
    sign.is_empty().then_some(all)
}

/// `>=1.2 <2`, `1.x`, `1.2 - 2.3`: as Cargo writes them, where a version alone is not that one only.
fn npm(text: &str) -> Option<VersionReq> {
    let is_between = text.contains(" - ");
    let text = text.replacen(" - ", " <=", 1);
    let is_any = |version| matches!(version, "*" | "x" | "X");
    let mut all = Vec::new();
    for (at, (sign, version)) in signed(&text)?.into_iter().enumerate() {
        let sign = match sign.as_str() {
            "<" | ">" if is_any(version) => return None,
            _ if is_any(version) => continue,
            "" if is_between && at == 0 => ">=",
            "" => "=",
            "~>" => "~",
            other => other,
        };
        all.push(format!("{sign}{}", version.trim_start_matches('v')));
    }
    match all.is_empty() {
        true => Some(VersionReq::STAR),
        false => VersionReq::parse(&all.join(",")).ok(),
    }
}

/// `>=1.2,<2`, and what only Poetry writes: `^1.2`, `~1.2`, `1.2`, `1.*` and `*`.
fn python(text: &str) -> Option<VersionSpecifiers> {
    let mut all = Vec::new();
    for (sign, version) in signed(text)? {
        match sign.as_str() {
            "" | "=" if version == "*" => {}
            "" | "=" => all.push(format!("=={version}")),
            "^" | "~" => all.push(format!(">={version},<{}", below(&sign, version)?)),
            _ => all.push(sign + version),
        }
    }
    all.join(",").parse().ok()
}

/// The first version that `^version` or `~version` of Poetry does not take.
fn below(sign: &str, version: &str) -> Option<String> {
    let version: pep440_rs::Version = version.parse().ok()?;
    let mut numbers = version.release().to_vec();
    let last = numbers.len() - 1;
    let at = match sign {
        "^" => numbers.iter().position(|n| *n > 0).unwrap_or(last),
        _ => last.min(1),
    };
    numbers.truncate(at + 1);
    numbers[at] = numbers[at].saturating_add(1);
    let below = pep440_rs::Version::new(numbers).with_epoch(version.epoch());
    Some(below.to_string())
}

/// What a manifest asks for; nothing of one that cannot be read.
pub fn of_manifest(kind: ManifestKind, bytes: &[u8]) -> Vec<Ask> {
    let text = std::str::from_utf8(bytes).unwrap_or_default();
    let file = match kind {
        _ if text.len() > LARGEST => return Vec::new(),
        ManifestKind::Npm => tree::json(text.trim_start_matches('\u{feff}')),
        ManifestKind::Python | ManifestKind::Cargo => tree::toml(text),
    };
    let Ok(file) = file else { return Vec::new() };
    let inside = |keys: &[&str]| keys.iter().try_fold(&file, |node, key| node.get(key));
    let all = |keys| inside(keys).into_iter().flat_map(Node::entries);
    let each = |keys| all(keys).map(|(_, value)| value);
    let (mut maps, mut lists) = (vec![&file], Vec::new());
    match kind {
        ManifestKind::Npm => {}
        ManifestKind::Cargo => maps.extend(each(&["target"]).chain(inside(&["workspace"]))),
        ManifestKind::Python => {
            maps.extend(each(&["tool", "poetry", "group"]).chain(inside(&["tool", "poetry"])));
            lists.extend(each(&["project", "optional-dependencies"]));
            lists.extend(each(&["dependency-groups"]));
            lists.extend(inside(&["project", "dependencies"]));
            lists.extend(inside(&["build-system", "requires"]));
        }
    }
    let lines = lists.into_iter().flat_map(Node::items);
    let lines = lines.filter_map(Node::as_text);
    let named = maps.into_iter().flat_map(Node::entries);
    let named = named.filter(|(key, _)| key.to_lowercase().ends_with("dependencies"));
    let named = named.flat_map(|(_, map)| map.entries()).flat_map(written);
    lines.filter_map(requirement).chain(named).collect()
}

/// `left = "1"`, `"left": "npm:other@1"` or `left = { package = "other", version = "1" }`. Poetry can
/// write a list of the last. Of a name that is there twice, both count.
fn written<'n>((name, asked): (&'n str, &'n Node)) -> impl Iterator<Item = Ask> + 'n {
    asked.items().iter().filter_map(move |asked| {
        let range = asked.as_text().or_else(|| asked.text("version"))?;
        Some(renamed(asked.text("package").unwrap_or(name), range))
    })
}

/// One that is too long is no name, or no range that is understood.
pub(crate) fn ask(name: &str, range: &str) -> Ask {
    let short = |text: &str| Some(text.trim().to_owned()).filter(|text| text.len() <= LONGEST);
    let short = |text| short(text).unwrap_or_else(|| "?".to_owned());
    (short(name), short(range))
}

/// npm writes another name for a package as `npm:name@range`.
pub(crate) fn renamed(name: &str, range: &str) -> Ask {
    let Some(other) = range.strip_prefix("npm:") else {
        return ask(name, range);
    };
    match other.rfind('@').filter(|at| *at > 0) {
        Some(at) => ask(&other[..at], &other[at + 1..]),
        None => ask(other, "*"),
    }
}

/// `name[extra] (>=1,<2) ; when`, as Python writes it, also as a line of `requirements.txt`.
pub fn requirement(line: &str) -> Option<Ask> {
    let of_name = |c: char| c.is_ascii_alphanumeric() || "-_.".contains(c);
    let ends = [" #", " --", ";"].map(|end| line.find(end).unwrap_or(line.len()));
    let line = &line[..ends.into_iter().min()?];
    let line = line.trim().trim_end_matches('\\').trim();
    let (name, rest) = line.split_at(line.find(|c| !of_name(c)).unwrap_or(line.len()));
    let rest = rest.trim_start();
    let rest = match rest.strip_prefix('[') {
        Some(extras) => extras.split_once(']')?.1.trim_start(),
        None => rest,
    };
    let range = rest.trim_start_matches('(').trim_end_matches(')');
    let is_name = name.starts_with(|c: char| c.is_ascii_alphanumeric());
    is_name.then(|| ask(name, range))
}

/// What a tool says it found no version for: `found for name@^2.`, `name>=2` or `` `name = "^2"` ``.
pub fn said(ecosystem: Ecosystem, output: &str) -> Vec<Ask> {
    let ends = [',', '.', ';', ':', ')'];
    let npm = |line: &str| {
        let asked = line.split("found for ").nth(1)?.trim_end_matches(ends);
        let at = 1 + asked.get(1..)?.find('@')?;
        Some(ask(&asked[..at], &asked[at + 1..]))
    };
    let cargo = |text: &str| {
        let (name, range) = text.strip_suffix('"')?.split_once(" = \"")?;
        Some(ask(name, range))
    };
    match ecosystem {
        Ecosystem::Npm => output.lines().filter_map(npm).collect(),
        Ecosystem::CratesIo => output.split('`').filter_map(cargo).collect(),
        Ecosystem::PyPi => {
            let words = output.split(|c: char| c.is_whitespace() || "\"'`".contains(c));
            let asked = words.filter_map(|word| requirement(word.trim_end_matches(ends)));
            asked.filter(|(_, range)| !range.is_empty()).collect()
        }
    }
}

#[cfg(test)]
mod tests;
