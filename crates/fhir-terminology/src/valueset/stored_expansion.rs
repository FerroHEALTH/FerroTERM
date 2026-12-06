// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The expansion a `ValueSet` resource carries (`ValueSet.expansion`).
//!
//! An expansion is "a record of the set of codes in the value set at a point
//! in time under a given set of conditions"
//! (<https://hl7.org/fhir/R5/valueset-definitions.html#ValueSet.expansion>).

use crate::provider::{Designation, Property};
use crate::valueset::expansion::ExpansionProperty;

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
