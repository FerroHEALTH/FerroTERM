// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! Throwaway TLS material whose every key is ML-DSA-65 (RFC 9881), and a TLS
//! 1.3 peer that serves it.
//!
//! A handshake over this material can only have signed and verified with
//! ML-DSA (`mldsa65`, 0x0905 in the TLS `SignatureScheme` registry), so a test that sees one
//! pass shows ML-DSA certificate authentication. Every key is generated in
//! memory when the case runs, so no key is committed.

use std::net::{SocketAddr, TcpListener};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use rcgen::{
    BasicConstraints, CertificateParams, CertifiedIssuer, ExtendedKeyUsagePurpose, IsCa, KeyPair,
};
use rustls::crypto::aws_lc_rs;
use rustls::pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer};
use rustls::server::WebPkiClientVerifier;
use rustls::{RootCertStore, ServerConfig};

use crate::kx::{KxError, serve};

/// How long [`MlDsaPeer::answered`] waits for a connection to be recorded.
const WAIT: Duration = Duration::from_secs(10);

/// A CA, a server certificate it signed for `localhost` and `127.0.0.1`, and
/// the client certificates it signs on request, every key ML-DSA-65.
pub struct MlDsaPki {
    ca: CertifiedIssuer<'static, KeyPair>,
    server_certificate: rcgen::Certificate,
    server_key: KeyPair,
}

impl std::fmt::Debug for MlDsaPki {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MlDsaPki").finish_non_exhaustive()
    }
}

impl MlDsaPki {
    /// Generates the CA and the server certificate.
    ///
    /// # Errors
    /// Returns [`KxError::Certificate`] when a certificate cannot be made.
    pub fn generate() -> Result<Self, KxError> {
        let mut params = CertificateParams::new(Vec::<String>::new())?;
        params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        let ca =
            CertifiedIssuer::self_signed(params, KeyPair::generate_for(&rcgen::PKCS_ML_DSA_65)?)?;
        let server_key = KeyPair::generate_for(&rcgen::PKCS_ML_DSA_65)?;
        let mut server =
            CertificateParams::new(vec![String::from("localhost"), String::from("127.0.0.1")])?;
        server.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
        let server_certificate = server.signed_by(&server_key, &ca)?;
        Ok(Self {
            ca,
            server_certificate,
            server_key,
        })
    }

    /// The CA's certificate, PEM.
    #[must_use]
    pub fn ca(&self) -> String {
        self.ca.pem()
    }

    /// The server certificate, PEM.
    #[must_use]
    pub fn server_certificate(&self) -> String {
        self.server_certificate.pem()
    }

    /// The server key, PKCS #8 PEM.
    #[must_use]
    pub fn server_key(&self) -> String {
        self.server_key.serialize_pem()
    }

    /// A client certificate the CA signs for the DNS name `subject`, followed
    /// by its PKCS #8 key, in one PEM.
    ///
    /// # Errors
    /// Returns [`KxError::Certificate`] when the certificate cannot be made.
    pub fn client_identity(&self, subject: &str) -> Result<String, KxError> {
        let key = KeyPair::generate_for(&rcgen::PKCS_ML_DSA_65)?;
        let mut params = CertificateParams::new(vec![subject.to_owned()])?;
        params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ClientAuth];
        let certificate = params.signed_by(&key, &self.ca)?;
        Ok(format!("{}{}", certificate.pem(), key.serialize_pem()))
    }

    /// Starts a TLS 1.3 peer on a loopback port that presents the server
    /// certificate and, with `client_auth`, requires a client certificate
    /// that chains to the CA.
    ///
    /// # Errors
    /// Returns [`KxError`] when the configuration or the port cannot be made.
    pub fn peer(&self, client_auth: bool) -> Result<MlDsaPeer, KxError> {
        let provider = Arc::new(aws_lc_rs::default_provider());
        let builder = ServerConfig::builder_with_provider(Arc::clone(&provider))
            .with_protocol_versions(&[&rustls::version::TLS13])?;
        let builder = if client_auth {
            let mut roots = RootCertStore::empty();
            roots.add(self.ca.der().clone())?;
            builder.with_client_cert_verifier(
                WebPkiClientVerifier::builder_with_provider(Arc::new(roots), provider).build()?,
            )
        } else {
            builder.with_no_client_auth()
        };
        let config = Arc::new(builder.with_single_cert(
            vec![self.server_certificate.der().clone()],
            PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(self.server_key.serialize_der())),
        )?);
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let address = listener.local_addr()?;
        let answered = Arc::new(Mutex::new(Vec::new()));
        let record = Arc::clone(&answered);
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { continue };
                let served = serve(Arc::clone(&config), stream);
                record
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(served.answered);
            }
        });
        Ok(MlDsaPeer { address, answered })
    }
}

/// A TLS 1.3 peer over [`MlDsaPki`] material that answers each completed
/// handshake `204` and records whether each connection was answered.
#[derive(Debug)]
pub struct MlDsaPeer {
    address: SocketAddr,
    answered: Arc<Mutex<Vec<bool>>>,
}

impl MlDsaPeer {
    /// The `https://localhost:<port>/` URL of the peer.
    #[must_use]
    pub fn url(&self) -> String {
        format!("https://localhost:{}/", self.address.port())
    }

    /// Whether the `index`th connection completed its handshake and was
    /// answered, waiting until that connection is recorded.
    ///
    /// # Errors
    /// Returns the number of connections recorded when the `index`th was not
    /// recorded in time.
    pub fn answered(&self, index: usize) -> Result<bool, usize> {
        let deadline = Instant::now() + WAIT;
        loop {
            let seen = self
                .answered
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone();
            if let Some(answered) = seen.get(index) {
                return Ok(*answered);
            }
            if Instant::now() >= deadline {
                return Err(seen.len());
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}
