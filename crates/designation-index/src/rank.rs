// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The order of a search's matches: the name that is the searched text first,
//! then the shortest names.
//!
//! No specification fixes an order for a text search: FHIR delegates the
//! interpretation of `filter` to the server
//! (<https://hl7.org/fhir/R4B/valueset-operation-expand.html>), and SNOMED
//! International's own server ranks by matched-term length
//! (<https://github.com/IHTSDO/snowstorm/blob/master/docs/search.md>). Our own
//! design.

use roaring::RoaringBitmap;

use crate::index::TextIndex;

/// How well a term matches, the best first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Tier {
    /// The term is as long as the searched text, so it is the text itself, its
    /// words in any order.
    Exact,
    /// The term is a display of its concept.
    Display,
    /// The term is another designation of its concept.
    Designation,
}

/// The rank of one match: its tier, then the length of its term in
/// characters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Rank {
    /// The tier.
    pub tier: Tier,
    /// The length of the matched term, capped at `u16::MAX`.
    pub length: u16,
}

impl Rank {
    /// The rank of a term of `length` characters that matches a text of
    /// `searched` characters.
    #[must_use]
    pub const fn of(length: u16, searched: u16, display: bool) -> Self {
        let tier = if length <= searched {
            Tier::Exact
        } else if display {
            Tier::Display
        } else {
            Tier::Designation
        };
        Self { tier, length }
    }
}

/// The length of `text` in characters, one space between its words, capped at
/// `u16::MAX`.
#[must_use]
pub fn length(text: &str) -> u16 {
    let spaced = text.split_whitespace().map(|word| word.chars().count());
    let (words, characters) = spaced.fold((0_usize, 0_usize), |(words, characters), word| {
        (words.saturating_add(1), characters.saturating_add(word))
    });
    u16::try_from(characters.saturating_add(words.saturating_sub(1))).unwrap_or(u16::MAX)
}

/// What the ranking of one search needs beside its matches.
#[derive(Debug, Clone, Copy)]
pub struct Ranking<'a> {
    /// The length of the searched text ([`length`]).
    pub searched: u16,
    /// The designation uses that are a display, `None` when the index cannot
    /// tell and every use counts as one.
    pub display_uses: Option<&'a [u32]>,
}

/// The concepts a walk has met, one bit each: a deep page meets thousands in
/// no order, which a compressed set inserts slowly.
struct Seen(Vec<u64>);

impl Seen {
    /// Room for every concept of `within`.
    fn over(within: &RoaringBitmap) -> Self {
        let words = within.max().map_or(0, |last| (last >> 6).saturating_add(1));
        Self(vec![0; usize::try_from(words).unwrap_or(usize::MAX)])
    }

    /// Marks `concept`; whether it was met for the first time. A concept past
    /// the last of `within` is never new.
    fn insert(&mut self, concept: u32) -> bool {
        let word = usize::try_from(concept >> 6)
            .ok()
            .and_then(|at| self.0.get_mut(at));
        word.is_some_and(|word| {
            let bit = 1_u64 << (concept & 63);
            let fresh = *word & bit == 0;
            *word |= bit;
            fresh
        })
    }
}

