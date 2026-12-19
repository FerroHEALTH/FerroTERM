// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! `GET /server` and `POST /server/reload`: the FHIR roots the server
//! answers on, its health and what it serves, and the reload of its served
//! set.
//!
//! Each root's `CapabilityStatement` is its own read, so a root that does
//! not answer is drawn as that row's failure while the others draw
//! (<https://hl7.org/fhir/R5/http.html#capabilities>). The reload goes to
//! the server's admin listener with the reader's token
//! (`crate::fhir::sync`). No specification governs this page: our own
//! design.

use axum::extract::Extension;
use ferrohealth_session::record::Held;
use laravel::container::Inject;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;

use crate::app::STATUS;
use crate::auth::Operator;
use crate::fhir::FhirClient;
use crate::fhir::version::FhirVersion;
use crate::http::handlers::client;
use crate::http::handlers::sync_runs::sync_refusal;
use crate::state::ConsoleState;
use crate::view::Part;
use crate::view::server::{RootFacts, RootRow};

/// One root and what its `CapabilityStatement` said.
#[derive(Debug, Serialize)]
struct Root {
    /// The root.
    #[serde(flatten)]
    row: RootRow,
    /// Its statement's facts, or why the read failed.
    facts: Part<RootFacts>,
}

/// How many releases the server reads and how many wait in staging.
#[derive(Debug, Serialize)]
struct Served {
    /// The releases served.
    served: usize,
    /// The items waiting in staging.
    staged: usize,
}

/// The root of `version` and what its `CapabilityStatement` said.
async fn root(fhir: &FhirClient, version: FhirVersion) -> Root {
    let facts = fhir
        .capability_statement(version)
        .await
        .map(|statement| RootFacts::of(&statement));
    Root {
        row: RootRow::new(version, fhir.metadata_url(version)),
        facts: Part::of(facts),
    }
}

/// `GET /server`: the roots, the health and the served set.
pub(crate) async fn show(state: Inject<ConsoleState>, Extension(held): Extension<Held>) -> Page {
    let fhir = client(&state, &held);
    let (r4, r4b, r5, r6, health, releases) = tokio::join!(
        root(&fhir, FhirVersion::R4),
        root(&fhir, FhirVersion::R4B),
        root(&fhir, FhirVersion::R5),
        root(&fhir, FhirVersion::R6),
        fhir.probe(),
        fhir.releases(),
    );
    let served = releases.map(|releases| Served {
        served: releases.served.len(),
        staged: releases.staged.len(),
    });
    inertia::render(
        "Server",
        props! {
            roots => [r4, r4b, r5, r6],
            health => health.map(|status| status.as_u16()),
            releases => Part::of(served),
        },
    )
}

/// `POST /server/reload`: asks the server's admin listener to reload its
/// served set, and goes back to the server page.
///
/// # Errors
///
/// A `403` for a reader whose token carries no admin scope; a refused or
/// failed reload goes back with the problem named as `reload`.
pub(crate) async fn reload(
    state: Inject<ConsoleState>,
    Extension(held): Extension<Held>,
    Authenticated(operator): Authenticated<Operator>,
) -> laravel::Result<Redirect> {
    if !operator.abilities().admin {
        return Err(laravel::abort(403));
    }
    match client(&state, &held).reload().await {
        Ok(reloaded) if reloaded.status.is_success() => {
            Ok(Redirect::to("/server").with(STATUS, "reloaded"))
        }
        Ok(reloaded) => {
            let said = reloaded.status.as_u16().to_string();
            invalid!(reload => said);
        }
        Err(error) => {
            let said = sync_refusal(&error);
            invalid!(reload => said);
        }
    }
}
