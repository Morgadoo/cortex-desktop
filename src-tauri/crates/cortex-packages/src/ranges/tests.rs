use std::collections::HashSet;

use super::*;
use Ecosystem::{CratesIo, Npm, PyPi};

/// The versions of the tables for npm and Cargo, and for Python.
const NUMBERED: &str = "0.0.3 0.0.4 0.2.0 0.2.9 0.3.0 1.0.0-alpha.1 1.0.0 1.2.0-beta.1 1.2.0 \
    1.2.5 1.3.0 2.0.0-rc.1 2.0.0 2.3.0 2.3.4 2.4.0 3.0.0";
const OF_PYTHON: &str = "0.0.3 0.0.4 0.2 0.2.9 0.9 1 1.0a1 1.0.post1 1.0+local 1.2.dev1 1.2 1.2.5 \
    1.3b2 1.3 2.0rc1 2.0 2.0.1 1!1.0 1!2.0";

/// What npm 10.9.9 takes, by the `semver` and `npm-package-arg` that are in it; `None`: no range.
const NPM: &[(&str, Option<&str>)] = &[
    ("1.x.x", Some("1.0.0 1.2.0 1.2.5 1.3.0")),
    ("1.x", Some("1.0.0 1.2.0 1.2.5 1.3.0")),
    ("=1.x", Some("1.0.0 1.2.0 1.2.5 1.3.0")),
    ("1", Some("1.0.0 1.2.0 1.2.5 1.3.0")),
    ("1.2", Some("1.2.0 1.2.5")),
    ("1.2.x", Some("1.2.0 1.2.5")),
    ("1.2.*", Some("1.2.0 1.2.5")),
    ("1.2 - 2.3", Some("1.2.0 1.2.5 1.3.0 2.0.0 2.3.0 2.3.4")),
    ("1.2.0 - 2.3.0", Some("1.2.0 1.2.5 1.3.0 2.0.0 2.3.0")),
    (
        "1.2.0-beta.1 - 2",
        Some("1.2.0-beta.1 1.2.0 1.2.5 1.3.0 2.0.0 2.3.0 2.3.4 2.4.0"),
    ),
    (">=1.2 <2", Some("1.2.0 1.2.5 1.3.0")),
    (
        ">= 1.2",
        Some("1.2.0 1.2.5 1.3.0 2.0.0 2.3.0 2.3.4 2.4.0 3.0.0"),
    ),
    (">1.2", Some("1.3.0 2.0.0 2.3.0 2.3.4 2.4.0 3.0.0")),
    (">1", Some("2.0.0 2.3.0 2.3.4 2.4.0 3.0.0")),
    (
        "<=1.2",
        Some("0.0.3 0.0.4 0.2.0 0.2.9 0.3.0 1.0.0 1.2.0 1.2.5"),
    ),
    (
        "<=2",
        Some("0.0.3 0.0.4 0.2.0 0.2.9 0.3.0 1.0.0 1.2.0 1.2.5 1.3.0 2.0.0 2.3.0 2.3.4 2.4.0"),
    ),
    (
        "<2",
        Some("0.0.3 0.0.4 0.2.0 0.2.9 0.3.0 1.0.0 1.2.0 1.2.5 1.3.0"),
    ),
    ("^0.2", Some("0.2.0 0.2.9")),
    ("^0.0.3", Some("0.0.3")),
    ("^0.0", Some("0.0.3 0.0.4")),
    ("^0", Some("0.0.3 0.0.4 0.2.0 0.2.9 0.3.0")),
    ("~1", Some("1.0.0 1.2.0 1.2.5 1.3.0")),
    ("~1.2", Some("1.2.0 1.2.5")),
    ("~>1.2", Some("1.2.0 1.2.5")),
    ("~ 1.2", Some("1.2.0 1.2.5")),
    ("^ 1.2", Some("1.2.0 1.2.5 1.3.0")),
    ("v1.2", Some("1.2.0 1.2.5")),
    ("=v1.2.0", Some("1.2.0")),
    ("^v1.2.0", Some("1.2.0 1.2.5 1.3.0")),
    (
        "",
        Some("0.0.3 0.0.4 0.2.0 0.2.9 0.3.0 1.0.0 1.2.0 1.2.5 1.3.0 2.0.0 2.3.0 2.3.4 2.4.0 3.0.0"),
    ),
    (
        "*",
        Some("0.0.3 0.0.4 0.2.0 0.2.9 0.3.0 1.0.0 1.2.0 1.2.5 1.3.0 2.0.0 2.3.0 2.3.4 2.4.0 3.0.0"),
    ),
    (
        "x",
        Some("0.0.3 0.0.4 0.2.0 0.2.9 0.3.0 1.0.0 1.2.0 1.2.5 1.3.0 2.0.0 2.3.0 2.3.4 2.4.0 3.0.0"),
    ),
    (
        "X",
        Some("0.0.3 0.0.4 0.2.0 0.2.9 0.3.0 1.0.0 1.2.0 1.2.5 1.3.0 2.0.0 2.3.0 2.3.4 2.4.0 3.0.0"),
    ),
    (
        ">=*",
        Some("0.0.3 0.0.4 0.2.0 0.2.9 0.3.0 1.0.0 1.2.0 1.2.5 1.3.0 2.0.0 2.3.0 2.3.4 2.4.0 3.0.0"),
    ),
    ("latest", None),
    ("next", None),
    ("workspace:*", None),
    ("workspace:^1.2.0", None),
    ("^1.2.0-beta.1", Some("1.2.0-beta.1 1.2.0 1.2.5 1.3.0")),
    (">=1.2.0-beta.1 <1.3", Some("1.2.0-beta.1 1.2.0 1.2.5")),
    (
        ">=2.0.0-0",
        Some("2.0.0-rc.1 2.0.0 2.3.0 2.3.4 2.4.0 3.0.0"),
    ),
    ("1.2.0-beta.1", Some("1.2.0-beta.1")),
    ("<0.3 || >=2.4", Some("0.0.3 0.0.4 0.2.0 0.2.9 2.4.0 3.0.0")),
    (
        "^1||",
        Some("0.0.3 0.0.4 0.2.0 0.2.9 0.3.0 1.0.0 1.2.0 1.2.5 1.3.0 2.0.0 2.3.0 2.3.4 2.4.0 3.0.0"),
    ),
    (
        "||",
        Some("0.0.3 0.0.4 0.2.0 0.2.9 0.3.0 1.0.0 1.2.0 1.2.5 1.3.0 2.0.0 2.3.0 2.3.4 2.4.0 3.0.0"),
    ),
    ("1.2.0||latest", Some("1.2.0")),
    ("^1 || garbage!", Some("1.0.0 1.2.0 1.2.5 1.3.0")),
    ("1.2.0+build", Some("1.2.0")),
    ("git+https://example.com/a.git", None),
    ("file:../a", None),
    ("https://example.com/a.tgz", None),
    (">1.x", Some("2.0.0 2.3.0 2.3.4 2.4.0 3.0.0")),
    ("<1.x", Some("0.0.3 0.0.4 0.2.0 0.2.9 0.3.0")),
    (
        "<=1.x",
        Some("0.0.3 0.0.4 0.2.0 0.2.9 0.3.0 1.0.0 1.2.0 1.2.5 1.3.0"),
    ),
    (
        ">=1.x",
        Some("1.0.0 1.2.0 1.2.5 1.3.0 2.0.0 2.3.0 2.3.4 2.4.0 3.0.0"),
    ),
    ("^1.x", Some("1.0.0 1.2.0 1.2.5 1.3.0")),
    ("~1.x", Some("1.0.0 1.2.0 1.2.5 1.3.0")),
    ("1.2.3.4", None),
    (">=1.2.0<2", None),
    ("<>1", None),
    ("!1.2.0", None),
    ("1.2.0 1.3.0", Some("")),
    (
        "1.0.0 - 2.0.0 || 3.x",
        Some("1.0.0 1.2.0 1.2.5 1.3.0 2.0.0 3.0.0"),
    ),
    (
        "^*",
        Some("0.0.3 0.0.4 0.2.0 0.2.9 0.3.0 1.0.0 1.2.0 1.2.5 1.3.0 2.0.0 2.3.0 2.3.4 2.4.0 3.0.0"),
    ),
    (
        "~*",
        Some("0.0.3 0.0.4 0.2.0 0.2.9 0.3.0 1.0.0 1.2.0 1.2.5 1.3.0 2.0.0 2.3.0 2.3.4 2.4.0 3.0.0"),
    ),
    (
        "=*",
        Some("0.0.3 0.0.4 0.2.0 0.2.9 0.3.0 1.0.0 1.2.0 1.2.5 1.3.0 2.0.0 2.3.0 2.3.4 2.4.0 3.0.0"),
    ),
];

