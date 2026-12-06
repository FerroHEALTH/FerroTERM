// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! Request-scoped resources: `tx-resource` parameters and `$cache-control`.
//!
//! The terminology ecosystem's runner never uploads its setup resources: it
//! sends them as `tx-resource` parameters on every operation, or front-loads
//! them once with `$cache-control?mode=start` and names the returned cache
//! with the `X-Cache-Id` header
//! (<https://build.fhir.org/ig/HL7/fhir-tx-ecosystem-ig/requirements.html>).
//! A request's resources form a [`Scope`]: the loaded registry and value set
//! store with those resources layered on top, for that request only. Each
//! served version converts its own generated resources to the models held
//! here, so a cache started on one version serves every version.

use std::sync::Arc;

use fhir_terminology::operations::{OperationError, sources::Sources};
use fhir_terminology::provider::declaration::ContentMode;
use fhir_terminology::registry::Registry;
use fhir_terminology::standalone_icf;
use fhir_terminology::supplement::Supplement;
use fhir_terminology::valueset::store::ValueSetStore;
use http::{HeaderMap, StatusCode};

use crate::artefact::{Loaded, TX_RESOURCE, Unusable};
use crate::outcome::Failure;
use crate::state::AppState;
use crate::state::layer::Layer;

/// The ecosystem runner's profile parameter naming the expansion identifier
/// to use; not declared by any version, peeled off with the resources.
pub const UUID: &str = "uuid";
/// The header that names a cache started with `$cache-control`.
pub const CACHE_ID_HEADER: &str = "X-Cache-Id";

/// The registry, value set store, and concept map store one request sees.
#[derive(Debug)]
pub struct Scope {
    /// The layer the request started with: the loaded state and the persisted
    /// client resources.
    served: Arc<Layer>,
    /// The same layer with the request's own resources over it, when it sent
    /// any.
    layered: Option<Layer>,
    /// The supplied resources the server cannot use.
    unusable: Vec<Unusable>,
}

impl Scope {
    /// The layer the surface of `fhir_version` serves, unchanged.
    #[must_use]
    pub fn base(state: &AppState, fhir_version: &str) -> Self {
        Self {
            served: state.served_layer(fhir_version),
            layered: None,
            unusable: Vec::new(),
        }
    }

    /// The loaded registry and stores with `resources` layered on top.
    ///
    /// A resource with the url and version of a loaded one replaces it for
    /// this request; a `CodeSystem` supplement is kept for the request to name.
    ///
    /// # Errors
    ///
    /// A `CodeSystem` the engine cannot serve is a 400, and so is a supplement
    /// that names no code system. A supplement whose target this request cannot
    /// resolve is left out, so a request that names it is refused as naming an
    /// unknown supplement.
    pub fn layered(
        state: &AppState,
        fhir_version: &str,
        resources: &[Loaded],
    ) -> Result<Self, Failure> {
        if resources.is_empty() {
            return Ok(Self::base(state, fhir_version));
        }
        let served = state.served_layer(fhir_version);
        let mut registry = served.registry().clone();
        let mut value_sets = served.value_sets().clone();
        let mut concept_maps = served.concept_maps().clone();
        let mut supplements = Vec::new();
        let mut unusable = Vec::new();
        for resource in resources {
            match resource {
                Loaded::Unusable(held) => unusable.push(held.clone()),
                // NOTE: a `Provenance` or `NamingSystem` changes no answer of a
                // terminology operation, so a request's scope holds nothing of it.
                Loaded::Record => {}
                Loaded::CodeSystem(model) => {
                    if model.content == ContentMode::Supplement {
                        supplements.push(model);
                        continue;
                    }
                    let provider = standalone_icf::serve(model.clone()).map_err(|e| {
                        Failure::new(
                            StatusCode::BAD_REQUEST,
                            "invalid",
                            format!("a `{TX_RESOURCE}` cannot be served: {e}"),
                        )
                    })?;
                    registry.register_or_replace(provider);
                }
                Loaded::ValueSet(model) => value_sets.replace(model.clone()),
                Loaded::ConceptMap(model) => concept_maps.replace(model.clone()),
            }
        }
        for model in supplements {
            let Some(target) = &model.supplements else {
                return Err(Failure::new(
                    StatusCode::BAD_REQUEST,
                    "invalid",
                    format!(
                        "the supplement `{}` names no code system to supplement",
                        model.url
                    ),
                ));
            };
            let (url, version) = match target.split_once('|') {
                Some((url, version)) => (url, Some(version)),
                None => (target.as_str(), None),
            };
            // NOTE: a supplement applies only to the code system version it names
            // (<https://hl7.org/fhir/uv/tx-ecosystem/requirements.html>), so one for a
            // version this request cannot resolve applies to nothing, and naming it fails.
            if registry.resolve(url, version).is_err() {
                continue;
            }
            // NOTE: a supplied supplement that is not global is dormant like a loaded one: a
            // request applies it in `useSupplement` or the value set's `valueset-supplement`
            // (<https://hl7.org/fhir/uv/tx-ecosystem/requirements.html>, CodeSystem supplements).
            registry.register_supplement(target.clone(), Supplement::from_code_system(model));
        }
        Ok(Self {
            served,
            layered: Some(Layer::of(registry, value_sets, concept_maps)),
            unusable,
        })
    }

