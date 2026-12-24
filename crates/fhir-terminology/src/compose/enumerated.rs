// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! An include that names its concepts.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::{ComposeError, Options};
use crate::provider::compose::Include;
use crate::provider::matched::TextMatch;
use crate::provider::{CodeSystemProvider, ConceptSet, error::ProviderError};

/// What one include selects: the concept set with the compose's display
/// overrides and spellings, by ordinal.
pub(super) struct Selected {
    pub(super) set: ConceptSet,
    /// The enumerated concepts in the order the include named them, or `None`
    /// when the include stated a filter and named no concept.
    pub(super) stated: Option<Vec<u32>>,
    /// Whether the criteria admit codes the set does not hold.
    pub(super) unclosed: bool,
    /// Why the system says so, when it says.
    pub(super) unclosed_reason: Option<String>,
    pub(super) overrides: BTreeMap<u32, String>,
    pub(super) spellings: BTreeMap<u32, String>,
    /// The enumerated codes the system lacks, in the order the include named them.
    pub(super) unknown: Vec<String>,
    /// What the text filter matched in the system, when the request has one.
    pub(super) matched: Option<Box<TextMatch>>,
}

/// The concepts `include` names, in the order it names them, with its
/// display overrides and the spellings it used.
pub(super) fn enumerated(
    provider: &Arc<dyn CodeSystemProvider>,
    include: &Include,
    options: &Options,
) -> Result<Selected, ComposeError> {
    let system = provider.identity().url.clone();
    let failed = |source: ProviderError| ComposeError::Provider {
        system: system.clone(),
        source,
    };
    let mut overrides = BTreeMap::new();
    let mut spellings = BTreeMap::new();
    let mut stated: Vec<u32> = Vec::new();
    let mut set = ConceptSet::new();
    let mut unknown = Vec::new();
    for concept in &include.concepts {
        // NOTE: a code the system lacks leaves the expansion, and the expansion says so
        // in an `expansion-issue` (the ecosystem's `simple-expand-enum-invalid` case).
        let Some(located) = provider.locate(&concept.code).map_err(failed)? else {
            unknown.push(concept.code.clone());
            continue;
        };
        if options.exclude_post_coordinated && provider.is_postcoordinated(located.concept) {
            continue;
        }
        if set.insert(located.concept.index()) {
            stated.push(located.concept.index());
        }
        if let Some(display) = &concept.display {
            overrides.insert(located.concept.index(), display.clone());
        }
        // NOTE: an expression in normal form locates under the spelling it was
        // sent in, which still differs from the code its handle reads back.
        if (located.code != concept.code || provider.is_postcoordinated(located.concept))
            && provider.keeps_spelling(&concept.code, &located)
        {
            spellings.insert(located.concept.index(), concept.code.clone());
        }
    }
    // An include that names its concepts is closed: the codes it lists are
    // the members, whatever else the system admits.
    Ok(Selected {
        set,
        stated: Some(stated),
        unclosed: false,
        unclosed_reason: None,
        overrides,
        spellings,
        unknown,
        matched: None,
    })
}