/// What Cargo 1.100.1 locks from an index with that version alone; `None`: it reads no range.
const CARGO: &[(&str, Option<&str>)] = &[
    ("1", Some("1.0.0 1.2.0 1.2.5 1.3.0")),
    ("1.x", Some("1.0.0 1.2.0 1.2.5 1.3.0")),
    ("1.x.x", Some("1.0.0 1.2.0 1.2.5 1.3.0")),
    ("1.*", Some("1.0.0 1.2.0 1.2.5 1.3.0")),
    ("=1.x", Some("1.0.0 1.2.0 1.2.5 1.3.0")),
    ("=1", Some("1.0.0 1.2.0 1.2.5 1.3.0")),
    ("1.2", Some("1.2.0 1.2.5 1.3.0")),
    ("^1.2", Some("1.2.0 1.2.5 1.3.0")),
    ("^0.2", Some("0.2.0 0.2.9")),
    ("^0.0.3", Some("0.0.3")),
    ("^0", Some("0.0.3 0.0.4 0.2.0 0.2.9 0.3.0")),
    ("~1", Some("1.0.0 1.2.0 1.2.5 1.3.0")),
    ("~1.2", Some("1.2.0 1.2.5")),
    ("v1.2", None),
    ("", None),
    (
        "*",
        Some("0.0.3 0.0.4 0.2.0 0.2.9 0.3.0 1.0.0 1.2.0 1.2.5 1.3.0 2.0.0 2.3.0 2.3.4 2.4.0 3.0.0"),
    ),
    ("latest", None),
    (">=1.2, <2", Some("1.2.0 1.2.5 1.3.0")),
    (">=1.2 <2", None),
    (
        ">= 1.2",
        Some("1.2.0 1.2.5 1.3.0 2.0.0 2.3.0 2.3.4 2.4.0 3.0.0"),
    ),
    (">1.2", Some("1.3.0 2.0.0 2.3.0 2.3.4 2.4.0 3.0.0")),
    (
        "<=1.2",
        Some("0.0.3 0.0.4 0.2.0 0.2.9 0.3.0 1.0.0 1.2.0 1.2.5"),
    ),
    ("=1.2.0", Some("1.2.0")),
    ("^1.2.0-beta.1", Some("1.2.0-beta.1 1.2.0 1.2.5 1.3.0")),
    ("1.2.0-beta.1", Some("1.2.0-beta.1 1.2.0 1.2.5 1.3.0")),
    (
        ">=2.0.0-0",
        Some("2.0.0-rc.1 2.0.0 2.3.0 2.3.4 2.4.0 3.0.0"),
    ),
    ("1 || 2", None),
    ("1.2 - 2.3", None),
    (">=1.2,", None),
    ("1.2.0+build", Some("1.2.0 1.2.5 1.3.0")),
];

