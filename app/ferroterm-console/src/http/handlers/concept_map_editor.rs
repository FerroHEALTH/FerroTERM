// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The concept map editor: `GET /concept-map/new`,
//! `GET /concept-map/edit?id=`, `POST /concept-map` and `PUT /concept-map`.
//!
//! The editor edits a `ConceptMap`'s groups as tables of mappings
//! (<https://hl7.org/fhir/R5/conceptmap.html>), written in the elements of
//! the FHIR version the reader is served, which
//! `crate::authoring::concept_map::Dialect` names. A save rebuilds the
//! draft from the form over the version it was opened on, so every element
//! the form does not draw travels back, and a stored map is updated with
//! that version in `If-Match`
//! (<https://hl7.org/fhir/R5/http.html#concurrency>); a new one is created
//! (<https://hl7.org/fhir/R5/http.html#create>).

use std::collections::BTreeMap;

use axum::extract::{Extension, Query};
use ferrohealth_session::record::Held;
use laravel::container::Inject;
use laravel::http::Request;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::{InvalidInput, invalid};
use serde::{Deserialize, Serialize};

use crate::auth::Operator;
use crate::authoring::concept_map::{MapDraft, dialect};
use crate::fhir::compose::STATUSES;
use crate::fhir::version::FhirVersion;
use crate::fhir::{CONCEPT_MAP, FhirClient, VALUE_SET};
use crate::http::handlers::concepts::choices;
use crate::http::handlers::{Editable, save_refused, writer};
use crate::state::ConsoleState;
use crate::view::Part;
use crate::view::history::ResourceType;
use crate::view::map_editor::MapForm;

/// Where a saved concept map goes.
const CONCEPT_MAPS: Editable = Editable {
    resource_type: CONCEPT_MAP,
    list: "/concept-maps",
    page: "/concept-map",
    notice: "conceptMapSaved",
};

/// `?id=`: the concept map the editor opens.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Opened {
    /// The logical id.
    id: String,
}

/// One code system or value set a field picks from.
#[derive(Debug, Serialize)]
struct Offered {
    /// The canonical.
    url: String,
    /// The name a reader reads.
    name: String,
}

/// How the served FHIR version writes a mapping: the relationship codes a
/// target may carry.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Spelling {
    /// The relationship codes a target may carry.
    relationships: &'static [&'static str],
}

/// The editor page over `draft`, with the code systems and value sets its
/// fields pick from.
async fn editor_page(fhir: &FhirClient, version: FhirVersion, draft: Part<MapForm>) -> Page {
    let (systems, named) = tokio::join!(
        choices(fhir, version),
        fhir.published_names(version, VALUE_SET)
    );
    let systems = systems.map(|(_, choices)| {
        choices
            .into_iter()
            .map(|choice| Offered {
                url: choice.url,
                name: choice.name,
            })
            .collect::<Vec<_>>()
    });
    // NOTE: the value sets only fill the scope pickers; a root that cannot list them
    // leaves the canonical to be typed.
    let value_sets: Vec<Offered> = named.map_or_else(
        |_unlisted| Vec::new(),
        |named| {
            named
                .listed()
                .into_iter()
                .filter(|listed| !listed.url.is_empty())
                .map(|listed| Offered {
                    url: listed.url,
                    name: listed.label,
                })
                .collect()
        },
    );
    let spoken = dialect(version);
    inertia::render(
        "ConceptMaps/Edit",
        props! {
            draft => draft,
            systems => Part::of(systems),
            valueSets => value_sets,
            statuses => STATUSES,
            spelling => Spelling {
                relationships: spoken.relationships,
            },
        },
    )
}

/// `GET /concept-map/new`: the editor over a new draft with one empty
/// group.
///
/// # Errors
///
/// A `403` for a reader whose token cannot change a `ConceptMap`.
pub(crate) async fn create(
    state: Inject<ConsoleState>,
    Extension(held): Extension<Held>,
    Authenticated(operator): Authenticated<Operator>,
    request: Request,
) -> laravel::Result<Page> {
    let (fhir, version) = writer(&state, &held, &operator, ResourceType::ConceptMap, &request)?;
    let mut form = MapForm::of(&MapDraft::new());
    form.groups
        .push(crate::view::map_editor::GroupForm::empty());
    Ok(editor_page(&fhir, version, Part::Ready { value: form }).await)
}

