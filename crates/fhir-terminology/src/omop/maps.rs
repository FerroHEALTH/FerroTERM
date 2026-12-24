// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The implicit concept maps from OMOP to the vocabularies the site states a
//! FHIR system for: an OMOP concept of a vocabulary keeps that vocabulary's code
//! as its `concept_code` (<https://ohdsi.github.io/CommonDataModel/cdm54.html#concept>),
//! so it translates to that code, `equivalent`.
//!
//! The map is `https://fhir-terminology.ohdsi.org/ConceptMap/[vocabulary_concept_id]`,
//! the `originMap` the ecosystem's `translate-loinc-implicit` case names; it
//! is built from the loaded release alone (#1759). No HL7 page defines an
//! OMOP concept map: our own design, following the case.

use concept_graph::ordinal::Ordinal;

use super::{CONCEPT_CODE_KEY, OmopProvider, SYSTEM, StoredSystem, VOCABULARY_KEY};
use crate::provider::concept_map::{
    ConceptMapModel, Element, Group, MapSelection, Relationship, Target,
};
use crate::provider::{CodeSystemProvider, Concept, PropertyValue, error::ProviderError};

/// The prefix of an OMOP concept map.
const MAP_PREFIX: &str = "https://fhir-terminology.ohdsi.org/ConceptMap/";
/// The stored concept id of a concept's vocabulary.
pub(super) const VOCABULARY_CONCEPT_KEY: &str = "vocabulary-concept-id";
/// What a code outside the map's vocabulary translates to, in the words of
/// the ecosystem's `translate-loinc-implicit-bad` case.
const UNTRANSLATED: &str = "No translations found";

/// A system URI without its `|version`.
fn bare(system: &str) -> &str {
    system.split_once('|').map_or(system, |(url, _)| url)
}

/// The vocabulary and FHIR system an OMOP map URL names.
fn vocabulary_of<'a>(provider: &'a OmopProvider, url: &str) -> Option<(&'a str, &'a str)> {
    let concept_id = url.strip_prefix(MAP_PREFIX)?;
    let omop = provider.system();
    let (vocabulary, _) = omop
        .vocabulary_concepts
        .iter()
        .find(|(_, id)| id.as_str() == concept_id)?;
    Some((vocabulary, omop.systems.get(vocabulary)?))
}

/// The OMOP map from `source` to `target`, when `source` is OMOP and the
/// release holds a vocabulary the site states `target` for.
pub(super) fn urls(provider: &OmopProvider, source: &str, target: &str) -> Vec<String> {
    if bare(source) != SYSTEM {
        return Vec::new();
    }
    let omop = provider.system();
    omop.systems
        .iter()
        .filter(|(_, system)| *system == bare(target))
        .filter_map(|(vocabulary, _)| omop.vocabulary_concepts.get(vocabulary))
        .map(|concept_id| format!("{MAP_PREFIX}{concept_id}"))
        .collect()
}

/// The text of the stored property `name` of `concept`.
fn property(
    provider: &OmopProvider,
    concept: Concept,
    name: &str,
) -> Result<Option<String>, ProviderError> {
    let Some(properties) = provider.stored().stored_properties(concept)? else {
        return Ok(None);
    };
    Ok(properties
        .into_iter()
        .find(|p| p.code == name)
        .and_then(|p| p.value)
        .map(|value| PropertyValue::as_text(&value)))
}

/// The element of `ordinal`: its OMOP code to its code in the vocabulary.
fn element(provider: &OmopProvider, ordinal: u32) -> Result<Option<Element>, ProviderError> {
    let concept = Concept::new(ordinal);
    let (Some(code), Some(target)) = (
        provider.code_at(Ordinal::new(ordinal)).cloned(),
        property(provider, concept, CONCEPT_CODE_KEY)?,
    ) else {
        return Ok(None);
    };
    let display = <super::Omop as StoredSystem>::display(provider, concept, None)?;
    Ok(Some(Element {
        value_set: None,
        code: Some(code),
        display: None,
        no_map: false,
        comment: None,
        targets: vec![Target {
            value_set: None,
            code: Some(target),
            display,
            relationship: Relationship::Equivalent,
            comment: None,
            depends_on: Vec::new(),
            product: Vec::new(),
        }],
    }))
}

