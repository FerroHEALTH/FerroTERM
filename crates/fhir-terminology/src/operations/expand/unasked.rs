// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The properties an expansion entry carries unasked
//! (`Declaration::expansion_properties`).

use std::sync::Arc;

use crate::compose::Item;
use crate::operations::sources::Sources;
use crate::provider::{CodeSystemProvider, Property, PropertyValue};

/// The code system version the last entry came from.
struct Held<'a> {
    system: &'a str,
    version: &'a str,
    provider: Option<Arc<dyn CodeSystemProvider>>,
}

/// The properties each entry of a code system version carries unasked,
/// resolved once per run of entries from the same version.
#[derive(Default)]
pub(super) struct Unasked<'a> {
    held: Option<Held<'a>>,
}

impl<'a> Unasked<'a> {
    /// The property codes `item` carries whether or not they were asked for.
    pub(super) fn of(&mut self, sources: &Sources<'_>, item: &'a Item) -> &[String] {
        let same = self
            .held
            .as_ref()
            .is_some_and(|held| held.system == item.system && held.version == item.version);
        if !same {
            // NOTE: an entry of a system this server does not serve legitimately has no
            // provider, and so no properties it carries unasked.
            let provider = sources
                .registry
                .resolve(&item.system, Some(&item.version))
                .ok()
                .map(|resolved| resolved.provider);
            self.held = Some(Held {
                system: &item.system,
                version: &item.version,
                provider,
            });
        }
        match self.held.as_ref().and_then(|held| held.provider.as_ref()) {
            Some(provider) => &provider.declaration().expansion_properties,
            None => &[],
        }
    }
}

/// Adds the `status` an inactive or deprecated `item` carries unasked, where
/// `properties` has none.
///
/// "the status property may also be used to indicate that a concept is
/// inactive" (<https://hl7.org/fhir/R5/codesystem.html#defined-props>), so a
/// system stating only `inactive` still answers a status.
pub(super) fn status(item: &Item, properties: &mut Vec<Property>) {
    if properties.iter().any(|p| p.code == "status") {
        return;
    }
    let status = if item.inactive {
        "inactive"
    } else if item.deprecated {
        // NOTE: the ecosystem's `known-properties` cases state a deprecated concept's
        // status in an expansion as an inactive one's (test cases 1.12.0).
        "deprecated"
    } else {
        return;
    };
    properties.push(Property {
        code: String::from("status"),
        value: Some(PropertyValue::Code(String::from(status))),
        ..Property::default()
    });
}
