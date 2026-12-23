// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! `GET /code-system/new`, `GET /code-system/edit?url=`, `POST /code-system`
//! and `PUT /code-system`: the editor of a code system the server stores.
//!
//! A new code system starts as an empty draft and is created by a `POST`
//! (<https://hl7.org/fhir/R4B/http.html#create>); a canonical the server
//! holds already is refused in the form.
//!
//! The editor opens the stored `CodeSystem` as a draft
//! (`crate::authoring::code_system`). A save reads the version the draft was
//! opened on, writes the posted fields over it, so every element the form
//! does not draw travels back, and updates the resource with that version in
//! `If-Match` (<https://hl7.org/fhir/R4B/http.html#concurrency>). A `412`
//! answers that someone saved a newer version first: the reader goes back to
//! the form with the draft kept and the newer version named.

use std::collections::BTreeMap;

use axum::extract::{Extension, Query};
use ferrohealth_session::record::Held;
use laravel::container::Inject;
use laravel::http::Request;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::{InvalidInput, invalid};
use serde::{Deserialize, Serialize};

use crate::app::STATUS;
use crate::auth::Operator;
use crate::authoring::code_system::{Concept, Declared, Draft, Lifecycle};
use crate::fhir::CODE_SYSTEM;
use crate::http::handlers::{save_refused, update_refused, writer};
use crate::state::ConsoleState;
use crate::view::Part;
use crate::view::history::ResourceType;

/// `?url=`: the canonical of the system the editor opens.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Opened {
    /// The system canonical.
    url: String,
}

/// The draft as the form draws it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct EditorDraft {
    /// The logical id.
    id: String,
    /// The version the draft was opened on.
    version_id: String,
    /// `CodeSystem.url`.
    url: String,
    /// `CodeSystem.version`.
    version: String,
    /// `CodeSystem.title`.
    title: String,
    /// `CodeSystem.name`.
    name: String,
    /// `CodeSystem.status`.
    status: String,
    /// `CodeSystem.content`.
    content: String,
    /// `CodeSystem.hierarchyMeaning`, empty where it states none.
    hierarchy_meaning: String,
    /// `CodeSystem.caseSensitive`.
    case_sensitive: bool,
    /// The properties the system declares, the lifecycle's own apart.
    properties: Vec<PropertyRow>,
    /// The concepts.
    concepts: Vec<ConceptRow>,
}

/// One declared property, as the form draws it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct PropertyRow {
    /// `property.code`.
    code: String,
    /// `property.type`.
    #[serde(rename = "type")]
    kind: String,
    /// `property.description`.
    description: String,
}

/// One concept, as the form draws it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ConceptRow {
    /// `concept.code`.
    code: String,
    /// `concept.display`.
    display: String,
    /// `concept.definition`.
    definition: String,
    /// The code of the concept it stands under, empty at the top.
    parent: String,
    /// The lifecycle's `status` code.
    lifecycle: &'static str,
    /// The `status` the concept has, where the lifecycle has no word for it.
    own_status: String,
}

impl EditorDraft {
    /// The form of `draft`.
    pub(crate) fn of(draft: &Draft) -> Self {
        Self {
            id: draft.id.clone(),
            version_id: draft.version_id.clone(),
            url: draft.url.clone(),
            version: draft.version.clone(),
            title: draft.title.clone(),
            name: draft.name.clone(),
            status: draft.status.clone(),
            content: draft.content.clone(),
            hierarchy_meaning: draft.hierarchy_meaning.clone(),
            case_sensitive: draft.case_sensitive,
            properties: draft
                .properties
                .iter()
                .map(|property| PropertyRow {
                    code: property.code.clone(),
                    kind: property.kind.clone(),
                    description: property.description.clone(),
                })
                .collect(),
            concepts: draft
                .concepts
                .iter()
                .map(|concept| ConceptRow {
                    code: concept.code.clone(),
                    display: concept.display.clone(),
                    definition: concept.definition.clone(),
                    parent: concept.parent.clone(),
                    lifecycle: concept.lifecycle.status(),
                    own_status: concept.own_status.clone(),
                })
                .collect(),
        }
    }
}

/// `GET /code-system/edit?url=`: the editor.
///
/// # Errors
///
/// A `403` for a reader whose token cannot change a `CodeSystem`, a `404`
/// when the root stores no `CodeSystem` of the canonical, and a `409` for one
/// the server holds but does not manage through its REST API.
pub(crate) async fn edit(
    state: Inject<ConsoleState>,
    Extension(held): Extension<Held>,
    Authenticated(operator): Authenticated<Operator>,
    Query(opened): Query<Opened>,
    request: Request,
) -> laravel::Result<Page> {
    let (fhir, version) = writer(&state, &held, &operator, ResourceType::CodeSystem, &request)?;
    let draft = match fhir.authored(version, &opened.url).await {
        Ok(Some(draft)) => draft,
        Ok(None) => return Err(laravel::abort(404)),
        Err(error) => {
            return Ok(editor_page(&opened.url, Part::of(Err(error))));
        }
    };
    if !draft.managed() {
        return Err(laravel::abort(409));
    }
    Ok(editor_page(
        &opened.url,
        Part::Ready {
            value: EditorDraft::of(&draft),
        },
    )
    .with("unfit", draft.unfit()))
}

