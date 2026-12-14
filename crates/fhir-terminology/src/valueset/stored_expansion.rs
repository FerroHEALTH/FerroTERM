// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The expansion a `ValueSet` resource carries (`ValueSet.expansion`).
//!
//! An expansion is "a record of the set of codes in the value set at a point
//! in time under a given set of conditions"
//! (<https://hl7.org/fhir/R5/valueset-definitions.html#ValueSet.expansion>).

use std::sync::Arc;

use crate::compose::{ComposeError, Item};
use crate::fhir_codesystem::provider::{BuildError, FhirCodeSystem};
use crate::language;
use crate::provider::code_system::{CodeSystemModel, ConceptEntry, Supplementing};
use crate::provider::compose::{Compose, ConceptRef, Include, SystemRef};
use crate::provider::declaration::ContentMode;
use crate::provider::{CodeSystemProvider, Designation, Property, PropertyValue};
use crate::text_match::same_language;
use crate::valueset::expansion::ExpansionProperty;

/// The language of a stored expansion that records none and whose value set
/// states none.
// NOTE: no specification fixes it; the ecosystem's `stored-expansion-expand-lang-en` and
// `-refuse-lang` cases read such an expansion as English.
const DEFAULT_LANGUAGE: &str = "en";

/// Why a stored expansion cannot answer a request (the ecosystem's
/// `VALUESET_STORED_EXPANSION_*` message ids).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoredRefusal {
    /// It is only part of an expansion.
    Partial,
    /// It was made with a parameter value the request does not share.
    Parameter,
    /// It lacks content the request asks for.
    Missing,
    /// It was made from a code system version the request does not accept.
    Version,
}

/// A request a stored expansion cannot answer, and why.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{message}")]
pub struct Refusal {
    /// Why.
    pub reason: StoredRefusal,
    /// The explanation.
    pub message: String,
}

/// A stored expansion, as the resource states it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StoredExpansion {
    /// `expansion.total`.
    pub total: Option<i64>,
    /// `expansion.offset`: present only on "a partial view into the
    /// expansion".
    pub offset: Option<i64>,
    /// `expansion.parameter`: "the parameters that affect the $expand
    /// operation", each value as its text.
    pub parameters: Vec<StoredParameter>,
    /// `expansion.property` (R5; the cross-version extension in R4 and R4B).
    pub properties: Vec<ExpansionProperty>,
    /// `expansion.contains`.
    pub contains: Vec<StoredEntry>,
}

/// One `expansion.parameter`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredParameter {
    /// `name`.
    pub name: String,
    /// `value[x]`, as its text.
    pub value: String,
}

/// One `expansion.contains` entry, with its children.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StoredEntry {
    /// `system`.
    pub system: Option<String>,
    /// `version`.
    pub version: Option<String>,
    /// `code`; an entry without one is a grouper that holds only children.
    pub code: Option<String>,
    /// `display`.
    pub display: Option<String>,
    /// `inactive`.
    pub inactive: bool,
    /// `abstract`.
    pub abstract_concept: bool,
    /// `designation`.
    pub designations: Vec<Designation>,
    /// `property` (R5; the cross-version extension in R4 and R4B).
    pub properties: Vec<Property>,
    /// `contains`.
    pub contains: Vec<StoredEntry>,
}

impl StoredExpansion {
    /// The number of concepts at every depth: the entries with a code.
    #[must_use]
    pub fn size(&self) -> usize {
        count(&self.contains)
    }

