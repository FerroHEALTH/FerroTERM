// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! Serving a [`CodeSystemModel`] through the seam.

use std::collections::{BTreeMap, BTreeSet};

use concept_graph::closure::Closure;
use concept_graph::csr::Csr;
use concept_graph::ordinal::Ordinal;
use roaring::RoaringBitmap;

use crate::provider::code_system::{
    CHILD, CONCEPT_PROPERTIES, CodeSystemModel, ConceptEntry, DEPRECATED, DEPRECATION_DATE,
    INACTIVE, NOT_SELECTABLE, PARENT, RETIRED, RETIREMENT_DATE, STATUS, WITHDRAWN,
};
use crate::provider::declaration::{
    Capability, Compositional, ContentMode, Declaration, HierarchyMeaning, PropertyDefinition,
    PropertyKind,
};
use crate::provider::filter::{Filter, FilterOperator};
use crate::provider::hierarchy::Hierarchy;
use crate::provider::matched::{Evidence, TextMatch};
use crate::provider::standing::DisplayStanding;
use crate::provider::{
    CodeSystemProvider, Concept, ConceptSet, Designation, Identity, Located, Property,
    PropertyValue, Status, error::ProviderError,
};
use crate::text_match;

/// A failure to build the provider from a model.
#[derive(Debug, thiserror::Error)]
pub enum BuildError {
    /// The concept hierarchy has a cycle.
    #[error("the hierarchy of `{url}` is not acyclic")]
    Cycle {
        /// The system.
        url: String,
        /// The cause.
        #[source]
        source: concept_graph::closure::ClosureError,
    },
    /// The concept hierarchy does not fit the graph arrays.
    #[error("the hierarchy of `{url}` cannot be built")]
    Hierarchy {
        /// The system.
        url: String,
        /// The cause.
        #[source]
        source: concept_graph::csr::CsrError,
    },
    /// Too many concepts for a `u32` ordinal.
    #[error("`{url}` has more concepts than the provider can number")]
    TooMany {
        /// The system.
        url: String,
    },
    /// A reserved code space states a pattern that is no regular expression.
    #[error("a reserved code space of `{url}` is no regular expression")]
    ReservedCodeSpace {
        /// The system.
        url: String,
        /// The cause.
        #[source]
        source: regex::Error,
    },
}

/// The hierarchy of a system whose `hierarchyMeaning` is `is-a`.
#[derive(Debug)]
struct ModelHierarchy {
    parents: Csr,
    children: Csr,
    closure: Closure,
}

impl Hierarchy for ModelHierarchy {
    fn parents(&self, concept: Concept) -> ConceptSet {
        self.parents
            .neighbours(Ordinal::new(concept.index()))
            .iter()
            .copied()
            .collect()
    }

    fn children(&self, concept: Concept) -> ConceptSet {
        self.children
            .neighbours(Ordinal::new(concept.index()))
            .iter()
            .copied()
            .collect()
    }

    fn ancestors(&self, concept: Concept) -> ConceptSet {
        self.closure
            .ancestors(Ordinal::new(concept.index()))
            .clone()
    }

    fn descendants(&self, concept: Concept) -> ConceptSet {
        self.closure
            .descendants(Ordinal::new(concept.index()))
            .clone()
    }
}

/// A code system served from a `CodeSystem` resource.
#[derive(Debug)]
pub struct FhirCodeSystem {
    identity: Identity,
    declaration: Declaration,
    model: CodeSystemModel,
    /// The comparison key of each code (lowercased when case-insensitive) to its ordinal.
    codes: BTreeMap<String, u32>,
    hierarchy: Option<ModelHierarchy>,
    all: RoaringBitmap,
    reserved: super::reserved::Reserved,
}

