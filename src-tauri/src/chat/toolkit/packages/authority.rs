//! The certificate with which the store answers for the registries, inside the isolation of a
//! command (design D3 of `trusted-packages`).
//!
//! An authority is made each time the app starts. Its key is used once, for the store's own
//! certificate, and then dropped. Neither key is ever written: only the authority's public
//! certificate is, in the folder the caller names, to be mounted in the isolation. It can only
//! speak for the registries' hosts, so trusting it by mistake would open no other site.

#![cfg_attr(
    not(test),
    allow(dead_code, reason = "no command is given a way to the store yet")
)]

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use base64::prelude::{Engine as _, BASE64_STANDARD};
use chrono::{DateTime, Datelike as _, TimeDelta, Utc};
use cortex_machines::task_shell::packages::CERTIFICATE;
use cortex_packages::request::HOSTS;
use rcgen::{
    BasicConstraints, CertificateParams, CertifiedIssuer, DnType, ExtendedKeyUsagePurpose,
    GeneralSubtree, IsCa, KeyPair, KeyUsagePurpose, NameConstraints,
};
use rustls::pki_types::{CertificateDer, PrivatePkcs8KeyDer};
use rustls::ServerConfig;

use crate::chat::error::ChatError;

/// Longer than the app stays open.
const LASTS: TimeDelta = TimeDelta::days(365);

pub(super) struct Authority {
    /// Public.
    certificate: CertificateDer<'static>,
    server: Arc<ServerConfig>,
}

impl Authority {
    pub(super) fn new(now: DateTime<Utc>) -> Result<Self, ChatError> {
        let issuer = issuer(now)?;
        let key = KeyPair::generate().map_err(ChatError::internal)?;
        let mut params = params(now, "Cortex packages")?;
        params.subject_alt_names = CertificateParams::new(HOSTS.map(String::from))
            .map_err(ChatError::internal)?
            .subject_alt_names;
        params.key_usages = vec![KeyUsagePurpose::DigitalSignature];
        params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
        let own = params
            .signed_by(&key, &issuer)
            .map_err(ChatError::internal)?;
        let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
        let mut server = ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .map_err(ChatError::internal)?
            .with_no_client_auth()
            .with_single_cert(
                vec![own.der().clone()],
                PrivatePkcs8KeyDer::from(key.serialize_der()).into(),
            )
            .map_err(ChatError::internal)?;
        server.alpn_protocols = vec![b"http/1.1".to_vec()];
        Ok(Self {
            certificate: issuer.der().clone(),
            server: Arc::new(server),
        })
    }

    /// What ends the TLS of a tool's connection.
    pub(super) fn server(&self) -> Arc<ServerConfig> {
        self.server.clone()
    }

    /// Writes the public certificate in `folder`, for the tools of one isolation, and gives its
    /// path.
    pub(super) fn write_certificate(&self, folder: &Path) -> io::Result<PathBuf> {
        let path = folder.join(CERTIFICATE);
        std::fs::write(&path, pem(&self.certificate))?;
        Ok(path)
    }
}

fn pem(certificate: &CertificateDer) -> String {
    let mut pem = String::from("-----BEGIN CERTIFICATE-----\n");
    for line in BASE64_STANDARD.encode(certificate).as_bytes().chunks(64) {
        pem.extend(line.iter().map(|byte| char::from(*byte)));
        pem.push('\n');
    }
    pem + "-----END CERTIFICATE-----\n"
}

fn issuer(now: DateTime<Utc>) -> Result<CertifiedIssuer<'static, KeyPair>, ChatError> {
    let mut params = params(now, "Cortex packages, only inside this isolation")?;
    params.is_ca = IsCa::Ca(BasicConstraints::Constrained(0));
    params.key_usages = vec![KeyUsagePurpose::KeyCertSign];
    let hosts = HOSTS.map(|host| GeneralSubtree::DnsName(host.into()));
    params.name_constraints = Some(NameConstraints {
        permitted_subtrees: hosts.into(),
        excluded_subtrees: Vec::new(),
    });
    let key = KeyPair::generate().map_err(ChatError::internal)?;
    CertifiedIssuer::self_signed(params, key).map_err(ChatError::internal)
}

fn params(now: DateTime<Utc>, name: &str) -> Result<CertificateParams, ChatError> {
    let mut params = CertificateParams::default();
    // From the day before, for a clock that is a little behind.
    let day = |at: DateTime<Utc>| {
        let part = |n: u32| u8::try_from(n).map_err(ChatError::internal);
        Ok::<_, ChatError>(rcgen::date_time_ymd(
            at.year(),
            part(at.month())?,
            part(at.day())?,
        ))
    };
    params.not_before = day(now - TimeDelta::days(1))?;
    params.not_after = day(now + LASTS)?;
    params.distinguished_name.push(DnType::CommonName, name);
    params.use_authority_key_identifier_extension = true;
    Ok(params)
}

#[cfg(test)]
mod tests;
