// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The OMOP pipeline: read a vocabulary export, number the concepts, write the
//! artifacts.
//!
//! The codes are the `concept_id`s, sorted numerically; the display is the
//! `concept_name`, written first as an English designation, and the synonyms
//! follow it; the columns of `CONCEPT` and the concept ids of a concept's
//! domain, class and vocabulary are properties; the valid rows of
//! `CONCEPT_RELATIONSHIP` are typed edges under their `relationship_id` in
//! `relations.bin` (the tables are the OMOP CDM v5.4 vocabulary tables,
//! <https://ohdsi.github.io/CommonDataModel/cdm54.html>). No FHIR or OHDSI
//! specification governs the artifact layout: our own design, shared with the
//! other builds.

#![expect(
    clippy::disallowed_types,
    reason = "the build tool projects source terminologies into FHIR JSON"
)]

pub mod systems;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use concept_graph::ordinal::Ordinal;
use concept_graph::relations::{Relations, RelationsError};
use concept_store::builder::StoreBuilder;
use concept_store::record::{Concept, Designation, PropertyValue};
use concept_store::tables;
use omop_vocabulary::{Export, VocabularyError, row};
use serde_json::json;

use crate::artifact::{self, LanguageKey, Placed, PropertyKeys};
use crate::pipeline::{MANIFEST_VERSION, STORE_FILE, TEXT_FILE};
use systems::{Systems, SystemsError};

/// The system URI, the one the terminology ecosystem's `omop` cases name.
pub const SYSTEM: &str = "https://fhir-terminology.ohdsi.org";
/// The typed relationships file beside the store.
pub const RELATIONS_FILE: &str = "relations.bin";
/// The designation use of a concept's name.
pub const NAME_USE: &str = "preferredForLanguage";
/// The designation use of a synonym.
pub const SYNONYM_USE: &str = "synonym";
/// The language of `concept_name`.
///
/// The OMOP CDM defines `concept_name` as "an unambiguous, meaningful and
/// descriptive name for the Concept", and the standardized vocabularies write
/// it in English (<https://ohdsi.github.io/CommonDataModel/cdm54.html#concept>).
pub const NAME_LANGUAGE: &str = "en";
/// The property keys, in the order the store numbers them.
pub const PROPERTY_KEYS: [&str; 11] = [
    "domain-id",
    "domain-concept-id",
    "concept-class-id",
    "concept-class-concept-id",
    "vocabulary-id",
    "vocabulary-concept-id",
    "standard-concept",
    "concept-code",
    "valid-start-date",
    "valid-end-date",
    "invalid-reason",
];
/// The `standard-concept` value of a concept whose `standard_concept` is empty.
///
/// The terminology ecosystem's `omop-lookup-code3` case spells a non-standard
/// concept `NS`; the OMOP CDM leaves the column empty. No FHIR or OHDSI
/// specification names the value: our own design, following the case.
pub const NON_STANDARD: &str = "NS";

/// The BCP 47 tag of an OMOP language concept, by its `concept_name`.
///
/// The standardized vocabularies name a language by a concept of the
/// `Language` domain (`CONCEPT_SYNONYM.language_concept_id`). No FHIR or OHDSI
/// specification maps those names to BCP 47: our own design.
const LANGUAGES: [(&str, &str); 14] = [
    ("Chinese language", "zh"),
    ("Danish language", "da"),
    ("Dutch language", "nl"),
    ("English language", "en"),
    ("Finnish language", "fi"),
    ("French language", "fr"),
    ("German language", "de"),
    ("Italian language", "it"),
    ("Japanese language", "ja"),
    ("Korean language", "ko"),
    ("Norwegian language", "no"),
    ("Portuguese language", "pt"),
    ("Spanish language", "es"),
    ("Swedish language", "sv"),
];

/// What the build wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    /// The release recorded as the version, `YYYYMMDD`.
    pub version: String,
    /// The store file.
    pub store: PathBuf,
    /// Concepts written.
    pub concepts: u64,
    /// Designations written.
    pub designations: u64,
    /// Typed edges written.
    pub relationships: u64,
    /// Words indexed.
    pub words: u64,
    /// The vocabularies kept whose FHIR system the site did not state.
    pub unstated: Vec<String>,
}