/// The ordinals of the vocabulary's concepts the selection asks for.
fn selected(
    provider: &OmopProvider,
    vocabulary: &str,
    selection: MapSelection<'_>,
) -> Result<Vec<u32>, ProviderError> {
    let Some(members) = provider.system().vocabularies.get(vocabulary) else {
        return Ok(Vec::new());
    };
    Ok(match selection {
        MapSelection::Whole => members.iter().collect(),
        MapSelection::Source(code) => provider
            .locate(code)?
            .map(|located| located.concept.index())
            .filter(|index| members.contains(*index))
            .into_iter()
            .collect(),
        MapSelection::Target(code) => {
            let mut out = Vec::new();
            for index in members {
                if property(provider, Concept::new(index), CONCEPT_CODE_KEY)?.as_deref()
                    == Some(code)
                {
                    out.push(index);
                }
            }
            out
        }
    })
}

/// The map `url` names, with the mappings `selection` asks for.
pub(super) fn concept_map(
    provider: &OmopProvider,
    url: &str,
    selection: MapSelection<'_>,
) -> Option<Result<ConceptMapModel, ProviderError>> {
    url.strip_prefix(MAP_PREFIX)?;
    let Some((vocabulary, system)) = vocabulary_of(provider, url) else {
        return Some(Err(ProviderError::UnknownImplicitConceptMap {
            url: url.to_owned(),
        }));
    };
    let elements = selected(provider, vocabulary, selection).and_then(|ordinals| {
        let mut out = Vec::with_capacity(ordinals.len());
        for ordinal in ordinals {
            out.extend(element(provider, ordinal)?);
        }
        Ok(out)
    });
    let elements = match elements {
        Ok(elements) => elements,
        Err(error) => return Some(Err(error)),
    };
    let version = provider.identity().version.clone();
    let mut map = ConceptMapModel::implicit(
        url,
        &version,
        format!("OMOP_to_{vocabulary}"),
        Group {
            source: Some(SYSTEM.to_owned()),
            source_version: Some(version.clone()),
            target: Some(system.to_owned()),
            target_version: None,
            elements,
            unmapped: None,
        },
    );
    map.title = Some(format!("OMOP concepts to their {vocabulary} codes"));
    Some(Ok(map))
}

/// Why the concept `code` translates to nothing whatever the target: nobody
/// stated the FHIR system of its vocabulary.
pub(super) fn unmapped(
    provider: &OmopProvider,
    code: &str,
) -> Result<Option<String>, ProviderError> {
    let Some(located) = provider.locate(code)? else {
        return Ok(None);
    };
    Ok(property(provider, located.concept, VOCABULARY_KEY)?
        .filter(|vocabulary| provider.system().unstated(vocabulary))
        .map(|vocabulary| {
            format!(
                "No FHIR code system was stated for the OMOP vocabulary '{vocabulary}' when it was loaded, so the concept {code} has no translation"
            )
        }))
}

/// Why `code` has no translation in the map `url`: nobody stated the system
/// of its vocabulary, or it is no concept of the map's.
pub(super) fn untranslated(
    provider: &OmopProvider,
    url: &str,
    code: &str,
) -> Result<Option<String>, ProviderError> {
    let Some((vocabulary, _)) = vocabulary_of(provider, url) else {
        return Ok(None);
    };
    if !selected(provider, vocabulary, MapSelection::Source(code))?.is_empty() {
        return Ok(None);
    }
    Ok(Some(
        unmapped(provider, code)?.unwrap_or_else(|| String::from(UNTRANSLATED)),
    ))
}
