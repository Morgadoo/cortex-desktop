//! A registry that is only here, for the tests of the store: nothing leaves this computer.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use axum::body::Bytes as Part;
use base64::prelude::{Engine as _, BASE64_STANDARD};
use cortex_packages::files::Files;
use cortex_packages::list::List;
use cortex_packages::request::Fetch;
use futures::stream::{self, StreamExt as _};
use sha2::{Digest as _, Sha256};

use super::authority::Authority;
use super::serve::{Got, No, Registry, Store};
use super::socket::Shop;

pub(crate) const NPM: &str = "https://registry.npmjs.org";

#[derive(Clone)]
pub(crate) enum Has {
    Bytes(Vec<u8>),
    /// This many parts of a million bytes.
    Endless(usize),
    GoesOn(String),
    Breaks,
}

/// What it has at each address, and what it was asked for.
#[derive(Clone, Default)]
pub(crate) struct StandIn {
    has: Arc<Mutex<HashMap<String, Has>>>,
    asked: Arc<Mutex<Vec<String>>>,
    taken: Arc<Mutex<usize>>,
}

impl StandIn {
    pub(crate) fn put(&self, address: &str, has: Has) {
        self.has.lock().unwrap().insert(address.to_owned(), has);
    }

    /// An npm package with these versions and the bytes of their files.
    pub(crate) fn npm(&self, name: &str, versions: &[(&str, &[u8])]) {
        self.announce(name, versions);
        for (version, bytes) in versions {
            let address = format!("{NPM}/{name}/-/{name}-{version}.tgz");
            self.put(&address, Has::Bytes(bytes.to_vec()));
        }
    }

    /// Only what the registry says of them.
    pub(crate) fn announce(&self, name: &str, versions: &[(&str, &[u8])]) {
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
    pub(crate) fn asked(&self) -> Vec<String> {
        let asked = std::mem::take(&mut *self.asked.lock().unwrap());
        let short = |address: String| address.replace(NPM, "");
        asked.into_iter().map(short).collect()
    }

    /// How many parts of an endless answer were read.
    pub(crate) fn taken(&self) -> usize {
        *self.taken.lock().unwrap()
    }

    /// The store of an app whose helper is `relay`, with its folders in `base`.
    pub(crate) fn shop(&self, base: &Path, relay: PathBuf) -> Arc<Shop> {
        let store = self.store(base, "nleft\tM|MAL-2026-1|=1.1.0\n");
        let authority = Authority::new(chrono::Utc::now()).unwrap();
        std::fs::create_dir_all(base.join("r")).unwrap();
        let runtime = base.join("r");
        Arc::new(Shop {
            store,
            config_dir: base.join("config"),
            authority,
            relay,
            runtime,
            unreached: Arc::default(),
        })
    }

    pub(super) fn store(&self, folder: &Path, reports: &str) -> Arc<Store> {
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
    let head = format!("cortex-package-list\t2\t2026-12-31T00:00:00Z\t{count}\t{count}\tattacks\n");
    let mut out = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    out.write_all(format!("{head}{rows}").as_bytes()).unwrap();
    List::read(&out.finish().unwrap()).unwrap()
}

/// The helper as `cargo test --workspace` builds it beside this program, or as `CORTEX_TEST_RELAY`
/// says.
pub(crate) fn relay() -> Option<PathBuf> {
    let named = std::env::var_os("CORTEX_TEST_RELAY").map(PathBuf::from);
    let program = std::env::current_exe().unwrap();
    let mut beside = program
        .ancestors()
        .map(|dir| dir.join("cortex-package-relay"));
    let found = named.or_else(|| beside.find(|relay| relay.is_file()));
    if found.is_none() {
        let required = std::env::var("CORTEX_REQUIRE_BWRAP");
        assert_ne!(required.as_deref(), Ok("1"), "the helper is not built");
        eprintln!("SKIP: the helper is not built (cargo build -p cortex-packages)");
    }
    found
}

#[test]
fn a_release_build_has_no_store() {
    let base = tempfile::tempdir().unwrap();
    let shop = || Some(StandIn::default().shop(base.path(), PathBuf::new()));
    assert!(super::for_build(false, shop()).is_none());
    assert!(super::for_build(true, shop()).is_some());
    // And no build has one until task 3.3.
    assert!(super::shop().is_none());
}
