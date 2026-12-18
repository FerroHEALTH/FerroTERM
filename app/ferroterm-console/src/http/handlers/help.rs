// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! `GET /help`: the book, what is new, the diagnostic and About.
//!
//! About states this build of the console (`crate::about`) and, for each
//! FHIR root the server mounts, the software its `CapabilityStatement`
//! names. Each root's read stands alone: one that fails is drawn as that
//! root's failure while the others draw.

use axum::extract::Extension;
use ferrohealth_session::record::Held;

use laravel::container::Inject;
use laravel::inertia::{self, Page, props};
use serde::Serialize;

use crate::about::BUILD;
use crate::fhir::FhirClient;
use crate::fhir::version::FhirVersion;
use crate::http::handlers::client;
use crate::state::ConsoleState;
use crate::view::Part;

/// One FHIR root as About shows it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Root {
    /// The version's name, `R4B`.
    version: &'static str,
    /// The release the root answers, `FHIR 4.3.0`.
    release: &'static str,
    /// The root's `metadata` address.
    url: String,
    /// The software the root's `CapabilityStatement` names, with its version.
    software: Part<Option<String>>,
}

/// Reads what the root of `version` says of itself.
async fn root(fhir: &FhirClient, version: FhirVersion) -> Root {
    let read = fhir.capability_statement(version).await;
    Root {
        version: version.label(),
        release: version.release(),
        url: fhir.metadata_url(version),
        software: Part::of(read.map(|capabilities| capabilities.software_line())),
    }
}

/// `GET /help`: the help page.
pub(crate) async fn show(state: Inject<ConsoleState>, Extension(held): Extension<Held>) -> Page {
    let fhir = client(&state, &held);
    let [r4, r4b, r5, r6] = FhirVersion::ALL;
    let roots = tokio::join!(
        root(&fhir, r4),
        root(&fhir, r4b),
        root(&fhir, r5),
        root(&fhir, r6),
    );
    inertia::render(
        "Help",
        props! {
            build => BUILD,
            roots => [roots.0, roots.1, roots.2, roots.3],
        },
    )
}
