// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The handlers of the console's pages, one module per area.
//!
//! A handler reads what its page shows from the terminology server, through
//! the reader's own [`FhirClient`], and answers an Inertia page whose props
//! are the typed view models of [`crate::view`]. A read that fails becomes
//! that part's failure, never an empty value.

pub(crate) mod audit;
pub(crate) mod auth;
pub(crate) mod code_system_editor;
pub(crate) mod code_systems;
pub(crate) mod concept_map_editor;
pub(crate) mod concept_maps;
pub(crate) mod concepts;
pub(crate) mod help;
pub(crate) mod hierarchy;
pub(crate) mod history;
pub(crate) mod operations;
pub(crate) mod overview;
pub(crate) mod preferences;
pub(crate) mod releases;
pub(crate) mod server;
pub(crate) mod settings;
pub(crate) mod sync_runs;
pub(crate) mod usage;
pub(crate) mod value_set_editor;
pub(crate) mod value_sets;

use ferrohealth_session::record::Held;

use laravel::http::Request;
use laravel::prelude::Redirect;
use laravel::validation::invalid;

use crate::app::STATUS;
use crate::auth::{Abilities, Operator};
use crate::fhir::FhirClient;
use crate::fhir::error::FhirError;
use crate::fhir::version::FhirVersion;
use crate::preferences::Preferences;
use crate::state::ConsoleState;
use crate::upstream::Upstream;
use crate::view::Failure;
use crate::view::history::ResourceType;
use http::StatusCode;

/// The FHIR client of the reader whose request holds `held`: their token
/// rides every request, and a visitor's carries none.
#[must_use]
pub(crate) fn client(state: &ConsoleState, held: &Held) -> FhirClient {
    FhirClient::new(state.settings().ferroterm.shown_root())
        .with_upstream(Upstream::of(state, held))
}

/// The FHIR client and the FHIR version a write of `request` goes through,
/// for an `operator` whose token may change a `resource_type`.
///
/// # Errors
///
/// A `403` for an operator whose token cannot make the write.
pub(crate) fn writer(
    state: &ConsoleState,
    held: &Held,
    operator: &Operator,
    resource_type: ResourceType,
    request: &Request,
) -> laravel::Result<(FhirClient, FhirVersion)> {
    if !may_change(operator.abilities(), resource_type) {
        return Err(laravel::abort(403));
    }
    Ok((client(state, held), Preferences::of(request).fhir_version))
}

/// How a form names a write the server refused: the status it answered, or
/// `unreachable` when it did not answer.
pub(crate) fn refusal(error: &FhirError) -> String {
    error.status().map_or_else(
        || String::from("unreachable"),
        |status| status.as_u16().to_string(),
    )
}

/// Whether `error` says that another resource of the type has the canonical and
/// the version of this one, which the server answers `409` with the issue
/// `duplicate` (<https://hl7.org/fhir/R5/valueset-issue-type.html>).
fn is_duplicate(error: &FhirError) -> bool {
    error.status() == Some(StatusCode::CONFLICT)
        && Failure::of(error)
            .issues
            .iter()
            .any(|issue| issue.code == "duplicate")
}

/// The form again with a save's refusal: a canonical another resource has on
/// its own field, else [`refusal`].
///
/// # Errors
///
/// Always: the refusal, as the form's `url` or `save` error.
pub(crate) fn save_refused(error: &FhirError) -> laravel::Result<Redirect> {
    if is_duplicate(error) {
        invalid!(url => "taken");
    }
    invalid!(save => refusal(error));
}

/// The form again after the server refused an update of the stored
/// `resource_type` `id`: `conflict` with the newer version after a `412`
/// (<https://hl7.org/fhir/R5/http.html#concurrency>), else the save's
/// refusal.
///
/// # Errors
///
/// Always: the refusal, as the form's `conflict`, `url` or `save` error.
pub(crate) async fn update_refused(
    fhir: &FhirClient,
    version: FhirVersion,
    resource_type: &str,
    id: &str,
    error: &FhirError,
) -> laravel::Result<Redirect> {
    if error.status() == Some(StatusCode::PRECONDITION_FAILED) {
        // NOTE: the newer version only names what to reload; a read that fails leaves
        // the conflict unnamed, and the server still refused the save.
        let newer = fhir
            .resource(version, resource_type, id)
            .await
            .ok()
            .and_then(|stored| stored.stamp.version_id)
            .unwrap_or_default();
        invalid!(conflict => newer);
    }
    save_refused(error)
}

