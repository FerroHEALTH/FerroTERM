// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The is-a hierarchy a provider walks: parents, children, the transitive
//! closures and subsumption over them.

use std::fmt;

use concept_graph::subsumption::Outcome;

use super::{Concept, ConceptSet};

/// The hierarchy of a system whose `hierarchyMeaning` is `is-a`.
pub trait Hierarchy: fmt::Debug {
    /// The direct parents.
    fn parents(&self, concept: Concept) -> ConceptSet;
    /// Whether any direct parent of `concept` lies in `set`.
    ///
    /// This is the root test of a nested expansion, asked once per member of
    /// the selection, so the default's set per call is worth overriding wherever
    /// the adjacency is already a list.
    fn any_parent_in(&self, concept: Concept, set: &ConceptSet) -> bool {
        self.parents(concept)
            .iter()
            .any(|parent| set.contains(parent))
    }
    /// The direct children.
    fn children(&self, concept: Concept) -> ConceptSet;
    /// Every ancestor, excluding the concept.
    fn ancestors(&self, concept: Concept) -> ConceptSet;
    /// Every descendant, excluding the concept.
    fn descendants(&self, concept: Concept) -> ConceptSet;
    /// Whether `a` subsumes `b`, in the FHIR `$subsumes` vocabulary.
    fn subsumes(&self, a: Concept, b: Concept) -> Outcome {
        if a == b {
            Outcome::Equivalent
        } else if self.descendants(a).contains(b.index()) {
            Outcome::Subsumes
        } else if self.descendants(b).contains(a.index()) {
            Outcome::SubsumedBy
        } else {
            Outcome::NotSubsumed
        }
    }
}
