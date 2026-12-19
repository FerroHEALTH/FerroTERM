// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The value set composer: `GET /value-set/new`, `GET /value-set/edit?id=`,
//! `POST /value-set`, `PUT /value-set` and `POST /value-set/preview`.
//!
//! The composer edits `ValueSet.compose` as clauses
//! (<https://hl7.org/fhir/R5/valueset.html#compositions>). A save rebuilds
//! the draft from the form over the version it was opened on, so every
//! element the form does not draw travels back, and a stored value set is
//! updated with that version in `If-Match`
//! (<https://hl7.org/fhir/R5/http.html#concurrency>); a new one is created
//! (<https://hl7.org/fhir/R5/http.html#create>). The preview expands the
//! unsaved draft inline, one page at a time, and names each clause that
//! breaks an invariant of `ValueSet.compose.include`.

use axum::extract::{Extension, Query};
use ferrohealth_session::record::Held;
use http::StatusCode;
use laravel::container::Inject;
use laravel::http::Request;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::{InvalidInput, invalid};
use serde::{Deserialize, Serialize};

use crate::app::STATUS;
use crate::auth::Operator;
use crate::fhir::compose::stored::StoredValueSet;
use crate::fhir::compose::{Draft, Preview, STATUSES};
use crate::fhir::error::FhirError;
use crate::fhir::version::FhirVersion;
use crate::fhir::{FhirClient, VALUE_SET};
use crate::http::handlers::client;
use crate::http::handlers::concepts::choices;
use crate::preferences::Preferences;
use crate::state::ConsoleState;
use crate::view::Part;
use crate::view::composer::{BrokenClause, ComposeSystem, ComposerForm, PreviewPage, broken};
use crate::view::concept::SystemChoice;

/// How many codes one page of the preview lists.
const PREVIEW_ROWS: i32 = 20;

/// `?system=&code=&display=`: a code a new value set starts with, from the
/// concept page's "Add to a value set".
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Seed {
    /// The code system.
    system: Option<String>,
    /// The code.
    code: Option<String>,
}

/// `?id=`: the value set the composer opens.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Opened {
    /// The logical id.
    id: String,
}

/// The answer the composer page draws from: the draft, the code systems
/// and the value sets a clause picks from.
async fn composer_page(fhir: &FhirClient, version: FhirVersion, draft: Part<ComposerForm>) -> Page {
    let (systems, named) = tokio::join!(
        choices(fhir, version),
        fhir.published_names(version, VALUE_SET)
    );
    let systems = systems.map(|(cards, choices)| ComposeSystem::of(&cards, &choices));
    // NOTE: the value sets only fill the picker of "Include a value set"; a root that
    // cannot list them leaves the canonical to be typed.
    let value_sets = named.map_or_else(|_unlisted| Vec::new(), |named| named.listed());
    let value_sets: Vec<Offered> = value_sets
        .into_iter()
        .filter(|listed| !listed.url.is_empty())
        .map(|listed| Offered {
            url: listed.url,
            name: listed.label,
        })
        .collect();
    inertia::render(
        "ValueSets/Compose",
        props! {
            draft => draft,
            systems => Part::of(systems),
            valueSets => value_sets,
            statuses => STATUSES,
        },
    )
}

/// One published value set a clause can draw in whole.
#[derive(Debug, Serialize)]
struct Offered {
    /// The canonical.
    url: String,
    /// The name a reader reads.
    name: String,
}

/// `GET /value-set/new`: the composer over a new draft.
///
/// # Errors
///
/// A `403` for a reader whose token cannot change a `ValueSet`.
pub(crate) async fn create(
    state: Inject<ConsoleState>,
    Extension(held): Extension<Held>,
    Authenticated(operator): Authenticated<Operator>,
    Query(seed): Query<Seed>,
    request: Request,
) -> laravel::Result<Page> {
    if !operator.abilities().edit_value_sets {
        return Err(laravel::abort(403));
    }
    let fhir = client(&state, &held);
    let version = Preferences::of(&request).fhir_version;
    let mut draft = Draft::new();
    if let (Some(system), Some(code)) = (seed.system, seed.code)
        && let Some(key) = draft.clause_keys(true).first().copied()
    {
        draft.add_concept(key, &code, "");
        if let Some(clause) = draft.clause_mut(key) {
            clause.system = system;
        }
    }
    Ok(composer_page(
        &fhir,
        version,
        Part::Ready {
            value: ComposerForm::of(&draft),
        },
    )
    .await)
}

