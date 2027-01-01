use std::collections::BTreeMap;
use std::process::Command;
use std::time::SystemTime;

use rustls::pki_types::pem::PemObject as _;
use rustls::pki_types::ServerName;
use rustls::{ClientConfig, ClientConnection, RootCertStore, ServerConnection};

use super::*;

/// Set in a process that a test starts: where it writes the certificate.
const CHILD: &str = "CORTEX_TEST_AUTHORITY";

/// Whether a tool that trusts only `certificate` accepts `server` as `host`.
fn accepts(certificate: &CertificateDer<'static>, server: Arc<ServerConfig>, host: &str) -> bool {
    shown(certificate, server, host).is_some()
}

/// The certificate that such a tool accepted.
fn shown(
    certificate: &CertificateDer<'static>,
    server: Arc<ServerConfig>,
    host: &str,
) -> Option<CertificateDer<'static>> {
    let mut trusted = RootCertStore::empty();
    trusted.add(certificate.clone()).unwrap();
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let client = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_root_certificates(trusted)
        .with_no_client_auth();
    let host = ServerName::try_from(host.to_owned()).unwrap();
    let mut client = ClientConnection::new(Arc::new(client), host).unwrap();
    let mut server = ServerConnection::new(server).unwrap();
    // Nothing is sent over a network: each side reads what the other wrote.
    for _ in 0..10 {
        let mut sent = Vec::new();
        while client.wants_write() {
            client.write_tls(&mut sent).unwrap();
        }
        server.read_tls(&mut sent.as_slice()).unwrap();
        server.process_new_packets().ok()?;
        let mut sent = Vec::new();
        while server.wants_write() {
            server.write_tls(&mut sent).unwrap();
        }
        client.read_tls(&mut sent.as_slice()).unwrap();
        client.process_new_packets().ok()?;
        if !client.is_handshaking() && !server.is_handshaking() {
            return Some(client.peer_certificates()?.first()?.clone().into_owned());
        }
    }
    None
}

#[test]
fn a_tool_that_trusts_it_accepts_the_store_as_each_registry_and_as_nothing_else() {
    let authority = Authority::new(Utc::now()).unwrap();
    let is = |host| accepts(&authority.certificate, authority.server(), host);
    for host in HOSTS {
        assert!(is(host), "{host}");
    }
    for host in ["example.com", "npmjs.org", "a.pypi.org", "127.0.0.1"] {
        assert!(!is(host), "{host}");
    }
    // One made at another start is not this one.
    let other = Authority::new(Utc::now()).unwrap();
    assert!(!accepts(&other.certificate, authority.server(), HOSTS[0]));
}

#[test]
fn the_authority_cannot_speak_for_another_site() {
    let issuer = issuer(Utc::now()).unwrap();
    let server = |host: &str| {
        let key = KeyPair::generate().unwrap();
        let params = CertificateParams::new([host.to_owned()]).unwrap();
        let own = params.signed_by(&key, &issuer).unwrap();
        let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
        let config = ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(
                vec![own.der().clone()],
                PrivatePkcs8KeyDer::from(key.serialize_der()).into(),
            );
        Arc::new(config.unwrap())
    };
    let is = |host| accepts(issuer.der(), server(host), host);
    assert!(is(HOSTS[0]));
    assert!(!is("example.com"));
}

#[test]
fn it_ends_after_a_year() {
    let old = Authority::new(Utc::now() - TimeDelta::days(370)).unwrap();
    assert!(!accepts(&old.certificate, old.server(), HOSTS[0]));
}

/// Everything under `folder`, with when it was changed and how large it is.
fn all(folder: &Path) -> BTreeMap<PathBuf, (Option<SystemTime>, u64)> {
    let entries = walkdir::WalkDir::new(folder).into_iter().flatten();
    let files = entries.filter(|entry| !entry.file_type().is_dir());
    files
        .filter_map(|entry| {
            let found = entry.metadata().ok()?;
            Some((entry.into_path(), (found.modified().ok(), found.len())))
        })
        .collect()
}

/// Does nothing unless the next test started it.
#[test]
fn the_other_process() {
    let Some(folder) = std::env::var_os(CHILD) else {
        return;
    };
    let authority = Authority::new(Utc::now()).unwrap();
    authority.write_certificate(Path::new(&folder)).unwrap();
    assert!(accepts(
        &authority.certificate,
        authority.server(),
        HOSTS[0]
    ));
}

#[test]
fn only_the_public_certificate_is_written_and_only_in_the_folder_given() {
    let base = tempfile::tempdir().unwrap();
    let home = base.path().join("home");
    let given = base.path().join("given");
    std::fs::create_dir_all(&given).unwrap();
    // What a person and the tools have, which must stay as it is.
    for file in [
        ".npmrc",
        ".config/pip/pip.conf",
        ".config/uv/uv.toml",
        ".cargo/config.toml",
        ".pki/nssdb/cert9.db",
        "certificates.pem",
    ] {
        let path = home.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "as it was").unwrap();
    }
    let system = ["/etc/ssl", "/etc/pki", "/usr/share/ca-certificates"].map(Path::new);
    let before = (all(base.path()), system.map(all));
    let run = Command::new(std::env::current_exe().unwrap())
        .args(["authority::tests::the_other_process", "--nocapture"])
        .env(CHILD, &given)
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .env("XDG_DATA_HOME", home.join(".local/share"))
        .env("XDG_CACHE_HOME", home.join(".cache"))
        .env("CARGO_HOME", home.join(".cargo"))
        .env("SSL_CERT_FILE", home.join("certificates.pem"))
        .env("TMPDIR", base.path())
        .current_dir(base.path())
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&run.stdout);
    assert!(run.status.success() && said.contains("1 passed"), "{run:?}");
    let mut after = (all(base.path()), system.map(all));
    let written = given.join(CERTIFICATE);
    assert!(after.0.remove(&written).is_some());
    assert_eq!(after, before);
    let pem = std::fs::read_to_string(&written).unwrap();
    assert_eq!(pem.matches("-----BEGIN").count(), 1);
    assert!(!pem.contains("PRIVATE"));
    CertificateDer::from_pem_slice(pem.as_bytes()).unwrap();
}

/// Python, Node.js and Cargo use OpenSSL, which reads certificates in its own way; Python asks for
/// its strict rules.
#[cfg(target_os = "linux")]
#[test]
fn openssl_accepts_it_by_its_strict_rules() {
    let folder = tempfile::tempdir().unwrap();
    let authority = Authority::new(Utc::now()).unwrap();
    let trusted = authority.write_certificate(folder.path()).unwrap();
    let own = shown(&authority.certificate, authority.server(), HOSTS[0]).unwrap();
    let own_path = folder.path().join("own.pem");
    std::fs::write(&own_path, pem(&own)).unwrap();
    let verify = |host: &str| {
        let run = Command::new("openssl")
            .args(["verify", "-x509_strict", "-purpose", "sslserver"])
            .args(["-verify_hostname", host, "-CAfile"])
            .arg(&trusted)
            .arg(&own_path)
            .output();
        run.ok().map(|run| run.status.success())
    };
    if verify("example.com").is_none() {
        return cortex_machines::testing::skipped("no openssl");
    }
    for host in HOSTS {
        assert_eq!(verify(host), Some(true), "{host}");
    }
    assert_eq!(verify("example.com"), Some(false));
}
