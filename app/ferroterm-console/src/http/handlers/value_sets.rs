// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! `GET /value-sets`, `GET /value-set?id=` and `DELETE /value-set`: every
//! value set the root publishes, one of them with its expansion, and the
//! delete of a stored one.
//!
//! The list is the narrowed search of the published `ValueSet` resources;
//! a value set's page is the read of one by its logical id, with its
//! expansion read by `$expand` when the reader opens that tab
//! (<https://hl7.org/fhir/R5/http.html#read>,
//! <https://hl7.org/fhir/R5/valueset-operation-expand.html>). The id rides
//! in the query string, never in the path.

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
use crate::fhir::error::FhirError;
use crate::fhir::expansion::ExpandRequest;
use crate::fhir::named::NamedSearch;
use crate::fhir::{VALUE_SET, resources_text};
use crate::http::handlers::client;
use crate::http::handlers::concepts::{choices, sheet};
use crate::preferences::Preferences;
use crate::state::ConsoleState;
use crate::view::Part;
use crate::view::concept::SystemChoice;
use crate::view::listing::{Ask, Window};
use crate::view::value_set::{ExpansionView, Filters, ValueSetPage, ValueSetRow};

/// `GET /value-sets`: the list.
pub(crate) async fn index(
    state: Inject<ConsoleState>,
    Extension(held): Extension<Held>,
    Query(ask): Query<Ask>,
    Query(filters): Query<Filters>,
    request: Request,
) -> Page {
    let fhir = client(&state, &held);
    let version = Preferences::of(&request).fhir_version;
    let (rows, publishers) = match fhir.published_names(version, VALUE_SET).await {
        Ok(named) => {
            let rows = ValueSetRow::rows(NamedSearch::listed(&named));
            let publishers = ValueSetRow::publishers(&rows);
            let rows = rows
                .into_iter()
                .filter(|row| {
                    row.passes(&filters)
                        && ask.matches(&[row.name.as_str(), row.url.as_str(), row.id.as_str()])
                })
                .collect();
            (
                Part::Ready {
                    value: Window::of(rows, &ask, ValueSetRow::order),
                },
                publishers,
            )
        }
        Err(error) => (Part::of(Err(error)), Vec::new()),
    };
    inertia::render(
        "ValueSets/Index",
        props! {
            version => version.label(),
            valueSets => rows,
            status => &filters.status,
            source => &filters.source,
            publisher => &filters.publisher,
            publishers => publishers,
        },
    )
}

/// Which view of a value set's page is open.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Tab {
    /// The clauses of its definition.
    #[default]
    Definition,
    /// Its expansion, read by `$expand`.
    Expansion,
    /// The resource as the server sent it.
    Json,
}

/// `?id=&tab=&active=&preview=`: the value set a page shows and what of it.
#[derive(Debug, Deserialize)]
pub(crate) struct Shown {
    /// The logical id.
    id: String,
    /// The tab open.
    #[serde(default)]
    tab: Tab,
    /// Whether the expansion leaves inactive concepts out.
    #[serde(default)]
    active: bool,
    /// The concept the sheet over the expansion shows, `system|code`.
    #[serde(default)]
    preview: Option<String>,
}

/// `GET /value-set?id=`: one value set.
pub(crate) async fn show(
    state: Inject<ConsoleState>,
    Extension(held): Extension<Held>,
    Query(shown): Query<Shown>,
    Query(ask): Query<Ask>,
    request: Request,
) -> Page {
    let fhir = client(&state, &held);
    let version = Preferences::of(&request).fhir_version;
    let (read, named) = tokio::join!(
        fhir.value_set_read(version, &shown.id),
        choices(&fhir, version)
    );
    // NOTE: the code system names only label the clauses and rows; a root that
    // cannot list its systems leaves each one named by its canonical.
    let choices: Vec<SystemChoice> = named.map_or_else(|_unnamed| Vec::new(), |(_, named)| named);
    let page = read.map(|document| {
        ValueSetPage::of(
            &shown.id,
            &document.value,
            resources_text(&document.text),
            &choices,
        )
    });
    let expansion = match (&page, shown.tab) {
        (Ok(page), Tab::Expansion) => match page.url.as_deref() {
            Some(url) => Some(expansion(&fhir, version, url, &ask, shown.active, &choices).await),
            None => None,
        },
        _shown => None,
    };
    let preview = match (
        shown.tab,
        shown.preview.as_deref().and_then(|key| key.split_once('|')),
    ) {
        (Tab::Expansion, Some(concept)) => Some(Part::of(
            sheet(&fhir, version, concept, None, &choices).await,
        )),
        _closed => None,
    };
    inertia::render(
        "ValueSets/Show",
        props! {
            id => &shown.id,
            valueSet => Part::of(page),
            tab => shown.tab,
            active => shown.active,
            expansion => expansion,
            preview => preview,
        },
    )
}

/// One page of the expansion of `url`, searched for `ask.q`.
async fn expansion(
    fhir: &crate::fhir::FhirClient,
    version: crate::fhir::version::FhirVersion,
    url: &str,
    ask: &Ask,
    active_only: bool,
    choices: &[SystemChoice],
) -> Part<ExpansionView> {
    let asked = ExpandRequest {
        url: url.to_owned(),
        filter: Some(ask.q.trim().to_owned()).filter(|typed| !typed.is_empty()),
        count: u32::try_from(ask.rows()).ok(),
        offset: u32::try_from(ask.offset())
            .ok()
            .filter(|offset| *offset > 0),
        active_only: active_only.then_some(true),
        ..ExpandRequest::default()
    };
    Part::of(
        fhir.expand(version, &asked)
            .await
            .map(|expanded| ExpansionView::of(expanded.expansion(), choices, ask)),
    )
}

/// `DELETE /value-set`: what the delete posts.
#[laravel::input]
#[serde(rename_all = "camelCase")]
#[validate(authenticated)]
pub(crate) struct DeleteInput {
    /// The logical id.
    #[validate(required.message("id"))]
    id: String,
}

/// `DELETE /value-set`: deletes a stored value set
/// (<https://hl7.org/fhir/R5/http.html#delete>).
///
/// # Errors
///
/// A `403` for a reader whose token cannot change a `ValueSet`; a refused
/// delete goes back to the page with the status the server answered.
pub(crate) async fn destroy(
    state: Inject<ConsoleState>,
    Extension(held): Extension<Held>,
    Authenticated(operator): Authenticated<Operator>,
    request: Request,
) -> laravel::Result<Redirect> {
    if !operator.abilities().edit_value_sets {
        return Err(laravel::abort(403));
    }
    let fhir = client(&state, &held);
    let version = Preferences::of(&request).fhir_version;
    let input: DeleteInput = request.validate().await?;
    match fhir.delete(version, VALUE_SET, &input.id).await {
        Ok(()) => Ok(Redirect::to("/value-sets").with(STATUS, "valueSetDeleted")),
        Err(error) => refused(&error),
    }
}

/// The page again with a delete's refusal named by the status the server
/// answered, or `unreachable` when it did not answer.
fn refused(error: &FhirError) -> laravel::Result<Redirect> {
    let said = error.status().map_or_else(
        || String::from("unreachable"),
        |status| status.as_u16().to_string(),
    );
    invalid!(delete => said);
}