/// What pip 26.3.1 takes, by the `packaging` that is in it, and uv 0.11.26 picks the same from a
/// registry: first where a final version fits, then where only an early one does.
const PIP: &[(&str, Option<&str>, Option<&str>)] = &[
    ("", Some("0.0.3 0.0.4 0.2 0.2.9 0.9 1 1.0.post1 1.0+local 1.2 1.2.5 1.3 2.0 2.0.1 1!1.0 1!2.0"), Some("0.0.3 0.0.4 0.2 0.2.9 0.9 1 1.0a1 1.0.post1 1.0+local 1.2.dev1 1.2 1.2.5 1.3b2 1.3 2.0rc1 2.0 2.0.1 1!1.0 1!2.0")),
    (">=1.2", Some("1.2 1.2.5 1.3 2.0 2.0.1 1!1.0 1!2.0"), Some("1.2 1.2.5 1.3b2 1.3 2.0rc1 2.0 2.0.1 1!1.0 1!2.0")),
    (">= 1.2", Some("1.2 1.2.5 1.3 2.0 2.0.1 1!1.0 1!2.0"), Some("1.2 1.2.5 1.3b2 1.3 2.0rc1 2.0 2.0.1 1!1.0 1!2.0")),
    (">=1.2,<2", Some("1.2 1.2.5 1.3"), Some("1.2 1.2.5 1.3b2 1.3")),
    (">=1.2, <2", Some("1.2 1.2.5 1.3"), Some("1.2 1.2.5 1.3b2 1.3")),
    ("~=1.2", Some("1.2 1.2.5 1.3"), Some("1.2 1.2.5 1.3b2 1.3")),
    ("~=1.2.0", Some("1.2 1.2.5"), Some("1.2 1.2.5")),
    ("~=1", None, None),
    ("==1.*", Some("1 1.0.post1 1.0+local 1.2 1.2.5 1.3"), Some("1 1.0a1 1.0.post1 1.0+local 1.2.dev1 1.2 1.2.5 1.3b2 1.3")),
    ("==1.0.*", Some("1 1.0.post1 1.0+local"), Some("1 1.0a1 1.0.post1 1.0+local")),
    ("==1.2.*", Some("1.2 1.2.5"), Some("1.2.dev1 1.2 1.2.5")),
    ("==1.2", Some("1.2"), Some("1.2")),
    ("==1.0", Some("1 1.0+local"), Some("1 1.0+local")),
    ("==1.0+local", Some("1.0+local"), Some("1.0+local")),
    ("!=1.2", Some("0.0.3 0.0.4 0.2 0.2.9 0.9 1 1.0.post1 1.0+local 1.2.5 1.3 2.0 2.0.1 1!1.0 1!2.0"), Some("0.0.3 0.0.4 0.2 0.2.9 0.9 1 1.0a1 1.0.post1 1.0+local 1.2.dev1 1.2.5 1.3b2 1.3 2.0rc1 2.0 2.0.1 1!1.0 1!2.0")),
    ("!=1.*", Some("0.0.3 0.0.4 0.2 0.2.9 0.9 2.0 2.0.1 1!1.0 1!2.0"), Some("0.0.3 0.0.4 0.2 0.2.9 0.9 2.0rc1 2.0 2.0.1 1!1.0 1!2.0")),
    ("!=1.0.*", Some("0.0.3 0.0.4 0.2 0.2.9 0.9 1.2 1.2.5 1.3 2.0 2.0.1 1!1.0 1!2.0"), Some("0.0.3 0.0.4 0.2 0.2.9 0.9 1.2.dev1 1.2 1.2.5 1.3b2 1.3 2.0rc1 2.0 2.0.1 1!1.0 1!2.0")),
    ("===1.2", Some("1.2"), Some("1.2")),
    ("===1.0+local", Some("1.0+local"), Some("1.0+local")),
    (">1.0", Some("1.2 1.2.5 1.3 2.0 2.0.1 1!1.0 1!2.0"), Some("1.2.dev1 1.2 1.2.5 1.3b2 1.3 2.0rc1 2.0 2.0.1 1!1.0 1!2.0")),
    ("<2.0", Some("0.0.3 0.0.4 0.2 0.2.9 0.9 1 1.0.post1 1.0+local 1.2 1.2.5 1.3"), Some("0.0.3 0.0.4 0.2 0.2.9 0.9 1 1.0a1 1.0.post1 1.0+local 1.2.dev1 1.2 1.2.5 1.3b2 1.3")),
    ("<=2.0", Some("0.0.3 0.0.4 0.2 0.2.9 0.9 1 1.0.post1 1.0+local 1.2 1.2.5 1.3 2.0"), Some("0.0.3 0.0.4 0.2 0.2.9 0.9 1 1.0a1 1.0.post1 1.0+local 1.2.dev1 1.2 1.2.5 1.3b2 1.3 2.0rc1 2.0")),
    (">=1.3b1", Some("1.3b2 1.3 2.0rc1 2.0 2.0.1 1!1.0 1!2.0"), Some("1.3b2 1.3 2.0rc1 2.0 2.0.1 1!1.0 1!2.0")),
    ("==2.0rc1", Some("2.0rc1"), Some("2.0rc1")),
    (">=1!1.0", Some("1!1.0 1!2.0"), Some("1!1.0 1!2.0")),
    ("==1!1.*", Some("1!1.0"), Some("1!1.0")),
    (">=1.2,garbage", None, None),
    (">=1.*", None, None),
    ("=>1", None, None),
];