    /// The values of the parameter `name`, in order.
    pub fn values<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a str> + 'a {
        self.parameters
            .iter()
            .filter(move |p| p.name == name)
            .map(|p| p.value.as_str())
    }

    /// The boolean parameter `name`, `false` when it is not recorded: an
    /// expansion is made with each parameter it does not record at its
    /// default, and every boolean `$expand` parameter defaults to `false`
    /// (<https://hl7.org/fhir/R5/valueset-operation-expand.html>).
    #[must_use]
    pub fn flag(&self, name: &str) -> bool {
        self.values(name).any(|v| v == "true")
    }

    /// Whether the resource holds only part of an expansion: it sits at an
    /// offset, holds fewer entries than its total, or states no total and as
    /// many entries as the `count` it was made with.
    #[must_use]
    pub fn is_partial(&self) -> bool {
        let size = i64::try_from(self.size()).unwrap_or(i64::MAX);
        let paged = self.offset.is_some_and(|offset| offset > 0);
        let short = self.total.is_some_and(|total| total > size);
        // NOTE: `count` is an `integer` parameter of `$expand`, so a recorded value that
        // does not parse states no page size and leaves the test to the total.
        let counted = self.total.is_none()
            && self
                .values("count")
                .filter_map(|count| count.parse::<i64>().ok())
                .any(|count| size >= count);
        paged || short || counted
    }
}

fn count(entries: &[StoredEntry]) -> usize {
    entries
        .iter()
        .map(|entry| usize::from(entry.code.is_some()) + count(&entry.contains))
        .sum()
}

impl StoredExpansion {
    /// Refuses a stored expansion that is only part of an expansion; `name` is
    /// the value set's canonical, for the message.
    ///
    /// # Errors
    ///
    /// Returns a [`StoredRefusal::Partial`] refusal when [`Self::is_partial`].
    pub fn check_whole(&self, name: &str) -> Result<(), Refusal> {
        if self.is_partial() {
            return Err(Refusal {
                reason: StoredRefusal::Partial,
                message: format!(
                    "The value set '{name}' carries only part of an expansion, so it cannot be expanded from it"
                ),
            });
        }
        Ok(())
    }

    /// Refuses a display language the expansion was not made in: the
    /// `displayLanguage` it records, else the value set's `language`
    /// (`value_set_language`), else English.
    ///
    /// # Errors
    ///
    /// Returns a [`StoredRefusal::Parameter`] refusal when the most preferred
    /// range of `requested` is another language.
    pub fn check_language(
        &self,
        name: &str,
        value_set_language: Option<&str>,
        requested: Option<&str>,
    ) -> Result<(), Refusal> {
        let Some(requested) = requested else {
            return Ok(());
        };
        let made = self
            .values("displayLanguage")
            .next()
            .or(value_set_language)
            .unwrap_or(DEFAULT_LANGUAGE);
        match language::ranges(requested).first() {
            Some(first) if first.tag != "*" && !same_language(&first.tag, made) => Err(Refusal {
                reason: StoredRefusal::Parameter,
                message: format!(
                    "The stored expansion of the value set '{name}' was made with a different value of the parameter displayLanguage"
                ),
            }),
            _ => Ok(()),
        }
    }

    /// The version the expansion records for `system`: the entry's own, else
    /// its `used-codesystem` parameter.
    fn version_of(&self, entry: &StoredEntry, system: &str) -> Option<String> {
        entry.version.clone().or_else(|| {
            self.values("used-codesystem")
                .map(split)
                .find(|(url, _)| *url == system)
                .and_then(|(_, version)| version.map(str::to_owned))
        })
    }

    /// The expansion as an enumerating compose: one include per code system
    /// version its entries name, so a membership question is answered by the
    /// code systems themselves.
    #[must_use]
    pub fn compose(&self) -> Compose {
        let mut include: Vec<Include> = Vec::new();
        for (system, version, entry) in self.coded() {
            let concept = ConceptRef {
                code: entry.code.clone().unwrap_or_default(),
                ..ConceptRef::default()
            };
            let same = |i: &&mut Include| {
                i.system
                    .as_ref()
                    .is_some_and(|s| s.url == system && s.version == version)
            };
            match include.iter_mut().find(same) {
                Some(existing) => existing.concepts.push(concept),
                None => include.push(Include {
                    system: Some(SystemRef {
                        url: system.to_owned(),
                        version,
                    }),
                    concepts: vec![concept],
                    ..Include::default()
                }),
            }
        }
        Compose {
            include,
            ..Compose::default()
        }
    }

