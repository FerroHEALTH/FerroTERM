// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! Synthetic fixtures for the FerroTERM test suites.
//!
//! Shared by the crates' integration tests as a dev-dependency; nothing here
//! ships. Every fixture is invented content shaped like the real thing.
#![doc(test(attr(deny(warnings))))]
// The synthetic CodeSystem literals nest deeper than the default macro budget.
#![recursion_limit = "256"]

pub mod atc;
pub mod classification;
pub mod dhd;
mod edition;
pub mod fhir;
pub mod gstandaard;
pub mod icd11;
#[cfg(feature = "tls")]
pub mod kx;
pub mod lab;
pub mod labcodeset;
pub mod loinc;
pub mod mvc;
pub mod omop;
pub mod openehr;
#[cfg(feature = "tls")]
pub mod pki;
pub mod rxnorm;
pub mod scaled;
pub mod snomed;
pub mod tables;