    /// The failure `error` really names: the recorded one when it is the
    /// not-found for a supplied resource the server could not use, and the
    /// operation's own otherwise.
    #[must_use]
    pub fn refused(&self, error: OperationError) -> Failure {
        let named = match &error {
            OperationError::UnknownValueSet(url)
            | OperationError::UnknownImport(url)
            | OperationError::UnknownSystem(url)
            | OperationError::UnknownConceptMap(url) => url.as_str(),
            OperationError::UnknownSupplement(unknown) => unknown.0.as_str(),
            _ => return Failure::from(error),
        };
        self.unusable(named).unwrap_or_else(|| Failure::from(error))
    }

    /// Why the supplied resource `canonical` names cannot be used, when the
    /// request supplied one the server could not use; a version after `|` is
    /// ignored.
    #[must_use]
    pub fn unusable(&self, canonical: &str) -> Option<Failure> {
        let named = canonical.split('|').next().unwrap_or(canonical);
        self.unusable
            .iter()
            .find(|held| held.url.as_deref() == Some(named))
            .map(|held| held.failure.clone())
    }

    /// The layer this request resolves in.
    fn view(&self) -> &Layer {
        self.layered.as_ref().unwrap_or(&self.served)
    }

    /// The registry this request resolves systems in.
    #[must_use]
    pub fn registry(&self) -> &Registry {
        self.view().registry()
    }

    /// The value sets this request resolves.
    #[must_use]
    pub fn value_sets(&self) -> &ValueSetStore {
        self.view().value_sets()
    }

    /// The engine's view of this scope.
    #[must_use]
    pub fn sources(&self) -> Sources<'_> {
        self.view().sources()
    }
}

/// The scope of one request: the named cache's resources, then the request's
/// own, over the loaded state.
///
/// # Errors
///
/// A malformed or unknown `X-Cache-Id`, or a resource that cannot be layered.
pub fn scope_of(
    state: &AppState,
    fhir_version: &str,
    headers: &HeaderMap,
    mut resources: Vec<Loaded>,
) -> Result<Scope, Failure> {
    if let Some(id) = cache_id(headers)? {
        let cached = state.caches().get(&id)?;
        let mut all = Vec::with_capacity(cached.len() + resources.len());
        all.extend(cached.iter().cloned());
        all.append(&mut resources);
        resources = all;
    }
    Scope::layered(state, fhir_version, &resources)
}

/// The cache the request names, if any.
///
/// # Errors
///
/// More than one `X-Cache-Id`, or one that is not text.
pub fn cache_id(headers: &HeaderMap) -> Result<Option<String>, Failure> {
    let mut values = headers.get_all(CACHE_ID_HEADER).iter();
    let Some(first) = values.next() else {
        return Ok(None);
    };
    if values.next().is_some() {
        return Err(Failure::new(
            StatusCode::BAD_REQUEST,
            "invalid",
            format!("the request carries more than one `{CACHE_ID_HEADER}`"),
        ));
    }
    // The failure names the header; the header crate's error adds nothing to it.
    let Ok(id) = first.to_str() else {
        return Err(Failure::new(
            StatusCode::BAD_REQUEST,
            "invalid",
            format!("`{CACHE_ID_HEADER}` is not text"),
        ));
    };
    Ok(Some(id.to_owned()))
}