impl FhirCodeSystem {
    /// Builds the provider; the hierarchy exists when `hierarchyMeaning` is
    /// `is-a` or absent, with no edges when no concept names a parent.
    ///
    /// # Errors
    ///
    /// Returns [`BuildError`] for a cyclic hierarchy or too many concepts.
    pub fn new(mut model: CodeSystemModel) -> Result<Self, BuildError> {
        // NOTE: no FHIR spec fixes an expansion order; concepts are numbered in code
        // order so paging over ordinals is paging over codes, as for every built system.
        model.concepts.sort_by(|a, b| a.code.cmp(&b.code));
        // The error names the system; the conversion error adds nothing to it.
        let Ok(count) = u32::try_from(model.concepts.len()) else {
            return Err(BuildError::TooMany {
                url: model.url.clone(),
            });
        };
        let key = |code: &str| {
            if model.case_sensitive {
                code.to_owned()
            } else {
                code.to_lowercase()
            }
        };
        let mut codes = BTreeMap::new();
        for (i, concept) in model.concepts.iter().enumerate() {
            codes.insert(key(&concept.code), u32::try_from(i).unwrap_or(u32::MAX));
        }
        let hierarchy = build_hierarchy(&model, count)?;
        let languages = languages_of(&model);
        let properties = with_standard_properties(&model.properties);
        let mut capabilities = BTreeSet::new();
        if hierarchy.is_some() {
            capabilities.insert(Capability::Subsumption);
        }
        if matches!(model.content, ContentMode::Complete | ContentMode::Fragment) {
            capabilities.insert(Capability::Enumeration);
        }
        let identity = Identity {
            url: model.url.clone(),
            version: model.version.clone(),
            name: model.name.clone(),
            title: model.title.clone(),
            version_needed: model.version_needed,
        };
        let declaration = Declaration {
            expansion_properties: Vec::new(),
            content: model.content,
            case_sensitive: model.case_sensitive,
            hierarchy_meaning: model.hierarchy_meaning,
            // NOTE: this provider serves the concepts a resource enumerates and
            // evaluates no grammar, so a declared grammar is `Defined`: the code
            // system has it, this server does not support it.
            compositional: if model.compositional {
                Compositional::Defined
            } else {
                Compositional::None
            },
            languages,
            properties,
            filters: model.filters.clone(),
            capabilities,
            implicit_forms: Vec::new(),
        };
        let mut all = RoaringBitmap::new();
        all.insert_range(0..count);
        let reserved = super::reserved::Reserved::new(&model.reserved_code_spaces, count).map_err(
            |source| BuildError::ReservedCodeSpace {
                url: model.url.clone(),
                source,
            },
        )?;
        Ok(Self {
            identity,
            declaration,
            model,
            codes,
            hierarchy,
            all,
            reserved,
        })
    }

    /// The model this provider serves.
    #[must_use]
    pub fn model(&self) -> &CodeSystemModel {
        &self.model
    }

    fn entry(&self, concept: Concept) -> Option<&ConceptEntry> {
        self.model
            .concepts
            .get(usize::try_from(concept.index()).ok()?)
    }

    /// Refuses a read on a system whose content the resource does not carry.
    ///
    /// `not-present` defines no codes at all and `example` a handful with "no
    /// useful intent" (<https://hl7.org/fhir/R4B/codesystem-content-mode.html>),
    /// so neither can say whether a code is valid.
    fn complete_enough(&self) -> Result<(), ProviderError> {
        match self.model.content {
            ContentMode::NotPresent | ContentMode::Example => {
                Err(ProviderError::IncompleteContent {
                    system: self.model.url.clone(),
                    content: self.model.content.code(),
                })
            }
            ContentMode::Fragment | ContentMode::Complete | ContentMode::Supplement => Ok(()),
        }
    }

    /// The standard concept property the local `code` stands for.
    ///
    /// A declaration under a `concept-properties` URI names that property
    /// whatever its code, one under another URI names none, and with no URI
    /// declared the code is read as the standard code (tx-ecosystem IG,
    /// "Concept Properties", §72 to §74,
    /// <https://hl7.org/fhir/uv/tx-ecosystem/requirements.html>).
    fn standard_name<'a>(&'a self, code: &'a str) -> Option<&'a str> {
        // NOTE: `CodeSystem.property.uri` is "the formal meaning of the property"
        // (<https://hl7.org/fhir/R4B/codesystem-definitions.html#CodeSystem.property.uri>).
        let declared = self.model.properties.iter().find(|p| p.code == code);
        match declared.and_then(|p| p.uri.as_deref()) {
            Some(uri) => uri.strip_prefix(CONCEPT_PROPERTIES),
            None => Some(code),
        }
    }

