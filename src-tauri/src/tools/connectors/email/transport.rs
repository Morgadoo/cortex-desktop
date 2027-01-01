//! IMAP and SMTP connections to the account's server.
//!
//! Every connection is encrypted, by implicit TLS or by STARTTLS before credentials are sent;
//! there is no plain-text mode. A remote server's certificate is checked against the system's
//! trust store; only a server on this machine's loopback address (Proton Mail Bridge, or any
//! local bridge) may present a self-signed one.

use super::config::{is_loopback, validate_config, ConnectionSecurity, EmailConfig};
use super::{ImapSession, IO_TIMEOUT};
use crate::chat::egress::Pass;
use lettre::transport::smtp::authentication::{Credentials, DEFAULT_MECHANISMS};
use lettre::transport::smtp::client::{AsyncSmtpConnection, TlsParameters};
use lettre::transport::smtp::extension::ClientId;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::client::verify_server_name;
use rustls::crypto::{verify_tls12_signature, verify_tls13_signature, CryptoProvider};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::server::ParsedCertificate;
use rustls::{ClientConfig, DigitallySignedStruct, SignatureScheme};
use rustls_platform_verifier::BuilderVerifierExt;
use std::sync::Arc;
use tokio::time::timeout;
use tokio_rustls::TlsConnector;

/// A session with the account's IMAP server, signed in. Each command asks `pass`.
pub(super) async fn connect_imap(
    pass: &Pass,
    config: &EmailConfig,
    password: &str,
) -> Result<ImapSession, String> {
    validate_config(config)?;
    let tcp = timeout(
        IO_TIMEOUT,
        pass.connect(&config.imap_host, &config.imap_host, config.imap_port),
    )
    .await
    .map_err(|_| "IMAP connection timed out; make sure the mail server is reachable".to_string())?
    .map_err(|e| describe_connection_error("IMAP", &e.to_string()))?;
    let server_name = ServerName::try_from(config.imap_host.clone()).map_err(|e| e.to_string())?;
    let connector = tls_connector(&config.imap_host)?;
    let tls_stream = match config.imap_security {
        ConnectionSecurity::Tls => timeout(IO_TIMEOUT, connector.connect(server_name, tcp))
            .await
            .map_err(|_| "IMAP TLS handshake timed out".to_string())?
            .map_err(|e| describe_connection_error("IMAP TLS", &e.to_string()))?,
        ConnectionSecurity::StartTls => {
            let mut client = async_imap::Client::new(tcp);
            timeout(IO_TIMEOUT, client.read_response())
                .await
                .map_err(|_| "IMAP greeting timed out".to_string())?
                .map_err(|e| describe_connection_error("IMAP", &e.to_string()))?
                .ok_or_else(|| {
                    "the server closed the IMAP connection before its greeting".to_string()
                })?;
            timeout(
                IO_TIMEOUT,
                client.run_command_and_check_ok("STARTTLS", None),
            )
            .await
            .map_err(|_| "IMAP STARTTLS timed out".to_string())?
            .map_err(|e| describe_connection_error("IMAP STARTTLS", &e.to_string()))?;
            timeout(
                IO_TIMEOUT,
                connector.connect(server_name, client.into_inner()),
            )
            .await
            .map_err(|_| "IMAP TLS handshake timed out".to_string())?
            .map_err(|e| describe_connection_error("IMAP TLS", &e.to_string()))?
        }
    };
    let mut client = async_imap::Client::new(tls_stream);
    if config.imap_security == ConnectionSecurity::Tls {
        timeout(IO_TIMEOUT, client.read_response())
            .await
            .map_err(|_| "IMAP greeting timed out".to_string())?
            .map_err(|e| describe_connection_error("IMAP", &e.to_string()))?
            .ok_or_else(|| {
                "the server closed the IMAP connection before its greeting".to_string()
            })?;
    }
    timeout(IO_TIMEOUT, client.login(&config.username, password))
        .await
        .map_err(|_| "IMAP login timed out".to_string())?
        .map_err(|(e, _)| describe_connection_error("IMAP login", &e.to_string()))
}