/// A failure of the OMOP build.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The store, the text index or the manifest cannot be written.
    #[error(transparent)]
    Artifact(#[from] artifact::Error),
    /// The typed edges cannot be built or written.
    #[error(transparent)]
    Relations(#[from] RelationsError),
    /// A table of the export does not read.
    #[error(transparent)]
    Export(#[from] VocabularyError),
    /// The file of FHIR systems states nothing usable.
    #[error(transparent)]
    Systems(#[from] SystemsError),
    /// Neither the export's `None` vocabulary nor `--omop-version` names the release.
    #[error("the export's `None` vocabulary names no release; pass `--omop-version`")]
    NoVersion,
}

/// The concept ids of the export's vocabularies, domains and classes, by id.
#[derive(Default)]
struct Lookups {
    vocabularies: BTreeMap<String, u64>,
    domains: BTreeMap<String, u64>,
    classes: BTreeMap<String, u64>,
}

/// Reads the vocabulary, domain and class tables.
///
/// # Errors
///
/// Returns [`Error`] when a table does not read.
fn lookups(export: &Export) -> Result<Lookups, Error> {
    let mut lookups = Lookups::default();
    for row in export.vocabularies()? {
        let row = row?;
        lookups.vocabularies.insert(row.id, row.concept);
    }
    if let Some(rows) = export.domains()? {
        for row in rows {
            let row = row?;
            lookups.domains.insert(row.id, row.concept);
        }
    }
    if let Some(rows) = export.concept_classes()? {
        for row in rows {
            let row = row?;
            lookups.classes.insert(row.id, row.concept);
        }
    }
    Ok(lookups)
}

/// The kept concepts, by `concept_id`, and the BCP 47 tag of every language
/// concept the export defines.
struct Read {
    concepts: BTreeMap<u64, row::Concept>,
    languages: BTreeMap<u64, &'static str>,
}

/// Reads the concepts, keeping those of `vocabularies` (all when empty).
///
/// # Errors
///
/// Returns [`Error`] when the table does not read.
fn read_concepts(export: &Export, vocabularies: &[String]) -> Result<Read, Error> {
    let mut concepts = BTreeMap::new();
    let mut languages = BTreeMap::new();
    for concept in export.concepts()? {
        let concept = concept?;
        if concept.domain == "Language"
            && let Some((_, tag)) = LANGUAGES
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case(&concept.name))
        {
            languages.insert(concept.id, *tag);
        }
        if vocabularies.is_empty() || vocabularies.contains(&concept.vocabulary) {
            concepts.insert(concept.id, concept);
        }
    }
    Ok(Read {
        concepts,
        languages,
    })
}

/// The synonyms of the kept concepts, by `concept_id`, as text and BCP 47 tag
/// (empty when the export's language concept is not one the build places),
/// leaving out a synonym that repeats the concept's name.
///
/// # Errors
///
/// Returns [`Error`] when the table does not read.
fn read_synonyms(
    export: &Export,
    read: &Read,
) -> Result<BTreeMap<u64, Vec<(String, String)>>, Error> {
    let mut synonyms: BTreeMap<u64, Vec<(String, String)>> = BTreeMap::new();
    let Some(rows) = export.synonyms()? else {
        return Ok(synonyms);
    };
    for synonym in rows {
        let synonym = synonym?;
        let Some(concept) = read.concepts.get(&synonym.concept) else {
            continue;
        };
        if synonym.name == concept.name {
            continue;
        }
        let language = read
            .languages
            .get(&synonym.language)
            .map_or_else(String::new, |tag| (*tag).to_owned());
        synonyms
            .entry(synonym.concept)
            .or_default()
            .push((synonym.name, language));
    }
    for list in synonyms.values_mut() {
        list.sort();
        list.dedup();
    }
    Ok(synonyms)
}

/// Builds the typed edges from the valid relationships between kept concepts,
/// the types numbered in their sorted order.
///
/// # Errors
///
/// Returns [`Error`] when the table does not read or the edges do not build.
fn build_relations(export: &Export, ordinals: &BTreeMap<u64, Ordinal>) -> Result<Relations, Error> {
    let mut by_type: BTreeMap<String, Vec<(Ordinal, Ordinal)>> = BTreeMap::new();
    if let Some(rows) = export.concept_relationships()? {
        for relationship in rows {
            let relationship = relationship?;
            if relationship.invalid_reason.is_some() {
                continue;
            }
            if let (Some(&source), Some(&target)) = (
                ordinals.get(&relationship.source),
                ordinals.get(&relationship.target),
            ) {
                by_type
                    .entry(relationship.relationship)
                    .or_default()
                    .push((source, target));
            }
        }
    }
    let mut types = Vec::with_capacity(by_type.len());
    let mut edges = Vec::new();
    for (i, (name, pairs)) in by_type.into_iter().enumerate() {
        let kind = artifact::ordinal(i)?.index();
        edges.extend(
            pairs
                .into_iter()
                .map(|(source, target)| (source, kind, target)),
        );
        types.push(name);
    }
    let count = artifact::ordinal(ordinals.len())?.index();
    Ok(Relations::build(count, types, edges)?)
}

/// The relationship types the export marks hierarchical, sorted.
///
/// # Errors
///
/// Returns [`Error`] when the table does not read.
fn hierarchical(export: &Export) -> Result<Vec<String>, Error> {
    let mut out = BTreeSet::new();
    if let Some(rows) = export.relationships()? {
        for row in rows {
            let row = row?;
            if row.hierarchical {
                out.insert(row.id);
            }
        }
    }
    Ok(out.into_iter().collect())
}

/// The property values of one concept, by key.
fn properties(concept: &row::Concept, lookups: &Lookups) -> Vec<(&'static str, PropertyValue)> {
    let id = |map: &BTreeMap<String, u64>, key: &str| {
        map.get(key).map(|id| PropertyValue::Code(id.to_string()))
    };
    let out = vec![
        (
            "domain-id",
            Some(PropertyValue::Code(concept.domain.clone())),
        ),
        ("domain-concept-id", id(&lookups.domains, &concept.domain)),
        (
            "concept-class-id",
            Some(PropertyValue::Code(concept.class.clone())),
        ),
        (
            "concept-class-concept-id",
            id(&lookups.classes, &concept.class),
        ),
        (
            "vocabulary-id",
            Some(PropertyValue::String(concept.vocabulary.clone())),
        ),
        (
            "vocabulary-concept-id",
            id(&lookups.vocabularies, &concept.vocabulary),
        ),
        (
            "standard-concept",
            Some(PropertyValue::Code(
                concept
                    .standard
                    .clone()
                    .unwrap_or_else(|| NON_STANDARD.to_owned()),
            )),
        ),
        (
            "concept-code",
            Some(PropertyValue::String(concept.code.clone())),
        ),
        (
            "valid-start-date",
            Some(PropertyValue::DateTime(concept.valid_start.clone())),
        ),
        (
            "valid-end-date",
            Some(PropertyValue::DateTime(concept.valid_end.clone())),
        ),
        (
            "invalid-reason",
            concept.invalid_reason.clone().map(PropertyValue::String),
        ),
    ];
    out.into_iter()
        .filter_map(|(key, value)| value.map(|value| (key, value)))
        .collect()
}

/// Writes the concepts with their properties, gathering the designations.
///
/// # Errors
///
/// Returns [`artifact::Error`] when the store does not take a concept or a
/// property, or a key is unknown.
fn write_concepts(
    builder: &mut StoreBuilder,
    read: &Read,
    ordinals: &BTreeMap<u64, Ordinal>,
    synonyms: &BTreeMap<u64, Vec<(String, String)>>,
    lookups: &Lookups,
    keys: &PropertyKeys,
) -> Result<Vec<Placed>, artifact::Error> {
    let mut placed = Vec::new();
    for (id, concept) in &read.concepts {
        let Some(&ordinal) = ordinals.get(id) else {
            continue;
        };
        // NOTE: FHIR's `inactive` is "not considered active - e.g. not a valid concept any more" (R4
        // codesystem-concept-properties.html), as OMOP's `invalid_reason` D or U is (cdm54.html#concept).
        let active = concept.invalid_reason.is_none();
        builder.concept(
            ordinal,
            &Concept {
                code: id.to_string(),
                active,
                effective_time: None,
                module: None,
            },
        )?;
        placed.push(Placed {
            ordinal,
            index: 0,
            record: Designation {
                id: None,
                term: concept.name.clone(),
                language: NAME_LANGUAGE.to_owned(),
                use_ordinal: 0,
                active: true,
            },
        });
        let mut index = 1u32;
        for (term, language) in synonyms.get(id).map_or_default(Vec::as_slice) {
            placed.push(Placed {
                ordinal,
                index,
                record: Designation {
                    id: None,
                    term: term.clone(),
                    language: language.clone(),
                    use_ordinal: 1,
                    active: true,
                },
            });
            index = index.saturating_add(1);
        }
        for (key, value) in properties(concept, lookups) {
            builder.properties(ordinal, keys.key(key)?, &[value])?;
        }
    }
    Ok(placed)
}

/// The counts the manifest and the report record.
struct Counts {
    concepts: usize,
    designations: usize,
    relationships: usize,
    words: usize,
}

/// Writes the manifest beside the store.
///
/// # Errors
///
/// Returns [`artifact::Error`] when the manifest cannot be rendered or
/// written.
fn write_manifest(
    out: &Path,
    version: &str,
    (vocabularies, systems): (&BTreeSet<&str>, &Systems),
    hierarchical: &[String],
    languages: &BTreeSet<String>,
    counts: &Counts,
) -> Result<(), artifact::Error> {
    let (stated, without) = (systems.stated(vocabularies), systems.without(vocabularies));
    artifact::write_manifest(
        out,
        &json!({
            "manifest": MANIFEST_VERSION,
            "system": SYSTEM,
            "edition": SYSTEM,
            "version": version,
            "store": STORE_FILE,
            "storeLayout": tables::LAYOUT_VERSION,
            "text": TEXT_FILE,
            "relations": RELATIONS_FILE,
            "vocabularies": vocabularies,
            "vocabularySystems": stated,
            "vocabulariesWithoutSystem": without,
            "hierarchical": hierarchical,
            "concepts": counts.concepts,
            "designations": counts.designations,
            "relationships": counts.relationships,
            "words": counts.words,
            "language": NAME_LANGUAGE,
            "languages": languages,
        }),
    )
}

/// Builds the artifacts for the export under `root` into `out`.
///
/// `vocabularies` names the vocabularies (`vocabulary_id`) whose concepts are
/// kept, all of them when empty, so an operator can leave out a vocabulary the
/// export carries under a licence they do not hold. `systems` states the FHIR
/// system of each vocabulary; one it does not name is in [`Report::unstated`].
///
/// # Errors
///
/// Returns [`Error`] when the export does not read, no release is known, or
/// an artifact cannot be written.
pub fn build(
    root: &Path,
    version: Option<&str>,
    vocabularies: &[String],
    systems: &Systems,
    out: &Path,
) -> Result<Report, Error> {
    let export = Export::open(root)?;
    let version = match version {
        Some(version) => version.to_owned(),
        None => export.release()?.ok_or(Error::NoVersion)?,
    };
    let lookups = lookups(&export)?;
    let read = read_concepts(&export, vocabularies)?;
    let held: BTreeSet<&str> = read
        .concepts
        .values()
        .map(|c| c.vocabulary.as_str())
        .collect();
    systems.check(|id| held.contains(id) || lookups.vocabularies.contains_key(id))?;
    let mut ordinals: BTreeMap<u64, Ordinal> = BTreeMap::new();
    for (i, id) in read.concepts.keys().enumerate() {
        ordinals.insert(*id, artifact::ordinal(i)?);
    }
    let synonyms = read_synonyms(&export, &read)?;
    let relations = build_relations(&export, &ordinals)?;
    let hierarchical = hierarchical(&export)?;
    std::fs::create_dir_all(out).map_err(artifact::io_error(out))?;
    let store_path = out.join(STORE_FILE);
    let mut builder =
        artifact::open_store(&store_path, SYSTEM, &version, &[NAME_USE, SYNONYM_USE])?;
    let keys = PropertyKeys::write(&mut builder, &PROPERTY_KEYS)?;
    let placed = write_concepts(&mut builder, &read, &ordinals, &synonyms, &lookups, &keys)?;
    artifact::write_designations(&mut builder, &placed)?;
    let words = artifact::write_text_index(out, &placed, LanguageKey::PrimarySubtag)?;
    let mut relation_bytes = Vec::new();
    relations.write_to(&mut relation_bytes)?;
    artifact::write_file(&out.join(RELATIONS_FILE), &relation_bytes)?;
    artifact::finish(builder)?;
    let languages: BTreeSet<String> = placed
        .iter()
        .map(|p| p.record.language.clone())
        .filter(|l| !l.is_empty())
        .collect();
    let counts = Counts {
        concepts: ordinals.len(),
        designations: placed.len(),
        relationships: relations.edges(),
        words,
    };
    write_manifest(
        out,
        &version,
        (&held, systems),
        &hierarchical,
        &languages,
        &counts,
    )?;
    Ok(Report {
        version,
        store: store_path,
        concepts: u64::try_from(counts.concepts).unwrap_or(u64::MAX),
        designations: u64::try_from(counts.designations).unwrap_or(u64::MAX),
        relationships: u64::try_from(counts.relationships).unwrap_or(u64::MAX),
        words: u64::try_from(counts.words).unwrap_or(u64::MAX),
        unstated: systems.unstated(&held),
    })
}
