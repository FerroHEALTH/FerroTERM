// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The concept maps one translation reads: the inline map, the stored or
//! implicit map `url` names, or the stored maps the scopes fit, with the
//! implicit maps between the source and target systems
//! (<https://hl7.org/fhir/R5/conceptmap-operation-translate.html>).

use std::sync::Arc;

use super::{Subject, TranslateInput};
use crate::operations::{OperationError, sources::Sources};
use crate::provider::CodeSystemProvider;
use crate::provider::concept_map::{ConceptMapModel, MapSelection};

/// A map to read for one subject, and the code system version behind it when
/// it is implicit.
pub(super) struct Candidate {
    pub(super) map: Arc<ConceptMapModel>,
    pub(super) implicit: Option<Arc<dyn CodeSystemProvider>>,
}

/// Where the maps of a translation come from.
pub(super) enum Candidates {
    /// Maps that stand whole whatever code is translated: the inline one, the
    /// stored one `url` names, or the stored maps the scopes fit.
    Stored(Vec<Arc<ConceptMapModel>>),
    /// The implicit map `url` names, built per code out of the system that
    /// defines it.
    Implicit(String),
}

/// The maps to consult: the inline one, the one `url` names, or every stored
/// map whose scopes fit `source` and `target`.
pub(super) fn candidate_maps(
    sources: &Sources<'_>,
    input: &TranslateInput,
) -> Result<Candidates, OperationError> {
    let url = input.url.as_deref();
    match (&input.inline_concept_map, url) {
        (Some(_), Some(_)) => Err(OperationError::Invalid(String::from(
            "provide either `url` or an inline `conceptMap`, not both",
        ))),
        (Some(inline), None) => Ok(Candidates::Stored(vec![Arc::new(
            inline
                .clone()
                .map_err(|e| OperationError::Invalid(e.to_string()))?,
        )])),
        (None, Some(url)) => {
            let version = input.concept_map_version.as_deref();
            match sources.concept_maps.resolve(url, version) {
                Some(map) => Ok(Candidates::Stored(vec![map])),
                // NOTE: a system may define concept maps by URI, the way SNOMED CT's
                // `?fhir_cm=[sctid]` names a map reference set
                // (<https://hl7.org/fhir/R4B/snomedct.html>).
                None => Ok(Candidates::Implicit(url.to_owned())),
            }
        }
        (None, None) => {
            let source = input.source.as_deref();
            let target = input.target.as_deref();
            Ok(Candidates::Stored(
                sources
                    .concept_maps
                    .iter()
                    .filter(|map| {
                        source.is_none_or(|s| map.source_scope.as_deref() == Some(s))
                            && target.is_none_or(|t| map.target_scope.as_deref() == Some(t))
                    })
                    .cloned()
                    .collect(),
            ))
        }
    }
}

/// The maps to read for `subject`.
///
/// An implicit map is built for the code under translation, so it carries the
/// mappings that answer this request and no others; a stored map is already
/// whole. Both give the same answer, and the implicit one costs the size of
/// that answer rather than the size of the reference set behind it.
pub(super) fn maps_for(
    sources: &Sources<'_>,
    candidates: &Candidates,
    input: &TranslateInput,
    subject: &Subject,
    reverse: bool,
) -> Result<Vec<Candidate>, OperationError> {
    let selection = if reverse {
        MapSelection::Target(&subject.code)
    } else {
        MapSelection::Source(&subject.code)
    };
    let url = match candidates {
        Candidates::Stored(maps) => {
            let mut maps: Vec<Candidate> = maps
                .iter()
                .map(|map| Candidate {
                    map: Arc::clone(map),
                    implicit: None,
                })
                .collect();
            // NOTE: a request that names no map has the server find the maps that fit
            // it (tx-ecosystem IG, requirements, $translate), the implicit ones its
            // code systems define between the source and the target system among them.
            if let (None, None, Some(target)) =
                (&input.url, &input.inline_concept_map, &input.target_system)
            {
                for url in sources
                    .registry
                    .implicit_concept_maps(&subject.system, target)?
                {
                    if let Some(found) = sources.registry.implicit_concept_map(&url, selection) {
                        let found = found?;
                        maps.push(Candidate {
                            map: Arc::new(found.map),
                            implicit: Some(found.provider),
                        });
                    }
                }
            }
            return Ok(maps);
        }
        Candidates::Implicit(url) => url,
    };
    match sources.registry.implicit_concept_map(url, selection) {
        Some(Ok(found)) => Ok(vec![Candidate {
            map: Arc::new(found.map),
            implicit: Some(found.provider),
        }]),
        Some(Err(source)) => Err(source.into()),
        None => Err(OperationError::UnknownConceptMap(
            match input.concept_map_version.as_deref() {
                Some(version) => format!("{url}|{version}"),
                None => url.clone(),
            },
        )),
    }
}