/// `GET /code-system/new`: the editor over an empty draft.
///
/// # Errors
///
/// A `403` for a reader whose token cannot change a `CodeSystem`.
pub(crate) async fn create(
    state: Inject<ConsoleState>,
    Extension(held): Extension<Held>,
    Authenticated(operator): Authenticated<Operator>,
    request: Request,
) -> laravel::Result<Page> {
    writer(&state, &held, &operator, ResourceType::CodeSystem, &request)?;
    Ok(editor_page(
        "",
        Part::Ready {
            value: EditorDraft::of(&Draft::new()),
        },
    ))
}

/// The editor page.
fn editor_page(url: &str, draft: Part<EditorDraft>) -> Page {
    inertia::render(
        "CodeSystems/Edit",
        props! {
            url => url,
            draft => draft,
            lifecycles => ["active", "experimental", "deprecated", "retired"],
        },
    )
}

/// What a save posts: the draft as the reader left it.
#[laravel::input]
#[serde(rename_all = "camelCase")]
#[validate(authenticated)]
pub(crate) struct CodeSystemInput {
    /// The logical id of the stored resource, none for a new one.
    id: Option<String>,
    /// The version the draft was opened on, which the update states in
    /// `If-Match`; none for a new one.
    version_id: Option<String>,
    /// `CodeSystem.url`.
    #[validate(required.message("url"))]
    url: String,
    /// `CodeSystem.version`.
    version: Option<String>,
    /// `CodeSystem.title`.
    title: Option<String>,
    /// `CodeSystem.name`.
    name: Option<String>,
    /// `CodeSystem.status`.
    #[validate(required.message("status"))]
    status: String,
    /// `CodeSystem.content`.
    #[validate(required.message("content"))]
    content: String,
    /// `CodeSystem.hierarchyMeaning`.
    hierarchy_meaning: Option<String>,
    /// `CodeSystem.caseSensitive`.
    case_sensitive: bool,
    /// The declared properties.
    properties: Vec<PropertyInput>,
    /// The concepts.
    concepts: Vec<ConceptInput>,
}

/// One declared property a save posts.
#[laravel::input]
#[serde(rename_all = "camelCase")]
pub(crate) struct PropertyInput {
    /// `property.code`.
    #[validate(required.message("propertyCode"))]
    code: String,
    /// `property.type`.
    #[serde(rename = "type")]
    #[validate(required.message("propertyType"))]
    kind: String,
    /// `property.description`.
    description: Option<String>,
}

/// One concept a save posts.
#[laravel::input]
#[serde(rename_all = "camelCase")]
pub(crate) struct ConceptInput {
    /// `concept.code`.
    #[validate(required.message("conceptCode"))]
    code: String,
    /// `concept.display`.
    display: Option<String>,
    /// `concept.definition`.
    definition: Option<String>,
    /// The code of the concept it stands under, none at the top.
    parent: Option<String>,
    /// The lifecycle's `status` code.
    #[validate(required.message("lifecycle"))]
    lifecycle: String,
}

