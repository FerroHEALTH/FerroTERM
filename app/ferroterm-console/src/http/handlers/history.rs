// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! `GET /history`, `GET /history/resource?type=&id=&at=` and
//! `POST /history/restore`: every revision written to the stored
//! resources, one resource's versions compared, and a restore.
//!
//! The list reads the type-level `_history` of each type the root declares
//! `history-type` for; one resource reads its instance history, or its
//! versions one `vread` at a time where the root declares only that
//! (<https://hl7.org/fhir/R5/http.html#history>,
//! `crate::authoring::history`). A restore sends the chosen version back
//! whole as an update stating the current version in `If-Match`
//! (<https://hl7.org/fhir/R5/http.html#concurrency>).

use axum::extract::{Extension, Query};
use ferrohealth_session::record::Held;
use http::StatusCode;
use laravel::container::Inject;
use laravel::http::Request;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Deserialize;

use crate::app::STATUS;
use crate::auth::{Abilities, Operator};
use crate::authoring::history::{Subject, Support, open, restore};
use crate::fhir::error::FhirError;
use crate::http::handlers::client;
use crate::preferences::Preferences;
use crate::state::ConsoleState;
use crate::view::Part;
use crate::view::history::{Filters, ResourceHistory, ResourceType, RevisionRow};
use crate::view::listing::{Ask, Window};

/// `GET /history`: every revision of every stored resource, newest first.
pub(crate) async fn index(
    state: Inject<ConsoleState>,
    Extension(held): Extension<Held>,
    Query(ask): Query<Ask>,
    Query(filters): Query<Filters>,
    request: Request,
) -> Page {
    let fhir = client(&state, &held);
    let version = Preferences::of(&request).fhir_version;
    let read = async {
        let statement = fhir.capability_statement(version).await?;
        let mut rows = Vec::new();
        for resource_type in ResourceType::ALL {
            if !statement.declares_interaction(resource_type.name(), "history-type") {
                continue;
            }
            let history = fhir.type_history(version, resource_type.name()).await?;
            rows.extend(RevisionRow::rows(resource_type, &history));
        }
        Ok::<_, FhirError>(rows)
    };
    let rows = read.await.map(|mut rows| {
        rows.sort_by(|left, right| right.when.cmp(&left.when));
        let rows = rows
            .into_iter()
            .filter(|row| {
                row.passes(&filters) && ask.matches(&[row.name.as_str(), row.id.as_str()])
            })
            .collect();
        Window::of(rows, &ask, RevisionRow::order)
    });
    inertia::render(
        "History/Index",
        props! {
            revisions => Part::of(rows),
            resourceType => &filters.resource_type,
            interaction => &filters.interaction,
        },
    )
}

/// `?type=&id=&at=`: the resource a page shows and the version compared.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Shown {
    /// The resource type.
    #[serde(rename = "type")]
    resource_type: ResourceType,
    /// The logical id.
    id: String,
    /// The version compared with the current one.
    #[serde(default)]
    at: Option<String>,
}

/// Whether `abilities` may change a resource of `resource_type`.
const fn may_change(abilities: Abilities, resource_type: ResourceType) -> bool {
    match resource_type {
        ResourceType::CodeSystem => abilities.edit_code_systems,
        ResourceType::ValueSet => abilities.edit_value_sets,
        ResourceType::ConceptMap => abilities.edit_concept_maps,
    }
}

/// `GET /history/resource?type=&id=&at=`: one resource's versions.
pub(crate) async fn show(
    state: Inject<ConsoleState>,
    Extension(held): Extension<Held>,
    Query(shown): Query<Shown>,
    request: Request,
) -> Page {
    let fhir = client(&state, &held);
    let version = Preferences::of(&request).fhir_version;
    let read = async {
        let statement = fhir.capability_statement(version).await?;
        let support = Support::of(&statement, shown.resource_type.name());
        let subject = Subject {
            resource_type: shown.resource_type.name().to_owned(),
            id: shown.id.clone(),
        };
        let opened = open(&fhir, version, support, subject).await?;
        Ok::<_, FhirError>(ResourceHistory::of(
            shown.resource_type,
            &opened,
            shown.at.as_deref(),
        ))
    };
    inertia::render(
        "History/Show",
        props! {
            resourceType => shown.resource_type,
            id => &shown.id,
            history => Part::of(read.await),
        },
    )
}

/// `POST /history/restore`: what a restore posts.
#[laravel::input]
#[serde(rename_all = "camelCase")]
#[validate(authenticated)]
pub(crate) struct RestoreInput {
    /// The resource type.
    #[serde(rename = "type")]
    resource_type: ResourceType,
    /// The logical id.
    #[validate(required.message("id"))]
    id: String,
    /// The version put back.
    #[validate(required.message("at"))]
    at: String,
    /// The version the resource is at now, stated in `If-Match`.
    #[validate(required.message("current"))]
    current: String,
}

/// `POST /history/restore`: puts the chosen version back as the current
/// one.
///
/// # Errors
///
/// A `403` for a reader whose token cannot change the resource's type; a
/// refused restore goes back to the page with `conflict` after a `412` or
/// `409`, else `restore` with the status the server answered.
pub(crate) async fn store(
    state: Inject<ConsoleState>,
    Extension(held): Extension<Held>,
    Authenticated(operator): Authenticated<Operator>,
    request: Request,
) -> laravel::Result<Redirect> {
    let fhir = client(&state, &held);
    let version = Preferences::of(&request).fhir_version;
    let input: RestoreInput = request.validate().await?;
    if !may_change(operator.abilities(), input.resource_type) {
        return Err(laravel::abort(403));
    }
    let name = input.resource_type.name();
    let chosen = match fhir.version_read(version, name, &input.id, &input.at).await {
        Ok(chosen) => chosen,
        Err(error) => return refused(&error),
    };
    let restored = restore(&chosen.document, &input.id, &input.current);
    match fhir
        .update(
            version,
            name,
            &input.id,
            &restored.body,
            Some(&restored.version_id),
        )
        .await
    {
        Ok(_written) => Ok(Redirect::to(format!(
            "/history/resource?{}",
            url::form_urlencoded::Serializer::new(String::new())
                .append_pair("type", name)
                .append_pair("id", &input.id)
                .finish()
        ))
        .with(STATUS, "restored")),
        Err(error)
            if matches!(
                error.status(),
                Some(StatusCode::PRECONDITION_FAILED | StatusCode::CONFLICT)
            ) =>
        {
            invalid!(conflict => "conflict");
        }
        Err(error) => refused(&error),
    }
}

/// The page again with a restore's refusal named by the status the server
/// answered, or `unreachable` when it did not answer.
fn refused(error: &FhirError) -> laravel::Result<Redirect> {
    let said = error.status().map_or_else(
        || String::from("unreachable"),
        |status| status.as_u16().to_string(),
    );
    invalid!(restore => said);
}
