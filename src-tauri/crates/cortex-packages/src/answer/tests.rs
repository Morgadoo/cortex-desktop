//! With real answers, made shorter: a few versions of each, without the names of people.

use serde_json::Value;

use super::*;
use Ecosystem::{CratesIo, Npm, PyPi};

macro_rules! recorded {
    ($name:literal) => {
        include_str!(concat!("../../tests/fixtures/registries/", $name))
    };
}
const IS_NUMBER: &str = recorded!("npm-is-number.json");
const SCOPED: &str = recorded!("npm-scoped.json");
const COLORAMA: &str = recorded!("pypi-colorama.json");
const INICONFIG: &str = recorded!("pypi-iniconfig.json");
const CFG_IF: &str = recorded!("crates-cfg-if");
const BABEL: &str = "@babel/helper-string-parser";

const ALL: [(Ecosystem, &str, &str); 5] = [
    (Npm, "is-number", IS_NUMBER),
    (Npm, BABEL, SCOPED),
    (PyPi, "colorama", COLORAMA),
    (PyPi, "iniconfig", INICONFIG),
    (CratesIo, "cfg-if", CFG_IF),
];

fn read<'a>(ecosystem: Ecosystem, name: &str, text: &'a str) -> Answer<'a> {
    Answer::read(ecosystem, name, text.as_bytes()).unwrap()
}

fn refused(ecosystem: Ecosystem, name: &str, text: &str) -> BadAnswer {
    let read = Answer::read(ecosystem, name, text.as_bytes());
    read.err().unwrap()
}

fn without(answer: &Answer, versions: &[&str]) -> String {
    let shown = answer.without(|file| !versions.contains(&file.version.as_str()));
    String::from_utf8(shown).unwrap()
}

