// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! `GET /concept-maps`, `GET /concept-map?id=` and `DELETE /concept-map`:
//! every concept map the root publishes, one of them with its mappings,
//! its graph and its JSON, and the delete of a stored one.
//!
//! The list is the search of the published `ConceptMap` resources, and a
//! concept map's page is the read of one by its logical id
//! (<https://hl7.org/fhir/R5/http.html#search>,
//! <https://hl7.org/fhir/R5/http.html#read>). The graph's nodes and edges
//! ride in the page's props, so the browser reads the server once. The id
//! rides in the query string, never in the path.

use axum::extract::{Extension, Query};
use ferrohealth_session::record::Held;
use laravel::container::Inject;
use laravel::http::Request;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Deserialize;

use crate::app::STATUS;
use crate::auth::Operator;
use crate::fhir::searchset::SearchFilter;
use crate::fhir::{CONCEPT_MAP, resources_text};
use crate::http::handlers::concepts::choices;
use crate::http::handlers::{client, refusal, writer};
use crate::preferences::Preferences;
use crate::state::ConsoleState;
use crate::view::Part;
use crate::view::concept::SystemChoice;
use crate::view::concept_map::{
    ConceptMapPage, ConceptMapRow, GraphView, MappingFilters, MappingsView,
};
use crate::view::history::ResourceType;
use crate::view::listing::{Ask, Window};
use crate::view::value_set::Filters;

/// `GET /concept-maps`: the list.
pub(crate) async fn index(
    state: Inject<ConsoleState>,
    Extension(held): Extension<Held>,
    Query(ask): Query<Ask>,
    Query(filters): Query<Filters>,
    request: Request,
) -> Page {
    let fhir = client(&state, &held);
    let version = Preferences::of(&request).fhir_version;
    let every = SearchFilter::default();
    let (found, named) = tokio::join!(
        fhir.concept_map_search(version, &every),
        choices(&fhir, version)
    );
    // NOTE: the code system names only label the rows; a root that cannot list its
    // systems leaves each one named by its canonical.
    let choices: Vec<SystemChoice> = named.map_or_else(|_unnamed| Vec::new(), |(_, named)| named);
    let rows = found.map(|found| {
        let rows = ConceptMapRow::rows(&found.found(), &choices)
            .into_iter()
            .filter(|row| row.head.kept(&filters, &ask))
            .collect();
        Window::of(rows, &ask, ConceptMapRow::order)
    });
    inertia::render(
        "ConceptMaps/Index",
        props! {
            version => version.label(),
            conceptMaps => Part::of(rows),
            status => &filters.status,
            source => &filters.source,
        },
    )
}

/// Which view of a concept map's page is open.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Tab {
    /// Its mappings, as a table.
    #[default]
    Mappings,
    /// Its mappings, as a graph.
    Graph,
    /// The resource as the server sent it.
    Json,
}

/// `?id=&tab=`: the concept map a page shows and which view of it.
#[derive(Debug, Deserialize)]
pub(crate) struct Shown {
    /// The logical id.
    id: String,
    /// The tab open.
    #[serde(default)]
    tab: Tab,
}

/// `GET /concept-map?id=`: one concept map.
pub(crate) async fn show(
    state: Inject<ConsoleState>,
    Extension(held): Extension<Held>,
    Query(shown): Query<Shown>,
    Query(ask): Query<Ask>,
    Query(filters): Query<MappingFilters>,
    request: Request,
) -> Page {
    let fhir = client(&state, &held);
    let version = Preferences::of(&request).fhir_version;
    let (read, named) = tokio::join!(
        fhir.concept_map_read(version, &shown.id),
        choices(&fhir, version)
    );
    // NOTE: the code system names only label the groups and rows; a root that cannot
    // list its systems leaves each one named by its canonical.
    let choices: Vec<SystemChoice> = named.map_or_else(|_unnamed| Vec::new(), |(_, named)| named);
    let (mappings, graph) = match (&read, shown.tab) {
        (Ok(document), Tab::Mappings) => (
            Some(MappingsView::of(&document.value, &ask, &filters, &choices)),
            None,
        ),
        (Ok(document), Tab::Graph) => (None, Some(GraphView::of(&document.value, &ask, &choices))),
        _other => (None, None),
    };
    let page = read.map(|document| {
        ConceptMapPage::of(
            &shown.id,
            &document.value,
            resources_text(&document.text),
            &choices,
        )
    });
    inertia::render(
        "ConceptMaps/Show",
        props! {
            id => &shown.id,
            conceptMap => Part::of(page),
            tab => shown.tab,
            relationship => &filters.relationship,
            mappings => mappings,
            graph => graph,
        },
    )
}

/// `DELETE /concept-map`: what the delete posts.
#[laravel::input]
#[serde(rename_all = "camelCase")]
#[validate(authenticated)]
pub(crate) struct DeleteInput {
    /// The logical id.
    #[validate(required.message("id"))]
    id: String,
}

/// `DELETE /concept-map`: deletes a stored concept map
/// (<https://hl7.org/fhir/R5/http.html#delete>).
///
/// # Errors
///
/// A `403` for a reader whose token cannot change a `ConceptMap`; a refused
/// delete goes back to the page with the status the server answered, or
/// `unreachable` when it did not answer.
pub(crate) async fn destroy(
    state: Inject<ConsoleState>,
    Extension(held): Extension<Held>,
    Authenticated(operator): Authenticated<Operator>,
    request: Request,
) -> laravel::Result<Redirect> {
    let (fhir, version) = writer(&state, &held, &operator, ResourceType::ConceptMap, &request)?;
    let input: DeleteInput = request.validate().await?;
    match fhir.delete(version, CONCEPT_MAP, &input.id).await {
        Ok(()) => Ok(Redirect::to("/concept-maps").with(STATUS, "conceptMapDeleted")),
        Err(error) => {
            let said = refusal(&error);
            invalid!(delete => said);
        }
    }
}
