// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The shipped `[nts]` table reaches a service that speaks TLS 1.2 alone, as
//! the NTS does: the issuer's metadata, the token endpoint and the listing all
//! go over TLS 1.2. The same table held to TLS 1.3 reaches none of it.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use addon_nts::config::NtsConfig;
use addon_nts::source::NtsSource;
use ferrohealth_config::tls::TlsVersion;
use ferrohealth_secret::secret_url::SecretUrl;
use ferrohealth_smart::config::endpoint::EndpointSection;
use rcgen::{BasicConstraints, CertificateParams, CertifiedIssuer, IsCa, KeyPair};
use rustls::crypto::aws_lc_rs;
use rustls::pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer};
use rustls::{ProtocolVersion, ServerConfig, ServerConnection};
use terminology_syndication::source::Source;

use crate::support;

/// A service on a loopback port that speaks TLS 1.2 alone, answers the
/// issuer's metadata, the token endpoint and the listing, and records the
/// protocol of every handshake it completed.
struct Tls12Service {
    address: SocketAddr,
    ca: String,
    versions: Arc<Mutex<Vec<ProtocolVersion>>>,
}

impl Tls12Service {
    fn start() -> Self {
        let mut params = CertificateParams::new(Vec::<String>::new()).expect("the CA parameters");
        params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        let ca = CertifiedIssuer::self_signed(params, KeyPair::generate().expect("a CA key"))
            .expect("the CA");
        let key = KeyPair::generate().expect("a key");
        let leaf = CertificateParams::new(vec![String::from("localhost")])
            .expect("the parameters")
            .signed_by(&key, &ca)
            .expect("the certificate");
        let config = Arc::new(
            ServerConfig::builder_with_provider(Arc::new(aws_lc_rs::default_provider()))
                .with_protocol_versions(&[&rustls::version::TLS12])
                .expect("TLS 1.2")
                .with_no_client_auth()
                .with_single_cert(
                    vec![leaf.der().clone()],
                    PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.serialize_der())),
                )
                .expect("the certificate"),
        );
        let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
        let address = listener.local_addr().expect("an address");
        let versions = Arc::new(Mutex::new(Vec::new()));
        let record = Arc::clone(&versions);
        let base = format!("https://localhost:{}", address.port());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { continue };
                let (config, record, base) =
                    (Arc::clone(&config), Arc::clone(&record), base.clone());
                std::thread::spawn(move || answer(&config, stream, &record, &base));
            }
        });
        Self {
            address,
            ca: ca.pem(),
            versions,
        }
    }

    fn base(&self) -> String {
        format!("https://localhost:{}", self.address.port())
    }

    fn versions(&self) -> Vec<ProtocolVersion> {
        self.versions.lock().expect("not poisoned").clone()
    }
}

/// Completes one handshake, reads one request and answers it by its path.
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn answer(
    config: &Arc<ServerConfig>,
    mut stream: TcpStream,
    record: &Mutex<Vec<ProtocolVersion>>,
    base: &str,
) {
    let timeout = Some(Duration::from_secs(10));
    stream.set_read_timeout(timeout).expect("a read timeout");
    let mut connection = ServerConnection::new(Arc::clone(config)).expect("a connection");
    while connection.is_handshaking() {
        if connection.complete_io(&mut stream).is_err() {
            return;
        }
    }
    if let Some(version) = connection.protocol_version() {
        record.lock().expect("not poisoned").push(version);
    }
    let mut tls = rustls::Stream::new(&mut connection, &mut stream);
    let mut request = Vec::new();
    let mut chunk = [0_u8; 4096];
    let head_end = loop {
        let Ok(read) = tls.read(&mut chunk) else {
            return;
        };
        if read == 0 {
            return;
        }
        request.extend_from_slice(&chunk[..read]);
        if let Some(end) = request.windows(4).position(|window| window == b"\r\n\r\n") {
            break end + 4;
        }
    };
    let head = String::from_utf8_lossy(&request[..head_end]).to_ascii_lowercase();
    let length = head
        .lines()
        .find_map(|line| line.strip_prefix("content-length:"))
        .and_then(|value| value.trim().parse::<usize>().ok())
        .unwrap_or(0);
    while request.len() < head_end + length {
        let Ok(read) = tls.read(&mut chunk) else {
            return;
        };
        if read == 0 {
            break;
        }
        request.extend_from_slice(&chunk[..read]);
    }
    let path = head
        .split_whitespace()
        .nth(1)
        .unwrap_or_default()
        .to_owned();
    let (status, content_type, body) = match path.as_str() {
        support::DISCOVERY => (
            "200 OK",
            "application/json",
            serde_json::json!({
                "issuer": format!("{base}/realms/synthetic"),
                "authorization_endpoint": format!("{base}/authorize"),
                "token_endpoint": format!("{base}/token"),
                "jwks_uri": format!("{base}/certs"),
                "response_types_supported": ["code"],
                "grant_types_supported": ["client_credentials"],
            })
            .to_string(),
        ),
        "/token" => (
            "200 OK",
            "application/json",
            support::token_body("access-first", 300, "refresh-first").to_string(),
        ),
        "/synd/syndication.xml" => ("200 OK", "application/atom+xml", support::feed_xml()),
        _ => ("404 Not Found", "text/plain", String::new()),
    };
    let response = format!(
        "HTTP/1.1 {status}\r\ncontent-type: {content_type}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
        body.len()
    );
    if tls
        .write_all(response.as_bytes())
        .and_then(|()| tls.flush())
        .is_ok()
    {
        tls.conn.send_close_notify();
        let _closed = tls.conn.complete_io(tls.sock);
    }
}

