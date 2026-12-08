// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The codings of a `CodeableConcept` whose code systems the server does not
//! serve, as `CodeSystem/$validate-code` with no `url` reports them: an issue
//! at each coding's `system`, and each system named once
//! (<https://hl7.org/fhir/uv/tx-ecosystem/requirements.html>, the
//! `$validate-code` return parameters).

use super::super::{CodeableConceptRef, CodingRef, Invocation, Issue, OperationError, resolve};
use super::{ValidationOutcome, incomplete};
use crate::registry::Registry;

/// The indices of the codings that name a code and a system the server does
/// not serve. A supplement's url is served data the operation refuses as a
/// system, so it is not one of them.
pub(super) fn codings(registry: &Registry, codings: &[CodingRef]) -> Vec<usize> {
    codings
        .iter()
        .enumerate()
        .filter(|(_, coding)| coding.code.is_some())
        .filter(|(_, coding)| {
            coding.system.as_deref().is_some_and(|system| {
                registry.supplement_named(system).is_none()
                    && matches!(
                        resolve(registry, &Invocation::Type, Some(system), None),
                        Err(OperationError::UnknownSystem(_))
                    )
            })
        })
        .map(|(index, _)| index)
        .collect()
}

/// The answer when every coding that names a system names one the server does
/// not serve: `false`, with each system the cause (`x-caused-by-unknown-system`).
pub(super) fn none_served(concept: &CodeableConceptRef, unserved: &[usize]) -> ValidationOutcome {
    let reported = Reported::of(&concept.coding, unserved, "error");
    let mut outcome = incomplete(None, reported.issues);
    outcome.message = Some(reported.texts.join("; "));
    outcome.unknown_systems = reported.canonicals;
    outcome.codeable_concept = Some(concept.clone());
    outcome
}

/// `outcome`, the validation against the first served system, with the unserved
/// codings reported after its issues: a warning each beside a true result, an
/// error each beside a false one, whose systems are then `x-unknown-system`
/// since the served coding decided it.
pub(super) fn beside(
    mut outcome: ValidationOutcome,
    codings: &[CodingRef],
    unserved: &[usize],
) -> ValidationOutcome {
    if unserved.is_empty() {
        return outcome;
    }
    let severity = if outcome.result { "warning" } else { "error" };
    let reported = Reported::of(codings, unserved, severity);
    let mut texts = reported.texts;
    texts.extend(outcome.message.take());
    outcome.message = Some(texts.join("; "));
    outcome.issues.extend(reported.issues);
    if !outcome.result {
        for canonical in reported.canonicals {
            if !outcome.x_unknown_systems.contains(&canonical)
                && !outcome.unknown_systems.contains(&canonical)
            {
                outcome.x_unknown_systems.push(canonical);
            }
        }
    }
    outcome
}

/// The `not-found` issue of each unserved coding, and its texts and systems
/// once each, in the order of the codings.
struct Reported {
    issues: Vec<Issue>,
    texts: Vec<String>,
    canonicals: Vec<String>,
}

impl Reported {
    fn of(codings: &[CodingRef], unserved: &[usize], severity: &'static str) -> Self {
        let mut reported = Self {
            issues: Vec::with_capacity(unserved.len()),
            texts: Vec::new(),
            canonicals: Vec::new(),
        };
        for &index in unserved {
            let Some(system) = codings.get(index).and_then(|c| c.system.as_deref()) else {
                continue;
            };
            let at = super::super::at(&format!("CodeableConcept.coding[{index}]"), "system");
            let (canonical, issue) = super::super::unserved::system(system, None, at, &[]);
            if !reported.texts.contains(&issue.text) {
                reported.texts.push(issue.text.clone());
            }
            if !reported.canonicals.contains(&canonical) {
                reported.canonicals.push(canonical);
            }
            reported.issues.push(Issue { severity, ..issue });
        }
        reported
    }
}