impl TextIndex {
    /// The best `wanted` concepts among `within` that a designation of
    /// `matches` names, each once at its best rank: by [`Rank`], then in
    /// designation order.
    ///
    /// The walk reads the designations by term length from the shortest and
    /// stops at `wanted`, so a page costs the lengths it reaches and never a
    /// sort of every match.
    #[must_use]
    pub fn ranked(
        &self,
        matches: &RoaringBitmap,
        ranking: Ranking<'_>,
        within: &RoaringBitmap,
        wanted: usize,
    ) -> Vec<(Rank, u32)> {
        let displays = ranking.display_uses.map(|uses| self.of_uses(uses));
        let mut out = Vec::new();
        let mut seen = Seen::over(within);
        for tier in [Tier::Exact, Tier::Display, Tier::Designation] {
            let pool = match (tier, &displays) {
                (Tier::Exact, _) | (Tier::Display, None) => None,
                (Tier::Display, Some(displays)) => Some(matches & displays),
                (Tier::Designation, Some(displays)) => Some(matches - displays),
                (Tier::Designation, None) => continue,
            };
            let pool = pool.as_ref().unwrap_or(matches);
            for (length, designations) in self.lengths() {
                if (*length <= ranking.searched) != (tier == Tier::Exact) {
                    continue;
                }
                for designation in designations & pool {
                    if out.len() >= wanted {
                        return out;
                    }
                    let Some(entry) = self.entry(designation) else {
                        continue;
                    };
                    let concept = entry.concept.index();
                    if seen.insert(concept) && within.contains(concept) {
                        let rank = Rank {
                            tier,
                            length: *length,
                        };
                        out.push((rank, concept));
                    }
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use concept_graph::ordinal::Ordinal;
    use roaring::RoaringBitmap;

    use super::{Ranking, length};
    use crate::index::{IndexBuilder, Input, Query, TextIndex};

    const NAME: u32 = 0;
    const OTHER: u32 = 1;

    /// Invented names in code order: the name searched for stands last but one.
    fn index() -> TextIndex {
        let mut builder = IndexBuilder::default();
        for (concept, term, use_ordinal) in [
            (0, "Weak pump of the left side", NAME),
            (0, "Heart wheeze", OTHER),
            (1, "Wheeze in the night, mild", NAME),
            (2, "Mild wheeze", NAME),
            (3, "Wheeze", NAME),
            (3, "Wheeze illness", OTHER),
            (4, "Common winter fever", NAME),
            (4, "Whe", OTHER),
        ] {
            builder
                .add(&Input {
                    concept: Ordinal::new(concept),
                    index: 0,
                    term,
                    language: "en",
                    use_ordinal,
                    active: true,
                    refsets: &[],
                })
                .expect("adds");
        }
        builder.build().expect("builds")
    }

    fn ranked(text: &str, uses: Option<&[u32]>, within: &RoaringBitmap, wanted: usize) -> Vec<u32> {
        let index = index();
        let matches = index.matches(&Query {
            text: text.to_owned(),
            ..Query::default()
        });
        let ranking = Ranking {
            searched: length(text),
            display_uses: uses,
        };
        index
            .ranked(&matches, ranking, within, wanted)
            .into_iter()
            .map(|(_, concept)| concept)
            .collect()
    }

    #[test]
    fn the_exact_name_comes_first_then_displays_then_other_names_by_length() {
        let all: RoaringBitmap = (0..5).collect();
        assert_eq!(ranked("wheeze", Some(&[NAME]), &all, 10), vec![3, 2, 1, 0]);
        // Any designation that is the text itself comes first.
        assert_eq!(ranked("whe", Some(&[NAME]), &all, 10), vec![4, 3, 2, 1, 0]);
        // An index that cannot tell a display ranks by length alone.
        assert_eq!(ranked("wheeze", None, &all, 10), vec![3, 2, 0, 1]);
    }

    #[test]
    fn a_page_is_the_start_of_the_whole_order_within_the_selection() {
        let selected: RoaringBitmap = [0, 1, 3].into_iter().collect();
        let whole = ranked("wheeze", Some(&[NAME]), &selected, usize::MAX);
        assert_eq!(whole, vec![3, 1, 0]);
        for wanted in 0..=whole.len() {
            assert_eq!(
                ranked("wheeze", Some(&[NAME]), &selected, wanted),
                whole.iter().copied().take(wanted).collect::<Vec<_>>()
            );
        }
    }

    #[test]
    fn the_length_of_a_text_counts_one_space_between_words() {
        assert_eq!(length("  heart   failure "), 13);
        assert_eq!(length(""), 0);
    }
}