fn json(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

fn versions(answer: &Answer) -> Vec<String> {
    answer.files().iter().map(|f| f.version.clone()).collect()
}

#[test]
fn an_answer_with_all_let_in_is_as_it_was() {
    for (ecosystem, name, text) in ALL {
        let answer = read(ecosystem, name, text);
        assert_eq!(answer.unusable(), [""; 0], "{name}");
        let shown = without(&answer, &[]);
        match ecosystem {
            CratesIo => assert_eq!(shown, text),
            _ => assert_eq!(json(&shown), json(text), "{name}"),
        }
    }
}

#[test]
fn what_a_registry_announces_is_read() {
    let npm = read(Npm, "is-number", IS_NUMBER);
    let last = npm.files().last().unwrap();
    assert_eq!(last.version, "7.0.0");
    let address = "https://registry.npmjs.org/is-number/-/is-number-7.0.0.tgz";
    assert_eq!(last.address, address);
    assert_eq!(last.published, time("2018-07-04T15:08:58.238Z"));
    assert!(last.published.is_some() && !last.checksum.is_weak());
    let python = read(PyPi, "colorama", COLORAMA);
    let wheel = |f: &&Announced| f.file == "colorama-0.4.6-py2.py3-none-any.whl";
    let wheel = python.files().iter().find(wheel).unwrap();
    assert!(wheel.metadata_checksum.is_some());
    assert!(python.files().iter().any(|f| f.metadata_checksum.is_none()));
    let rust = read(CratesIo, "cfg-if", CFG_IF);
    assert!(rust.files().iter().all(|f| f.published.is_some()));
    let address = "https://static.crates.io/crates/cfg-if/1.0.4/download";
    assert!(rust.files().iter().any(|f| f.address == address));
}

#[test]
fn a_version_left_out_of_npm_is_nowhere_and_latest_goes_back() {
    let answer = read(Npm, "is-number", IS_NUMBER);
    let shown = without(&answer, &["7.0.0"]);
    assert!(!shown.contains("7.0.0"));
    let (shown, mut before) = (json(&shown), json(IS_NUMBER));
    assert_eq!(shown["dist-tags"]["latest"], "6.0.0");
    // All the rest is as it was.
    before["versions"].as_object_mut().unwrap().remove("7.0.0");
    before["time"].as_object_mut().unwrap().remove("7.0.0");
    before["dist-tags"]["latest"] = "6.0.0".into();
    assert_eq!(shown, before);
}

#[test]
fn npm_tags_name_only_versions_that_are_there() {
    let answer = read(Npm, BABEL, SCOPED);
    // Not to a pre-release, nor to one that another tag is for and that is later.
    let tags = |left_out: &[&str]| json(&without(&answer, left_out))["dist-tags"].clone();
    let expected = r#"{"next": "8.0.0-rc.6", "latest-7": "7.29.20", "latest": "7.29.20"}"#;
    assert_eq!(tags(&["8.1.8"]), json(expected));
    let expected = r#"{"latest-7": "7.29.20", "latest": "8.1.8"}"#;
    assert_eq!(tags(&["8.0.0-rc.6"]), json(expected));
    let only_old = tags(&["8.1.8", "7.29.20", "8.0.0-rc.6"]);
    assert_eq!(only_old, json(r#"{"latest": "7.18.10"}"#));
    let none = tags(&["8.1.8", "7.29.20", "7.18.10"]);
    assert_eq!(none, json(r#"{"next": "8.0.0-rc.6"}"#));
}

#[test]
fn a_package_is_as_old_as_its_first_version_with_a_time() {
    let whole = read(Npm, "is-number", IS_NUMBER).first_published();
    let mut text = json(IS_NUMBER);
    let times = text["time"].as_object_mut().unwrap();
    let last = times["7.0.0"].as_str().unwrap().parse().ok();
    assert!(whole < last && whole.is_some());
    times.retain(|version, _| version == "7.0.0");
    let one = text.to_string();
    assert_eq!(read(Npm, "is-number", &one).first_published(), last);
    text["time"] = json("{}");
    let none = text.to_string();
    assert_eq!(read(Npm, "is-number", &none).first_published(), None);
}

#[test]
fn latest_does_not_go_on_to_a_later_version() {
    let mut text = json(SCOPED);
    text["dist-tags"]["latest"] = "7.29.20".into();
    let text = text.to_string();
    let answer = read(Npm, BABEL, &text);
    let shown = json(&without(&answer, &["7.29.20"]));
    assert!(shown["versions"].get("8.1.8").is_some());
    assert_eq!(shown["dist-tags"]["latest"], "7.18.10");
}

#[test]
fn a_latest_that_cannot_be_read_becomes_no_other_version() {
    for odd in ["latest-build", "7", ""] {
        let mut text = json(IS_NUMBER);
        text["dist-tags"]["latest"] = odd.into();
        let text = text.to_string();
        let shown = json(&without(&read(Npm, "is-number", &text), &[]));
        assert!(shown["versions"].get("7.0.0").is_some());
        assert_eq!(shown["dist-tags"].get("latest"), None, "{odd:?}");
    }
}

#[test]
fn latest_does_not_go_back_to_a_version_its_author_gave_up() {
    let mut marked = json(IS_NUMBER);
    marked["versions"]["6.0.0"]["deprecated"] = "broken".into();
    marked["versions"]["5.0.0"]["deprecated"] = false.into();
    let marked = marked.to_string();
    let answer = read(Npm, "is-number", &marked);
    let latest =
        |left_out: &[&str]| json(&without(&answer, left_out))["dist-tags"]["latest"].clone();
    assert_eq!(latest(&["7.0.0"]), "5.0.0");
    // Rather than none at all.
    assert_eq!(latest(&["7.0.0", "5.0.0", "4.0.0", "3.0.0"]), "6.0.0");
}

#[test]
fn a_version_left_out_of_pypi_goes_with_its_files() {
    let answer = read(PyPi, "colorama", COLORAMA);
    let shown = without(&answer, &["0.4.6"]);
    assert!(!shown.contains("0.4.6"));
    let shown = json(&shown);
    assert_eq!(shown["versions"], json(r#"["0.1", "0.4.1", "0.4.2"]"#));
    // One that was withdrawn by its author still says so, with why.
    let files = shown["files"].as_array().unwrap();
    let yanked = files.iter().filter(|f| f["yanked"].is_string()).count();
    assert_eq!(yanked, 2);
    assert_eq!(shown["meta"], json(COLORAMA)["meta"]);
}

#[test]
fn a_file_of_pypi_can_be_left_out_alone() {
    let answer = read(PyPi, "iniconfig", INICONFIG);
    let shown = answer.without(|file| file.file != "iniconfig-2.3.1.tar.gz");
    let shown = json(std::str::from_utf8(&shown).unwrap());
    assert_eq!(shown["versions"], json(INICONFIG)["versions"]);
    let count = |json: &Value| json["files"].as_array().unwrap().len();
    assert_eq!(count(&shown), count(&json(INICONFIG)) - 1);
}

#[test]
fn a_version_of_python_written_in_two_ways_is_one() {
    let text = COLORAMA.replace("\"0.4.6\"", "\"0.4.6.0\"");
    let shown = without(&read(PyPi, "colorama", &text), &[]);
    assert!(json(&shown)["versions"].to_string().contains("0.4.6.0"));
}

#[test]
fn a_line_left_out_of_the_crates_index_leaves_the_others() {
    let answer = read(CratesIo, "cfg-if", CFG_IF);
    let last = versions(&answer).pop().unwrap();
    let shown = without(&answer, &[&last]);
    let mut lines: Vec<&str> = CFG_IF.lines().collect();
    lines.pop();
    assert_eq!(shown, lines.join("\n") + "\n");
    assert!(shown.contains("\"yanked\":true"));
}

#[test]
fn with_nothing_let_in_the_answer_is_still_one() {
    for (ecosystem, name, text) in ALL {
        let answer = read(ecosystem, name, text);
        let shown = String::from_utf8(answer.without(|_| false)).unwrap();
        for version in versions(&answer) {
            assert!(!shown.contains(&format!("\"{version}\"")), "{version}");
        }
        assert!(read(ecosystem, name, &shown).files().is_empty());
    }
}

#[test]
fn an_answer_about_another_package_is_refused() {
    for (ecosystem, _, text) in ALL {
        assert_eq!(refused(ecosystem, "other", text), BadAnswer::AnotherPackage);
    }
    // The same one in another form is not another.
    read(PyPi, "Colorama", COLORAMA);
    read(CratesIo, "cfg_if", CFG_IF);
    assert_eq!(
        refused(Npm, "Is-Number", IS_NUMBER),
        BadAnswer::AnotherPackage
    );
}

#[test]
fn a_file_elsewhere_or_without_a_checksum_is_never_shown() {
    let good = "https://registry.npmjs.org/is-number/-/is-number-7.0.0.tgz";
    for bad in [
        "http://registry.npmjs.org/is-number/-/is-number-7.0.0.tgz",
        "https://example.com/is-number/-/is-number-7.0.0.tgz",
        "https://registry.npmjs.org@example.com/is-number/-/is-number-7.0.0.tgz",
        "https://registry.npmjs.org:444/is-number/-/is-number-7.0.0.tgz",
        "https://registry.npmjs.org/is-odd/-/is-odd-7.0.0.tgz",
        "https://registry.npmjs.org/is-number/-/is-number-6.0.0.tgz",
        "https://registry.npmjs.org/is-number/-/is-number-7.0.0.tgz?a=b",
        "https://registry.npmjs.org/is-number",
    ] {
        let text = IS_NUMBER.replace(good, bad);
        assert_ne!(text, IS_NUMBER);
        let answer = read(Npm, "is-number", &text);
        assert_eq!(answer.unusable(), ["7.0.0"], "{bad}");
        let shown = json(&without(&answer, &[]));
        assert_eq!(shown["versions"].get("7.0.0"), None, "{bad}");
        assert_eq!(shown["dist-tags"]["latest"], "6.0.0");
    }
    let without_sum = |text: &str, field: &str| text.replacen(field, "\"x\":", 1);
    let python = without_sum(COLORAMA, "\"sha256\":");
    assert_eq!(read(PyPi, "colorama", &python).unusable().len(), 1);
    let odd = CFG_IF.replacen("\"cksum\":\"", "\"cksum\":\"z", 1);
    assert_eq!(read(CratesIo, "cfg-if", &odd).unusable().len(), 1);
    // An `integrity` that is not understood is not replaced by the weaker `shasum`.
    let odd = IS_NUMBER.replacen("\"integrity\":\"sha512-", "\"integrity\":\"sha999-", 1);
    assert_eq!(read(Npm, "is-number", &odd).unusable().len(), 1);
    let old = IS_NUMBER.replace("\"integrity\":", "\"x\":");
    let old = read(Npm, "is-number", &old);
    assert!(old.files().iter().all(|f| f.checksum.is_weak()));
    assert_eq!(old.files().len(), 5);
}

#[test]
fn a_time_that_is_missing_or_odd_is_not_known() {
    for (ecosystem, name, field, text) in [
        (Npm, "is-number", "\"7.0.0\":\"2018-", IS_NUMBER),
        (PyPi, "iniconfig", "\"upload-time\":\"", INICONFIG),
        (CratesIo, "cfg-if", "\"pubtime\":\"", CFG_IF),
    ] {
        for odd in [format!("{field}x"), "\"x\":\"".to_owned()] {
            let text = text.replacen(field, &odd, 1);
            let answer = read(ecosystem, name, &text);
            let unknown = answer.files().iter().filter(|f| f.published.is_none());
            assert_eq!(unknown.count(), 1, "{name} {odd}");
        }
    }
}

#[test]
fn an_entry_that_is_there_twice_is_refused_or_not_shown() {
    let twice = IS_NUMBER.replacen("\"6.0.0\":{", "\"7.0.0\":{", 1);
    assert_eq!(refused(Npm, "is-number", &twice), BadAnswer::NotUnderstood);
    // Written in another way, it is the same key.
    let twice = IS_NUMBER.replacen("\"6.0.0\":{", "\"\\u0037.0.0\":{", 1);
    assert_eq!(refused(Npm, "is-number", &twice), BadAnswer::NotUnderstood);
    let twice = IS_NUMBER.replacen("{\"", "{\"versions\":{},\"", 1);
    assert_eq!(refused(Npm, "is-number", &twice), BadAnswer::NotUnderstood);
    let twice = CFG_IF.to_owned() + CFG_IF.lines().last().unwrap();
    let answer = read(CratesIo, "cfg-if", &twice);
    assert_eq!(answer.unusable().len(), 1);
    assert_eq!(without(&answer, &[]), CFG_IF);
}

#[test]
fn a_crate_version_written_as_in_an_address_is_not_a_second_one() {
    let last = CFG_IF.lines().last().unwrap();
    let as_version = |version: &str| {
        let mut line = json(last);
        line["vers"] = version.into();
        format!("{line}\n")
    };
    let good = as_version("9.0.0+abc");
    for other in ["9.0.0%2Babc", "9.0.0%2babc"] {
        // Whichever comes first.
        for text in [as_version(other) + &good, good.clone() + &as_version(other)] {
            let answer = read(CratesIo, "cfg-if", &text);
            assert_eq!(answer.unusable(), [other]);
            assert_eq!(without(&answer, &[]), good);
        }
    }
}

#[test]
fn of_two_entries_for_one_file_of_pypi_the_first_is_shown() {
    let mut text = json(INICONFIG);
    let files = text["files"].as_array_mut().unwrap();
    let mut other = files[0].clone();
    other["hashes"]["sha256"] = "0".repeat(64).into();
    files.push(other);
    let text = text.to_string();
    let answer = read(PyPi, "iniconfig", &text);
    assert_eq!(answer.unusable().len(), 1);
    assert_eq!(json(&without(&answer, &[])), json(INICONFIG));
}

#[test]
fn versions_of_python_with_only_old_files_are_named() {
    let mut text = json(INICONFIG);
    let entry = text["files"][0].clone();
    let served = text["versions"][0].clone();
    let mut add = |version: &str, file: &str| {
        let mut entry = entry.clone();
        let address = entry["url"].as_str().unwrap().rsplit_once('/').unwrap().0;
        entry["url"] = format!("{address}/{file}").into();
        entry["filename"] = file.into();
        text["files"].as_array_mut().unwrap().push(entry);
        text["versions"]
            .as_array_mut()
            .unwrap()
            .push(version.into());
    };
    add("0.1", "iniconfig-0.1-py2.7.egg");
    add("0.2", "iniconfig-0.2.win32.exe");
    add("2004d", "iniconfig-2004d.tar.gz");
    // This one has another file, which is served.
    add("0.3", "iniconfig-0.3.win32.exe");
    add("0.3", "iniconfig-0.3.tar.gz");
    // Nothing is known of why this one has no file.
    text["versions"].as_array_mut().unwrap().push("0.4".into());
    let text = text.to_string();
    let answer = read(PyPi, "iniconfig", &text);
    assert_eq!(answer.only_old_files(), ["0.1", "0.2", "2004d"]);
    let shown = json(&without(&answer, &[]));
    let versions = shown["versions"].as_array().unwrap();
    assert!(versions.contains(&served) && versions.contains(&"0.3".into()));
    assert!(!versions.contains(&"0.1".into()));
    assert_eq!(read(PyPi, "iniconfig", INICONFIG).only_old_files(), [""; 0]);
}

#[test]
fn only_an_announced_file_is_found() {
    let answer = read(Npm, "is-number", IS_NUMBER);
    let asked = |path| match request::asked("GET", "registry.npmjs.org", path) {
        Ok(Asked::File(file)) => file,
        other => panic!("{other:?}"),
    };
    let there = asked("/is-number/-/is-number-7.0.0.tgz");
    assert_eq!(answer.file(&there).unwrap().version, "7.0.0");
    let not_there = asked("/is-number/-/is-number-7.0.0-a-message.tgz");
    assert_eq!(answer.file(&not_there), None);
}

#[test]
fn an_answer_that_is_too_large_or_too_deep_is_refused() {
    let large = vec![b' '; LARGEST + 1];
    let read = Answer::read(Npm, "a", &large);
    assert_eq!(read.err(), Some(BadAnswer::TooLarge));
    let deep = |n| {
        format!(
            "{{\"name\":\"a\",\"x\":{}{}}}",
            "[".repeat(n),
            "]".repeat(n)
        )
    };
    assert!(Answer::read(Npm, "a", deep(DEEPEST - 1).as_bytes()).is_ok());
    for n in [DEEPEST, 100_000] {
        assert_eq!(refused(Npm, "a", &deep(n)), BadAnswer::NotUnderstood);
    }
    // Brackets in a text are not things inside things.
    let text = format!("{{\"name\":\"a\",\"x\":\"\\\"{}\"}}", "[".repeat(1000));
    assert!(Answer::read(Npm, "a", text.as_bytes()).is_ok());
    let keys: String = (0..=MOST).map(|n| format!(",\"{n}\":0")).collect();
    let many = format!("{{\"name\":\"a\"{keys}}}");
    assert_eq!(refused(Npm, "a", &many), BadAnswer::NotUnderstood);
}

#[test]
fn no_change_to_an_answer_makes_a_version_left_out_come_back() {
    let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
    let mut random = move |below: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % below as u64) as usize
    };
    let odd = b"{}[]\"':,\\/. \n0179-+eE\0\xc3\xff";
    let mut understood = 0;
    for (ecosystem, name, good) in ALL {
        for _ in 0..2_000 {
            let mut bytes = good.as_bytes().to_vec();
            for _ in 0..random(4) {
                let at = random(bytes.len());
                let end = (at + random(300)).min(bytes.len());
                match random(4) {
                    0 => bytes[at] = odd[random(odd.len())],
                    1 => bytes.insert(at, odd[random(odd.len())]),
                    2 => drop(bytes.drain(at..end.min(at + 30))),
                    _ => {
                        let piece = bytes[at..end].to_vec();
                        let to = random(bytes.len());
                        bytes.splice(to..to, piece);
                    }
                }
            }
            let Ok(answer) = Answer::read(ecosystem, name, &bytes) else {
                continue;
            };
            understood += 1;
            let left_out: Vec<bool> = answer.files().iter().map(|_| random(2) == 0).collect();
            let mut next = left_out.iter();
            let shown = answer.without(|_| !next.next().unwrap());
            // What the tool then reads: the files let in, each as it was announced.
            let again = Answer::read(ecosystem, name, &shown).unwrap();
            let files = answer.files().iter().zip(&left_out);
            let expected: Vec<_> = files.filter(|(_, out)| !**out).map(|(f, _)| f).collect();
            assert_eq!(again.files().iter().collect::<Vec<_>>(), expected);
            assert_eq!(again.unusable(), [""; 0]);
        }
    }
    assert!(understood > 3_000, "{understood}");
}

/// A tool that is told of separate metadata asks for it, and the store serves none without a
/// checksum.
#[test]
fn separate_metadata_is_announced_only_with_a_checksum_that_is_understood() {
    let mut whole = json(INICONFIG);
    let odd = [
        serde_json::json!(true),
        serde_json::json!({"md5": "0"}),
        serde_json::json!({"sha256": "short"}),
    ];
    for odd in odd {
        let first = &mut whole["files"][0];
        first["core-metadata"] = odd.clone();
        first["data-dist-info-metadata"] = odd;
        let text = whole.to_string();
        let shown = json(&without(&read(PyPi, "iniconfig", &text), &[]));
        let first = &shown["files"][0];
        assert!(first["hashes"]["sha256"].is_string());
        assert!(first.get("core-metadata").is_none(), "{first}");
        assert!(first.get("data-dist-info-metadata").is_none(), "{first}");
        // The others are as they were.
        assert_eq!(shown["files"][2], whole["files"][2]);
    }
}

#[test]
fn what_the_shown_versions_need_is_named() {
    let sum = "0".repeat(64);
    let line = |version: &str, deps: &str| {
        format!(
            "{{\"name\":\"left\",\"vers\":\"{version}\",\"deps\":[{deps}],\"cksum\":\"{sum}\",\
             \"features\":{{}},\"yanked\":false}}\n"
        )
    };
    let text = line(
        "1.0.0",
        r#"{"name":"a","req":"^1"},{"name":"b","package":"real-b","req":"2"}"#,
    ) + &line("1.1.0", r#"{"name":"c","req":"1"}"#);
    let answer = read(Ecosystem::CratesIo, "left", &text);
    let asks = |asks: &[(&str, &str)]| {
        let owned = asks
            .iter()
            .map(|(name, range)| (name.to_string(), range.to_string()));
        owned.collect::<HashSet<_>>()
    };
    assert_eq!(
        answer.needed(&[true, false]),
        asks(&[("a", "^1"), ("real-b", "2")])
    );

    let entry = |version: &str, more: &str| {
        let at = format!("https://registry.npmjs.org/left/-/left-{version}.tgz");
        let sum = "0".repeat(40);
        format!(
            r#""{version}":{{"name":"left","version":"{version}","dist":{{"tarball":"{at}","shasum":"{sum}"}},{more}}}"#
        )
    };
    let one = entry(
        "1.0.0",
        r#""dependencies":{"a":"1","x":"npm:@s/b@^1","y":"npm:c"},"optionalDependencies":{"d":"1"},"peerDependencies":{"e":"1"},"devDependencies":{"no":"1"}"#,
    );
    let two = entry("1.1.0", r#""dependencies":{"f":"1"}"#);
    let text = format!(r#"{{"name":"left","versions":{{{one},{two}}}}}"#);
    let answer = read(Ecosystem::Npm, "left", &text);
    let needed = answer.needed(&[true, false]);
    assert_eq!(
        needed,
        asks(&[
            ("a", "1"),
            ("@s/b", "^1"),
            ("c", "*"),
            ("d", "1"),
            ("e", "1")
        ])
    );

    let metadata = "Name: left\nRequires-Dist: a.b (>=1)\nRequires-Dist: c[x]>=2; extra == 'y'\n\
                    \nRequires-Dist: in-the-text\n";
    assert_eq!(required(metadata), asks(&[("a.b", ">=1"), ("c", ">=2")]));
}
