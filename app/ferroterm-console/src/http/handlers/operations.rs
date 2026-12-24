// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! `GET /operations`, `GET /translate` and `GET /records`: the operation
//! runners, translate, and the records the command menu finds.
//!
//! A runner page is an address: every parameter rides in the query string,
//! so a run can be linked, reloaded and walked back. The page runs the
//! operation when what it was asked names enough for it
//! (<https://hl7.org/fhir/R4B/terminology-service.html>), and draws a
//! refusal from the server's own `OperationOutcome`.

use axum::Json;
use axum::extract::{Extension, Query};
use ferrohealth_session::record::Held;
use laravel::container::Inject;
use laravel::http::Request;
use laravel::inertia::{self, Page, props};
use serde::{Deserialize, Serialize};

use crate::fhir::concept::LookupRequest;
use crate::fhir::error::FhirError;
use crate::fhir::expansion::{ExpandRequest, ExpandedValueSet};
use crate::fhir::named::NamedSearch;
use crate::fhir::translate::TranslateRequest;
use crate::fhir::validation::SubsumesRequest;
use crate::fhir::version::FhirVersion;
use crate::fhir::{CODE_SYSTEM, CONCEPT_MAP, FhirClient, VALUE_SET};
use crate::http::handlers::client;
use crate::http::handlers::concepts::choices;
use crate::preferences::Preferences;
use crate::state::ConsoleState;
use crate::view::Part;
use crate::view::concept::SystemChoice;
use crate::view::operation::{Answered, Asked, Op, TranslateAsked, Translated};

/// How many concepts one `$expand` run of the runner lists.
const EXPAND_ROWS: u32 = 20;

/// `?` the empty string for an unset parameter.
fn stated(value: &str) -> Option<String> {
    Some(value.trim().to_owned()).filter(|typed| !typed.is_empty())
}

/// The run `asked` names and its answer, `None` when it names too little to
/// send.
async fn run(
    fhir: &FhirClient,
    version: FhirVersion,
    asked: &Asked,
) -> Option<(String, Result<Answered, FhirError>)> {
    match asked.op {
        Op::Lookup => {
            let request = LookupRequest {
                system: asked.system.trim().to_owned(),
                system_version: stated(&asked.version),
                code: asked.code.trim().to_owned(),
                display_language: None,
            };
            if request.system.is_empty() || request.code.is_empty() {
                return None;
            }
            let url = fhir.lookup_url(version, &request).ok()?;
            let answer = fhir
                .lookup(version, &request)
                .await
                .map(|document| Answered::lookup(&document.value, document.text));
            Some((url, answer))
        }
        Op::ValidateCode => {
            let request = asked.validation();
            if !request.runnable() {
                return None;
            }
            let url = fhir.validate_code_url(version, &request).ok()?;
            let answer = fhir
                .validate_code(version, &request)
                .await
                .map(|document| Answered::validation(&document.value, document.text));
            Some((url, answer))
        }
        Op::Subsumes => {
            let request = SubsumesRequest {
                system: asked.system.trim().to_owned(),
                version: asked.version.trim().to_owned(),
                id: String::new(),
                code_a: asked.code.trim().to_owned(),
                code_b: asked.code_b.trim().to_owned(),
            };
            if !request.runnable() {
                return None;
            }
            let url = fhir.subsumes_url(version, &request).ok()?;
            let answer = fhir
                .subsumes(version, &request)
                .await
                .map(|document| Answered::subsumption(&document.value, document.text));
            Some((url, answer))
        }
        Op::Expand => {
            let request = ExpandRequest {
                url: asked.url.trim().to_owned(),
                filter: stated(&asked.filter),
                count: Some(EXPAND_ROWS),
                ..ExpandRequest::default()
            };
            if request.url.is_empty() {
                return None;
            }
            let operation = fhir.operation(version, request.request()).ok()?;
            let url = operation.url().to_owned();
            let answer = async {
                let document = fhir.operate(version, &operation).await?;
                let expanded = ExpandedValueSet::read(document.value, &url, version)?;
                Ok(Answered::expansion(&expanded.expansion(), document.text))
            }
            .await;
            Some((url, answer))
        }
    }
}

/// The code systems the forms offer; a root that cannot list them leaves
/// the reader to type a canonical.
async fn offered(fhir: &FhirClient, version: FhirVersion) -> Part<Vec<SystemChoice>> {
    Part::of(choices(fhir, version).await.map(|(_, named)| named))
}

/// `GET /operations`: the runner of `$lookup`, `$validate-code`,
/// `$subsumes` and `$expand`.
pub(crate) async fn index(
    state: Inject<ConsoleState>,
    Extension(held): Extension<Held>,
    Query(asked): Query<Asked>,
    request: Request,
) -> Page {
    let fhir = client(&state, &held);
    let version = Preferences::of(&request).fhir_version;
    let (systems, ran) = tokio::join!(offered(&fhir, version), run(&fhir, version, &asked));
    let (url, result) = match ran {
        Some((url, answer)) => (Some(url), Some(Part::of(answer))),
        None => (None, None),
    };
    inertia::render(
        "Operations/Index",
        props! {
            asked => &asked,
            systems => systems,
            request => url,
            result => result,
        },
    )
}