/// What Poetry takes (`poetry-core` 2.5.0), early versions too.
const POETRY: &[(&str, Option<&str>)] = &[
    ("*", Some("0.0.3 0.0.4 0.2 0.2.9 0.9 1 1.0a1 1.0.post1 1.0+local 1.2.dev1 1.2 1.2.5 1.3b2 1.3 2.0rc1 2.0 2.0.1 1!1.0 1!2.0")),
    ("1.2", Some("1.2")),
    ("=1.2", Some("1.2")),
    ("==1.2", Some("1.2")),
    ("^1.2", Some("1.2 1.2.5 1.3b2 1.3")),
    ("^1", Some("1 1.0.post1 1.0+local 1.2.dev1 1.2 1.2.5 1.3b2 1.3")),
    ("^0.2", Some("0.2 0.2.9")),
    ("^0.0.3", Some("0.0.3")),
    ("^0.0", Some("0.0.3 0.0.4")),
    ("^0", Some("0.0.3 0.0.4 0.2 0.2.9 0.9")),
    ("~1", Some("1 1.0.post1 1.0+local 1.2.dev1 1.2 1.2.5 1.3b2 1.3")),
    ("~1.2", Some("1.2 1.2.5")),
    ("~1.2.5", Some("1.2.5")),
    ("~0.2", Some("0.2 0.2.9")),
    ("1.*", Some("1 1.0a1 1.0.post1 1.0+local 1.2.dev1 1.2 1.2.5 1.3b2 1.3")),
    ("1.2.*", Some("1.2.dev1 1.2 1.2.5")),
    (">=1.2,<2", Some("1.2 1.2.5 1.3b2 1.3")),
    (">=1.2 <2", Some("1.2 1.2.5 1.3b2 1.3")),
    ("^0.2 || ^2.0", Some("0.2 0.2.9 2.0 2.0.1")),
    ("^0.2|^2.0", Some("0.2 0.2.9 2.0 2.0.1")),
    ("^1.2b1", Some("1.2 1.2.5 1.3b2 1.3")),
    ("^1!1.0", Some("1!1.0")),
    ("latest", None),
    ("^1.2,!=1.3", Some("1.2 1.2.5 1.3b2")),
    ("^1.*", None),
    ("^ 1.2", Some("1.2 1.2.5 1.3b2 1.3")),
];

