//! A registry that answers over HTTPS on this computer, as all five hosts, for the tests of what
//! fetches. It keeps the head of each request as it came. The client is the app's own, which here
//! finds those hosts at this computer and trusts the certificate that is made for them.

use std::collections::HashMap;
use std::io::Write as _;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use base64::prelude::{Engine as _, BASE64_STANDARD};
use cortex_packages::request::HOSTS;
use serde_json::json;
use sha2::{Digest as _, Sha256, Sha512};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};
use tokio_rustls::TlsAcceptor;

use super::super::authority::Authority;
use super::super::fetch::Registries;
use super::super::socket::Shop;
use crate::chat::egress::Client;

/// What it does with a connection once a request came, one after the other; then it closes.
#[derive(Clone)]
pub(crate) enum Step {
    Send(Vec<u8>),
    /// Says nothing for so long.
    Wait(Duration),
    /// The same again until the other side closes, for ten real seconds at most: a test of a limit
    /// that is missing then fails and does not hang.
    Forever(Vec<u8>, Duration),
}

#[derive(Clone)]
pub(crate) struct Web {
    /// By host and path.
    has: Arc<Mutex<HashMap<String, Vec<Step>>>>,
    heard: Arc<Mutex<Vec<String>>>,
    /// Connections open now.
    open: Arc<Mutex<usize>>,
    client: Client,
    /// Nobody listens there.
    pub(crate) nowhere: Client,
}

/// An answer with this status line, these further lines and this body.
pub(crate) fn answer(status: &str, lines: &str, body: &[u8]) -> Vec<Step> {
    let size = body.len();
    let head =
        format!("HTTP/1.1 {status}\r\nConnection: close\r\nContent-Length: {size}\r\n{lines}\r\n");
    vec![Step::Send([head.as_bytes(), body].concat())]
}

pub(crate) fn gzip(bytes: &[u8]) -> Vec<u8> {
    let mut out = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    out.write_all(bytes).unwrap();
    out.finish().unwrap()
}

/// As the real ones answer about a package: compressed.
pub(crate) fn about(kind: &str, text: &str) -> Vec<Step> {
    let lines = format!("Content-Type: {kind}\r\nContent-Encoding: gzip\r\n");
    answer("200 OK", &lines, &gzip(text.as_bytes()))
}

pub(crate) const NPM_KIND: &str = "application/json";
pub(crate) const PYPI_KIND: &str = "application/vnd.pypi.simple.v1+json";

fn client(at: SocketAddr, certificate: &Path) -> Client {
    let pem = std::fs::read(certificate).unwrap();
    let pem = reqwest::Certificate::from_pem(&pem).unwrap();
    let made = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(2))
        .no_proxy()
        .tls_certs_only([pem]);
    // The port of an address without one is the one given here.
    let made = HOSTS.iter().fold(made, |made, host| made.resolve(host, at));
    Client::for_test(crate::support::http::build("", made).unwrap())
}

impl Web {
    pub(crate) async fn new() -> Self {
        let authority = Authority::new(chrono::Utc::now()).unwrap();
        let folder = tempfile::tempdir().unwrap();
        let certificate = authority.write_certificate(folder.path()).unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let free = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let (at, nowhere) = (listener.local_addr(), free.local_addr());
        drop(free);
        let web = Self {
            has: Arc::default(),
            heard: Arc::default(),
            open: Arc::default(),
            client: client(at.unwrap(), &certificate),
            nowhere: client(nowhere.unwrap(), &certificate),
        };
        let (tls, here) = (TlsAcceptor::from(authority.server()), web.clone());
        tokio::spawn(async move {
            while let Ok((tool, _)) = listener.accept().await {
                // A test's own clock goes on while the system holds small parts back.
                tool.set_nodelay(true).unwrap();
                let (tls, here) = (tls.clone(), here.clone());
                tokio::spawn(async move {
                    *here.open.lock().unwrap() += 1;
                    here.connection(tls, tool).await;
                    *here.open.lock().unwrap() -= 1;
                });
            }
        });
        web
    }

    async fn connection(&self, tls: TlsAcceptor, tool: TcpStream) -> Option<()> {
        let mut tool = tls.accept(tool).await.ok()?;
        let host = tool.get_ref().1.server_name()?.to_owned();
        let mut head = Vec::new();
        while !head.ends_with(b"\r\n\r\n") {
            head.push(tool.read_u8().await.ok()?);
        }
        let head = String::from_utf8(head).unwrap();
        let path = head.split(' ').nth(1)?.to_owned();
        self.heard.lock().unwrap().push(head);
        let has = self.has.lock().unwrap().get(&(host + &path)).cloned();
        let missing = || answer("404 Not Found", "Content-Type: text/html\r\n", b"none");
        let since = std::time::Instant::now();
        for step in has.unwrap_or_else(missing) {
            match step {
                Step::Send(bytes) => tool.write_all(&bytes).await.ok()?,
                Step::Wait(time) => tokio::time::sleep(time).await,
                Step::Forever(bytes, time) => loop {
                    (since.elapsed() < Duration::from_secs(10)).then_some(())?;
                    tool.write_all(&bytes).await.ok()?;
                    tool.flush().await.ok()?;
                    // The other side says nothing more: what can be read is its end.
                    let end = tokio::time::timeout(time, tool.read_u8()).await;
                    end.is_err().then_some(())?;
                },
            }
        }
        tool.shutdown().await.ok()
    }

    /// `address` is a host and a path.
    pub(crate) fn put(&self, address: &str, steps: Vec<Step>) {
        self.has.lock().unwrap().insert(address.to_owned(), steps);
    }

    /// The heads of the requests since the last time.
    pub(crate) fn heard(&self) -> Vec<String> {
        std::mem::take(&mut *self.heard.lock().unwrap())
    }

