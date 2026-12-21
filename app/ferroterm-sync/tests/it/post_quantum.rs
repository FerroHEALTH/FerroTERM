// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The key exchange of the outbound clients the sync service builds: each
//! offers X25519MLKEM768 (RFC 10024) first, then X25519 ahead of P-384, agrees
//! on X25519MLKEM768 with a peer that has it, and on the classical group a
//! peer without it picks. The peer's certificate is trusted by no root, so
//! each call ends after the key exchange. Over material whose every key is
//! ML-DSA-65 (RFC 9881), the clients verify an ML-DSA chain to their trust
//! roots, and on Linux to a platform root, and present an ML-DSA client
//! certificate.

use std::path::{Path, PathBuf};

use ferrohealth_config::tls::TlsClientSection;
use ferrohealth_smart::config::endpoint::EndpointSection;
use ferroterm_sync::record::{Outcome, Summary};
use ferroterm_sync::reload::AdminClient;
use ferroterm_sync::webhook::Webhook;
use ferroterm_testkit::kx::{FAMILY_OFFER, KxPeer};
use ferroterm_testkit::pki::MlDsaPki;
use rustls::NamedGroup;
use rustls::crypto::SupportedKxGroup;
use rustls::crypto::aws_lc_rs::kx_group;

use crate::support::endpoint;

/// A synthetic run summary for the webhook to carry.
fn summary() -> Summary {
    Summary {
        id: String::from("run-1"),
        trigger: String::from("manual"),
        outcome: Outcome::Ok,
        started: jiff::Timestamp::UNIX_EPOCH,
        finished: jiff::Timestamp::UNIX_EPOCH,
        duration_ms: 0,
        entries_taken: 0,
        entries_skipped: 0,
        entries_not_subscribed: 0,
        activated: 0,
        bytes_staged: 0,
        bytes_used: 0,
        revalidation_findings: 0,
        revalidation: String::new(),
        import: None,
        errors: Vec::new(),
    }
}

/// What the admin client and the webhook offered to a peer that offers
/// `groups`, and the group each agreed on.
async fn agreed(
    groups: Vec<&'static dyn SupportedKxGroup>,
) -> [(Vec<NamedGroup>, Option<NamedGroup>); 2] {
    let admin_peer = KxPeer::start(groups.clone()).expect("the peer starts");
    let admin = AdminClient::new(&endpoint(&admin_peer.url())).expect("the client builds");
    assert!(
        admin.reload().await.is_err(),
        "the peer's certificate is trusted by no root"
    );
    let webhook_peer = KxPeer::start(groups).expect("the peer starts");
    Webhook::new(&endpoint(&webhook_peer.url()))
        .expect("the client builds")
        .deliver(&summary())
        .await;
    [
        (
            admin_peer.offered(0).expect("the admin call is recorded"),
            admin_peer.agreed(0).expect("the admin call is recorded"),
        ),
        (
            webhook_peer
                .offered(0)
                .expect("the webhook call is recorded"),
            webhook_peer
                .agreed(0)
                .expect("the webhook call is recorded"),
        ),
    ]
}

/// A binary with no argument of its own, for the run path case.
#[derive(Debug, clap::Parser)]
struct Cli {}

// NOTE: rustls 0.23.49 `NamedGroup::rank`; the peer picks the group it ranks highest, P-384
// ahead of X25519, so the run path's order shows in what the clients offered.
#[test]
fn the_sync_clients_over_the_run_path_fall_back_to_a_classical_group() {
    let code = ferrohealth_server::run::Run::new("ferroterm-sync").run(
        ["ferroterm-sync"],
        |_: Cli| async {
            let groups = vec![kx_group::SECP384R1, kx_group::X25519, kx_group::SECP256R1];
            let want = (FAMILY_OFFER.to_vec(), Some(NamedGroup::secp384r1));
            assert_eq!([want.clone(), want], agreed(groups).await);
            Ok(std::process::ExitCode::SUCCESS)
        },
    );
    assert_eq!(std::process::ExitCode::SUCCESS, code);
}

#[tokio::test]
async fn the_sync_clients_prefer_x25519mlkem768() {
    let want = (FAMILY_OFFER.to_vec(), Some(NamedGroup::X25519MLKEM768));
    assert_eq!(
        [want.clone(), want],
        agreed(vec![kx_group::X25519, kx_group::X25519MLKEM768]).await
    );
}

