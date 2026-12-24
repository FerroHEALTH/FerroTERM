// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! `GET /concepts`: the concept search, by words, by code or by expression
//! constraint, with the concept sheet over it, and the concept reads the
//! hierarchy shares.
//!
//! Words and expressions are one inline `ValueSet/$expand` over the systems
//! picked, paged by the server with `offset` and `count`
//! (<https://hl7.org/fhir/R5/valueset-operation-expand.html>); a code is one
//! `CodeSystem/$lookup` per system
//! (<https://hl7.org/fhir/R5/codesystem-operation-lookup.html>). The systems,
//! their languages and whether a system takes an expression all come from
//! the root's `TerminologyCapabilities`.

use axum::extract::{Extension, Query};
use ferrohealth_session::record::Held;
use http::StatusCode;
use laravel::container::Inject;
use laravel::http::Request;
use laravel::inertia::{self, Page, props};
use serde::Serialize;

use crate::fhir::concept::{
    CHILD_PROPERTY, ConceptQuery, LookupRequest, PARENT_PROPERTY, enumerated, expression, whole,
};
use crate::fhir::error::FhirError;
use crate::fhir::expansion::ConceptRow;
use crate::fhir::named::NamedSearch;
use crate::fhir::terminology::SystemCard;
use crate::fhir::translate::TranslateRequest;
use crate::fhir::version::FhirVersion;
use crate::fhir::{CODE_SYSTEM, FhirClient};
use crate::http::handlers::client;
use crate::preferences::Preferences;
use crate::state::ConsoleState;
use crate::view::concept::{
    ConceptSheet, ConceptView, FindFilters, FindRow, Mapping, Mappings, Mode, Node, SystemChoice,
    name_of,
};
use crate::view::listing::{Ask, Window};
use crate::view::{Failure, Part};

/// How many children or parents one concept names at most.
pub(crate) const LEVEL: u32 = 100;

/// The code systems the root declares and the choices that name them, or
/// why the root could not say.
pub(crate) async fn choices(
    fhir: &FhirClient,
    version: FhirVersion,
) -> Result<(Vec<SystemCard>, Vec<SystemChoice>), FhirError> {
    declared(fhir, version)
        .await
        .map(|(cards, choices, _unnamed)| (cards, choices))
}

/// The code systems the root declares, the choices that name them, and
/// whether the search for their names failed, or why the root could not say.
async fn declared(
    fhir: &FhirClient,
    version: FhirVersion,
) -> Result<(Vec<SystemCard>, Vec<SystemChoice>, bool), FhirError> {
    let (capabilities, named) = tokio::join!(
        fhir.terminology_capabilities(version),
        fhir.published_names(version, CODE_SYSTEM),
    );
    let (listed, unnamed) = match named {
        Ok(named) => (NamedSearch::listed(&named), false),
        // NOTE: a root that refuses the search still declares its systems, which the
        // choices name by canonical; an answer that does not decode is a defect and fails.
        Err(error @ FhirError::Decode { .. }) => return Err(error),
        Err(_refused) => (Vec::new(), true),
    };
    let cards = capabilities?.cards();
    let choices = SystemChoice::of(&cards, &listed);
    Ok((cards, choices, unnamed))
}

/// `GET /concepts`: the search.
pub(crate) async fn index(
    state: Inject<ConsoleState>,
    Extension(held): Extension<Held>,
    Query(ask): Query<Ask>,
    Query(filters): Query<FindFilters>,
    request: Request,
) -> Page {
    let fhir = client(&state, &held);
    let version = Preferences::of(&request).fhir_version;
    let (choices, unnamed, results, unasked, preview) = match declared(&fhir, version).await {
        Ok((_cards, choices, unnamed)) => {
            let found = if ask.q.trim().is_empty() {
                None
            } else {
                Some(search(&fhir, version, &ask, &filters, &choices).await)
            };
            let (results, unasked) = match found {
                None => (None, Vec::new()),
                Some(Ok(found)) => (
                    Some(Part::Ready {
                        value: found.window,
                    }),
                    found.unasked,
                ),
                Some(Err(error)) => (Some(Part::of(Err(error))), Vec::new()),
            };
            let preview = match filters.previewed() {
                Some((system, code)) => Some(Part::of(
                    sheet(&fhir, version, (system, code), filters.language(), &choices).await,
                )),
                None => None,
            };
            (
                Part::Ready { value: choices },
                unnamed,
                results,
                unasked,
                preview,
            )
        }
        Err(error) => (Part::of(Err(error)), false, None, Vec::new(), None),
    };
    inertia::render(
        "Concepts/Index",
        props! {
            systems => choices,
            unnamed => unnamed,
            results => results,
            unasked => unasked,
            preview => preview,
            q => ask.q,
            mode => filters.mode,
            system => filters.system,
            status => filters.status,
            language => filters.language,
        },
    )
}