    /// Whether the stated property `code` is one `$lookup` renders from the
    /// concept's status or hierarchy instead.
    ///
    /// A property coded `inactive` or `notSelectable` but declared under
    /// another URI "is a different property" and is answered as stated
    /// (tx-ecosystem IG, "Concept Properties", §74,
    /// <https://hl7.org/fhir/uv/tx-ecosystem/requirements.html>).
    fn rendered_elsewhere(&self, code: &str, abstract_concept: bool) -> bool {
        let standard = self.standard_name(code) == Some(code);
        (code == INACTIVE && standard)
            || (code == NOT_SELECTABLE && standard && abstract_concept)
            || code == PARENT
            || code == CHILD
    }

    /// The concept's standing, read from the standard status properties and
    /// the standards-status extension.
    ///
    /// A `status` of `inactive` or `retired` makes a concept inactive and
    /// `deprecated` does not; with no `status` property the standards-status
    /// extension may give it, where `withdrawn` makes the concept inactive
    /// (<https://hl7.org/fhir/uv/tx-ecosystem/requirements.html>, "Inactive,
    /// Deprecated and Not-Selectable Codes"). `inactive = true` says so
    /// outright (<https://hl7.org/fhir/R5/codesystem-concept-properties.html>).
    fn status_of(&self, entry: &ConceptEntry) -> Status {
        let mut abstract_concept = false;
        let mut flagged = false;
        let mut stated = false;
        let mut stated_inactive: Option<&str> = None;
        let mut retired_by_date = false;
        let mut deprecated = false;
        let mut at: Option<jiff::Timestamp> = None;
        for property in &entry.properties {
            match (self.standard_name(&property.code), &property.value) {
                (Some(INACTIVE), Some(PropertyValue::Boolean(true))) => flagged = true,
                (Some(STATUS), Some(PropertyValue::Code(status))) => {
                    stated = true;
                    match status.as_str() {
                        RETIRED => stated_inactive = Some(RETIRED),
                        INACTIVE => {
                            stated_inactive = stated_inactive.or(Some(INACTIVE));
                        }
                        // NOTE: a `status` of `deprecated` "does not make a concept
                        // inactive" (<https://hl7.org/fhir/uv/tx-ecosystem/requirements.html>).
                        DEPRECATED => deprecated = true,
                        _ => {}
                    }
                }
                // NOTE: R5 types `deprecated` as a `dateTime`, and the ecosystem's
                // `known-properties` cases state it as a boolean, whose `true` says so outright.
                (Some(DEPRECATED), Some(PropertyValue::Boolean(true))) => deprecated = true,
                (Some(DEPRECATED | DEPRECATION_DATE), Some(PropertyValue::DateTime(date))) => {
                    let now = *at.get_or_insert_with(crate::clock::now);
                    deprecated = deprecated || super::date_time::retires_at(date, now);
                }
                (Some(RETIREMENT_DATE), Some(PropertyValue::DateTime(date))) => {
                    // NOTE: no FHIR/SNOMED spec governs this: our own design
                    // reads the date as at the request, once per concept, and
                    // a value that is no `dateTime` as a retirement in force.
                    let now = *at.get_or_insert_with(crate::clock::now);
                    retired_by_date = retired_by_date || super::date_time::retires_at(date, now);
                }
                (Some(NOT_SELECTABLE), Some(PropertyValue::Boolean(true))) => {
                    abstract_concept = true;
                }
                _ => {}
            }
        }
        // NOTE: the extension gives the status only "if there is no status property"
        // (<https://hl7.org/fhir/uv/tx-ecosystem/requirements.html>).
        let extension = if stated {
            None
        } else {
            entry.standards_status.as_deref()
        };
        // NOTE: the reason is the status the system states (IG §223 reports it as
        // `status`); `inactive = true` or a date alone states none
        // (<https://hl7.org/fhir/uv/tx-ecosystem/requirements.html>).
        let reason = match stated_inactive {
            Some(stated) => Some(stated.to_owned()),
            None => (extension == Some(WITHDRAWN)).then(|| WITHDRAWN.to_owned()),
        };
        let inactive = reason.is_some() || flagged || retired_by_date;
        let standards_status = extension
            .map(str::to_owned)
            .or_else(|| (deprecated && !inactive).then(|| DEPRECATED.to_owned()));
        Status {
            standards_status,
            active: !inactive,
            inactive_reason: reason,
            noted_status: None,
            abstract_concept,
        }
    }

