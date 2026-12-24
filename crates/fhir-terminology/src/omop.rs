// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The OMOP provider: one release of the OMOP Standardized Vocabularies read
//! from its artifact directory (`store.redb`, `text.bin`, `relations.bin`, and
//! `manifest.json`).
//!
//! No HL7 page defines OMOP. The terminology ecosystem IG states what its
//! `omop` mode asks (`requirements.md` §OMOP): validate a code, a `Coding` and
//! a `CodeableConcept` with display and version, `$lookup` of standard
//! concepts, and value sets filtered by OMOP domain. The system URI, the
//! property names and the domain value sets are the ones its `omop` cases
//! use; where they leave a choice open, it is our own design.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use concept_graph::ordinal::Ordinal;
use concept_graph::relations::{Relations, RelationsError};
use concept_store::record;
use roaring::RoaringBitmap;
use serde::Deserialize;

use crate::provider::compose::{Compose, ImplicitMetadata, Include, SystemRef};
use crate::provider::concept_map::{ConceptMapModel, MapSelection};
use crate::provider::declaration::{
    Capability, Compositional, ContentMode, Declaration, FilterDefinition, ImplicitArgument,
    ImplicitForm, PropertyDefinition, PropertyKind,
};
use crate::provider::filter::{Filter, FilterOperator};
use crate::provider::source::Source;
use crate::provider::{
    CodeSystemProvider, Concept, ConceptSet, DesignationUse, Identity, Located, Property,
    PropertyValue, Status, error::ProviderError,
};
use crate::stored;

mod maps;
use crate::stored::artifact::{Artifact, Layout};
use crate::stored::system::{StoredProvider, StoredSystem};

/// The system URI, the one the terminology ecosystem's `omop` cases name.
pub const SYSTEM: &str = "https://fhir-terminology.ohdsi.org";
/// The prefix of the implicit value set of one OMOP domain.
pub const DOMAIN_VALUE_SETS: &str = "https://fhir-terminology.ohdsi.org/ValueSet/";
/// The filter on a concept's `domain_id`.
pub const DOMAIN_FILTER: &str = "domain";
/// The property that holds a concept's `domain_id`.
const DOMAIN_KEY: &str = "domain-id";
/// The stored code of a concept in its source vocabulary, served as
/// [`SOURCE_CODE`] instead.
const CONCEPT_CODE_KEY: &str = "concept-code";
/// The stored vocabulary of a concept.
const VOCABULARY_KEY: &str = "vocabulary-id";
/// The property that names a concept's code in its source vocabulary as a
/// `Coding`, the form the `omop-lookup-code` case expects.
pub const SOURCE_CODE: &str = "source-concept-code";
/// The language of the `concept_name`, when the manifest states none.
const DEFAULT_LANGUAGE: &str = "en";
/// The stored designation uses, as the build names them.
const NAME_USE: &str = "preferredForLanguage";
/// The stored use of a synonym.
const SYNONYM_USE: &str = "synonym";

/// The property that names the vocabulary of a concept whose FHIR system the
/// site did not state when it built the artifact.
pub const UNSTATED: &str = "source-system-not-stated";