/// The systems a search reads: those picked, else every one.
fn picked<'a>(choices: &'a [SystemChoice], filters: &FindFilters) -> Vec<&'a SystemChoice> {
    choices
        .iter()
        .filter(|choice| filters.system.is_empty() || filters.system.contains(&choice.url))
        .collect()
}

/// What a search found.
struct Found {
    /// The concepts, one page of them.
    window: Window<FindRow>,
    /// The code systems that could not be asked, so may hold the code.
    unasked: Vec<Unasked>,
}

impl From<Window<FindRow>> for Found {
    fn from(window: Window<FindRow>) -> Self {
        Self {
            window,
            unasked: Vec::new(),
        }
    }
}

/// A code system a search by code got no answer from.
#[derive(Serialize)]
struct Unasked {
    /// The system's name.
    name: String,
    /// Why there is no answer.
    failure: Failure,
}

/// Whether `error` says that a code system does not hold the code.
///
/// A `$lookup` of a code that is not there is refused as `not-found` or
/// `code-invalid` (<https://hl7.org/fhir/R5/valueset-issue-type.html>); any
/// other refusal says nothing about the code.
fn names_no_code(error: &FhirError) -> bool {
    error.status() == Some(StatusCode::NOT_FOUND)
        || Failure::of(error)
            .issues
            .iter()
            .any(|issue| matches!(issue.code.as_str(), "not-found" | "code-invalid"))
}

/// The window of concepts `ask` and `filters` find.
async fn search(
    fhir: &FhirClient,
    version: FhirVersion,
    ask: &Ask,
    filters: &FindFilters,
    choices: &[SystemChoice],
) -> Result<Found, FhirError> {
    let systems = picked(choices, filters);
    let typed = ask.q.trim();
    let includes = match filters.mode {
        Mode::Code => return looked_up(fhir, version, ask, filters, &systems, choices).await,
        Mode::Words => systems
            .iter()
            .map(|choice| whole(&choice.url, None))
            .collect::<Vec<_>>(),
        Mode::Ecl => systems
            .iter()
            .filter(|choice| choice.expressions)
            .map(|choice| expression(&choice.url, None, typed))
            .collect(),
    };
    if includes.is_empty() {
        return Ok(Found::from(Window::paged(Vec::new(), ask, 0)));
    }
    let words = filters.mode == Mode::Words;
    let query = ConceptQuery {
        includes,
        filter: words.then(|| typed.to_owned()),
        display_language: filters.language().map(str::to_owned),
        active_only: filters.active_only().then_some(true),
        include_designations: words.then_some(true),
        offset: Some(u32::try_from(ask.offset()).unwrap_or(u32::MAX)),
        count: u32::try_from(ask.rows()).unwrap_or(u32::MAX),
    };
    let expansion = fhir
        .expand_inline(version, query.request())
        .await?
        .expansion();
    let total = expansion.total.map_or_else(
        || ask.offset().saturating_add(expansion.concepts.len()),
        |total| usize::try_from(total).unwrap_or(usize::MAX),
    );
    let rows = expansion
        .concepts
        .iter()
        .map(|row| FindRow::of(row, choices, if words { typed } else { "" }))
        .collect();
    Ok(Found::from(Window::paged(rows, ask, total)))
}