    /// The coded entries at every depth in document order, each as an
    /// expansion item of depth `0` that comes from a stored expansion.
    #[must_use]
    pub fn items(&self) -> Vec<Item> {
        self.coded()
            .into_iter()
            .map(|(system, version, entry)| Item {
                system: system.to_owned(),
                version: version.unwrap_or_default(),
                code: entry.code.clone().unwrap_or_default(),
                display: entry.display.clone(),
                inactive: entry.inactive,
                abstract_concept: entry.abstract_concept,
                deprecated: false,
                depth: 0,
                stored: true,
                supplements: Vec::new(),
            })
            .collect()
    }

    /// Every entry with a system and a code, at every depth in document order,
    /// with the version the expansion records for it.
    fn coded(&self) -> Vec<(&str, Option<String>, &StoredEntry)> {
        let mut out = Vec::new();
        let mut stack: Vec<&StoredEntry> = self.contains.iter().rev().collect();
        while let Some(entry) = stack.pop() {
            if let (Some(system), Some(_)) = (entry.system.as_deref(), &entry.code) {
                out.push((system, self.version_of(entry, system), entry));
            }
            stack.extend(entry.contains.iter().rev());
        }
        out
    }
}

/// A provider holding exactly `items`, the codes a stored expansion lists for
/// one code system version the server does not hold.
// NOTE: only the selection of the value set that carries the expansion reads it, and
// that selection may draw on nothing but these codes, so their system is complete for it.
///
/// # Errors
///
/// Returns [`BuildError`] when the provider cannot be built.
pub fn provider(
    url: &str,
    version: &str,
    items: &[&Item],
) -> Result<Arc<dyn CodeSystemProvider>, BuildError> {
    let concepts = items
        .iter()
        .map(|item| {
            let mut properties = Vec::new();
            if item.inactive {
                properties.push(Property {
                    code: String::from("status"),
                    value: Some(PropertyValue::Code(String::from("inactive"))),
                    ..Property::default()
                });
            }
            if item.abstract_concept {
                properties.push(Property {
                    code: String::from("notSelectable"),
                    value: Some(PropertyValue::Boolean(true)),
                    ..Property::default()
                });
            }
            ConceptEntry {
                code: item.code.clone(),
                display: item.display.clone(),
                definition: None,
                designations: Vec::new(),
                standards_status: None,
                properties,
                echoes: crate::provider::compose::Echoes::default(),
                parents: Vec::new(),
            }
        })
        .collect();
    let model = CodeSystemModel {
        id: None,
        url: url.to_owned(),
        version: version.to_owned(),
        name: None,
        title: None,
        language: None,
        status: String::from("active"),
        version_algorithm: None,
        experimental: None,
        date: None,
        publisher: None,
        description: None,
        standards_status: None,
        content: ContentMode::Complete,
        case_sensitive: true,
        hierarchy_meaning: None,
        compositional: false,
        version_needed: false,
        supplements: None,
        supplementing: Supplementing::default(),
        reserved_code_spaces: Vec::new(),
        properties: Vec::new(),
        filters: Vec::new(),
        concepts,
    };
    Ok(Arc::new(FhirCodeSystem::new(model)?))
}

/// A canonical's URL and version.
#[must_use]
pub fn split(canonical: &str) -> (&str, Option<&str>) {
    match canonical.split_once('|') {
        Some((url, version)) => (url, Some(version)),
        None => (canonical, None),
    }
}

/// A provider holding the codes `items` lists for the system version of
/// `item`, a code of a stored expansion.
///
/// # Errors
///
/// Returns [`ComposeError::StoredCodes`] when the provider cannot be built.
pub fn listed(items: &[Item], item: &Item) -> Result<Arc<dyn CodeSystemProvider>, ComposeError> {
    let listed: Vec<&Item> = items
        .iter()
        .filter(|other| other.system == item.system && other.version == item.version)
        .collect();
    provider(&item.system, &item.version, &listed).map_err(|source| ComposeError::StoredCodes {
        system: item.system.clone(),
        source,
    })
}
