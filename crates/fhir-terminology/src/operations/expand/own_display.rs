// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The code system's display of a code the value set gives its own display
//! for, kept in the expansion as a designation.

use super::super::OperationError;
use super::super::sources::Sources;
use crate::compose::Item;
use crate::language;
use crate::provider::compose::Compose;
use crate::provider::{Designation, DesignationUse};

/// SNOMED CT `900000000000003001` |Fully specified name|, the use the
/// specification's example gives the code system's display, which states the
/// use as a system and a code.
const FULLY_SPECIFIED_NAME: (&str, &str) = ("http://snomed.info/sct", "900000000000003001");

/// The designation that carries the code system's display of `item`, when
/// `compose` enumerates the code with a display of its own that the
/// expansion shows in its place.
///
/// # Errors
///
/// Returns [`OperationError`] when the code system's provider cannot be read.
// NOTE: tx-ecosystem IG requirements.md at c624672, `$expand`, Core behaviour: the value set's display is the
// expansion's, and the code system's "SHALL be returned as a designation" with the use SNOMED CT 900000000000003001.
pub(super) fn designation(
    sources: &Sources<'_>,
    compose: &Compose,
    item: &Item,
) -> Result<Option<Designation>, OperationError> {
    let Some(own) = own_display(compose, item) else {
        return Ok(None);
    };
    if item.display.as_deref() != Some(own) {
        return Ok(None);
    }
    let resolved = sources
        .registry
        .resolve(&item.system, Some(&item.version))?;
    let provider = resolved.provider.as_ref();
    let Some(located) = provider.locate(&item.code)? else {
        return Ok(None);
    };
    // NOTE: where the value set's display is the code system's, the designation "MAY be left out".
    let Some(base) = provider
        .spelled_display(located.concept, &item.code, None)?
        .filter(|base| base != own)
    else {
        return Ok(None);
    };
    let (system, code) = FULLY_SPECIFIED_NAME;
    Ok(Some(Designation {
        language: language::answered(provider, None),
        use_: Some(DesignationUse {
            system: String::from(system),
            code: String::from(code),
            display: None,
        }),
        value: base,
        standards_status: None,
    }))
}

/// The display `compose` gives `item` where it enumerates the code.
fn own_display<'c>(compose: &'c Compose, item: &Item) -> Option<&'c str> {
    compose
        .include
        .iter()
        .filter(|include| {
            include
                .system
                .as_ref()
                .is_some_and(|system| system.url == item.system)
        })
        .flat_map(|include| &include.concepts)
        .find(|concept| concept.code == item.code)
        .and_then(|concept| concept.display.as_deref())
}
