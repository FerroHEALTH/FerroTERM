// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The key exchange of the WHO ICD-API client the offline build reads an
//! ICD-11 deployment with: it offers X25519MLKEM768 (RFC 10024) first, then
//! X25519 ahead of P-384, agrees on X25519MLKEM768 with a peer that has it,
//! and on the classical group a peer without it picks. The peer's certificate
//! is trusted by no root, so the call ends after the key exchange.

use ferroterm_testkit::kx::{FAMILY_OFFER, KxPeer};
use rustls::NamedGroup;
use rustls::crypto::SupportedKxGroup;
use rustls::crypto::aws_lc_rs::kx_group;

/// The groups the ICD-API client offered to a peer that offers `groups`,
/// over the process default the binary installs, and the group they agreed
/// on.
fn agreed(groups: Vec<&'static dyn SupportedKxGroup>) -> (Vec<NamedGroup>, Option<NamedGroup>) {
    ferroterm_build::tls::install_provider();
    let peer = KxPeer::start(groups).expect("the peer starts");
    let client = icd11::api::Client::new(&peer.url(), "2026-01").expect("the client builds");
    assert!(
        client.get(&peer.url(), "en").is_err(),
        "the peer's certificate is trusted by no root"
    );
    (
        peer.offered(0).expect("the call is recorded"),
        peer.agreed(0).expect("the call is recorded"),
    )
}

#[test]
fn the_icd_api_client_prefers_x25519mlkem768() {
    assert_eq!(
        (FAMILY_OFFER.to_vec(), Some(NamedGroup::X25519MLKEM768)),
        agreed(vec![kx_group::X25519, kx_group::X25519MLKEM768])
    );
}

#[test]
fn the_icd_api_client_agrees_on_x25519_with_a_classical_only_peer() {
    assert_eq!(
        (FAMILY_OFFER.to_vec(), Some(NamedGroup::X25519)),
        agreed(vec![kx_group::X25519])
    );
}

// NOTE: rustls 0.23.49 `NamedGroup::rank`; the peer picks the group it ranks highest, P-384
// ahead of X25519, so the client's order shows in what it offered.
#[test]
fn the_icd_api_client_falls_back_to_a_classical_group() {
    assert_eq!(
        (FAMILY_OFFER.to_vec(), Some(NamedGroup::secp384r1)),
        agreed(vec![
            kx_group::SECP384R1,
            kx_group::X25519,
            kx_group::SECP256R1
        ])
    );
}