/// `GET /value-set/edit?id=`: the composer over a stored value set.
///
/// # Errors
///
/// A `403` for a reader whose token cannot change a `ValueSet`, and a `409`
/// for a value set the server holds but does not manage through its REST
/// API.
pub(crate) async fn edit(
    state: Inject<ConsoleState>,
    Extension(held): Extension<Held>,
    Authenticated(operator): Authenticated<Operator>,
    Query(opened): Query<Opened>,
    request: Request,
) -> laravel::Result<Page> {
    if !operator.abilities().edit_value_sets {
        return Err(laravel::abort(403));
    }
    let fhir = client(&state, &held);
    let version = Preferences::of(&request).fhir_version;
    let draft = match fhir.value_set_stored(version, &opened.id).await {
        Ok((stored, _document)) if !stored.writable() => return Err(laravel::abort(409)),
        Ok((stored, document)) => Ok(ComposerForm::of(&stored.draft(&document))),
        Err(error) => Err(error),
    };
    Ok(composer_page(&fhir, version, Part::of(draft)).await)
}

/// The form's draft checked for what a save needs: a canonical, a status,
/// an include and no broken clause.
fn checked(draft: &Draft) -> Result<(), InvalidInput> {
    let mut errors = InvalidInput::new();
    if draft.url.is_empty() {
        errors.add("url", "required");
    }
    if !STATUSES.contains(&draft.status.as_str()) {
        errors.add("status", "required");
    }
    if draft.clause_keys(true).is_empty() {
        errors.add("clauses", "include");
    }
    for found in broken(draft) {
        errors.add(format!("clauses.{}", found.clause), found.constraint);
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

/// `POST /value-set`: creates the value set the form composes.
///
/// # Errors
///
/// A `403` for a reader whose token cannot change a `ValueSet`; a draft
/// that cannot be saved, or one the server refuses, goes back to the form
/// with the draft kept.
pub(crate) async fn store(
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
    let form: ComposerForm = request.validate().await?;
    let mut draft = form.over(Draft::new());
    draft.id = String::new();
    checked(&draft)?;
    let Ok(body) = draft.body(version) else {
        invalid!(save => "unwritten");
    };
    match fhir.create(version, VALUE_SET, &body).await {
        Ok(written) => {
            let id = written
                .resource
                .and_then(|stamp| stamp.id)
                .or_else(|| written.location.as_deref().and_then(created_id))
                .unwrap_or_default();
            Ok(saved(&id))
        }
        Err(error) => refused(&error),
    }
}

/// The logical id a create's `Location` names:
/// `[base]/ValueSet/[id]/_history/[vid]`
/// (<https://hl7.org/fhir/R5/http.html#create>).
fn created_id(location: &str) -> Option<String> {
    let path = location.split('?').next()?;
    let mut segments = path.rsplit('/');
    let mut previous = segments.next()?;
    for segment in segments {
        if segment == VALUE_SET {
            return Some(previous.to_owned()).filter(|id| !id.is_empty());
        }
        previous = segment;
    }
    None
}

/// The value set's page after a save, or the list when the server named no
/// id.
fn saved(id: &str) -> Redirect {
    let to = if id.is_empty() {
        String::from("/value-sets")
    } else {
        format!(
            "/value-set?{}",
            url::form_urlencoded::Serializer::new(String::new())
                .append_pair("id", id)
                .finish()
        )
    };
    Redirect::to(to).with(STATUS, "valueSetSaved")
}

/// `PUT /value-set`: saves the draft over the version it was opened on.
///
/// # Errors
///
/// A `403` for a reader whose token cannot change a `ValueSet`; a refused
/// save goes back to the form with the draft kept and the refusal named:
/// `conflict` with the newer version after a `412` or `409`, else `save`
/// with the status the server answered.
pub(crate) async fn update(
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
    let form: ComposerForm = request.validate().await?;
    let (Some(id), Some(version_id)) = (form.id.as_deref(), form.version_id.as_deref()) else {
        invalid!(save => "unwritten");
    };
    let opened = match opened_version(&fhir, version, id, version_id).await {
        Ok(opened) => opened,
        Err(error) => return refused(&error),
    };
    let draft = form.over(opened);
    checked(&draft)?;
    let Ok(body) = draft.body(version) else {
        invalid!(save => "unwritten");
    };
    match fhir
        .update(
            version,
            VALUE_SET,
            &draft.id,
            &body,
            Some(&draft.version_id),
        )
        .await
    {
        Ok(_written) => Ok(saved(&draft.id)),
        Err(error) => {
            if matches!(
                error.status(),
                Some(StatusCode::PRECONDITION_FAILED | StatusCode::CONFLICT)
            ) {
                // NOTE: the newer version only names what to reload; a read that fails leaves
                // the conflict unnamed, and the server still refused the save.
                let newer = fhir
                    .resource(version, VALUE_SET, &draft.id)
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

/// The draft of the version `version_id` of the stored value set `id`, as
/// the server holds it (<https://hl7.org/fhir/R5/http.html#vread>).
async fn opened_version(
    fhir: &FhirClient,
    version: FhirVersion,
    id: &str,
    version_id: &str,
) -> Result<Draft, FhirError> {
    let url = fhir.version_read_url(version, VALUE_SET, id, version_id);
    let stored = fhir
        .version_read(version, VALUE_SET, id, version_id)
        .await?;
    let read: StoredValueSet = version
        .decode(&stored.document.to_string())
        .map_err(|error| FhirError::undecoded(&url, version, &error))?;
    Ok(read.draft(&stored.document))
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

/// `?offset=`: the page of the preview asked for.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct PreviewAsk {
    /// Where the page starts.
    offset: u32,
}

/// What one run of the preview answers.
#[derive(Debug, Serialize)]
pub(crate) struct Previewed {
    /// The clauses that break an invariant; none when the draft can be
    /// expanded.
    broken: Vec<BrokenClause>,
    /// The page the server expanded, absent while a clause is broken.
    expansion: Option<Part<PreviewPage>>,
}

/// `POST /value-set/preview?offset=`: one page of what the unsaved draft
/// selects.
///
/// # Errors
///
/// A `403` for a reader whose token cannot change a `ValueSet`.
pub(crate) async fn preview(
    state: Inject<ConsoleState>,
    Extension(held): Extension<Held>,
    Authenticated(operator): Authenticated<Operator>,
    Query(ask): Query<PreviewAsk>,
    request: Request,
) -> laravel::Result<Json<Previewed>> {
    if !operator.abilities().edit_value_sets {
        return Err(laravel::abort(403));
    }
    let fhir = client(&state, &held);
    let version = Preferences::of(&request).fhir_version;
    let form: ComposerForm = request.validate().await?;
    let draft = form.over(Draft::new());
    let found = broken(&draft);
    if !found.is_empty() || draft.clause_keys(true).is_empty() {
        return Ok(Json(Previewed {
            broken: found,
            expansion: None,
        }));
    }
    let page = Preview {
        filter: None,
        count: PREVIEW_ROWS,
        offset: i32::try_from(ask.offset).unwrap_or(i32::MAX),
    };
    let (expanded, systems) = tokio::join!(
        fhir.preview_compose(version, &draft, &page),
        choices(&fhir, version)
    );
    // NOTE: the code system names only label the rows; a root that cannot list its
    // systems leaves each one named by its canonical.
    let names: Vec<SystemChoice> = systems.map_or_else(|_unnamed| Vec::new(), |(_, named)| named);
    Ok(Json(Previewed {
        broken: found,
        expansion: Some(Part::of(expanded.map(|expanded| {
            PreviewPage::of(expanded.expansion(), ask.offset, &names)
        }))),
    }))
}

#[cfg(test)]
mod tests {
    use super::created_id;

    #[test]
    fn a_create_s_location_names_the_new_id() {
        assert_eq!(
            Some(String::from("abc")),
            created_id("https://tx.example/r4b/ValueSet/abc/_history/1")
        );
        assert_eq!(
            Some(String::from("abc")),
            created_id("https://tx.example/r4b/ValueSet/abc")
        );
        assert_eq!(None, created_id("https://tx.example/r4b/CodeSystem/abc"));
    }
}