/// The logical id a create's `Location` names:
/// `[base]/[type]/[id]/_history/[vid]`
/// (<https://hl7.org/fhir/R5/http.html#create>).
pub(crate) fn created_id(location: &str, resource_type: &str) -> Option<String> {
    let path = location.split('?').next()?;
    let mut segments = path.rsplit('/');
    let mut previous = segments.next()?;
    for segment in segments {
        if segment == resource_type {
            return Some(previous.to_owned()).filter(|id| !id.is_empty());
        }
        previous = segment;
    }
    None
}

/// Whether a reader with `abilities` may change a `resource_type`.
pub(crate) const fn may_change(abilities: Abilities, resource_type: ResourceType) -> bool {
    match resource_type {
        ResourceType::CodeSystem => abilities.edit_code_systems,
        ResourceType::ValueSet => abilities.edit_value_sets,
        ResourceType::ConceptMap => abilities.edit_concept_maps,
    }
}

/// A resource type the editors write by its logical id, with the pages a
/// save goes to.
#[derive(Debug)]
pub(crate) struct Editable {
    /// The FHIR resource type.
    pub(crate) resource_type: &'static str,
    /// The list a save goes to when the server named no id.
    pub(crate) list: &'static str,
    /// The page a save goes to, `page?id=`.
    pub(crate) page: &'static str,
    /// The notice a save flashes.
    pub(crate) notice: &'static str,
}

impl Editable {
    /// The page of the resource `id` after a save, with the notice flashed;
    /// the list when the server named no id.
    fn saved(&self, id: &str) -> Redirect {
        let to = if id.is_empty() {
            self.list.to_owned()
        } else {
            format!(
                "{}?{}",
                self.page,
                url::form_urlencoded::Serializer::new(String::new())
                    .append_pair("id", id)
                    .finish()
            )
        };
        Redirect::to(to).with(STATUS, self.notice)
    }

    /// Creates `body` and goes to the new resource's page.
    ///
    /// # Errors
    ///
    /// A refused create goes back to the form with the draft kept and the
    /// refusal named as `save`.
    pub(crate) async fn create(
        &self,
        fhir: &FhirClient,
        version: FhirVersion,
        body: &str,
    ) -> laravel::Result<Redirect> {
        match fhir.create(version, self.resource_type, body).await {
            Ok(written) => {
                let id = written
                    .resource
                    .and_then(|stamp| stamp.id)
                    .or_else(|| {
                        written
                            .location
                            .as_deref()
                            .and_then(|location| created_id(location, self.resource_type))
                    })
                    .unwrap_or_default();
                Ok(self.saved(&id))
            }
            Err(error) => save_refused(&error),
        }
    }

    /// Saves `body` as the resource `id` over its version `version_id` and
    /// goes to its page.
    ///
    /// # Errors
    ///
    /// A refused save goes back to the form with the draft kept, named as
    /// [`update_refused`] names it.
    pub(crate) async fn update(
        &self,
        fhir: &FhirClient,
        version: FhirVersion,
        id: &str,
        body: &str,
        version_id: &str,
    ) -> laravel::Result<Redirect> {
        match fhir
            .update(version, self.resource_type, id, body, Some(version_id))
            .await
        {
            Ok(_written) => Ok(self.saved(id)),
            Err(error) => update_refused(fhir, version, self.resource_type, id, &error).await,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::created_id;

    #[test]
    fn a_create_s_location_names_the_new_id() {
        assert_eq!(
            Some(String::from("abc")),
            created_id("https://tx.example/r4b/ValueSet/abc/_history/1", "ValueSet")
        );
        assert_eq!(
            Some(String::from("abc")),
            created_id("https://tx.example/r4b/ValueSet/abc", "ValueSet")
        );
        assert_eq!(
            None,
            created_id("https://tx.example/r4b/CodeSystem/abc", "ValueSet")
        );
    }
}
