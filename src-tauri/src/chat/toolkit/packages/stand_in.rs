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
use super::choice::AWAY;
use super::kept;
use super::serve::{Got, No, Registry, Store, Visit};
use super::socket::Shop;

pub(crate) mod web_tests;

pub(crate) const NPM: &str = "https://registry.npmjs.org";

#[derive(Clone)]
pub(crate) enum Has {
    Bytes(Vec<u8>),
    /// This many parts of a million bytes.
    Endless(usize),
    GoesOn(String),
    Breaks,
    Fails,
}

/// What it has at each address, and what it was asked for.
#[derive(Clone, Default)]
pub(crate) struct StandIn {
    has: Arc<Mutex<HashMap<String, Has>>>,
    asked: Arc<Mutex<Vec<String>>>,
    taken: Arc<Mutex<usize>>,
    away: Arc<Mutex<bool>>,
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

    /// Only what the registry says of them, all published long ago.
    pub(crate) fn announce(&self, name: &str, versions: &[(&str, &[u8])]) {
        let aged = versions.iter().map(|(v, bytes)| (*v, *bytes, Some(400)));
        self.announce_aged(name, &aged.collect::<Vec<_>>());
    }

    /// The same with the days since each was published; `None`: the registry does not say.
    pub(crate) fn announce_aged(&self, name: &str, aged: &[(&str, &[u8], Option<i64>)]) {
        let time = aged.iter().filter_map(|(version, _, days)| {
            let at = chrono::Utc::now() - chrono::TimeDelta::days((*days)?);
            Some((version.to_string(), at.to_rfc3339().into()))
        });
        let time: serde_json::Map<String, serde_json::Value> = time.collect();
        let versions: Vec<_> = aged.iter().map(|(v, bytes, _)| (*v, *bytes)).collect();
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
            "name": name, "dist-tags": {"latest": latest}, "versions": versions, "time": time,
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

    /// What it says at `path` of npm.
    pub(crate) fn text(&self, path: &str) -> String {
        match &self.has.lock().unwrap()[&format!("{NPM}{path}")] {
            Has::Bytes(bytes) => String::from_utf8(bytes.clone()).unwrap(),
            _ => panic!("{path} is no text"),
        }
    }

    /// Whether it cannot be reached, as without a network.
    pub(crate) fn is_away(&self, away: bool) {
        *self.away.lock().unwrap() = away;
    }

    /// How many parts of an endless answer were read.
    pub(crate) fn taken(&self) -> usize {
        *self.taken.lock().unwrap()
    }

    /// The store of an app whose helper is `relay`, with its folders in `base`.
    pub(crate) fn shop(&self, base: &Path, relay: PathBuf) -> Arc<Shop> {
        shop(base, relay, Box::new(self.clone()))
    }

    pub(super) fn store(&self, folder: &Path, reports: &str) -> Arc<Store> {
        let files = Files::new(folder.join("packages"));
        Store::new(files, list(reports), Box::new(self.clone()))
    }
}

fn shop(base: &Path, relay: PathBuf, registry: Box<dyn Registry>) -> Arc<Shop> {
    // In the order of the list: crates, npm, PyPI.
    let reports = ["c", "n", "p"].map(|of| format!("{of}left\tM|MAL-2026-1|=1.1.0\n"));
    let files = Files::new(base.join("packages"));
    let authority = Authority::new(chrono::Utc::now()).unwrap();
    std::fs::create_dir_all(base.join("r")).unwrap();
    Arc::new(Shop {
        store: Store::new(files, list(&reports.concat()), registry),
        config_dir: base.join("config"),
        authority,
        relay,
        runtime: base.join("r"),
        unreached: Arc::default(),
    })
}

#[async_trait]
impl Registry for StandIn {
    async fn get(&self, fetch: &Fetch, _: &Visit) -> Result<Got, No> {
        let before = {
            let mut asked = self.asked.lock().unwrap();
            asked.push(fetch.address.clone());
            asked.len()
        };
        // Requests made together are answered one after the other, and not each at once.
        for _ in 0..before {
            tokio::task::yield_now().await;
        }
        if *self.away.lock().unwrap() {
            return Err(No::CannotAsk(AWAY));
        }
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
            Has::Fails => return Err(No::Failed("its registry answered with an error")),
            Has::Breaks => {
                let why = std::io::Error::other("/home/person/secret broke");
                stream::iter([Ok(Part::from_static(b"{")), Err(why)]).boxed()
            }
        };
        Ok(Got::Parts(parts))
    }
}

