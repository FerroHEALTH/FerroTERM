// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1
//! The FerroTERM Console: a FHIR terminology browser and editor, a Laravel
//! for Rust application whose pages are React components rendered through
//! Inertia, with a backend-for-frontend in front of the terminology server.
//!
//! The console is one more client of the server's public FHIR API: every
//! request it makes is an ordinary FHIR request (`fhir`), sent server to
//! server with the signed-in reader's own access token (`upstream`), and it
//! links no crate from this workspace, so anything the console can do, a
//! client can do. `ferrohealth-session` holds the reader's sign-in on the
//! console's server, so the browser carries an opaque cookie and never a
//! token (`auth`). A handler (`http`) reads what its page shows from the
//! terminology server and answers an Inertia page whose props are typed view
//! models (`view`) carrying data and message keys, never prose: the browser
//! words every page from its catalogs (`resources/js/lang`). `config` reads
//! the TOML configuration, `command` runs the binary. No specification
//! governs the console: our own design.
#![doc(test(attr(deny(warnings))))]

mod about;
pub mod app;
pub mod auth;
// TODO(#1882): the pages of #1886 to #1890 read the authoring and FHIR
// models; each page that lands takes its part of this expectation away.
#[expect(
    dead_code,
    reason = "the pages that read these land with #1886 to #1890"
)]
mod authoring;
pub mod command;
pub mod config;
#[expect(dead_code, reason = "the server page reads the evidence, #1890")]
mod evidence;
#[expect(
    dead_code,
    reason = "the pages that read these land with #1886 to #1890"
)]
pub mod fhir;
mod http;
mod lang;
pub mod log;
mod preferences;
mod routes;
#[expect(
    dead_code,
    reason = "the pages that word these land with #1886 to #1890"
)]
mod said;
pub mod state;
pub mod testing;
pub mod upstream;
mod url;
mod view;
