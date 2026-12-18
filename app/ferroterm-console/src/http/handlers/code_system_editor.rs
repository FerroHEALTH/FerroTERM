// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! `GET /code-system/edit?url=` and `PUT /code-system`: the editor of a
//! code system the server stores.
//!
//! The editor opens the stored `CodeSystem` as a draft
//! (`crate::authoring::code_system`). A save reads the version the draft was
//! opened on, writes the posted fields over it, so every element the form
//! does not draw travels back, and updates the resource with that version in
//! `If-Match` (<https://hl7.org/fhir/R4B/http.html#concurrency>). A `412`
//! answers that someone saved a newer version first: the reader goes back to
//! the form with the draft kept and the newer version named.

use axum::extract::{Extension, Query};
use ferrohealth_session::record::Held;
use http::StatusCode;
use laravel::container::Inject;
use laravel::http::Request;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::{Deserialize, Serialize};

use crate::app::STATUS;
use crate::auth::Operator;
use crate::authoring::code_system::{Concept, Declared, Draft, Lifecycle};
use crate::fhir::CODE_SYSTEM;
use crate::fhir::error::FhirError;
use crate::http::handlers::client;
use crate::preferences::Preferences;
use crate::state::ConsoleState;
use crate::view::Part;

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
    /// The lifecycle's `status` code.
    lifecycle: &'static str,
}

impl EditorDraft {
    /// The form of `draft`.
    fn of(draft: &Draft) -> Self {
        Self {
            id: draft.id.clone(),
            version_id: draft.version_id.clone(),
            url: draft.url.clone(),
            version: draft.version.clone(),
            title: draft.title.clone(),
            name: draft.name.clone(),
            status: draft.status.clone(),
            content: draft.content.clone(),
            case_sensitive: draft.case_sensitive,
            properties: draft
                .properties
                .iter()
                .map(|property| PropertyRow {
                    code: property.code.clone(),
                    kind: property.kind.clone(),
                })
                .collect(),
            concepts: draft
                .concepts
                .iter()
                .map(|concept| ConceptRow {
                    code: concept.code.clone(),
                    display: concept.display.clone(),
                    definition: concept.definition.clone(),
                    lifecycle: concept.lifecycle.status(),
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
    if !operator.abilities().edit_code_systems {
        return Err(laravel::abort(403));
    }
    let fhir = client(&state, &held);
    let version = Preferences::of(&request).fhir_version;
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
    /// The logical id of the stored resource.
    #[validate(required.message("id"))]
    id: String,
    /// The version the draft was opened on, which the update states in
    /// `If-Match`.
    #[validate(required.message("versionId"))]
    version_id: String,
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
    /// The lifecycle's `status` code.
    #[validate(required.message("lifecycle"))]
    lifecycle: String,
}

/// `PUT /code-system`: saves the draft over the version it was opened on.
///
/// # Errors
///
/// A `403` for a reader whose token cannot change a `CodeSystem`; a refused
/// save goes back to the form with the draft kept and the refusal named:
/// `conflict` with the newer version after a `412` or `409`, else `save`
/// with the status the server answered.
pub(crate) async fn update(
    state: Inject<ConsoleState>,
    Extension(held): Extension<Held>,
    Authenticated(operator): Authenticated<Operator>,
    request: Request,
) -> laravel::Result<Redirect> {
    if !operator.abilities().edit_code_systems {
        return Err(laravel::abort(403));
    }
    let fhir = client(&state, &held);
    let version = Preferences::of(&request).fhir_version;
    let input: CodeSystemInput = request.validate().await?;
    let opened = match fhir
        .authored_version(version, &input.id, &input.version_id)
        .await
    {
        Ok(opened) => opened,
        Err(error) => return refused(&error),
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
        Ok(_written) => Ok(Redirect::to(format!(
            "/code-system?{}",
            url::form_urlencoded::Serializer::new(String::new())
                .append_pair("url", draft.url.trim())
                .finish()
        ))
        .with(STATUS, "codeSystemSaved")),
        Err(error) => {
            if matches!(
                error.status(),
                Some(StatusCode::PRECONDITION_FAILED | StatusCode::CONFLICT)
            ) {
                // NOTE: the newer version only names what to reload; a read that fails leaves
                // the conflict unnamed, and the server still refused the save.
                let newer = fhir
                    .resource(version, CODE_SYSTEM, &draft.id)
                    .await
                    .ok()
                    .and_then(|stored| stored.stamp.version_id)
                    .unwrap_or_default();
                invalid!(conflict => newer);
            }
            refused(&error)
        }
    }
}

/// The form again with a save's refusal named by the status the server
/// answered, or `unreachable` when it did not answer.
fn refused(error: &FhirError) -> laravel::Result<Redirect> {
    let said = error.status().map_or_else(
        || String::from("unreachable"),
        |status| status.as_u16().to_string(),
    );
    invalid!(save => said);
}

/// The draft `input` posts, written over `opened`: a concept or property the
/// opened version held keeps what the form does not draw, its designations
/// and values, and a lifecycle that changed takes `today` as its date.
fn apply(input: CodeSystemInput, opened: &Draft, today: &str) -> Draft {
    let mut keys = opened.keys;
    let properties = input
        .properties
        .into_iter()
        .map(|property| Declared {
            key: keys.next(),
            uri: opened
                .properties
                .iter()
                .find(|held| held.code == property.code)
                .map_or_else(String::new, |held| held.uri.clone()),
            code: property.code,
            kind: property.kind,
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
    draft.case_sensitive = input.case_sensitive;
    draft.properties = properties;
    draft.concepts = concepts;
    draft.keys = keys;
    draft
}
