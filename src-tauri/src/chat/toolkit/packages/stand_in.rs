//! A registry that is only here, for the tests of the store: nothing leaves this computer.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use axum::body::Bytes as Part;
use base64::prelude::{Engine as _, BASE64_STANDARD};
use cortex_packages::files::Files;
use cortex_packages::list::List;
use cortex_packages::request::Fetch;
use futures::stream::{self, StreamExt as _};
use sha2::{Digest as _, Sha256};

use super::serve::{Got, No, Registry, Store};

pub(super) const NPM: &str = "https://registry.npmjs.org";

#[derive(Clone)]
pub(super) enum Has {
    Bytes(Vec<u8>),
    /// This many parts of a million bytes.
    Endless(usize),
    GoesOn(String),
    Breaks,
}

/// What it has at each address, and what it was asked for.
#[derive(Clone, Default)]
pub(super) struct StandIn {
    has: Arc<Mutex<HashMap<String, Has>>>,
    asked: Arc<Mutex<Vec<String>>>,
    taken: Arc<Mutex<usize>>,
}

impl StandIn {
    pub(super) fn put(&self, address: &str, has: Has) {
        self.has.lock().unwrap().insert(address.to_owned(), has);
    }

    /// An npm package with these versions and the bytes of their files.
    pub(super) fn npm(&self, name: &str, versions: &[(&str, &[u8])]) {
        self.announce(name, versions);
        for (version, bytes) in versions {
            let address = format!("{NPM}/{name}/-/{name}-{version}.tgz");
            self.put(&address, Has::Bytes(bytes.to_vec()));
        }
    }

    /// Only what the registry says of them.
    pub(super) fn announce(&self, name: &str, versions: &[(&str, &[u8])]) {
        let entry = |(version, bytes): &(&str, &[u8])| {
            let sum = BASE64_STANDARD.encode(Sha256::digest(bytes));
            let entry = serde_json::json!({"name": name, "version": version, "dist": {
                "tarball": format!("{NPM}/{name}/-/{name}-{version}.tgz"),
                "integrity": format!("sha256-{sum}"),
            }});
            (version.to_string(), entry)
        };
        let latest = versions.last().map(|(version, _)| version);
        let versions: serde_json::Map<_, _> = versions.iter().map(entry).collect();
        let whole = serde_json::json!({
            "name": name, "dist-tags": {"latest": latest}, "versions": versions,
        });
        let address = format!("{NPM}/{name}");
        self.put(&address, Has::Bytes(whole.to_string().into_bytes()));
    }

    /// The addresses asked for since the last time, without the host of npm.
    pub(super) fn asked(&self) -> Vec<String> {
        let asked = std::mem::take(&mut *self.asked.lock().unwrap());
        let short = |address: String| address.replace(NPM, "");
        asked.into_iter().map(short).collect()
    }

    /// How many parts of an endless answer were read.
    pub(super) fn taken(&self) -> usize {
        *self.taken.lock().unwrap()
    }

    pub(super) fn store(&self, folder: &std::path::Path, reports: &str) -> Arc<Store> {
        let files = Files::new(folder.join("packages"));
        Store::new(files, list(reports), Box::new(self.clone()))
    }
}

#[async_trait]
impl Registry for StandIn {
    async fn get(&self, fetch: &Fetch) -> Result<Got, No> {
        self.asked.lock().unwrap().push(fetch.address.clone());
        let has = self.has.lock().unwrap().get(&fetch.address).cloned();
        let parts = match has.ok_or(No::NotThere)? {
            Has::GoesOn(address) => return Ok(Got::GoOn(address)),
            Has::Bytes(bytes) => stream::iter([Ok(Part::from(bytes))]).boxed(),
            Has::Endless(parts) => {
                let (part, taken) = (Part::from(vec![b' '; 1_000_000]), self.taken.clone());
                let count = move |_| {
                    *taken.lock().unwrap() += 1;
                    Ok(part.clone())
                };
                stream::iter(0..parts).map(count).boxed()
            }
            Has::Breaks => {
                let why = std::io::Error::other("/home/person/secret broke");
                stream::iter([Ok(Part::from_static(b"{")), Err(why)]).boxed()
            }
        };
        Ok(Got::Parts(parts))
    }
}

/// A list with these rows, in its order.
fn list(rows: &str) -> List {
    use std::io::Write as _;
    let count = rows.lines().count();
    let head = format!("cortex-package-list\t1\t2026-12-31T00:00:00Z\t{count}\t{count}\n");
    let mut out = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    out.write_all(format!("{head}{rows}").as_bytes()).unwrap();
    List::read(&out.finish().unwrap()).unwrap()
}
