// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The extensions a code system defines on an input `Coding`, checked once
//! the coding's code is located.
//!
//! A system answers for an extension on its own codings
//! ([`CodeSystemProvider::coding_extension`]); an extension some served
//! system defines on the codings of other systems only is an error on any
//! other `Coding` ([`CodeSystemProvider::coding_extension_scope`]). The ICD-11
//! `classificationCode` extension is the first such rule (`HL7/fhir-tx-ecosystem-ig`
//! at `9c2bbce`, `input/pagecontent/icd-11.md`, "The classificationCode extension").
//! An extension no served system defines is left alone
//! (<https://hl7.org/fhir/R4B/extensibility.html>).

use std::sync::Arc;

use super::message_id::MessageId;
use super::{CodingExtension, Issue, OperationError};
use crate::provider::CodeSystemProvider;
use crate::provider::coding_extension::{Scope, Verdict};
use crate::registry::Registry;

/// The extensions a request sent on one `Coding`, with the code it sent and
/// the coding's place in the request (`coding`, `CodeableConcept.coding[n]`).
#[derive(Debug, Clone, Copy)]
pub(super) struct Sent<'a> {
    /// The code the coding sent.
    code: &'a str,
    /// Its extensions, in the order sent.
    extensions: &'a [CodingExtension],
    /// Its place in the request.
    base: &'a str,
}

impl<'a> Sent<'a> {
    /// The `coding` input.
    pub(super) const fn coding(code: &'a str, extensions: &'a [CodingExtension]) -> Self {
        Self {
            code,
            extensions,
            base: "coding",
        }
    }

    /// The coding at `base`, the `index`th of a `codeableConcept` input.
    pub(super) fn in_concept(
        code: &'a str,
        extensions: &'a [Vec<CodingExtension>],
        index: usize,
        base: &'a str,
    ) -> Self {
        Self {
            code,
            extensions: extensions.get(index).map_or(&[], Vec::as_slice),
            base,
        }
    }
}

/// The errors the extensions `sent` raise, its code located in `system` at
/// `version`; none when the system or the code is not served.
///
/// # Errors
///
/// Returns [`OperationError`] when a provider fails.
pub(super) fn faults(
    registry: &Registry,
    sent: Sent<'_>,
    system: Option<&str>,
    version: Option<&str>,
) -> Result<Vec<Issue>, OperationError> {
    if sent.extensions.is_empty() {
        return Ok(Vec::new());
    }
    let Some(system) = system else {
        return Ok(Vec::new());
    };
    let Ok(resolved) = registry.resolve(system, version) else {
        return Ok(Vec::new());
    };
    faults_in(registry, &resolved.provider, sent)
}

/// As [`faults`], with the coding's system already resolved to `provider`.
///
/// # Errors
///
/// Returns [`OperationError`] when a provider fails.
pub(super) fn faults_in(
    registry: &Registry,
    provider: &Arc<dyn CodeSystemProvider>,
    sent: Sent<'_>,
) -> Result<Vec<Issue>, OperationError> {
    let code = sent.code;
    if sent.extensions.is_empty() {
        return Ok(Vec::new());
    }
    let system = provider.identity().url.as_str();
    let Some(located) = provider.locate(code)? else {
        return Ok(Vec::new());
    };
    let mut issues = Vec::new();
    for (index, extension) in sent.extensions.iter().enumerate() {
        let value = extension.value_code.as_deref();
        let fault = match provider.coding_extension(&extension.url, code, &located, value)? {
            Verdict::Valid => None,
            Verdict::Invalid { message, text } => Some((message, text)),
            Verdict::Undefined => scope(registry, provider.as_ref(), &extension.url).map(|scope| {
                (
                    scope.message,
                    format!(
                        "The {} extension is only defined for {} codings, not {system}",
                        scope.name, scope.codings
                    ),
                )
            }),
        };
        if let Some((message, text)) = fault {
            issues.push(Issue {
                severity: "error",
                code: "invalid",
                kind: "invalid-data",
                message: Some(MessageId::Declared(message)),
                text,
                expression: super::at(sent.base, &format!("extension[{index}]")),
            });
        }
    }
    Ok(issues)
}

/// The scope of the extension `url` when a served system defines it: the
/// coding's own system first, then every other.
fn scope(registry: &Registry, own: &dyn CodeSystemProvider, url: &str) -> Option<Scope> {
    own.coding_extension_scope(url).or_else(|| {
        registry
            .systems()
            .flat_map(|system| registry.versions(system))
            .find_map(|provider| provider.coding_extension_scope(url))
    })
}
