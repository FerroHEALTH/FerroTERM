// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! What a text filter matched in one code system, and how well.

use std::collections::BTreeMap;

use designation_index::rank::Rank;
use roaring::RoaringBitmap;

use super::ConceptSet;

/// The concepts a text filter matched, with what ranks them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TextMatch {
    /// Every concept that matched.
    pub concepts: ConceptSet,
    /// What the system ranks the matches by.
    pub(crate) evidence: Evidence,
    /// The best rank the designations of the supplements in use give a concept.
    pub(crate) supplemented: BTreeMap<u32, Rank>,
}

/// What a system ranks its matches by.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) enum Evidence {
    /// Nothing: the matches keep the system's concept order.
    #[default]
    None,
    /// The matching designations of a built index, and the length of the text
    /// searched for.
    Designations {
        designations: RoaringBitmap,
        searched: u16,
    },
    /// The rank of each concept, for a system that reads its terms one by one.
    Concepts(BTreeMap<u32, Rank>),
}

impl TextMatch {
    /// Matches in the system's concept order.
    #[must_use]
    pub fn unranked(concepts: ConceptSet) -> Self {
        Self {
            concepts,
            ..Self::default()
        }
    }

    /// The best `wanted` concepts of `within` by the ranks of
    /// [`Evidence::Concepts`], then in concept order; none for other evidence.
    pub(crate) fn best_of_concepts(&self, within: &ConceptSet, wanted: usize) -> Vec<(Rank, u32)> {
        let Evidence::Concepts(ranks) = &self.evidence else {
            return Vec::new();
        };
        let mut best: Vec<(Rank, u32)> = ranks
            .iter()
            .filter(|(concept, _)| within.contains(**concept))
            .map(|(concept, rank)| (*rank, *concept))
            .collect();
        best.sort_unstable();
        best.truncate(wanted);
        best
    }
}
