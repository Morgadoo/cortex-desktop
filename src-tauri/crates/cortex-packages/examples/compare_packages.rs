//! What the list says of packages given on the standard input, for
//! `scripts/compare-package-list.py`, which asks OSV the same. Not part of the app.
//!
//! Each line has an ecosystem (`npm`, `pypi`, `crates`), a name and a version, separated by tabs.
//! A line of JSON comes out for each: `{"ids": [...], "doubts": [...]}`.

use std::io::Read as _;

use cortex_packages::list::List;
use cortex_packages::lockfile::{Package, PackageOrigin};

fn main() {
    let path = std::env::args().nth(1).expect("the path of the list");
    let list = List::read(&std::fs::read(path).expect("a list")).expect("a list that is whole");
    let mut asked = String::new();
    std::io::stdin().read_to_string(&mut asked).expect("text");
    for line in asked.lines() {
        let fields: Vec<&str> = line.split('\t').collect();
        let [ecosystem, name, version] = fields[..] else {
            panic!("not three fields: {line}");
        };
        let compared = list.compare(&Package {
            ecosystem: serde_json::from_value(ecosystem.into()).expect("an ecosystem"),
            name: name.into(),
            version: Some(version.into()),
            origin: PackageOrigin::Registry,
            chosen: None,
            checksums: Vec::new(),
        });
        let ids: Vec<_> = compared.findings.iter().flat_map(|f| &f.ids).collect();
        let answer = serde_json::json!({ "ids": ids, "doubts": compared.doubts });
        println!("{answer}");
    }
}
