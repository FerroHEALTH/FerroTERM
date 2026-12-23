// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The one integration-test binary for `ferroterm-console`; one module per
//! topic.
//!
//! The service, form and sign-in tests drive the console's router with
//! `tower::ServiceExt::oneshot` against a `wiremock` OpenID Provider whose
//! signing key is generated per run, so no private key is committed.
#![allow(
    clippy::panic_in_result_fn,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test assertions"
)]

mod code_systems;
mod command;
mod concept_maps;
mod concepts;
mod exchange;
mod history;
mod id_token_ml_dsa;
mod log;
mod logout;
mod monitoring;
mod neutrality;
mod operations;
mod overview;
mod post_quantum;
mod preferences;
mod provider;
mod refresh;
mod service;
mod sessions;
mod settings;
mod sign_in;
mod sync;
mod value_sets;
mod watch;