    /// The value a filter reads for the built-in property `name` of `entry`;
    /// `None` when the concept has none.
    ///
    /// `notSelectable` and `status` have a value only when something states
    /// it, `inactive` and `deprecated` always have one, and `status` falls back
    /// to what `inactive` or `deprecated` say (test cases 1.12.0 changelog,
    /// `known-properties`; tx-ecosystem IG "Inactive, Deprecated and
    /// Not-Selectable Codes", <https://hl7.org/fhir/uv/tx-ecosystem/requirements.html>).
    fn builtin_value(&self, name: &str, entry: &ConceptEntry) -> Option<String> {
        let status = self.status_of(entry);
        let deprecated = status.active && status.standards_status.as_deref() == Some(DEPRECATED);
        let stated = |wanted: &str| {
            entry
                .properties
                .iter()
                .find(|p| self.standard_name(&p.code) == Some(wanted))
                .and_then(|p| p.value.as_ref())
                .map(PropertyValue::as_text)
        };
        match name {
            INACTIVE => Some((!status.active).to_string()),
            DEPRECATED => Some(deprecated.to_string()),
            NOT_SELECTABLE => stated(NOT_SELECTABLE),
            STATUS => stated(STATUS).or_else(|| {
                if !status.active {
                    Some(
                        status
                            .inactive_reason
                            .unwrap_or_else(|| INACTIVE.to_owned()),
                    )
                } else if deprecated {
                    Some(DEPRECATED.to_owned())
                } else {
                    entry.standards_status.clone()
                }
            }),
            _ => None,
        }
    }

    /// The concepts a filter on a built-in property selects, by the values
    /// [`Self::builtin_value`] gives; `None` for any other filter.
    fn builtin_filter(&self, filter: &Filter) -> Option<Result<ConceptSet, ProviderError>> {
        let name = self.standard_name(&filter.property)?;
        if ![INACTIVE, DEPRECATED, NOT_SELECTABLE, STATUS].contains(&name) {
            return None;
        }
        let wanted: Vec<&str> = filter.value.split(',').map(str::trim).collect();
        let exists = match filter.op {
            FilterOperator::Exists => match crate::provider::filter::boolean(filter) {
                Ok(exists) => Some(exists),
                Err(error) => return Some(Err(error)),
            },
            FilterOperator::Equal | FilterOperator::In | FilterOperator::NotIn => None,
            _ => return None,
        };
        let mut set = ConceptSet::new();
        for index in &self.all {
            let Some(entry) = self.entry(Concept::new(index)) else {
                continue;
            };
            let value = self.builtin_value(name, entry);
            // NOTE: "A concept with no value for the property is selected by `not-in` and
            // `exists false`, and by nothing else" (test cases 1.12.0 changelog).
            let selected = match (filter.op, value.as_deref()) {
                (FilterOperator::Equal, Some(value)) => value == filter.value,
                (FilterOperator::In, Some(value)) => wanted.contains(&value),
                (FilterOperator::NotIn, Some(value)) => !wanted.contains(&value),
                (FilterOperator::NotIn, None) => true,
                (FilterOperator::Exists, value) => exists == Some(value.is_some()),
                _ => false,
            };
            if selected {
                set.insert(index);
            }
        }
        Some(Ok(set))
    }

    /// The `parent` and `child` properties the hierarchy states for `concept`,
    /// each described by the related concept's display.
    fn relation_properties(&self, concept: Concept) -> Result<Vec<Property>, ProviderError> {
        let Some(hierarchy) = &self.hierarchy else {
            return Ok(Vec::new());
        };
        let mut out = Vec::new();
        for (code, related) in [
            (PARENT, hierarchy.parents(concept)),
            (CHILD, hierarchy.children(concept)),
        ] {
            for index in related {
                if let Some(related_code) = self.code(Concept::new(index))? {
                    out.push(Property {
                        code: code.to_owned(),
                        description: self.display(Concept::new(index), None)?,
                        value: Some(PropertyValue::Code(related_code)),
                        ..Property::default()
                    });
                }
            }
        }
        Ok(out)
    }
}

impl CodeSystemProvider for FhirCodeSystem {
    fn identity(&self) -> &Identity {
        &self.identity
    }

