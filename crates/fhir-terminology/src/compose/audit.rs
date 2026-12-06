// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The codes a compose names that its code systems lack.

use crate::provider::compose::Compose;
use crate::provider::filter::FilterOperator;
use crate::provider::{CodeSystemProvider, error::ProviderError};
use crate::registry::Registry;

use super::ComposeError;

/// The codes the includes of `compose` name, by enumeration or as the value of
/// a filter on `concept` or `code`, that their code system lacks, in compose
/// order.
///
/// An include over a system the server does not hold is not this check's
/// concern: the operation reports the system.
///
/// # Errors
///
/// Returns [`ComposeError::Provider`] when a provider fails to read a code.
pub fn invalid_codes(registry: &Registry, compose: &Compose) -> Result<Vec<String>, ComposeError> {
    let mut out = Vec::new();
    for include in &compose.include {
        let Some(system) = &include.system else {
            continue;
        };
        // NOTE: a system the server does not hold is legitimately absent here; the
        // operation reports it as an unknown system.
        let Ok(resolved) = registry.resolve(&system.url, system.version.as_deref()) else {
            continue;
        };
        let provider = resolved.provider.as_ref();
        let named = include.concepts.iter().map(|concept| concept.code.as_str());
        let filtered = include
            .filters
            .iter()
            .filter(|filter| {
                matches!(filter.property.as_str(), "concept" | "code")
                    && !matches!(filter.op, FilterOperator::Regex | FilterOperator::Exists)
            })
            .flat_map(|filter| match filter.op {
                FilterOperator::In | FilterOperator::NotIn => {
                    filter.value.split(',').map(str::trim).collect::<Vec<_>>()
                }
                _ => vec![filter.value.trim()],
            });
        for code in named.chain(filtered).filter(|code| !code.is_empty()) {
            if !known(provider, code).map_err(|source| ComposeError::Provider {
                system: system.url.clone(),
                source,
            })? && !out.iter().any(|seen| seen == code)
            {
                out.push(code.to_owned());
            }
        }
    }
    Ok(out)
}

/// Whether `provider` holds `code`; a code its grammar refuses is not held.
fn known(provider: &dyn CodeSystemProvider, code: &str) -> Result<bool, ProviderError> {
    match provider.locate(code) {
        Ok(located) => Ok(located.is_some()),
        Err(ProviderError::InvalidCode { .. }) => Ok(false),
        Err(error) => Err(error),
    }
}
