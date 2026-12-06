// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The maps a LOINC release publishes, served as implicit concept maps.
//!
//! `http://loinc.org/cm/sct` comes from the SNOMED CT rows of
//! `PartRelatedCodeMapping.csv` (Part to SNOMED CT) and the answers' SNOMED CT
//! codes of `AnswerList.csv` (answer to SNOMED CT), both used either way, and
//! `http://loinc.org/cm/mdc` from the LOINC/IEEE Medical Device Code Mapping
//! Table (term to IEEE 11073-10101).
//!
//! No FHIR or HL7 publication defines either URL. The tx-ecosystem test cases
//! name them, and the IG's `$translate` section says "where they disagree, the
//! tests are right"; the URLs, the map names and the reverse group are our own
//! design. The equivalences are the release's own, which `PartFileReadMe.txt`
//! says are "based on the HL7 FHIR `ConceptMap` model".

use std::path::{Path, PathBuf};

use serde::Deserialize;

use super::{LoincProvider, SYSTEM};
use crate::provider::concept_map::{
    ConceptMapModel, Element, Group, MapSelection, Relationship, Target,
};
use crate::provider::{CodeSystemProvider, Concept, error::ProviderError};
use crate::stored::storage;

/// The side file `ferroterm-build --loinc` writes beside the store.
pub(super) const MAPS_FILE: &str = "maps.json";
/// The Part to SNOMED CT map.
pub const SCT_MAP: &str = "http://loinc.org/cm/sct";
/// The term to IEEE 11073-10101 map.
pub const MDC_MAP: &str = "http://loinc.org/cm/mdc";
/// The SNOMED CT system.
const SNOMED: &str = "http://snomed.info/sct";
/// The IEEE 11073-10101 nomenclature, as the tx-ecosystem cases name it.
const MDC: &str = "urn:iso:std:iso:11073:10101";

/// A failure to read the maps side file.
#[derive(Debug, thiserror::Error)]
pub enum MapsError {
    /// The file does not read.
    #[error("cannot read {path}")]
    Io {
        /// The file.
        path: PathBuf,
        /// The cause.
        #[source]
        source: std::io::Error,
    },
    /// The file is not the maps the build writes.
    #[error("{path} is not a LOINC maps file")]
    Json {
        /// The file.
        path: PathBuf,
        /// The cause.
        #[source]
        source: serde_json::Error,
    },
    /// A row states an equivalence the release does not define.
    #[error("{path}: `{value}` is not an equivalence the LOINC release uses")]
    Equivalence {
        /// The file.
        path: PathBuf,
        /// The value.
        value: String,
    },
}

/// One row as the side file holds it.
#[derive(Debug, Deserialize)]
struct Row {
    source: String,
    target: String,
    display: String,
    equivalence: String,
}

/// The side file.
#[derive(Debug, Default, Deserialize)]
struct File {
    #[serde(default)]
    sct: Vec<Row>,
    #[serde(default)]
    mdc: Vec<Row>,
}

/// One mapping, its relationship read from the target's point of view.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Mapping {
    source: String,
    target: String,
    display: Option<String>,
    relationship: Relationship,
}

/// The release's maps; an artifact built before the build wrote them has
/// none.
#[derive(Debug, Default)]
pub struct Maps {
    sct: Vec<Mapping>,
    mdc: Vec<Mapping>,
}

/// The relationship a release's equivalence states, from the target's point
/// of view, as the FHIR R4 `ConceptMapEquivalence` codes read.
fn relationship(value: &str) -> Option<Relationship> {
    Some(match value {
        "equivalent" => Relationship::Equivalent,
        // NOTE: the IEEE table's README: "whether the target concept is equivalent,
        // broader, or narrower than the source concept"; `broader` is R4's `wider`.
        "wider" | "broader" => Relationship::Wider,
        "narrower" => Relationship::Narrower,
        "relatedto" => Relationship::RelatedTo,
        _ => return None,
    })
}

/// The relationship read from the other end.
fn inverse(relationship: Relationship) -> Relationship {
    match relationship {
        Relationship::Wider => Relationship::Narrower,
        Relationship::Narrower => Relationship::Wider,
        other => other,
    }
}

impl Maps {
    /// Reads the side file in `dir`; none when the artifact has no such file.
    ///
    /// # Errors
    ///
    /// Returns [`MapsError`] when the file is present and does not read.
    pub(super) fn read(dir: &Path) -> Result<Self, MapsError> {
        let path = dir.join(MAPS_FILE);
        let bytes = match std::fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Self::default());
            }
            Err(source) => return Err(MapsError::Io { path, source }),
        };
        let file: File = serde_json::from_slice(&bytes).map_err(|source| MapsError::Json {
            path: path.clone(),
            source,
        })?;
        let convert = |rows: Vec<Row>| -> Result<Vec<Mapping>, MapsError> {
            rows.into_iter()
                .map(|row| {
                    let relationship =
                        relationship(&row.equivalence).ok_or_else(|| MapsError::Equivalence {
                            path: path.clone(),
                            value: row.equivalence.clone(),
                        })?;
                    Ok(Mapping {
                        source: row.source,
                        target: row.target,
                        display: (!row.display.is_empty()).then_some(row.display),
                        relationship,
                    })
                })
                .collect()
        };
        Ok(Self {
            sct: convert(file.sct)?,
            mdc: convert(file.mdc)?,
        })
    }

    /// The URLs of the maps from `source` to `target` (a system URI with an
    /// optional `|version`), each a code system URI.
    pub(super) fn urls(&self, source: &str, target: &str, version: &str) -> Vec<String> {
        let (target, target_version) = target
            .split_once('|')
            .map_or((target, None), |(s, v)| (s, Some(v)));
        let mut urls = Vec::new();
        let loinc_version = target_version.is_none_or(|v| v == version);
        let between_sct = (source == SYSTEM && target == SNOMED)
            || (source == SNOMED && target == SYSTEM && loinc_version);
        if between_sct && !self.sct.is_empty() {
            urls.push(SCT_MAP.to_owned());
        }
        if source == SYSTEM && target == MDC && !self.mdc.is_empty() {
            urls.push(MDC_MAP.to_owned());
        }
        urls
    }
}