/// Those of `all` that `range` takes.
fn taken(of: Ecosystem, range: &str, all: &str, or_early: bool) -> Option<String> {
    let range = Range::read(of, range)?;
    let takes = |text: &&str| range.takes(&Version::read(of, text).unwrap(), or_early);
    Some(all.split(' ').filter(takes).collect::<Vec<_>>().join(" "))
}

#[test]
fn a_range_takes_what_the_tools_take_for_it() {
    for (of, table) in [(Npm, NPM), (CratesIo, CARGO)] {
        for (range, want) in table {
            let got = taken(of, range, NUMBERED, false);
            assert_eq!(got.as_deref(), *want, "{of:?} {range:?}");
        }
    }
    for (range, if_final, or_early) in PIP {
        for (early, want) in [(false, if_final), (true, or_early)] {
            let got = taken(PyPi, range, OF_PYTHON, early);
            assert_eq!(got.as_deref(), *want, "{range:?}, early: {early}");
        }
    }
    for (range, want) in POETRY {
        let got = taken(PyPi, range, OF_PYTHON, true);
        assert_eq!(got.as_deref(), *want, "{range:?}");
    }
}

/// Found in none of the projects that were looked at. One that is not understood says nothing of what
/// is needed: a package could be missing until its tool names it. npm passes over `>=1.2,` and takes
/// `<2` alone: here both count, so a package could be one too many. The same goes for what only Poetry
/// reads and pip refuses, such as `^1.2`.
#[test]
fn where_a_range_is_read_otherwise_than_by_its_tool() {
    for (of, range) in [
        (Npm, "1.*.3"),
        (Npm, "<*"),
        (Npm, "01.2.0"),
        (PyPi, ">=1.*"),
    ] {
        assert!(Range::read(of, range).is_none(), "{range}");
    }
    let ours = taken(Npm, ">=1.2, <2", NUMBERED, false);
    assert_eq!(ours.as_deref(), Some("1.2.0 1.2.5 1.3.0"));
}

fn asks(list: &[(&str, &str)]) -> HashSet<Ask> {
    let owned = |(name, range): &(&str, &str)| (name.to_string(), range.to_string());
    list.iter().map(owned).collect()
}

fn of(kind: ManifestKind, text: &str) -> HashSet<Ask> {
    of_manifest(kind, text.as_bytes()).into_iter().collect()
}

