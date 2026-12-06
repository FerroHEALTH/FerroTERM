// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! What an expansion reports about itself (`expansion-issue`).

use crate::compose::Expansion;
use crate::operations::sources::Sources;
use crate::valueset::expansion::ExpansionIssue;

/// The issues of `expansion`: each enumerated code its system lacks, and each
/// code system it used that shares its url with a supplement.
pub(super) fn of(sources: &Sources<'_>, expansion: &Expansion) -> Vec<ExpansionIssue> {
    // NOTE: the ecosystem's `simple-expand-enum-invalid` case expands a value set that
    // names a code its system lacks without that code, with this warning (test cases 1.12.0).
    let mut out: Vec<ExpansionIssue> = expansion
        .unknown_codes
        .iter()
        .map(|unknown| ExpansionIssue {
            severity: "warning",
            code: "code-invalid",
            kind: "invalid-code",
            message_id: "VALUESET_EXPANSION_INCLUDE_UNKNOWN_CODE",
            text: format!(
                "The code '{}' is not in the code system '{}|{}', so the expansion leaves it out",
                unknown.code, unknown.system, unknown.version
            ),
        })
        .collect();
    // NOTE: the ecosystem's `supplement-url-expand-v1` case warns about a supplement that
    // shares its code system's url wherever the code system is expanded (test cases 1.12.0).
    for used in &expansion.versions {
        if let Some(supplement) = sources.registry.supplement_named(&used.url) {
            let canonical = match &supplement.version {
                Some(version) => format!("{}|{version}", used.url),
                None => used.url.clone(),
            };
            out.push(ExpansionIssue {
                severity: "warning",
                code: "invalid",
                kind: "version-error",
                message_id: "CODESYSTEM_CS_SUPP_SAME_URL",
                text: format!(
                    "The supplement '{canonical}' has the url of the code system it supplements, so the url names two resources"
                ),
            });
        }
    }
    out
}
