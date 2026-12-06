// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The `not-found` answer for a code system the server does not serve, as
//! `$validate-code` reports it.

use super::Issue;
use super::message_id::MessageId;

/// A system the server does not serve, as `x-caused-by-unknown-system` names it.
///
/// Returns the canonical (`url` or `url|version`) and the issue that says so;
/// the wording is the ecosystem's
/// (<https://hl7.org/fhir/uv/tx-ecosystem/requirements.html>, the
/// `$validate-code` return parameters).
#[must_use]
pub fn system(
    url: &str,
    version: Option<&str>,
    expression: Option<String>,
    valid: &[String],
) -> (String, Issue) {
    let (canonical, message, text) = match version {
        Some(version) => (
            format!("{url}|{version}"),
            MessageId::UnknownCodeSystemVersion,
            format!(
                "A definition for CodeSystem '{url}' version '{version}' could not be found, so the code cannot be validated{}",
                super::valid_versions(valid)
            ),
        ),
        None => (
            url.to_owned(),
            MessageId::UnknownCodeSystem,
            format!(
                "A definition for CodeSystem '{url}' could not be found, so the code cannot be validated"
            ),
        ),
    };
    (
        canonical,
        Issue {
            severity: "error",
            code: "not-found",
            kind: "not-found",
            message: Some(message),
            text,
            expression,
        },
    )
}

/// A coding that names a version of a system the server serves no version of:
/// the `not-found` issue names the version asked for, and the canonical the
/// answer reports unknown is the system's.
#[must_use]
pub fn version_none(url: &str, version: &str, expression: Option<String>) -> (String, Issue) {
    (
        url.to_owned(),
        Issue {
            severity: "error",
            code: "not-found",
            kind: "not-found",
            message: Some(MessageId::UnknownCodeSystemVersionNone),
            text: format!(
                "A definition for CodeSystem '{url}' version '{version}' could not be found, so the code cannot be validated. No version of this code system is served"
            ),
            expression,
        },
    )
}

/// The warning about a supplement that has the url of the code system it
/// supplements, by the supplement's canonical (`url` or `url|version`).
///
/// The url then names two resources; test cases 1.12.0 warn about it wherever
/// the code system is used (`supplement-url-expand-v1`, `-expand-v2`,
/// `-validate-v2`).
#[must_use]
pub fn same_url_supplement(canonical: &str) -> Issue {
    Issue {
        severity: "warning",
        code: "invalid",
        kind: "version-error",
        message: Some(MessageId::CodeSystemCsSuppSameUrl),
        text: format!(
            "The supplement '{canonical}' has the url of the code system it supplements, so the url names two resources"
        ),
        expression: None,
    }
}

/// The canonical of the supplement that has `url`, the url of a code system,
/// when the registry holds one.
#[must_use]
pub fn same_url_canonical(registry: &crate::registry::Registry, url: &str) -> Option<String> {
    registry
        .supplement_named(url)
        .map(|supplement| match &supplement.version {
            Some(version) => format!("{url}|{version}"),
            None => url.to_owned(),
        })
}