/// Refuses concepts a code system cannot hold: a code two of them name, since
/// it defines each code once (<https://hl7.org/fhir/R4B/codesystem.html>,
/// csd-1), a parent none of them is, and a concept that stands under itself.
pub(crate) fn placed(input: &CodeSystemInput) -> Result<(), InvalidInput> {
    let mut errors = InvalidInput::new();
    let mut parents: BTreeMap<&str, &str> = BTreeMap::new();
    for (position, concept) in input.concepts.iter().enumerate() {
        let parent = concept.parent.as_deref().unwrap_or_default().trim();
        if parents.insert(concept.code.trim(), parent).is_some() {
            errors.add(format!("concepts.{position}.code"), "twice");
        }
    }
    for (position, concept) in input.concepts.iter().enumerate() {
        let code = concept.code.trim();
        let mut above = parents.get(code).copied().unwrap_or_default();
        if !above.is_empty() && !parents.contains_key(above) {
            errors.add(format!("concepts.{position}.parent"), "unknown");
            continue;
        }
        let mut steps = 0_usize;
        while !above.is_empty() && above != code && steps <= parents.len() {
            above = parents.get(above).copied().unwrap_or_default();
            steps = steps.saturating_add(1);
        }
        if above == code {
            errors.add(format!("concepts.{position}.parent"), "circle");
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

/// Where a saved code system is shown.
fn saved(canonical: &str) -> Redirect {
    Redirect::to(format!(
        "/code-system?{}",
        url::form_urlencoded::Serializer::new(String::new())
            .append_pair("url", canonical.trim())
            .finish()
    ))
    .with(STATUS, "codeSystemSaved")
}

/// `POST /code-system`: creates the draft as a new code system.
///
/// # Errors
///
/// A `403` for a reader whose token cannot change a `CodeSystem`; a refused
/// save goes back to the form with the draft kept and the refusal named:
/// `url` for a canonical the server holds already, else `save` with the
/// status the server answered.
pub(crate) async fn store(
    state: Inject<ConsoleState>,
    Extension(held): Extension<Held>,
    Authenticated(operator): Authenticated<Operator>,
    request: Request,
) -> laravel::Result<Redirect> {
    let (fhir, version) = writer(&state, &held, &operator, ResourceType::CodeSystem, &request)?;
    let input: CodeSystemInput = request.validate().await?;
    placed(&input)?;
    let draft = apply(input, &Draft::new(), &laravel::time::today().to_string());
    let Ok(body) = draft.body(version) else {
        invalid!(save => "unwritten");
    };
    match fhir.create(version, CODE_SYSTEM, &body).await {
        Ok(_written) => Ok(saved(&draft.url)),
        Err(error) => save_refused(&error),
    }
}

/// `PUT /code-system`: saves the draft over the version it was opened on.
///
/// # Errors
///
/// A `403` for a reader whose token cannot change a `CodeSystem`; a refused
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
    let (fhir, version) = writer(&state, &held, &operator, ResourceType::CodeSystem, &request)?;
    let input: CodeSystemInput = request.validate().await?;
    placed(&input)?;
    let (Some(id), Some(version_id)) = (input.id.as_deref(), input.version_id.as_deref()) else {
        invalid!(save => "unwritten");
    };
    let opened = match fhir.authored_version(version, id, version_id).await {
        Ok(opened) => opened,
        Err(error) => return save_refused(&error),
    };
    let draft = apply(input, &opened, &laravel::time::today().to_string());
    let Ok(body) = draft.body(version) else {
        invalid!(save => "unwritten");
    };
    match fhir
        .update(
            version,
            CODE_SYSTEM,
            &draft.id,
            &body,
            Some(&draft.version_id),
        )
        .await
    {
        Ok(_written) => Ok(saved(&draft.url)),
        Err(error) => update_refused(&fhir, version, CODE_SYSTEM, &draft.id, &error).await,
    }
}

/// The draft `input` posts, written over `opened`: a concept or property the
/// opened version held keeps what the form does not draw, its designations
/// and values, and a lifecycle that changed takes `today` as its date.
pub(crate) fn apply(input: CodeSystemInput, opened: &Draft, today: &str) -> Draft {
    let mut keys = opened.keys;
    let mut turns = BTreeMap::new();
    let properties = input
        .properties
        .into_iter()
        .map(|property| {
            // A code declared more than once is told apart by its turn.
            let turn = turns.entry(property.code.clone()).or_insert(0_usize);
            let held = opened
                .properties
                .iter()
                .filter(|held| held.code == property.code)
                .nth(*turn);
            *turn = turn.saturating_add(1);
            Declared {
                key: keys.next(),
                uri: held.map_or_else(String::new, |held| held.uri.clone()),
                code: property.code,
                kind: property.kind,
                description: property.description.unwrap_or_default(),
            }
        })
        .collect();
    let concepts = input
        .concepts
        .into_iter()
        .map(|posted| {
            let held = opened.concepts.iter().find(|held| held.code == posted.code);
            let mut concept = held.cloned().unwrap_or_else(|| Concept {
                key: keys.next(),
                code: posted.code.clone(),
                ..Concept::default()
            });
            concept.display = posted.display.unwrap_or_default();
            concept.definition = posted.definition.unwrap_or_default();
            posted
                .parent
                .as_deref()
                .unwrap_or_default()
                .trim()
                .clone_into(&mut concept.parent);
            let on = match held {
                Some(held) if held.lifecycle.status() == posted.lifecycle => {
                    held.lifecycle.on().to_owned()
                }
                _ => today.to_owned(),
            };
            concept.lifecycle = Lifecycle::of(&posted.lifecycle, &on);
            concept
        })
        .collect();
    let mut draft = opened.clone();
    draft.url = input.url;
    draft.version = input.version.unwrap_or_default();
    draft.title = input.title.unwrap_or_default();
    draft.name = input.name.unwrap_or_default();
    draft.status = input.status;
    draft.content = input.content;
    draft.hierarchy_meaning = input.hierarchy_meaning.unwrap_or_default();
    draft.case_sensitive = input.case_sensitive;
    draft.properties = properties;
    draft.concepts = concepts;
    draft.keys = keys;
    draft
}
