// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The resources of a package directory the load refused: each one is left
//! unserved, named and logged, and the rest of the package loads.
//!
//! No FHIR specification governs how a server loads a package (checked: the
//! FHIR package specification, <https://hl7.org/fhir/packages.html>): our own
//! design.

use std::path::PathBuf;

/// A resource a package carried and the load refused, so it is not served.
///
/// It names the resource and the rule it broke, never the resource's content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused {
    /// The resource type.
    pub resource_type: &'static str,
    /// The `id` the resource states, when it states one.
    pub id: Option<String>,
    /// The package directory it came from.
    pub package: PathBuf,
    /// The file that carries it.
    pub file: PathBuf,
    /// The rule it broke, with the element path the codec names, or the
    /// refused resource it depends on.
    pub rule: String,
}

/// Logs `refusal` and adds it to `refused`.
pub(super) fn record(refused: &mut Vec<Refused>, refusal: Refused) {
    tracing::warn!(
        resource_type = refusal.resource_type,
        id = refusal.id.as_deref(),
        package = %refusal.package.display(),
        file = %refusal.file.display(),
        rule = %refusal.rule,
        "a package resource is refused and not served"
    );
    refused.push(refusal);
}

/// An error and every cause under it, so one line names the file and the
/// reason it did not load.
pub(crate) fn chain(error: &dyn std::error::Error) -> String {
    let mut out = error.to_string();
    let mut source = error.source();
    while let Some(cause) = source {
        out.push_str(": ");
        out.push_str(&cause.to_string());
        source = cause.source();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::chain;

    #[derive(Debug, thiserror::Error)]
    #[error("the outer failure")]
    struct Outer(#[source] Inner);

    #[derive(Debug, thiserror::Error)]
    #[error("the inner failure")]
    struct Inner;

    #[test]
    fn a_reason_carries_every_cause_under_it() {
        assert_eq!(chain(&Outer(Inner)), "the outer failure: the inner failure");
    }
}
