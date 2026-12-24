// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! One page of a text search, the best match first.
//!
//! "The interpretation of this is delegated to the server"
//! (<https://hl7.org/fhir/R4B/valueset-operation-expand.html>, `filter`), and
//! no version fixes the meaning of an expansion's order
//! (<https://hl7.org/fhir/R4B/valueset.html>), so the rank is our own design:
//! `designation_index::rank`. It orders a filter's concepts alone. An include
//! that names its concepts, and a value set it refers to, state an order, which
//! the expansion keeps.

use designation_index::rank::Rank;

use super::page::materialize;
use super::{ComposeError, Gathered, Options, Page, Segment, Selection, SelectionKey};
use crate::provider::ConceptSet;

/// Whether the page of `gathered` is ranked: a text search over selections no
/// include ordered.
pub(super) fn ranks(options: &Options, gathered: &Gathered) -> bool {
    options
        .text
        .as_deref()
        .is_some_and(|text| !text.trim().is_empty())
        && gathered.selections.values().all(|selection| {
            selection
                .segments
                .iter()
                .all(|segment| matches!(segment, Segment::Selected(_)))
        })
}

/// The page `options` asks for: every ranked match by its rank, equal ranks in
/// the order the compose names their systems, then the matches without a rank
/// in concept order.
///
/// The order depends on the content served and the request alone, so pages
/// partition the expansion.
pub(super) fn ranked(options: &Options, gathered: &Gathered) -> Result<Page, ComposeError> {
    let remaining = options.count.unwrap_or(usize::MAX);
    let wanted = options.offset.saturating_add(remaining);
    let named: Vec<(&SelectionKey, &Selection)> = gathered
        .order
        .iter()
        .filter_map(|key| Some((key, gathered.selections.get(key)?)))
        .collect();
    let mut best: Vec<(Rank, usize, u32)> = Vec::new();
    for (place, (_, selection)) in named.iter().enumerate() {
        let Some(matched) = &selection.matched else {
            continue;
        };
        let found = selection.provider.best(matched, &selection.set, wanted);
        best.extend(found.into_iter().map(|(rank, index)| (rank, place, index)));
    }
    // The sort is stable, so each system keeps its own order among equal ranks.
    best.sort_by_key(|(rank, place, _)| (*rank, *place));
    let mut order: Vec<(usize, u32)> = best
        .into_iter()
        .map(|(_, place, index)| (place, index))
        .take(wanted)
        .collect();
    // Fewer than `wanted` means that every ranked match is in `order`.
    for (place, (_, selection)) in named.iter().enumerate() {
        if order.len() >= wanted {
            break;
        }
        let taken: ConceptSet = order
            .iter()
            .filter(|(at, _)| *at == place)
            .map(|(_, index)| *index)
            .collect();
        let missing = wanted.saturating_sub(order.len());
        order.extend(
            (&selection.set - &taken)
                .iter()
                .take(missing)
                .map(|index| (place, index)),
        );
    }
    let mut items = Vec::new();
    for (place, index) in order.into_iter().skip(options.offset).take(remaining) {
        if let Some(((url, version), selection)) = named.get(place) {
            items.push(materialize(url, version, selection, index, 0, options)?);
        }
    }
    Ok(Page {
        items,
        nested: false,
    })
}