/// The code `ask.q` names, looked up in each system picked.
///
/// A system that does not hold the code refuses the lookup, which is the
/// answer "not here"; a server that cannot be reached, or an answer that does
/// not read, fails the search.
async fn looked_up(
    fhir: &FhirClient,
    version: FhirVersion,
    ask: &Ask,
    filters: &FindFilters,
    systems: &[&SystemChoice],
    choices: &[SystemChoice],
) -> Result<Found, FhirError> {
    let code = ask.q.trim();
    let mut rows = Vec::new();
    let mut unasked = Vec::new();
    for choice in systems {
        let asked = LookupRequest {
            system: choice.url.clone(),
            system_version: None,
            code: code.to_owned(),
            display_language: filters.language().map(str::to_owned),
        };
        match fhir.lookup(version, &asked).await {
            Ok(document) => {
                let row = FindRow::looked_up(&choice.url, code, &document.value, choices);
                if !(filters.active_only() && row.inactive) {
                    rows.push(row);
                }
            }
            Err(error) if names_no_code(&error) => {}
            Err(error @ (FhirError::Refused { .. } | FhirError::Status { .. })) => {
                unasked.push(Unasked {
                    name: choice.name.clone(),
                    failure: Failure::of(&error),
                });
            }
            Err(error) => return Err(error),
        }
    }
    Ok(Found {
        window: Window::of(rows, ask, |_column, _left, _right| None),
        unasked,
    })
}

/// The displays of `codes` of `system`, in the order the codes came; a code
/// the server did not answer keeps no display.
pub(crate) async fn named(
    fhir: &FhirClient,
    version: FhirVersion,
    (system, system_version): (&str, Option<&str>),
    codes: &[String],
    language: Option<&str>,
) -> Result<Vec<Node>, FhirError> {
    if codes.is_empty() {
        return Ok(Vec::new());
    }
    let request = enumerated(system, system_version, codes, language);
    let concepts = fhir
        .expand_inline(version, request)
        .await?
        .expansion()
        .concepts;
    Ok(codes
        .iter()
        .map(|code| Node {
            code: code.clone(),
            display: concepts
                .iter()
                .find(|row: &&ConceptRow| row.code == *code)
                .and_then(|row| row.display.clone()),
        })
        .collect())
}

/// The concept `code` of `system`, with its parents and children named from
/// the standard `parent` and `child` properties its `$lookup` answered.
pub(crate) async fn concept(
    fhir: &FhirClient,
    version: FhirVersion,
    (system, system_version): (&str, Option<&str>),
    (code, page): (&str, usize),
    language: Option<&str>,
    choices: &[SystemChoice],
) -> Result<ConceptView, FhirError> {
    let asked = LookupRequest {
        system: system.to_owned(),
        system_version: system_version.map(str::to_owned),
        code: code.to_owned(),
        display_language: language.map(str::to_owned),
    };
    let read = fhir.lookup(version, &asked).await?.value;
    let mut view = ConceptView::of(system, name_of(choices, system), code, &read);
    let level = usize::try_from(LEVEL).unwrap_or(usize::MAX);
    let parents: Vec<String> = read
        .property_values(PARENT_PROPERTY)
        .into_iter()
        .take(level)
        .collect();
    let every = read.property_values(CHILD_PROPERTY);
    view.children_total = Some(every.len());
    view.children_page = page;
    let children: Vec<String> = every
        .into_iter()
        .skip(page.saturating_sub(1).saturating_mul(level))
        .take(level)
        .collect();
    let at = (system, system_version);
    view.parents = named(fhir, version, at, &parents, language).await?;
    view.children = named(fhir, version, at, &children, language).await?;
    Ok(view)
}

/// What the server's concept maps translate `code` of `system` to; a root
/// that refuses the translation is that part's failure.
pub(crate) async fn mappings(
    fhir: &FhirClient,
    version: FhirVersion,
    system: &str,
    code: &str,
) -> Result<Mappings, FhirError> {
    let asked = TranslateRequest {
        system: system.to_owned(),
        code: code.to_owned(),
        ..TranslateRequest::default()
    };
    let answer = fhir.translate(version, &asked).await?.value;
    Ok(Mappings {
        matches: answer.matches().into_iter().map(Mapping::from).collect(),
        errors: answer.errors(),
    })
}

/// The sheet of the concept `code` of `system`.
pub(crate) async fn sheet(
    fhir: &FhirClient,
    version: FhirVersion,
    (system, code): (&str, &str),
    language: Option<&str>,
    choices: &[SystemChoice],
) -> Result<ConceptSheet, FhirError> {
    let concept = concept(fhir, version, (system, None), (code, 1), language, choices).await?;
    let mappings = Part::of(mappings(fhir, version, system, code).await);
    Ok(ConceptSheet { concept, mappings })
}
