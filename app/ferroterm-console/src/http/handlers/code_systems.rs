// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! `GET /code-systems` and `GET /code-system?url=`: every code system the
//! root serves, and one of them.
//!
//! The list is the root's `TerminologyCapabilities`, named from the
//! narrowed search of its published `CodeSystem` resources; a system's
//! page adds its published `CodeSystem`, read with `_summary=true` when an
//! index serves it so its concepts stay out of the answer
//! (<https://hl7.org/fhir/R5/search.html#summary>). The canonical rides in
//! the query string, never in the path.

use axum::extract::{Extension, Query};
use ferrohealth_session::record::Held;
use laravel::container::Inject;
use laravel::http::Request;
use laravel::inertia::{self, Page, props};
use serde::Deserialize;

use crate::fhir::CODE_SYSTEM;
use crate::fhir::error::FhirError;
use crate::fhir::named::NamedSearch;
use crate::fhir::resources_text;
use crate::http::handlers::client;
use crate::preferences::Preferences;
use crate::state::ConsoleState;
use crate::view::Part;
use crate::view::code_system::{CodeSystemPage, CodeSystemRow, Filters};
use crate::view::listing::{Ask, Window};

/// `GET /code-systems`: the list.
pub(crate) async fn index(
    state: Inject<ConsoleState>,
    Extension(held): Extension<Held>,
    Query(ask): Query<Ask>,
    Query(filters): Query<Filters>,
    request: Request,
) -> Page {
    let fhir = client(&state, &held);
    let version = Preferences::of(&request).fhir_version;
    let (capabilities, named) = tokio::join!(
        fhir.terminology_capabilities(version),
        fhir.published_names(version, CODE_SYSTEM),
    );
    let (listed, unnamed) = match named {
        Ok(named) => (NamedSearch::listed(&named), false),
        // NOTE: a root that refuses the search still declares its systems, which the
        // list names by canonical; an answer that does not decode is a defect and fails.
        Err(error @ FhirError::Decode { .. }) => {
            return list_page(version.label(), Part::of(Err(error)), &filters, false);
        }
        Err(_refused) => (Vec::new(), true),
    };
    let rows = capabilities.map(|capabilities| {
        let rows = CodeSystemRow::rows(capabilities.cards(), &listed)
            .into_iter()
            .filter(|row| {
                row.passes(&filters) && ask.matches(&[row.name.as_str(), row.url.as_str()])
            })
            .collect();
        Window::of(rows, &ask, CodeSystemRow::order)
    });
    list_page(version.label(), Part::of(rows), &filters, unnamed)
}

/// The list page of `rows`, `unnamed` when the search for their names failed.
fn list_page(
    version: &str,
    rows: Part<Window<CodeSystemRow>>,
    filters: &Filters,
    unnamed: bool,
) -> Page {
    inertia::render(
        "CodeSystems/Index",
        props! {
            version => version,
            codeSystems => rows,
            unnamed => unnamed,
            source => &filters.source,
        },
    )
}

/// `?url=`: the canonical of the system a page shows.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Named {
    /// The system canonical.
    url: String,
}

/// `GET /code-system?url=`: one code system.
///
/// # Errors
///
/// A `404` when the root declares no system of the canonical.
pub(crate) async fn show(
    state: Inject<ConsoleState>,
    Extension(held): Extension<Held>,
    Query(named): Query<Named>,
    request: Request,
) -> laravel::Result<Page> {
    let fhir = client(&state, &held);
    let version = Preferences::of(&request).fhir_version;
    let card = match fhir.terminology_capabilities(version).await {
        Ok(capabilities) => capabilities.card(&named.url),
        Err(error) => {
            return Ok(show_page(&named.url, Part::of(Err(error))));
        }
    };
    let Some(card) = card else {
        return Err(laravel::abort(404));
    };
    let indexed = card
        .versions
        .iter()
        .any(|version| version.artifact.is_some());
    let search = if indexed {
        fhir.code_system_summary(version, &named.url).await
    } else {
        fhir.code_system_search(version, &named.url).await
    };
    let page = match search {
        Ok(document) => {
            let published = document.value.found().first().copied().cloned();
            CodeSystemPage::of(
                card,
                published.as_ref(),
                Some(resources_text(&document.text)),
            )
        }
        // NOTE: a refused search leaves the system drawn from what the root declared of
        // it; an answer that does not decode is a defect and fails.
        Err(error @ FhirError::Decode { .. }) => {
            return Ok(show_page(&named.url, Part::of(Err(error))));
        }
        Err(_refused) => CodeSystemPage::of(card, None, None),
    };
    Ok(show_page(&named.url, Part::of(Ok(page))))
}

/// The page of one code system.
fn show_page(url: &str, system: Part<CodeSystemPage>) -> Page {
    inertia::render(
        "CodeSystems/Show",
        props! {
            url => url,
            codeSystem => system,
        },
    )
}