/// `GET /translate`: `ConceptMap/$translate`.
pub(crate) async fn translate(
    state: Inject<ConsoleState>,
    Extension(held): Extension<Held>,
    Query(asked): Query<TranslateAsked>,
    request: Request,
) -> Page {
    let fhir = client(&state, &held);
    let version = Preferences::of(&request).fhir_version;
    let (systems, maps) = tokio::join!(
        offered(&fhir, version),
        fhir.published_names(version, CONCEPT_MAP)
    );
    // NOTE: the maps only fill the picker; a root that cannot list them leaves the
    // reader the server's own choice of map, and the page says so.
    let unlisted = maps.is_err();
    let maps: Vec<MapChoice> = maps.map_or_else(
        |_unlisted| Vec::new(),
        |named| {
            NamedSearch::listed(&named)
                .into_iter()
                .filter(|listed| !listed.url.is_empty())
                .map(|listed| MapChoice {
                    url: listed.url,
                    name: listed.label,
                })
                .collect()
        },
    );
    let run = TranslateRequest {
        concept_map: asked.map.trim().to_owned(),
        system: asked.system.trim().to_owned(),
        code: asked.code.trim().to_owned(),
        target_system: asked.target.trim().to_owned(),
        ..TranslateRequest::default()
    };
    let (url, result) = if run.runnable() {
        let names = match &systems {
            Part::Ready { value } => value.as_slice(),
            Part::Failed { .. } => &[],
        };
        let url = fhir.translate_url(version, &run).ok();
        let answer = fhir
            .translate(version, &run)
            .await
            .map(|document| Translated::of(&document.value, document.text, names));
        (url, Some(Part::of(answer)))
    } else {
        (None, None)
    };
    inertia::render(
        "Operations/Translate",
        props! {
            asked => &asked,
            systems => systems,
            maps => maps,
            unlisted => unlisted,
            request => url,
            result => result,
        },
    )
}

/// One concept map translate can be asked to use.
#[derive(Debug, Serialize)]
pub(crate) struct MapChoice {
    /// The canonical.
    url: String,
    /// The name a reader reads.
    name: String,
}

/// `?q=`: the words a record's name holds.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Find {
    /// The words typed in the command menu.
    q: String,
}

/// One record the command menu offers.
#[derive(Debug, Serialize)]
pub(crate) struct Record {
    /// The resource type.
    kind: &'static str,
    /// The name a reader reads.
    title: String,
    /// Where it opens.
    href: String,
}

/// What `GET /records` answers.
#[derive(Debug, Serialize)]
pub(crate) struct Records {
    /// The records whose name holds the words: code systems, then value
    /// sets, then concept maps.
    records: Vec<Record>,
}

/// What a record's page is addressed by.
#[derive(Debug, Clone, Copy)]
enum Key {
    /// The canonical, as a code system's page takes it.
    Url,
    /// The logical id, as a value set's and a concept map's page take it.
    Id,
}

impl Key {
    /// The query parameter it rides in.
    const fn name(self) -> &'static str {
        match self {
            Self::Url => "url",
            Self::Id => "id",
        }
    }
}

/// How many records of each type the command menu lists.
const RECORDS_PER_TYPE: usize = 5;

/// `GET /records?q=`: the code systems, value sets and concept maps whose name or
/// canonical holds the words, for the command menu.
///
/// # Errors
///
/// A root that refuses a search answers the failure; the menu then shows
/// its pages alone.
pub(crate) async fn records(
    state: Inject<ConsoleState>,
    Extension(held): Extension<Held>,
    Query(find): Query<Find>,
    request: Request,
) -> laravel::Result<Json<Records>> {
    let words = find.q.trim().to_lowercase();
    if words.is_empty() {
        return Ok(Json(Records {
            records: Vec::new(),
        }));
    }
    let fhir = client(&state, &held);
    let version = Preferences::of(&request).fhir_version;
    let (systems, value_sets, concept_maps) = tokio::join!(
        fhir.published_names(version, CODE_SYSTEM),
        fhir.published_names(version, VALUE_SET),
        fhir.published_names(version, CONCEPT_MAP)
    );
    let refused = |_error: FhirError| laravel::abort(502);
    let mut records = Vec::new();
    for (named, kind, page, key) in [
        (systems, CODE_SYSTEM, "/code-system", Key::Url),
        (value_sets, VALUE_SET, "/value-set", Key::Id),
        (concept_maps, CONCEPT_MAP, "/concept-map", Key::Id),
    ] {
        records.extend(
            NamedSearch::listed(&named.map_err(refused)?)
                .into_iter()
                .filter(|listed| {
                    listed.label.to_lowercase().contains(&words)
                        || listed.url.to_lowercase().contains(&words)
                })
                .take(RECORDS_PER_TYPE)
                .map(|listed| Record {
                    kind,
                    href: format!(
                        "{page}?{}",
                        url::form_urlencoded::Serializer::new(String::new())
                            .append_pair(
                                key.name(),
                                match key {
                                    Key::Url => &listed.url,
                                    Key::Id => &listed.id,
                                }
                            )
                            .finish()
                    ),
                    title: listed.label,
                }),
        );
    }
    Ok(Json(Records { records }))
}