#[test]
fn a_manifest_says_what_its_project_asks_for() {
    let npm = r#"{"dependencies": {"a": "^1", "b": "npm:@s/b@^2", "c": "npm:d", "k": "npm:@s/l", "e": "workspace:*"},
        "devDependencies": {"f": "1", "odd": 1, "none": null}, "peerDependencies": {"g": ">=1"},
        "optionalDependencies": {"h": ""}, "scripts": {"i": "1"}}"#;
    let want = [
        ("a", "^1"),
        ("@s/b", "^2"),
        ("d", "*"),
        ("e", "workspace:*"),
        ("f", "1"),
    ];
    let more = [("odd", "1"), ("g", ">=1"), ("h", ""), ("@s/l", "*")];
    assert_eq!(
        of(ManifestKind::Npm, npm),
        asks(&[&want[..], &more].concat())
    );

    let cargo = r#"
        [dependencies]
        a = "1"
        b = { version = "2", features = ["x"] }
        c = { package = "real-c", version = "3" }
        here = { path = "../here" }
        up.workspace = true
        [dev-dependencies]
        d = "4"
        [build-dependencies]
        e = "5"
        [workspace.dependencies]
        up = "6"
        [target.'cfg(unix)'.dependencies]
        f = "7"
    "#;
    let want = [
        ("a", "1"),
        ("b", "2"),
        ("real-c", "3"),
        ("d", "4"),
        ("e", "5"),
        ("up", "6"),
    ];
    let want = asks(&[&want[..], &[("f", "7")]].concat());
    assert_eq!(of(ManifestKind::Cargo, cargo), want);

    let python = r#"
        [build-system]
        requires = ["hatchling>=1"]
        [project]
        dependencies = ["a>=1,<2", "B.c[x] ~= 2.0 ; python_version > '3'", "d", "e @ https://x/e.whl"]
        [project.optional-dependencies]
        y = ["f (==1.*)"]
        [dependency-groups]
        dev = ["g!=1", { include-group = "y" }]
    "#;
    let want = [
        ("hatchling", ">=1"),
        ("a", ">=1,<2"),
        ("B.c", "~= 2.0"),
        ("d", ""),
    ];
    let more = [("e", "@ https://x/e.whl"), ("f", "==1.*"), ("g", "!=1")];
    assert_eq!(
        of(ManifestKind::Python, python),
        asks(&[&want[..], &more].concat())
    );
    assert!(Range::read(PyPi, "@ https://x/e.whl").is_none());

    let poetry = r#"
        [tool.poetry.dependencies]
        python = "^3.12"
        a = "^1.2"
        b = { version = "~2", extras = ["x"] }
        c = [{ version = "<2", python = "<3.9" }, { version = ">=2", python = ">=3.9" }]
        d = { git = "https://x/d.git" }
        [tool.poetry.dev-dependencies]
        e = "*"
        [tool.poetry.group.test.dependencies]
        f = "1.*"
    "#;
    let want = [
        ("python", "^3.12"),
        ("a", "^1.2"),
        ("b", "~2"),
        ("c", "<2"),
        ("c", ">=2"),
    ];
    let want = asks(&[&want[..], &[("e", "*"), ("f", "1.*")]].concat());
    assert_eq!(of(ManifestKind::Python, poetry), want);
}

#[test]
fn a_line_of_requirements_is_read_and_an_option_is_not() {
    for (line, want) in [
        ("a>=1  # why", Some(("a", ">=1"))),
        ("a==1.0 \\", Some(("a", "==1.0"))),
        ("a==1.0 --hash=sha256:00", Some(("a", "==1.0"))),
        ("a[b,c] >= 1 ; sys_platform == 'linux'", Some(("a", ">= 1"))),
        ("a", Some(("a", ""))),
        ("a[b", None),
        ("-r other.txt", None),
        ("--index-url https://x", None),
        ("# a>=1", None),
        ("./a", None),
        ("", None),
    ] {
        let want = want.map(|(name, range)| (name.to_owned(), range.to_owned()));
        assert_eq!(requirement(line), want, "{line:?}");
    }
}