/// Turns package protection on or off, as a person does in Settings.
pub(crate) fn switch(config_dir: &Path, on: bool) {
    let at = chrono::Utc::now();
    let changed = kept::change(config_dir, |state| {
        state.switch = Some(kept::Switch { on, at })
    });
    changed.unwrap();
}

/// A list with these rows, in its order.
fn list(rows: &str) -> List {
    List::read(&packed(rows)).unwrap()
}

pub(super) fn packed(rows: &str) -> Vec<u8> {
    use std::io::Write as _;
    let count = rows.lines().count();
    let head = format!("cortex-package-list\t2\t2026-12-31T00:00:00Z\t{count}\t{count}\tattacks\n");
    let mut out = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    out.write_all(format!("{head}{rows}").as_bytes()).unwrap();
    out.finish().unwrap()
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
        cortex_machines::testing::skipped(
            "the helper is not built: cargo build -p cortex-packages",
        );
    }
    found
}

/// The file that reads the variable, compiled as a debug and as a release build are, and run with it.
#[test]
fn the_variable_starts_the_store_in_a_debug_build_only() {
    let base = tempfile::tempdir().unwrap();
    let file = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/src/chat/toolkit/packages/trial.rs"
    );
    let main = base.path().join("main.rs");
    let text = format!(
        "#[path = {file:?}] mod trial; fn main() {{ print!(\"{{:?}}\", trial::helper()); }}"
    );
    std::fs::write(&main, text).unwrap();
    for (flags, said) in [
        ("-Cdebug-assertions=on", "Some(\"/helper\")"),
        ("-O", "None"),
    ] {
        let program = base.path().join("program");
        let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".into());
        let mut made = std::process::Command::new(rustc);
        made.args(["--edition=2021", flags, "-o"])
            .args([&program, &main]);
        assert!(made.status().unwrap().success());
        let mut run = std::process::Command::new(&program);
        let out = run.env("CORTEX_PACKAGE_STORE", "/helper").output().unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stdout), said);
        let has_name = std::fs::read(&program).unwrap();
        let has_name = has_name.windows(20).any(|w| w == b"CORTEX_PACKAGE_STORE");
        assert_eq!(has_name, said != "None");
    }
    // The release profile leaves them off, and without the variable no build has a store.
    let settings = include_str!("../../../../Cargo.toml");
    assert!(!settings.contains("debug-assertions"));
    assert!(std::env::var_os("CORTEX_PACKAGE_STORE").is_some() || super::shop().is_none());
}

/// In a process of its own, as the store is made once for an app. Does nothing unless the next test
/// started it.
#[test]
fn an_app_with_the_variable() {
    if std::env::var_os("CORTEX_TEST_STARTS").is_some() {
        println!("store {}", super::shop().is_some());
    }
}

#[test]
fn a_debug_build_starts_the_store_with_the_variable_and_a_list() {
    let base = tempfile::tempdir().unwrap();
    let config = base.path().join("config");
    let starts = |variable: Option<&str>| {
        let mut app = std::process::Command::new(std::env::current_exe().unwrap());
        app.args(["--exact", "--nocapture"])
            .arg("chat::toolkit::packages::stand_in::an_app_with_the_variable")
            .env("CORTEX_TEST_STARTS", "1")
            .env("XDG_CONFIG_HOME", &config)
            .env("XDG_CACHE_HOME", base.path().join("cache"))
            .env("XDG_RUNTIME_DIR", base.path())
            .env_remove("CORTEX_PACKAGE_STORE")
            .envs(variable.map(|helper| ("CORTEX_PACKAGE_STORE", helper)));
        let out = String::from_utf8(app.output().unwrap().stdout).unwrap();
        assert!(out.contains("store "), "{out}");
        out.contains("store true")
    };
    // Without a list nothing could be refused, so there is no store.
    assert!(!starts(Some("/helper")));
    let folder = config.join(crate::settings::APP_ID).join("chat/packages");
    std::fs::create_dir_all(&folder).unwrap();
    let list = packed("nleft\tM|MAL-2026-1|=1.1.0\n");
    std::fs::write(folder.join("list.gz"), list).unwrap();
    assert!(!starts(None));
    assert!(starts(Some("/helper")));
}