/// A failure to open an artifact as OMOP.
#[derive(Debug, thiserror::Error)]
pub enum OpenError {
    /// The typed relationships beside the store do not read.
    #[error("cannot read the OMOP relationships")]
    Relations(#[from] RelationsError),
    /// The manifest, the store or the text index does not read.
    #[error(transparent)]
    Artifact(#[from] stored::OpenError),
    /// A concept or its properties cannot be read from the store.
    #[error(transparent)]
    Store(#[from] concept_store::store::StoreError),
    /// The manifest names another system.
    #[error("the artifact serves `{0}`, not OMOP")]
    NotOmop(String),
}

#[derive(Debug, Deserialize)]
struct Manifest {
    system: String,
    version: String,
    relations: String,
    #[serde(default)]
    language: String,
    #[serde(default)]
    languages: Vec<String>,
    #[serde(default, rename = "vocabularySystems")]
    systems: BTreeMap<String, String>,
    #[serde(default, rename = "vocabulariesWithoutSystem")]
    without_system: BTreeSet<String>,
}

/// What OMOP decides: the typed relationships, the codes by ordinal, and the
/// concepts of each domain.
pub struct Omop {
    relations: Relations,
    /// The code of every concept by ordinal, so a relationship target stays a
    /// point read.
    codes: Vec<String>,
    /// The concepts per `domain_id`.
    domains: BTreeMap<String, RoaringBitmap>,
    /// The concepts per `vocabulary_id`.
    vocabularies: BTreeMap<String, RoaringBitmap>,
    /// The `vocabulary_concept_id` of each vocabulary.
    vocabulary_concepts: BTreeMap<String, String>,
    /// The FHIR system the site states for each vocabulary.
    systems: BTreeMap<String, String>,
    /// The vocabularies the site states to have no system in FHIR.
    without_system: BTreeSet<String>,
    /// The language of the `concept_name`s.
    language: String,
}

impl std::fmt::Debug for Omop {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Omop")
            .field("relationships", &self.relations.edges())
            .field("domains", &self.domains.len())
            .finish_non_exhaustive()
    }
}

impl Omop {
    /// Whether nobody stated which FHIR system `vocabulary` is, or that it
    /// has none.
    fn unstated(&self, vocabulary: &str) -> bool {
        !self.systems.contains_key(vocabulary) && !self.without_system.contains(vocabulary)
    }
}

/// One OMOP vocabulary release behind the seam.
pub type OmopProvider = StoredProvider<Omop>;

/// What the provider reads from every concept once, at open.
#[derive(Default)]
struct Columns {
    codes: Vec<String>,
    domains: BTreeMap<String, RoaringBitmap>,
    vocabularies: BTreeMap<String, RoaringBitmap>,
    vocabulary_concepts: BTreeMap<String, String>,
}

/// Reads the code of every concept, the concepts of each domain and of each
/// vocabulary, and the concept id of each vocabulary.
fn columns(artifact: &Artifact) -> Result<Columns, concept_store::store::StoreError> {
    let domain_key = artifact.key_of(DOMAIN_KEY);
    let vocabulary_key = artifact.key_of(VOCABULARY_KEY);
    let vocabulary_concept_key = artifact.key_of(maps::VOCABULARY_CONCEPT_KEY);
    let mut out = Columns::default();
    for index in 0..artifact.concepts {
        let ordinal = Ordinal::new(index);
        let Some(concept) = artifact.store.concept(ordinal)? else {
            out.codes.push(String::new());
            continue;
        };
        out.codes.push(concept.code);
        let mut vocabulary = None;
        let mut vocabulary_concept = None;
        for (key, values) in artifact.store.properties(ordinal)? {
            for value in values {
                let (record::PropertyValueRef::Code(text) | record::PropertyValueRef::String(text)) =
                    value
                else {
                    continue;
                };
                if Some(key) == domain_key {
                    out.domains
                        .entry(text.to_owned())
                        .or_default()
                        .insert(index);
                } else if Some(key) == vocabulary_key {
                    vocabulary = Some(text.to_owned());
                } else if Some(key) == vocabulary_concept_key {
                    vocabulary_concept = Some(text.to_owned());
                }
            }
        }
        if let Some(vocabulary) = vocabulary {
            if let Some(concept_id) = vocabulary_concept {
                out.vocabulary_concepts
                    .entry(vocabulary.clone())
                    .or_insert(concept_id);
            }
            out.vocabularies
                .entry(vocabulary)
                .or_default()
                .insert(index);
        }
    }
    Ok(out)
}

impl OmopProvider {
    /// Opens the artifact directory `dir`.
    ///
    /// # Errors
    ///
    /// Returns [`OpenError`] when the manifest, the store, or the relations do
    /// not read, or the artifact is not an OMOP release.
    pub fn open(dir: &Path) -> Result<Self, OpenError> {
        let (artifact, manifest) = Artifact::open(dir, Layout::Flat, |manifest: &Manifest| {
            stored::serves(&manifest.system, SYSTEM, OpenError::NotOmop)
        })?;
        let relations = Relations::read_from(&mut stored::side_file(dir, &manifest.relations)?)?;
        let columns = columns(&artifact)?;
        let unstated = columns
            .vocabularies
            .keys()
            .any(|id| !manifest.systems.contains_key(id) && !manifest.without_system.contains(id));
        Ok(Self::new(
            Identity {
                url: SYSTEM.to_owned(),
                title: Some(String::from("OMOP Standardized Vocabularies")),
                name: Some(String::from("OMOP")),
                version_needed: false,
                version: manifest.version.clone(),
            },
            declaration(&artifact.keys, &relations, manifest.languages, unstated),
            Source::new(dir, &manifest.version),
            artifact,
            Omop {
                relations,
                codes: columns.codes,
                domains: columns.domains,
                vocabularies: columns.vocabularies,
                vocabulary_concepts: columns.vocabulary_concepts,
                systems: manifest.systems,
                without_system: manifest.without_system,
                language: if manifest.language.is_empty() {
                    String::from(DEFAULT_LANGUAGE)
                } else {
                    manifest.language
                },
            },
        ))
    }

    /// The loaded vocabularies whose FHIR system the site did not state when
    /// it built the artifact.
    #[must_use]
    pub fn unstated(&self) -> Vec<&str> {
        let system = self.system();
        system
            .vocabularies
            .keys()
            .map(String::as_str)
            .filter(|id| system.unstated(id))
            .collect()
    }

    /// The code at `ordinal`.
    fn code_at(&self, ordinal: Ordinal) -> Option<&String> {
        self.system()
            .codes
            .get(usize::try_from(ordinal.index()).ok()?)
    }
}

/// The use the `concept_name` is stored under.
fn name_use(provider: &OmopProvider) -> Option<u32> {
    provider
        .stored()
        .uses
        .iter()
        .find(|(_, use_)| use_.as_str() == NAME_USE)
        .map(|(ordinal, _)| *ordinal)
}

impl StoredSystem for Omop {
    fn language(provider: &OmopProvider) -> Option<&str> {
        Some(&provider.system().language)
    }

    /// The `concept_id` exactly as written: `04097430` and `4097430.0` are not
    /// `4097430` (the ecosystem's `omop-basic-validation-code-bad` cases).
    fn locate(provider: &OmopProvider, code: &str) -> Result<Option<Located>, ProviderError> {
        provider.stored().located(code)
    }

    fn display_uses(provider: &OmopProvider) -> Option<Vec<u32>> {
        Some(name_use(provider).into_iter().collect())
    }

    /// The `concept_name`, the one designation under the name's use.
    fn display(
        provider: &OmopProvider,
        concept: Concept,
        _language: Option<&str>,
    ) -> Result<Option<String>, ProviderError> {
        let name = name_use(provider);
        provider
            .stored()
            .first_term(Ordinal::new(concept.index()), &[None], |use_ordinal| {
                Some(use_ordinal) == name
            })
    }

    fn status(provider: &OmopProvider, concept: Concept) -> Result<Status, ProviderError> {
        let active = provider.stored().active(concept)?;
        Ok(Status {
            active,
            inactive_reason: (!active).then(|| String::from("invalid")),
            ..Status::default()
        })
    }

    /// The name as `preferredForLanguage` and a synonym under the FHIR
    /// designation use for one, `900000000000013009`
    /// (<https://hl7.org/fhir/R5/valueset-designation-use.html>).
    fn designation_use(provider: &OmopProvider, use_ordinal: u32) -> DesignationUse {
        let stored = provider
            .stored()
            .use_coding(&provider.identity().url, use_ordinal);
        match stored.code.as_str() {
            NAME_USE => DesignationUse {
                system: String::from("http://terminology.hl7.org/CodeSystem/hl7TermMaintInfra"),
                code: String::from(NAME_USE),
                display: Some(String::from("Preferred For Language")),
            },
            SYNONYM_USE => DesignationUse {
                system: String::from("http://snomed.info/sct"),
                code: String::from("900000000000013009"),
                display: Some(String::from("Synonym")),
            },
            _ => stored,
        }
    }

    /// The stored columns, the source code as a `Coding` of its vocabulary's
    /// FHIR system, or as stored beside [`UNSTATED`] when nobody stated the
    /// system, and every relationship as a `Coding` of its target, in the
    /// order of their codes.
    fn properties(
        provider: &OmopProvider,
        concept: Concept,
    ) -> Result<Vec<Property>, ProviderError> {
        let Some(stored) = provider.stored().stored_properties(concept)? else {
            return Ok(Vec::new());
        };
        let text = |name: &str| {
            stored
                .iter()
                .find(|p| p.code == name)
                .and_then(|p| p.value.as_ref())
                .map(PropertyValue::as_text)
        };
        let system = provider.system();
        let vocabulary = text(VOCABULARY_KEY);
        let unstated = vocabulary.clone().filter(|id| system.unstated(id));
        let source = vocabulary
            .and_then(|id| system.systems.get(&id))
            .zip(text(CONCEPT_CODE_KEY))
            .map(|(system, code)| Property {
                code: String::from(SOURCE_CODE),
                value: Some(PropertyValue::Coding {
                    system: system.clone(),
                    code,
                    display: None,
                }),
                ..Property::default()
            });
        let mut out: Vec<Property> = stored
            .into_iter()
            .filter(|p| p.code != CONCEPT_CODE_KEY || unstated.is_some())
            .chain(source)
            .collect();
        out.extend(unstated.map(|vocabulary| Property {
            code: String::from(UNSTATED),
            value: Some(PropertyValue::String(vocabulary)),
            ..Property::default()
        }));
        for (kind, target) in system.relations.outgoing(Ordinal::new(concept.index())) {
            let (Some(name), Some(code)) = (
                usize::try_from(kind)
                    .ok()
                    .and_then(|kind| system.relations.types().get(kind)),
                provider.code_at(target),
            ) else {
                continue;
            };
            out.push(Property {
                code: name.clone(),
                value: Some(PropertyValue::Coding {
                    system: SYSTEM.to_owned(),
                    code: code.clone(),
                    display: Self::display(provider, Concept::new(target.index()), None)?,
                }),
                ..Property::default()
            });
        }
        out.sort_by_cached_key(|p| p.code.to_lowercase());
        Ok(out)
    }

    /// `https://fhir-terminology.ohdsi.org/ValueSet/[domain]`: the concepts of
    /// one domain, as the ecosystem's `omop-basic-validation-*-vs` cases use it.
    fn implicit_value_set(
        _provider: &OmopProvider,
        url: &str,
    ) -> Option<Result<Compose, ProviderError>> {
        let domain = url.strip_prefix(DOMAIN_VALUE_SETS)?;
        if domain.is_empty() || domain.contains('/') {
            return Some(Err(ProviderError::malformed_implicit_value_set(
                url,
                "OMOP defines `ValueSet/[domain]`, one domain_id",
            )));
        }
        Some(Ok(Compose {
            include: vec![Include {
                system: Some(SystemRef {
                    url: SYSTEM.to_owned(),
                    version: None,
                }),
                filters: vec![Filter {
                    property: String::from(DOMAIN_FILTER),
                    op: FilterOperator::Equal,
                    value: domain.to_owned(),
                }],
                ..Include::default()
            }],
            ..Compose::default()
        }))
    }

    /// A domain value set is versioned by the release it is drawn from, as
    /// the ecosystem's `omop-basic-validation-*-bad-vs` cases name it.
    fn implicit_metadata(provider: &OmopProvider, url: &str) -> ImplicitMetadata {
        let Some(domain) = url.strip_prefix(DOMAIN_VALUE_SETS) else {
            return ImplicitMetadata::default();
        };
        ImplicitMetadata {
            version: Some(provider.identity().version.clone()),
            name: Some(format!("OMOP domain {domain}")),
            description: Some(format!("All OMOP concepts of the domain {domain}")),
            ..ImplicitMetadata::default()
        }
    }

    /// The map from OMOP to a vocabulary the site states a system for: each
    /// concept of the vocabulary to its own code there (#1759).
    fn implicit_concept_map(
        provider: &OmopProvider,
        url: &str,
        selection: MapSelection<'_>,
    ) -> Option<Result<ConceptMapModel, ProviderError>> {
        maps::concept_map(provider, url, selection)
    }

    /// The maps to `target`, one for each loaded vocabulary the site states
    /// that system for.
    fn implicit_concept_maps(
        provider: &OmopProvider,
        source: &str,
        target: &str,
    ) -> Result<Vec<String>, ProviderError> {
        Ok(maps::urls(provider, source, target))
    }

    /// A concept outside the map's vocabulary has no code there.
    fn untranslated(
        provider: &OmopProvider,
        url: &str,
        code: &str,
    ) -> Result<Option<String>, ProviderError> {
        maps::untranslated(provider, url, code)
    }

    /// A concept of a vocabulary whose system nobody stated.
    fn unmapped(provider: &OmopProvider, code: &str) -> Result<Option<String>, ProviderError> {
        maps::unmapped(provider, code)
    }

    /// `domain` from the index of the concepts per `domain_id`; everything
    /// else the generic evaluation.
    fn filter(
        provider: &OmopProvider,
        filter: &Filter,
    ) -> Option<Result<ConceptSet, ProviderError>> {
        if filter.property != DOMAIN_FILTER
            || !matches!(filter.op, FilterOperator::Equal | FilterOperator::In)
        {
            return None;
        }
        let domains = &provider.system().domains;
        let mut set = ConceptSet::new();
        for value in filter.value.split(',').map(str::trim) {
            if let Some(concepts) = domains.get(value) {
                set |= concepts;
            }
        }
        Some(Ok(set))
    }
}

/// The property a stored key declares.
fn key_property(name: &str) -> PropertyDefinition {
    let (kind, description) = match name {
        "domain-id" => (PropertyKind::Code, "The domain of the concept (domain_id)"),
        "domain-concept-id" => (PropertyKind::Code, "The concept of the domain"),
        "concept-class-id" => (
            PropertyKind::Code,
            "The class of the concept (concept_class_id)",
        ),
        "concept-class-concept-id" => (PropertyKind::Code, "The concept of the class"),
        "vocabulary-id" => (
            PropertyKind::String,
            "The vocabulary of the concept (vocabulary_id)",
        ),
        "vocabulary-concept-id" => (PropertyKind::Code, "The concept of the vocabulary"),
        "standard-concept" => (
            PropertyKind::Code,
            "S standard, C classification, NS non-standard (standard_concept)",
        ),
        "valid-start-date" => (
            PropertyKind::DateTime,
            "When the concept was first recorded",
        ),
        "valid-end-date" => (PropertyKind::DateTime, "When the concept became invalid"),
        CONCEPT_CODE_KEY => (
            PropertyKind::String,
            "The code of the concept in its source vocabulary (concept_code)",
        ),
        "invalid-reason" => (
            PropertyKind::String,
            "D deleted, U updated (invalid_reason)",
        ),
        _ => (PropertyKind::String, "A column of the OMOP concept"),
    };
    PropertyDefinition {
        code: name.to_owned(),
        uri: None,
        description: Some(description.to_owned()),
        kind,
    }
}

/// What the provider declares: the stored properties, the source code, every
/// relationship, the `domain` filter and the domain value sets; the stored
/// code and [`UNSTATED`] too when a vocabulary has no stated system.
fn declaration(
    keys: &BTreeMap<u32, String>,
    relations: &Relations,
    languages: Vec<String>,
    unstated: bool,
) -> Declaration {
    let mut properties: Vec<PropertyDefinition> = keys
        .values()
        .filter(|name| unstated || name.as_str() != CONCEPT_CODE_KEY)
        .map(|name| key_property(name))
        .collect();
    properties.push(PropertyDefinition {
        code: String::from(SOURCE_CODE),
        uri: None,
        description: Some(String::from(
            "The code of the concept in its source vocabulary (concept_code)",
        )),
        kind: PropertyKind::Coding,
    });
    if unstated {
        properties.push(PropertyDefinition {
            code: String::from(UNSTATED),
            uri: None,
            description: Some(String::from(
                "The vocabulary of the concept, when no FHIR system was stated for it at the load",
            )),
            kind: PropertyKind::String,
        });
    }
    for name in relations.types() {
        properties.push(PropertyDefinition {
            code: name.clone(),
            uri: None,
            description: Some(format!(
                "The concepts this one has the relationship `{name}` to"
            )),
            kind: PropertyKind::Coding,
        });
    }
    Declaration {
        expansion_properties: Vec::new(),
        content: ContentMode::NotPresent,
        case_sensitive: true,
        hierarchy_meaning: None,
        compositional: Compositional::None,
        languages,
        properties,
        filters: vec![FilterDefinition {
            code: String::from(DOMAIN_FILTER),
            description: Some(String::from("Concepts of the OMOP domain (domain_id)")),
            operators: vec![FilterOperator::Equal, FilterOperator::In],
            value: String::from("a domain_id (Drug, Measurement, ...)"),
        }],
        capabilities: BTreeSet::from([Capability::Enumeration]),
        implicit_forms: vec![ImplicitForm::new(
            "https://fhir-terminology.ohdsi.org/ValueSet/[domain]",
            ImplicitArgument::Expression,
        )],
    }
}
