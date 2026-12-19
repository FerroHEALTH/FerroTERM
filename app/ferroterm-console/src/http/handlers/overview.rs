// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! `GET /`: what the server serves, at the FHIR version the reader chose.
//!
//! The code systems come from `TerminologyCapabilities`, the counts of
//! value sets and concept maps from a `_summary=count` search of each, and
//! the server's state from `/health`, the calls of the last day from the
//! admin listener's `GET /usage`, the latest writes from its `GET /audit`, and
//! the releases served and waiting to be activated from the sync service.
//! Each read stands alone: one that fails is drawn as that part's failure
//! while the others draw.

use axum::extract::Extension;
use ferrohealth_session::record::Held;
use laravel::container::Inject;
use laravel::http::Request;
use laravel::inertia::{self, Page, props};

use crate::fhir::searchset::SearchFilter;
use crate::fhir::sync::audit::Service;
use crate::http::handlers::client;
use crate::preferences::Preferences;
use crate::state::ConsoleState;
use crate::view::overview::{DAY, ReleaseState, Today, changes};
use crate::view::{CodeSystemRow, Part};

/// `GET /`: the overview.
pub(crate) async fn show(
    state: Inject<ConsoleState>,
    Extension(held): Extension<Held>,
    request: Request,
) -> Page {
    let fhir = client(&state, &held);
    let version = Preferences::of(&request).fhir_version;
    let filter = SearchFilter::default();
    let (capabilities, value_sets, concept_maps, health) = tokio::join!(
        fhir.terminology_capabilities(version),
        fhir.value_set_search(version, &filter),
        fhir.concept_map_search(version, &filter),
        fhir.probe(),
    );
    let (usage, trail, releases) = tokio::join!(
        fhir.usage(DAY),
        fhir.audit(Service::Server),
        fhir.releases(),
    );
    let code_systems = Part::of(capabilities.map(|capabilities| {
        capabilities
            .cards()
            .iter()
            .map(CodeSystemRow::of)
            .collect::<Vec<_>>()
    }));
    inertia::render(
        "Overview",
        props! {
            version => version,
            codeSystems => code_systems,
            valueSets => Part::of(value_sets.map(|found| found.total)),
            conceptMaps => Part::of(concept_maps.map(|found| found.total)),
            health => health.map(|status| status.as_u16()),
            today => Part::of(usage.map(|usage| Today::of(&usage))),
            changes => Part::of(trail.map(changes)),
            releases => Part::of(releases.map(ReleaseState::from)),
        },
    )
}