    fn declaration(&self) -> &Declaration {
        &self.declaration
    }

    fn code_system(&self) -> Option<&CodeSystemModel> {
        Some(&self.model)
    }

    fn locate(&self, code: &str) -> Result<Option<Located>, ProviderError> {
        self.complete_enough()?;
        let key = if self.model.case_sensitive {
            code.to_owned()
        } else {
            code.to_lowercase()
        };
        let Some(&ordinal) = self.codes.get(&key) else {
            return self.reserved.locate(code);
        };
        Ok(Some(Located {
            concept: Concept::new(ordinal),
            code: self
                .model
                .concepts
                .get(usize::try_from(ordinal).unwrap_or(usize::MAX))
                .map_or_else(|| code.to_owned(), |c| c.code.clone()),
        }))
    }

    // NOTE: a code written in another case is the same code of a case-insensitive system, and
    // its expansion lists the code as the system has it (test cases 1.12.0, `case-ci-include-other-case`).
    fn keeps_spelling(&self, _sent: &str, _located: &Located) -> bool {
        self.model.case_sensitive
    }

    fn code(&self, concept: Concept) -> Result<Option<String>, ProviderError> {
        Ok(self
            .entry(concept)
            .map(|c| c.code.clone())
            .or_else(|| self.reserved.code(concept)))
    }

    fn display_standing(&self, concept: Concept) -> Result<DisplayStanding, ProviderError> {
        Ok(if self.reserved.code(concept).is_some() {
            DisplayStanding::Placeholder
        } else if self
            .entry(concept)
            .is_some_and(|entry| entry.display.is_none())
        {
            DisplayStanding::Absent
        } else {
            DisplayStanding::Defined
        })
    }

    fn display(
        &self,
        concept: Concept,
        language: Option<&str>,
    ) -> Result<Option<String>, ProviderError> {
        let Some(entry) = self.entry(concept) else {
            return Ok(self.reserved.display(concept));
        };
        // NOTE: a concept's display is already in `CodeSystem.language`, so
        // a request for that language reads it, not a designation sharing it
        // (<https://hl7.org/fhir/R5/codesystem-definitions.html#CodeSystem.language>).
        let asked_for_its_own = language.is_some_and(|asked| {
            self.model
                .language
                .as_deref()
                .is_some_and(|own| text_match::same_language(own, asked))
        });
        if let Some(language) = language
            && !(asked_for_its_own && entry.display.is_some())
            && let Some(designation) = entry.designations.iter().find(|d| {
                d.language
                    .as_deref()
                    .is_some_and(|l| text_match::same_language(l, language))
            })
        {
            return Ok(Some(designation.value.clone()));
        }
        Ok(entry
            .display
            .clone()
            .or_else(|| entry.designations.first().map(|d| d.value.clone())))
    }

    fn definition(&self, concept: Concept) -> Result<Option<String>, ProviderError> {
        Ok(self.entry(concept).and_then(|c| c.definition.clone()))
    }

    fn language(&self) -> Option<&str> {
        self.model.language.as_deref()
    }

    fn standing(&self) -> crate::provider::standing::Standing {
        crate::provider::standing::Standing {
            status: self.model.status.clone(),
            experimental: self.model.experimental.unwrap_or(false),
            standards_status: self.model.standards_status.clone(),
        }
    }

    fn status(&self, concept: Concept) -> Result<Status, ProviderError> {
        Ok(match self.entry(concept) {
            Some(entry) => self.status_of(entry),
            // NOTE: a reserved code is "a valid code in the code system"
            // (<https://hl7.org/fhir/uv/tx-ecosystem/requirements.html>), so it is active.
            None => Status {
                active: self.reserved.code(concept).is_some(),
                ..Status::default()
            },
        })
    }

    fn designations(
        &self,
        concept: Concept,
        language: Option<&str>,
    ) -> Result<Vec<Designation>, ProviderError> {
        Ok(self.entry(concept).map_or_default(|c| {
            // NOTE: a designation that states no language is in `CodeSystem.language` (R5
            // Resource.language, "the base language"; test cases 1.12.0, `simple-lookup-1`).
            c.designations
                .iter()
                .map(|d| d.or_language(self.model.language.as_deref()))
                .filter(|d| {
                    language.is_none_or(|wanted| {
                        d.language
                            .as_deref()
                            .is_some_and(|l| text_match::same_language(l, wanted))
                    })
                })
                .collect()
        }))
    }