#[tokio::test]
async fn the_sync_clients_agree_on_x25519_with_a_classical_only_peer() {
    let want = (FAMILY_OFFER.to_vec(), Some(NamedGroup::X25519));
    assert_eq!([want.clone(), want], agreed(vec![kx_group::X25519]).await);
}

/// Writes `pem` to `name` under `dir`.
fn written(dir: &Path, name: &str, pem: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, pem).expect("the PEM is written");
    path
}

#[tokio::test]
async fn the_sync_clients_authenticate_both_ways_with_ml_dsa_certificates() {
    let dir = tempfile::tempdir().expect("a directory");
    let pki = MlDsaPki::generate().expect("the material is generated");
    let identity = pki
        .client_identity("ferroterm-sync")
        .expect("the client certificate is generated");
    let tls = TlsClientSection {
        client_identity_file: Some(written(dir.path(), "identity.pem", &identity)),
        trust_roots_without_revocation_file: Some(written(dir.path(), "ca.pem", &pki.ca())),
        ..TlsClientSection::default()
    };
    let with_tls = |url: &str| EndpointSection {
        tls: tls.clone(),
        ..endpoint(url)
    };

    let admin_peer = pki.peer(true).expect("the peer starts");
    let admin = AdminClient::new(&with_tls(&admin_peer.url())).expect("the client builds");
    let reply = admin.reload().await;
    assert!(
        reply.is_ok(),
        "the admin client verifies the ML-DSA chain and presents its ML-DSA certificate: {reply:?}"
    );
    let webhook_peer = pki.peer(true).expect("the peer starts");
    Webhook::new(&with_tls(&webhook_peer.url()))
        .expect("the client builds")
        .deliver(&summary())
        .await;
    assert_eq!(
        Ok(true),
        webhook_peer.answered(0),
        "the webhook verifies the ML-DSA chain and presents its ML-DSA certificate"
    );
}

/// Runs `ferroterm-sync run-once` with its webhook at `url` and its platform
/// roots read from `roots` alone.
#[cfg(target_os = "linux")]
fn run_once_with_platform_roots(roots: &str, url: &str) -> std::process::Output {
    use std::fmt::Write as _;
    let dir = tempfile::tempdir().expect("a directory");
    let roots = written(dir.path(), "roots.pem", roots);
    let mut toml = String::new();
    for key in ["index_root", "resources", "staging", "records", "state"] {
        let path = dir.path().join(key);
        std::fs::create_dir_all(&path).expect("the directory is made");
        writeln!(toml, "{key} = {:?}", path.display().to_string()).expect("a string takes the key");
    }
    writeln!(toml, "\n[webhook]\nurl = {url:?}").expect("a string takes the table");
    let config = written(dir.path(), "sync.toml", &toml);
    std::process::Command::new(env!("CARGO_BIN_EXE_ferroterm-sync"))
        .arg("--config")
        .arg(&config)
        .arg("run-once")
        .env("SSL_CERT_FILE", &roots)
        .env_remove("SSL_CERT_DIR")
        .env_remove("FERROTERM_SYNC_CONFIG")
        .output()
        .expect("the binary runs")
}

// NOTE: rustls-platform-verifier 0.7.1 verifies with webpki over the provider on Linux and reads
// its roots through rustls-native-certs, which takes `SSL_CERT_FILE`; the macOS verifier refuses ML-DSA.
#[cfg(target_os = "linux")]
#[test]
fn the_run_once_binary_verifies_an_ml_dsa_chain_to_a_platform_root() {
    let pki = MlDsaPki::generate().expect("the material is generated");
    let peer = pki.peer(false).expect("the peer starts");
    let trusted = run_once_with_platform_roots(&pki.ca(), &peer.url());
    let stderr = String::from_utf8_lossy(&trusted.stderr);
    assert!(trusted.status.success(), "the run passes: {stderr}");
    assert_eq!(
        Ok(true),
        peer.answered(0),
        "the webhook verifies the ML-DSA chain to the platform root; stderr: {stderr}"
    );

    let other = MlDsaPki::generate().expect("the material is generated");
    let refusing = pki.peer(false).expect("the peer starts");
    let untrusted = run_once_with_platform_roots(&other.ca(), &refusing.url());
    assert_eq!(
        Ok(false),
        refusing.answered(0),
        "a platform root from another ML-DSA PKI refuses the chain, so the root came from \
         SSL_CERT_FILE; stderr: {}",
        String::from_utf8_lossy(&untrusted.stderr)
    );
}