/// `GET /concept-map/edit?id=`: the editor over a stored concept map.
///
/// # Errors
///
/// A `403` for a reader whose token cannot change a `ConceptMap`, and a `409`
/// for a concept map the server holds but does not manage through its REST
/// API.
pub(crate) async fn edit(
    state: Inject<ConsoleState>,
    Extension(held): Extension<Held>,
    Authenticated(operator): Authenticated<Operator>,
    Query(opened): Query<Opened>,
    request: Request,
) -> laravel::Result<Page> {
    let (fhir, version) = writer(&state, &held, &operator, ResourceType::ConceptMap, &request)?;
    let (form, problems) = match fhir.map_draft(version, &opened.id).await {
        Ok(draft) if !draft.managed() => return Err(laravel::abort(409)),
        Ok(draft) => {
            let form = MapForm::of(&draft);
            let problems = checked(&form, &draft, version).err();
            (Ok(form), problems)
        }
        Err(error) => (Err(error), None),
    };
    // What a save would refuse is said before anything is typed.
    let problems: BTreeMap<String, String> = problems
        .iter()
        .flat_map(InvalidInput::errors)
        .filter_map(|(field, codes)| Some((field.clone(), codes.first()?.clone())))
        .collect();
    Ok(editor_page(&fhir, version, Part::of(form))
        .await
        .with("problems", problems))
}

/// The draft `form` posted, checked for what a save of it as `version`
/// needs; each problem is named on the field it sits on.
fn checked(form: &MapForm, draft: &MapDraft, version: FhirVersion) -> Result<(), InvalidInput> {
    let mut errors = InvalidInput::new();
    if !STATUSES.contains(&draft.status.as_str()) {
        errors.add("status", "required");
    }
    for problem in draft.problems(version) {
        let (field, code) = form.place(&problem);
        errors.add(field, code);
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

/// `POST /concept-map`: creates the concept map the form holds.
///
/// # Errors
///
/// A `403` for a reader whose token cannot change a `ConceptMap`; a draft
/// that cannot be saved, or one the server refuses, goes back to the form
/// with the draft kept.
pub(crate) async fn store(
    state: Inject<ConsoleState>,
    Extension(held): Extension<Held>,
    Authenticated(operator): Authenticated<Operator>,
    request: Request,
) -> laravel::Result<Redirect> {
    let (fhir, version) = writer(&state, &held, &operator, ResourceType::ConceptMap, &request)?;
    let form: MapForm = request.validate().await?;
    let draft = form.over(MapDraft::new());
    checked(&form, &draft, version)?;
    let Ok(body) = draft.body(version) else {
        invalid!(save => "unwritten");
    };
    CONCEPT_MAPS.create(&fhir, version, &body).await
}

/// `PUT /concept-map`: saves the draft over the version it was opened on.
///
/// # Errors
///
/// A `403` for a reader whose token cannot change a `ConceptMap`; a refused
/// save goes back to the form with the draft kept and the refusal named:
/// `conflict` with the newer version after a `412`, `url` for a
/// canonical another resource has, else `save`
/// with the status the server answered.
pub(crate) async fn update(
    state: Inject<ConsoleState>,
    Extension(held): Extension<Held>,
    Authenticated(operator): Authenticated<Operator>,
    request: Request,
) -> laravel::Result<Redirect> {
    let (fhir, version) = writer(&state, &held, &operator, ResourceType::ConceptMap, &request)?;
    let form: MapForm = request.validate().await?;
    let (Some(id), Some(version_id)) = (form.id.as_deref(), form.version_id.as_deref()) else {
        invalid!(save => "unwritten");
    };
    let opened = match fhir.map_draft_version(version, id, version_id).await {
        Ok(opened) => opened,
        Err(error) => return save_refused(&error),
    };
    let draft = form.over(opened);
    checked(&form, &draft, version)?;
    let Ok(body) = draft.body(version) else {
        invalid!(save => "unwritten");
    };
    CONCEPT_MAPS
        .update(&fhir, version, &draft.id, &body, &draft.version_id)
        .await
}