    fn properties(&self, concept: Concept) -> Result<Vec<Property>, ProviderError> {
        let Some(entry) = self.entry(concept) else {
            return Ok(self
                .reserved
                .code(concept)
                .map(|_| Property {
                    code: INACTIVE.to_owned(),
                    value: Some(PropertyValue::Boolean(false)),
                    ..Property::default()
                })
                .into_iter()
                .collect());
        };
        let status = self.status_of(entry);
        // NOTE: no FHIR/SNOMED spec governs this: our own design answers the
        // derived `inactive`, so a read of the resource still shows the flag
        // the publisher wrote where another marker contradicts it.
        let mut out = vec![Property {
            code: INACTIVE.to_owned(),
            value: Some(PropertyValue::Boolean(!status.active)),
            ..Property::default()
        }];
        if status.abstract_concept {
            out.push(Property {
                code: NOT_SELECTABLE.to_owned(),
                value: Some(PropertyValue::Boolean(true)),
                ..Property::default()
            });
        }
        out.extend(
            entry
                .properties
                .iter()
                .filter(|property| {
                    !self.rendered_elsewhere(&property.code, status.abstract_concept)
                })
                .cloned(),
        );
        out.extend(self.relation_properties(concept)?);
        Ok(out)
    }

    fn hierarchy(&self) -> Option<&dyn Hierarchy> {
        match &self.hierarchy {
            Some(hierarchy) => Some(hierarchy),
            None => None,
        }
    }

    /// A `fragment` resource holds "a subset of the code system", so a
    /// selection over it leaves out the codes the system defines outside the
    /// resource (<https://hl7.org/fhir/R4B/codesystem-content-mode.html>); a
    /// `complete` one holds every code the system defines.
    ///
    /// A system with reserved code spaces holds codes no expansion can list,
    /// so an include of all of it is unclosed too; a filter never selects a
    /// reserved code, so a filtered include is not
    /// (<https://hl7.org/fhir/uv/tx-ecosystem/requirements.html>, `CodeSystem` supplements).
    fn unclosed(&self, filters: &[Filter]) -> bool {
        matches!(self.model.content, ContentMode::Fragment)
            || (filters.is_empty() && !self.reserved.is_empty())
    }

    // NOTE: "a filter never selects a code in a reserved code space - not even a
    // `concept in` or `code in` filter that lists it"
    // (<https://hl7.org/fhir/uv/tx-ecosystem/requirements.html>), so a selection keeps defined concepts only.
    fn filter(&self, filter: &Filter) -> Result<ConceptSet, ProviderError> {
        if let Some(selected) = self.builtin_filter(filter) {
            return selected;
        }
        Ok(crate::provider::filter::evaluate(self, filter)? & &self.all)
    }

    fn all(&self) -> Result<ConceptSet, ProviderError> {
        if !self
            .declaration
            .capabilities
            .contains(&Capability::Enumeration)
        {
            return Err(ProviderError::NotEnumerable);
        }
        Ok(self.all.clone())
    }

    fn search(&self, text: &str, language: Option<&str>) -> Result<ConceptSet, ProviderError> {
        Ok(self.text_match(text, language)?.concepts)
    }

    fn text_match(&self, text: &str, language: Option<&str>) -> Result<TextMatch, ProviderError> {
        self.complete_enough()?;
        let words = designation_index::tokenize::prefixes(text);
        let searched = designation_index::rank::length(text);
        let own = self.model.language.as_deref();
        let mut hits = ConceptSet::new();
        let mut ranks = BTreeMap::new();
        for (i, entry) in self.model.concepts.iter().enumerate() {
            let mut terms: Vec<&str> = Vec::new();
            if language.is_none() {
                terms.extend(entry.display.as_deref());
            }
            let displays = terms.len();
            // NOTE: a text filter searches one language, the code system's own when
            // the request asks for none (terminology ecosystem IG test cases 1.11.0,
            // `search-all-de-no-language`).
            terms.extend(
                entry
                    .designations
                    .iter()
                    .filter(|d| match (language, d.language.as_deref()) {
                        (Some(wanted), Some(l)) => text_match::same_language(l, wanted),
                        (Some(_), None) => false,
                        (None, Some(l)) => own.is_some_and(|own| text_match::same_language(l, own)),
                        (None, None) => true,
                    })
                    .map(|d| d.value.as_str()),
            );
            if text_match::matches_all(&words, &terms) {
                let index = u32::try_from(i).unwrap_or(u32::MAX);
                let named: Vec<(&str, bool)> = terms
                    .iter()
                    .enumerate()
                    .map(|(at, term)| (*term, at < displays))
                    .collect();
                hits.insert(index);
                ranks.insert(index, text_match::best_rank(&words, searched, &named));
            }
        }
        Ok(TextMatch {
            concepts: hits,
            evidence: Evidence::Concepts(ranks),
        })
    }
}

