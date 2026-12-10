// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The rustls process default of the offline build, which links no family
//! crate and so starts through no `run::Run`.

use rustls::crypto::CryptoProvider;
use rustls::crypto::aws_lc_rs::{self, kx_group};

/// Installs the aws-lc-rs provider with the family's key exchange order,
/// X25519MLKEM768, X25519, P-256 and P-384, as the rustls process default,
/// unless one is installed.
// NOTE: RFC 10024; rustls 0.23.48 orders its default groups P-384 before X25519,
// and a rustls server follows the client's order.
pub fn install_provider() {
    if CryptoProvider::get_default().is_none() {
        let provider = CryptoProvider {
            kx_groups: vec![
                kx_group::X25519MLKEM768,
                kx_group::X25519,
                kx_group::SECP256R1,
                kx_group::SECP384R1,
            ],
            ..aws_lc_rs::default_provider()
        };
        // An `Err` means another caller installed one first, which serves.
        drop(provider.install_default());
    }
}
