// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The one integration-test binary for `ferroterm-build`; one module per topic.
#![allow(
    clippy::panic_in_result_fn,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test assertions"
)]

mod archive;
mod classification;
mod cli_reference;
mod dhd;
mod fhir_package;
mod fixture;
mod gstandaard;
mod icd11;
mod icd11_walk;
mod lab;
mod labcodeset;
mod layered;
mod local_edition;
mod loinc;
mod omop;
mod options;
mod output;
mod pipeline;
mod post_quantum;
mod releases;
mod report;
mod rxnorm;