/// The is-a hierarchy of `model`, when `hierarchyMeaning` is `is-a` or absent;
/// a system whose concepts name no parent gets one with no edges.
fn build_hierarchy(
    model: &CodeSystemModel,
    count: u32,
) -> Result<Option<ModelHierarchy>, BuildError> {
    // NOTE: no version defines the hierarchy when `hierarchyMeaning` is absent
    // (<https://hl7.org/fhir/R4B/codesystem.html>); the ecosystem suite reads nested
    // concepts as is-a, so only another stated meaning withholds subsumption.
    let is_a = model
        .hierarchy_meaning
        .is_none_or(|meaning| meaning == HierarchyMeaning::IsA);
    if !is_a {
        return Ok(None);
    }
    // NOTE: `is-not-a` selects a code that "does not have an is-a relationship with the
    // provided value" (<https://hl7.org/fhir/R4/codesystem-filter-operator.html>), so a
    // flat system is an is-a hierarchy with no edges, never a refusal.
    let by_code: BTreeMap<&str, u32> = model
        .concepts
        .iter()
        .enumerate()
        .map(|(i, c)| (c.code.as_str(), u32::try_from(i).unwrap_or(u32::MAX)))
        .collect();
    let edges: Vec<(Ordinal, Ordinal)> = model
        .concepts
        .iter()
        .enumerate()
        .flat_map(|(i, c)| {
            let child = Ordinal::new(u32::try_from(i).unwrap_or(u32::MAX));
            c.parents
                .iter()
                .filter_map(|p| by_code.get(p.as_str()).map(|&o| (child, Ordinal::new(o))))
                .collect::<Vec<_>>()
        })
        .collect();
    let hierarchy = |source| BuildError::Hierarchy {
        url: model.url.clone(),
        source,
    };
    let parents = Csr::build(count, edges).map_err(hierarchy)?;
    let closure = Closure::compute(&parents).map_err(|source| BuildError::Cycle {
        url: model.url.clone(),
        source,
    })?;
    let children = parents.transpose().map_err(hierarchy)?;
    Ok(Some(ModelHierarchy {
        parents,
        children,
        closure,
    }))
}

/// The distinct languages of `model`, its own and its designations', sorted.
fn languages_of(model: &CodeSystemModel) -> Vec<String> {
    let mut languages: BTreeSet<String> = BTreeSet::new();
    languages.extend(model.language.clone());
    for concept in &model.concepts {
        for designation in &concept.designations {
            if let Some(language) = &designation.language {
                languages.insert(language.clone());
            }
        }
    }
    languages.into_iter().collect()
}

/// `declared` plus the standard properties every provider answers.
///
/// The URIs are the standard concept properties
/// (<https://hl7.org/fhir/R4B/codesystem-concept-properties.html>).
fn with_standard_properties(declared: &[PropertyDefinition]) -> Vec<PropertyDefinition> {
    let mut properties = declared.to_vec();
    for (code, kind) in [
        (INACTIVE, PropertyKind::Boolean),
        (NOT_SELECTABLE, PropertyKind::Boolean),
        (PARENT, PropertyKind::Code),
        (CHILD, PropertyKind::Code),
    ] {
        if !properties.iter().any(|p| p.code == code) {
            properties.push(PropertyDefinition {
                code: code.to_owned(),
                uri: Some(format!("http://hl7.org/fhir/concept-properties#{code}")),
                description: None,
                kind,
            });
        }
    }
    properties
}