    pub(crate) fn open(&self) -> usize {
        *self.open.lock().unwrap()
    }

    pub(in super::super) fn registries(&self) -> Registries {
        Registries(self.client.clone())
    }

    pub(crate) fn shop(&self, base: &Path, relay: PathBuf) -> Arc<Shop> {
        super::shop(base, relay, Box::new(self.registries()))
    }

    /// One whose registries cannot be reached.
    pub(crate) fn shop_without_network(&self, base: &Path, relay: PathBuf) -> Arc<Shop> {
        super::shop(base, relay, Box::new(Registries(self.nowhere.clone())))
    }

    /// The package `left` in the three registries, in 1.0.0, in 1.1.0, which is reported, and in
    /// 1.2.0, which was published yesterday.
    pub(crate) fn has_left(&self) {
        let versions = ["1.0.0", "1.1.0", "1.2.0"];
        let at = |version: &str| {
            let days = if version == "1.2.0" { 1 } else { 400 };
            let at = chrono::Utc::now() - chrono::TimeDelta::days(days);
            // As the registries write it: Cargo reads no other form.
            at.format("%FT%TZ").to_string()
        };
        let file = |kind: &str, bytes: &[u8]| {
            answer("200 OK", &format!("Content-Type: {kind}\r\n"), bytes)
        };
        let mut all = serde_json::Map::new();
        for version in versions {
            let manifest = json!({"name": "left", "version": version}).to_string();
            let bytes = packed(&[
                ("package/package.json", &manifest),
                ("package/index.js", "module.exports = 'from npm'\n"),
            ]);
            let path = format!("registry.npmjs.org/left/-/left-{version}.tgz");
            let sum = BASE64_STANDARD.encode(Sha512::digest(&bytes));
            let dist =
                json!({"tarball": format!("https://{path}"), "integrity": format!("sha512-{sum}")});
            let entry = json!({"name": "left", "version": version, "dist": dist});
            all.insert(version.into(), entry);
            self.put(&path, file("application/octet-stream", &bytes));
        }
        let whole = json!({
            "name": "left", "dist-tags": {"latest": "1.2.0"}, "versions": all,
            "time": {"1.0.0": at("1.0.0"), "1.1.0": at("1.1.0"), "1.2.0": at("1.2.0")},
        });
        self.put(
            "registry.npmjs.org/left",
            about(NPM_KIND, &whole.to_string()),
        );

        let mut files = Vec::new();
        for (version, digit) in versions.into_iter().zip(["1", "2", "3"]) {
            let metadata = format!("Metadata-Version: 2.1\nName: left\nVersion: {version}\n");
            let bytes = wheel(version, &metadata);
            let name = format!("left-{version}-py3-none-any.whl");
            let path = format!(
                "files.pythonhosted.org/packages/ab/cd/{}/{name}",
                digit.repeat(60)
            );
            let sum = |bytes: &[u8]| json!({"sha256": hex(&Sha256::digest(bytes))});
            files.push(json!({
                "filename": name, "url": format!("https://{path}"), "hashes": sum(&bytes),
                "core-metadata": sum(metadata.as_bytes()), "yanked": false, "upload-time": at(version),
            }));
            self.put(&path, file("application/octet-stream", &bytes));
            self.put(
                &format!("{path}.metadata"),
                file("application/octet-stream", metadata.as_bytes()),
            );
        }
        let meta = json!({"api-version": "1.3"});
        let whole = json!({"meta": meta, "name": "left", "versions": versions, "files": files});
        self.put(
            "pypi.org/simple/left/",
            about(PYPI_KIND, &whole.to_string()),
        );

        let mut lines = String::new();
        for version in versions {
            let folder = format!("left-{version}");
            let manifest = format!(
                "[package]\nname = \"left\"\nversion = \"{version}\"\nedition = \"2021\"\n"
            );
            let code = "pub const FROM: &str = \"from crates\";\n";
            let bytes = packed(&[
                (&format!("{folder}/Cargo.toml"), &manifest),
                (&format!("{folder}/src/lib.rs"), code),
            ]);
            let line = json!({
                "name": "left", "vers": version, "deps": [], "features": {}, "yanked": false, "pubtime": at(version),
                "cksum": hex(&Sha256::digest(&bytes)),
            });
            lines += &format!("{line}\n");
            let path = format!("static.crates.io/crates/left/{version}/download");
            self.put(&path, file("application/gzip", &bytes));
        }
        self.put("index.crates.io/le/ft/left", about("text/plain", &lines));
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn packed(files: &[(&str, &str)]) -> Vec<u8> {
    let mut tar = tar::Builder::new(Vec::new());
    for (path, text) in files {
        let mut header = tar::Header::new_gnu();
        header.set_size(text.len() as u64);
        header.set_mode(0o644);
        tar.append_data(&mut header, path, text.as_bytes()).unwrap();
    }
    gzip(&tar.into_inner().unwrap())
}

fn wheel(version: &str, metadata: &str) -> Vec<u8> {
    let info = format!("left-{version}.dist-info");
    let about = "Wheel-Version: 1.0\nGenerator: test\nRoot-Is-Purelib: true\nTag: py3-none-any\n";
    let record = format!("left.py,,\n{info}/METADATA,,\n{info}/WHEEL,,\n{info}/RECORD,,\n");
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (path, text) in [
        ("left.py", "FROM = 'from PyPI'\n"),
        (&format!("{info}/METADATA"), metadata),
        (&format!("{info}/WHEEL"), about),
        (&format!("{info}/RECORD"), &record),
    ] {
        let plain = zip::write::SimpleFileOptions::default();
        zip.start_file(path, plain).unwrap();
        zip.write_all(text.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}