/// The words are those of npm 10.9.9, pip 26.3.1, uv 0.11.26 and Cargo 1.100.1, tried with a
/// registry on this computer.
#[test]
fn a_tool_says_what_it_found_no_version_for() {
    let npm =
        "npm error code ETARGET\nnpm error notarget No matching version found for a@^2.0.0.\n\
        npm error notarget No matching version found for @s/b@>=2 <3.\n\
        npm error notarget In most cases you or one of your dependencies are requesting\n";
    assert_eq!(
        said(Npm, npm),
        [
            ("a".into(), "^2.0.0".into()),
            ("@s/b".into(), ">=2 <3".into())
        ]
    );
    let cargo = "error: failed to select a version for the requirement `a = \"^2\"`\n\
        candidate versions found which didn't match: 1.0.0\nlocation searched: `here` index\n\
        required by package `m v0.1.0 (/x)`\n";
    assert_eq!(said(CratesIo, cargo), [("a".into(), "^2".into())]);
    let pip =
        "ERROR: Could not find a version that satisfies the requirement a>=2 (from versions: \
        1.0.0)\nERROR: No matching distribution found for a>=2\n";
    let uv =
        "  ╰─▶ Because only a==1.0.0 is available and your project depends\n      on a>=2, we can";
    for (text, want) in [(pip, ">=2"), (uv, ">=2")] {
        assert!(
            said(PyPi, text).contains(&("a".into(), want.into())),
            "{text}"
        );
    }
    for of in [Npm, PyPi, CratesIo] {
        for text in [
            "",
            "found for ",
            "found for é",
            "found for @",
            "` = \"`",
            "`\"`",
            "====",
            "é>=é",
        ] {
            let all = said(of, text);
            assert!(
                all.iter().all(|(name, _)| !name.contains('é') || of == Npm),
                "{all:?}"
            );
        }
    }
}

/// None of it stops the reading, and what is not understood is no range.
#[test]
fn a_file_made_to_harm_gives_nothing_or_little() {
    use ManifestKind::{Cargo, Npm as Package, Python};
    for (kind, bytes) in [
        (Package, &b"{\"dependencies\": {\"a\": \"\xff\"}}"[..]),
        (Python, b"[project]\ndependencies = [\"a\xff\"]"),
        (Cargo, b"[dependencies]\na = \"1\"\na = \"2\""),
        (Package, b"{\"dependencies\": [\"a\"]}"),
        (Package, b"[]"),
        (Package, b""),
    ] {
        assert_eq!(
            of_manifest(kind, bytes),
            [],
            "{}",
            String::from_utf8_lossy(bytes)
        );
    }
    let deep = "[".repeat(100_000);
    assert_eq!(of_manifest(Package, deep.as_bytes()), []);
    let most = format!(
        "{{\"dependencies\": {{\"a\": \"1\"}}{}",
        " ".repeat(LARGEST)
    );
    assert_eq!(of_manifest(Package, (most + "}").as_bytes()), []);
    // JSON lets a key be there twice: which one counts is the tool's affair, so both do.
    let twice = r#"{"dependencies": {"a": "1", "a": "2"}, "dependencies": {"b": "3"}}"#;
    assert_eq!(
        of(Package, twice),
        asks(&[("a", "1"), ("a", "2"), ("b", "3")])
    );

    let long = "1".repeat(LONGEST + 1);
    let text = format!("{{\"dependencies\": {{\"{long}\": \"1\", \"a\": \"{long}\"}}}}");
    assert_eq!(of(Package, &text), asks(&[("?", "1"), ("a", "?")]));
    let bars = "|".repeat(LONGEST);
    let commas = ">=1,".repeat(LONGEST / 4);
    for of in [Npm, PyPi, CratesIo] {
        for text in [
            &long,
            &bars,
            &commas,
            &"<".repeat(LONGEST),
            "=",
            "~",
            "^",
            "^é",
            "\0",
            "1\u{202e}",
        ] {
            let range = Range::read(of, text);
            let version = Version::read(of, "1.0.0").unwrap();
            let _ = range.map(|range| range.takes(&version, true));
        }
        assert!(Range::read(of, &long).is_none());
        // Each of these would be understood if it were shorter.
        let many = [">=1,".repeat(LONGEST / 4), " ".into(), ">=1".into()].concat();
        let many = if of == Npm {
            "1||".repeat(LONGEST / 3 + 1) + "1"
        } else {
            many
        };
        assert!(many.len() > LONGEST && Range::read(of, &many).is_none());
        assert!(Range::read(of, "1.2 >").is_none());
    }
    // The largest numbers there are.
    for text in [
        "^18446744073709551615",
        "~0.18446744073709551615",
        "^18446744073709551616",
    ] {
        let _ = Range::read(PyPi, text);
    }
}