/// Whether `selection` keeps the mapping from `from` to `to`.
fn wanted(selection: MapSelection<'_>, from: &str, to: &str) -> bool {
    match selection {
        MapSelection::Whole => true,
        MapSelection::Source(code) => code.eq_ignore_ascii_case(from),
        MapSelection::Target(code) => code.eq_ignore_ascii_case(to),
    }
}

/// The display of the LOINC code `code`, when the release holds it.
fn loinc_display(provider: &LoincProvider, code: &str) -> Result<Option<String>, ProviderError> {
    let Some(ordinal) = provider
        .stored()
        .store
        .ordinal(&code.to_ascii_uppercase())
        .map_err(storage)?
    else {
        return Ok(None);
    };
    provider.display(Concept::new(ordinal.index()), None)
}

/// The elements of one direction of a map, one per source code, in code
/// order.
fn elements(
    provider: &LoincProvider,
    mappings: &[Mapping],
    forward: bool,
    selection: MapSelection<'_>,
) -> Result<Vec<Element>, ProviderError> {
    let mut by_source: std::collections::BTreeMap<String, Element> =
        std::collections::BTreeMap::new();
    for mapping in mappings {
        let (from, to) = if forward {
            (&mapping.source, &mapping.target)
        } else {
            (&mapping.target, &mapping.source)
        };
        if !wanted(selection, from, to) {
            continue;
        }
        let (from_display, to_display, relationship) = if forward {
            (
                loinc_display(provider, from)?,
                mapping.display.clone(),
                mapping.relationship,
            )
        } else {
            (
                mapping.display.clone(),
                loinc_display(provider, to)?,
                inverse(mapping.relationship),
            )
        };
        let element = by_source.entry(from.clone()).or_insert_with(|| Element {
            value_set: None,
            code: Some(from.clone()),
            display: from_display,
            no_map: false,
            comment: None,
            targets: Vec::new(),
        });
        element.targets.push(Target {
            value_set: None,
            code: Some(to.clone()),
            display: to_display,
            relationship,
            comment: None,
            depends_on: Vec::new(),
            product: Vec::new(),
        });
    }
    Ok(by_source.into_values().collect())
}

/// The concept map `url` names, when it is one of the release's maps.
pub(super) fn concept_map(
    provider: &LoincProvider,
    url: &str,
    selection: MapSelection<'_>,
) -> Option<Result<ConceptMapModel, ProviderError>> {
    let maps = &provider.system().maps;
    let (name, mappings, other) = match url {
        SCT_MAP => ("LOINCPartToSNOMEDCT", &maps.sct, SNOMED),
        MDC_MAP => ("LOINCToIEEE11073", &maps.mdc, MDC),
        _ => return None,
    };
    if mappings.is_empty() {
        return Some(Err(ProviderError::UnknownImplicitConceptMap {
            url: url.to_owned(),
        }));
    }
    let version = provider.identity().version.clone();
    let group = |forward: bool| -> Result<Group, ProviderError> {
        let elements = elements(provider, mappings, forward, selection)?;
        let (source, source_version, target, target_version) = if forward {
            (SYSTEM, Some(version.clone()), other, None)
        } else {
            (other, None, SYSTEM, Some(version.clone()))
        };
        Ok(Group {
            source: Some(source.to_owned()),
            source_version,
            target: Some(target.to_owned()),
            target_version,
            elements,
            unmapped: None,
        })
    };
    let groups = if url == SCT_MAP {
        vec![group(true), group(false)]
    } else {
        vec![group(true)]
    };
    let groups = match groups.into_iter().collect::<Result<Vec<_>, _>>() {
        Ok(groups) => groups,
        Err(error) => return Some(Err(error)),
    };
    Some(Ok(ConceptMapModel {
        id: None,
        url: url.to_owned(),
        version: Some(version),
        version_algorithm: None,
        name: Some(name.to_owned()),
        title: None,
        status: String::from("active"),
        experimental: None,
        date: None,
        publisher: None,
        description: None,
        source_scope: None,
        target_scope: None,
        groups,
    }))
}

#[cfg(test)]
mod tests {
    use super::{Relationship, inverse, relationship};

    #[test]
    fn the_release_equivalences_read_from_the_target_and_invert() {
        assert_eq!(relationship("equivalent"), Some(Relationship::Equivalent));
        assert_eq!(relationship("wider"), Some(Relationship::Wider));
        assert_eq!(relationship("broader"), Some(Relationship::Wider));
        assert_eq!(relationship("narrower"), Some(Relationship::Narrower));
        assert_eq!(relationship("relatedto"), Some(Relationship::RelatedTo));
        assert_eq!(relationship("sameas"), None);
        assert_eq!(inverse(Relationship::Narrower), Relationship::Wider);
        assert_eq!(inverse(Relationship::Equivalent), Relationship::Equivalent);
    }
}