/// The shipped `[nts]` table pointed at `service`, trusting its CA, with a
/// client, and `min_version` left as shipped unless `minimum` names one.
fn endpoint(
    service: &Tls12Service,
    ca: &std::path::Path,
    minimum: Option<TlsVersion>,
) -> EndpointSection {
    let mut endpoint = addon_nts::config::endpoint();
    endpoint.url = SecretUrl::new(service.base());
    endpoint.tls.trust_roots_without_revocation_file = Some(ca.to_path_buf());
    let oauth = endpoint
        .credentials
        .oauth
        .as_mut()
        .expect("the default table names the grant");
    oauth.tls.trust_roots_without_revocation_file = Some(ca.to_path_buf());
    if let Some(minimum) = minimum {
        endpoint.tls.min_version = minimum;
        oauth.tls.min_version = minimum;
    }
    oauth.issuer = SecretUrl::new(format!("{}/realms/synthetic", service.base()));
    "a-client".clone_into(&mut oauth.client_id);
    oauth.client_secret = Some(String::from("a-client-secret").into());
    endpoint
}

#[tokio::test]
async fn the_shipped_table_reaches_a_service_that_speaks_tls_1_2_alone() {
    let service = Tls12Service::start();
    let dir = tempfile::tempdir().expect("a directory");
    let ca = dir.path().join("ca.pem");
    std::fs::write(&ca, &service.ca).expect("the CA is written");

    let source = NtsSource::with_clock(
        &NtsConfig::default(),
        &endpoint(&service, &ca, None),
        support::TestClock::start(),
    )
    .expect("the source builds");
    let feed = source.list(1 << 20).await.expect("the listing is served");
    assert_eq!(feed.entries.len(), 5, "every entry is read");
    let versions = service.versions();
    assert!(
        versions.len() >= 3,
        "the metadata, the token and the listing each completed a handshake: {versions:?}"
    );
    assert!(
        versions
            .iter()
            .all(|version| *version == ProtocolVersion::TLSv1_2),
        "every connection spoke TLS 1.2: {versions:?}"
    );
}

#[tokio::test]
async fn the_table_held_to_tls_1_3_reaches_no_tls_1_2_service() {
    let service = Tls12Service::start();
    let dir = tempfile::tempdir().expect("a directory");
    let ca = dir.path().join("ca.pem");
    std::fs::write(&ca, &service.ca).expect("the CA is written");

    let source = NtsSource::with_clock(
        &NtsConfig::default(),
        &endpoint(&service, &ca, Some(TlsVersion::Tls13)),
        support::TestClock::start(),
    )
    .expect("the source builds");
    assert!(
        source.list(1 << 20).await.is_err(),
        "a TLS 1.3 minimum cannot reach the service"
    );
    assert!(service.versions().is_empty(), "no handshake completed");
}
