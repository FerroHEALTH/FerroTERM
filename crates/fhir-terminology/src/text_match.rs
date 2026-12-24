// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! Word-prefix matching over designations without a built text index.
//!
//! The fold and the word rules are `designation-index`'s, so a resource-backed
//! system and an indexed edition answer a text filter alike.

use std::collections::BTreeMap;

use designation_index::rank::{Rank, Tier, length};
use designation_index::tokenize::{fold, prefixes};

use crate::provider::ConceptSet;
use crate::provider::code_system::CodeSystemModel;
use crate::provider::matched::{Evidence, TextMatch};

/// Whether every query word is a prefix of some word of some term.
#[must_use]
pub fn matches_all(words: &[String], terms: &[&str]) -> bool {
    if words.is_empty() {
        return true;
    }
    let folded: Vec<String> = terms.iter().map(|t| fold(t)).collect();
    words.iter().all(|word| {
        folded.iter().any(|term| {
            term.split(|c: char| !c.is_alphanumeric())
                .any(|t| t.starts_with(word.as_str()))
        })
    })
}

/// The best rank a term gives the concept it names.
///
/// `words` are the query words of a text of `searched` characters, and each of
/// `terms` says whether it is the display. A concept whose terms hold the words
/// only between them ranks last.
pub(crate) fn best_rank(words: &[String], searched: u16, terms: &[(&str, bool)]) -> Rank {
    terms
        .iter()
        .filter(|(term, _)| matches_all(words, &[term]))
        .map(|(term, display)| Rank::of(length(term), searched, *display))
        .min()
        .unwrap_or(Rank {
            tier: Tier::Designation,
            length: u16::MAX,
        })
}

/// The concepts of `model` with a term in `language` that holds every word of
/// `text`, each with its best rank.
pub(crate) fn search(model: &CodeSystemModel, text: &str, language: Option<&str>) -> TextMatch {
    let words = prefixes(text);
    let searched = length(text);
    let own = model.language.as_deref();
    let mut hits = ConceptSet::new();
    let mut ranks = BTreeMap::new();
    for (i, entry) in model.concepts.iter().enumerate() {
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
                    (Some(wanted), Some(l)) => same_language(l, wanted),
                    (Some(_), None) => false,
                    (None, Some(l)) => own.is_some_and(|own| same_language(l, own)),
                    (None, None) => true,
                })
                .map(|d| d.value.as_str()),
        );
        if matches_all(&words, &terms) {
            let index = u32::try_from(i).unwrap_or(u32::MAX);
            let named: Vec<(&str, bool)> = terms
                .iter()
                .enumerate()
                .map(|(at, term)| (*term, at < displays))
                .collect();
            hits.insert(index);
            ranks.insert(index, best_rank(&words, searched, &named));
        }
    }
    TextMatch {
        concepts: hits,
        evidence: Evidence::Concepts(ranks),
        supplemented: BTreeMap::new(),
    }
}

/// Whether two BCP 47 tags share a primary language subtag, case-insensitively.
#[must_use]
pub fn same_language(a: &str, b: &str) -> bool {
    let primary = |t: &str| t.split(['-', '_']).next().unwrap_or(t).to_ascii_lowercase();
    primary(a) == primary(b)
}

#[cfg(test)]
mod tests {
    use designation_index::rank::Tier;
    use designation_index::tokenize::prefixes;

    use super::{best_rank, matches_all, same_language};

    #[test]
    fn the_exact_term_ranks_before_the_display_and_words_apart_rank_last() {
        let words = prefixes("heart failure");
        let rank = |terms: &[(&str, bool)]| best_rank(&words, 13, terms);
        assert_eq!(rank(&[("Heart failure", false)]).tier, Tier::Exact);
        assert!(rank(&[("Heart failure, mild", true)]) < rank(&[("Heart failures", false)]));
        assert!(rank(&[("Heart failures", false)]) < rank(&[("Heart", true), ("Failure", false)]));
    }

    #[test]
    fn prefixes_match_folded_words_in_any_order() {
        let words = prefixes("Fail HEART");
        assert!(matches_all(&words, &["Heart failure"]));
        assert!(!matches_all(&words, &["Heart"]));
        assert!(matches_all(&prefixes("meni"), &["Ménière's disease"]));
        assert!(matches_all(&prefixes(""), &[]));
        assert!(same_language("en-GB", "EN"));
        assert!(!same_language("nl", "en"));
    }
}