/// Bridge serves a self-signed certificate that only macOS installs into the OS trust store, so for
/// a loopback address the chain is not verified, only that the certificate names that address.
/// This is only safe because the connection never leaves the machine.
#[derive(Debug)]
pub(super) struct AcceptLocalCertificate(pub(super) Arc<CryptoProvider>);

impl ServerCertVerifier for AcceptLocalCertificate {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        verify_server_name(&ParsedCertificate::try_from(end_entity)?, server_name)?;
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls12_signature(
            message,
            cert,
            dss,
            &self.0.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls13_signature(
            message,
            cert,
            dss,
            &self.0.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.0.signature_verification_algorithms.supported_schemes()
    }
}

/// TLS for `host`: the system's verifier, or for a loopback address [`AcceptLocalCertificate`].
pub(super) fn tls_connector(host: &str) -> Result<TlsConnector, String> {
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let builder = ClientConfig::builder_with_provider(provider.clone())
        .with_safe_default_protocol_versions()
        .map_err(|e| format!("could not initialize TLS protocol versions: {e}"))?;
    let tls_config = if is_loopback(host) {
        builder
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(AcceptLocalCertificate(provider)))
            .with_no_client_auth()
    } else {
        builder
            .with_platform_verifier()
            .map_err(|e| format!("could not load the system's certificate verifier: {e}"))?
            .with_no_client_auth()
    };
    Ok(TlsConnector::from(Arc::new(tls_config)))
}

/// A session with the account's SMTP server, signed in. Each command asks `pass`.
pub(super) async fn connect_smtp(
    pass: &Pass,
    config: &EmailConfig,
    password: &str,
) -> Result<AsyncSmtpConnection, String> {
    validate_config(config)?;
    timeout(IO_TIMEOUT, smtp_session(pass, config, password))
        .await
        .map_err(|_| "SMTP connection timed out".to_string())?
}

async fn smtp_session(
    pass: &Pass,
    config: &EmailConfig,
    password: &str,
) -> Result<AsyncSmtpConnection, String> {
    let host = &config.smtp_host;
    let failed = |e: &dyn std::fmt::Display| describe_connection_error("SMTP", &e.to_string());
    let tcp = pass.connect(host, host, config.smtp_port).await;
    let tcp = tcp.map_err(|e| failed(&e))?;
    let name = ClientId::default();
    let connected = match config.smtp_security {
        ConnectionSecurity::Tls => {
            let server = ServerName::try_from(host.clone()).map_err(|e| e.to_string())?;
            let tls = tls_connector(host)?.connect(server, tcp).await;
            let tls = tls.map_err(|e| describe_connection_error("SMTP TLS", &e.to_string()))?;
            AsyncSmtpConnection::connect_with_transport(Box::new(pass.over(host, tls)), &name).await
        }
        ConnectionSecurity::StartTls => {
            AsyncSmtpConnection::connect_with_transport(Box::new(tcp), &name).await
        }
    };
    let mut session = connected.map_err(|e| failed(&e))?;
    if config.smtp_security == ConnectionSecurity::StartTls {
        // lettre checks the certificate with the system's verifier unless told otherwise.
        let tls = TlsParameters::builder(host.clone())
            .dangerous_accept_invalid_certs(is_loopback(host))
            .build()
            .map_err(|e| describe_connection_error("SMTP TLS", &e.to_string()))?;
        let encrypted = session.starttls(tls, &name).await;
        encrypted.map_err(|e| failed(&e))?;
    }
    let credentials = Credentials::new(config.username.clone(), password.to_string());
    let signed_in = session.auth(DEFAULT_MECHANISMS, &credentials).await;
    signed_in.map_err(|e| failed(&e))?;
    Ok(session)
}

pub(super) fn security_name(security: ConnectionSecurity) -> &'static str {
    match security {
        ConnectionSecurity::StartTls => "start_tls",
        ConnectionSecurity::Tls => "tls",
    }
}

pub(super) fn describe_connection_error(service: &str, error: &str) -> String {
    if error.to_ascii_lowercase().contains("connection refused") {
        format!("{service} connection was refused. Make sure the mail server (or Proton Mail Bridge) is running and the port is correct.")
    } else {
        format!("{service} connection failed: {error}")
    }
}
