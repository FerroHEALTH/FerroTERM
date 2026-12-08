// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! `CodeSystem/$validate-code` in the terms every served FHIR version shares.
//!
//! One of `code` (with `url`), `coding`, or `codeableConcept` is checked
//! against a served system; the outcome says whether the code is in the
//! system, why not, and the display the system prefers
//! (<https://hl7.org/fhir/R4B/codesystem-operation-validate-code.html>,
//! <https://hl7.org/fhir/R5/codesystem-operation-validate-code.html>).

use std::collections::BTreeSet;

use super::coding_extension::{Sent, faults_in};
use super::{
    CodeableConceptRef, CodingExtension, CodingRef, Invocation, Issue, OperationError, resolve,
};
use crate::language;
use crate::provider::declaration::ContentMode;
use crate::provider::error::ProviderError;
use crate::provider::{CodeSystemProvider, Concept, PropertyValue};
use crate::registry::Registry;

mod unknown;

/// The input of `CodeSystem/$validate-code`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ValidateCodeInput {
    /// The code system URI (`url`).
    pub url: Option<String>,
    /// The code system version.
    pub version: Option<String>,
    /// Whether an inline `codeSystem` resource was given; not supported.
    pub inline_code_system: bool,
    /// The code.
    pub code: Option<String>,
    /// The display the client asserts.
    pub display: Option<String>,
    /// The coding, instead of `code`.
    pub coding: Option<CodingRef>,
    /// The `codeableConcept`, instead of `code`.
    pub codeable_concept: Option<CodeableConceptRef>,
    /// The extensions on `coding`.
    pub coding_extensions: Vec<CodingExtension>,
    /// The extensions on each coding of `codeableConcept`, by index.
    pub concept_extensions: Vec<Vec<CodingExtension>>,
    /// The language of the display (a BCP 47 range list).
    pub display_language: Option<String>,
    /// `lenient-display-validation`: a wrong display is a warning and the
    /// result stays true (the ecosystem's extension of this operation).
    pub lenient_display: bool,
    /// `useSupplement`: the loaded supplements to apply, by canonical (the
    /// ecosystem's extension of this operation).
    pub use_supplement: Vec<String>,
}

/// The outcome of `CodeSystem/$validate-code`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationOutcome {
    /// Whether the code is valid in the system.
    pub result: bool,
    /// Why the result is what it is, when there is something to say.
    pub message: Option<String>,
    /// The display the system prefers, when the code was found.
    pub display: Option<String>,
    /// The code that was checked, when one was.
    pub code: Option<String>,
    /// The code as the system spells it when `code` is spelled otherwise
    /// (`normalized-code`, the ecosystem's output).
    pub normalized_code: Option<String>,
    /// `classificationCode`: the short form of the code, when it was given in
    /// another spelling (the ecosystem IG's ICD-11 page, ICD-11 Codes).
    pub classification_code: Option<String>,
    /// The system it was checked against.
    pub system: Option<String>,
    /// The version it was checked against.
    pub version: Option<String>,
    /// The itemised issues, for the versions that declare `issues`
    /// (<https://hl7.org/fhir/R5/codesystem-operation-validate-code.html>).
    pub issues: Vec<Issue>,
    /// The canonicals of the systems the server does not serve
    /// (`x-caused-by-unknown-system`, the terminology ecosystem's output).
    pub unknown_systems: Vec<String>,
    /// The systems a `CodeableConcept`'s codings name that the server does not
    /// serve (`x-unknown-system`, the ecosystem's output for that input).
    pub x_unknown_systems: Vec<String>,
    /// The `codeableConcept` input, echoed (an R5 output, pre-adopted).
    pub codeable_concept: Option<CodeableConceptRef>,
    /// `inactive`: whether the concept is inactive (the ecosystem's output).
    pub inactive: Option<bool>,
    /// `status`: the concept's status when its system states one (the
    /// ecosystem's output).
    pub status: Option<String>,
}

/// The `result = false` outcome for a system or version the server does not
/// serve: the code is echoed, and the system is named for the validator.
fn unserved(
    registry: &Registry,
    url: &str,
    version: Option<&str>,
    code: Option<&str>,
    expression: &str,
) -> ValidationOutcome {
    let valid: Vec<String> = registry
        .versions(url)
        .map(|p| p.identity().version.clone())
        .collect();
    let (canonical, issue) =
        super::unserved::system(url, version, super::at(expression, "system"), &valid);
    ValidationOutcome {
        normalized_code: None,
        classification_code: None,
        result: false,
        message: Some(issue.text.clone()),
        display: None,
        code: code.map(str::to_owned),
        system: Some(url.to_owned()),
        version: version.map(str::to_owned),
        issues: vec![issue],
        unknown_systems: vec![canonical],
        x_unknown_systems: Vec::new(),
        codeable_concept: None,
        inactive: None,
        status: None,
    }
}

/// The failed validation of a system that is a supplement: bad data, and the
/// supplement named as the system the client lacks (the ecosystem's
/// `bad-supplement-url` case).
fn supplement_as_system(
    url: &str,
    version: Option<&str>,
    code: Option<&str>,
    expression: &str,
) -> ValidationOutcome {
    let canonical = match version {
        Some(version) => format!("{url}|{version}"),
        None => url.to_owned(),
    };
    let text = format!(
        "CodeSystem {canonical} is a supplement, so can't be used as a value in Coding.system"
    );
    ValidationOutcome {
        normalized_code: None,
        classification_code: None,
        result: false,
        message: Some(text.clone()),
        display: None,
        code: code.map(str::to_owned),
        system: Some(url.to_owned()),
        version: None,
        issues: vec![Issue {
            severity: "error",
            code: "invalid",
            kind: "invalid-data",
            message: Some(super::message_id::MessageId::CodeSystemCsNoSupplement),
            text,
            expression: super::at(expression, "system"),
        }],
        unknown_systems: vec![url.to_owned()],
        x_unknown_systems: Vec::new(),
        codeable_concept: None,
        inactive: None,
        status: None,
    }
}

/// Resolves the system for a validation; a system or version the server does
/// not serve is a `false` result, never an error (the ecosystem's rule).
fn resolve_for(
    registry: &Registry,
    invocation: &Invocation,
    url: Option<&str>,
    version: Option<&str>,
    code: Option<&str>,
    expression: &str,
) -> Result<Result<super::Resolved, ValidationOutcome>, OperationError> {
    match resolve(registry, invocation, url, version) {
        Ok(resolved) => Ok(Ok(resolved)),
        Err(OperationError::UnknownSystem(url)) => {
            if let Some(supplement_version) = registry.supplement_named(&url) {
                return Ok(Err(supplement_as_system(
                    &url,
                    supplement_version.version.as_deref(),
                    code,
                    expression,
                )));
            }
            Ok(Err(unserved(registry, &url, None, code, expression)))
        }
        Err(OperationError::UnknownVersion { url, version, .. }) => Ok(Err(unserved(
            registry,
            &url,
            Some(&version),
            code,
            expression,
        ))),
        Err(error) => Err(error),
    }
}

/// Runs `$validate-code`.
///
/// # Errors
///
/// Returns [`OperationError`] for an inline `codeSystem`, none or more than
/// one of the code inputs, a coding whose system contradicts `url`, or a
/// provider failure. An unknown code, system, or version is a `false`
/// result, never an error.
pub fn validate_code(
    registry: &Registry,
    invocation: &Invocation,
    input: &ValidateCodeInput,
) -> Result<ValidationOutcome, OperationError> {
    language::check(input.display_language.as_deref())?;
    if input.inline_code_system {
        return Err(OperationError::NotSupported(String::from(
            "validating against an inline `codeSystem` resource is not supported; name a served system with `url`",
        )));
    }
    let inputs = usize::from(input.code.is_some())
        + usize::from(input.coding.is_some())
        + usize::from(input.codeable_concept.is_some());
    if inputs != 1 {
        return Err(OperationError::Invalid(String::from(
            "provide one and only one of `code`, `coding`, or `codeableConcept`",
        )));
    }
    // NOTE: tx-ecosystem requirements, CodeSystem supplements: a supplement other than a global
    // language pack SHALL be used only when `useSupplement` (or the value set) references it.
    let layered = if input.use_supplement.is_empty() {
        None
    } else {
        Some(registry.with_supplements(&input.use_supplement)?)
    };
    let registry = layered.as_ref().unwrap_or(registry);
    let url = input.url.as_deref();
    let version = input.version.as_deref();
    let language = input.display_language.as_deref();
    if let Some(code) = input.code.as_deref() {
        let resolved = match resolve_for(registry, invocation, url, version, Some(code), "code")? {
            Ok(resolved) => resolved,
            Err(unserved) => return Ok(unserved),
        };
        let outcome = check(
            &resolved.provider,
            code,
            input.display.as_deref(),
            language,
            input.lenient_display,
            "code",
        )?;
        return Ok(with_notes(
            outcome,
            super::version_needed(resolved.provider.as_ref(), version.is_some(), "code"),
        ));
    }
    if let Some(coding) = &input.coding {
        return validate_coding(registry, invocation, input, coding);
    }
    let Some(concept) = &input.codeable_concept else {
        return Err(OperationError::Invalid(String::from(
            "provide one of `code`, `coding`, or `codeableConcept`",
        )));
    };
    if let Some(outcome) = unidentified(invocation, url, concept) {
        return Ok(outcome);
    }
    let inferred = url.is_none() && matches!(invocation, Invocation::Type);
    let unserved = if inferred {
        unknown::codings(registry, &concept.coding)
    } else {
        Vec::new()
    };
    // NOTE: R5 `CodeSystem/$validate-code` `codeableConcept`: "true if one of the coding values is in
    // the code system", so with no `url` the first coding whose system is served names it (#1827).
    let named = concept
        .coding
        .iter()
        .enumerate()
        .position(|(index, coding)| {
            coding.system.is_some() && coding.code.is_some() && !unserved.contains(&index)
        })
        .filter(|_| inferred);
    if named.is_none() && !unserved.is_empty() {
        return Ok(unknown::none_served(concept, &unserved));
    }
    let coding = named.and_then(|index| concept.coding.get(index));
    let url = url.or_else(|| coding.and_then(|coding| coding.system.as_deref()));
    let version = version.or_else(|| coding.and_then(|coding| coding.version.as_deref()));
    let base = named.map_or_else(
        || String::from("codeableConcept"),
        |index| format!("CodeableConcept.coding[{index}]"),
    );
    let resolved = match resolve_for(registry, invocation, url, version, None, &base)? {
        Ok(resolved) => resolved,
        Err(failed) => {
            let mut answer = unknown::beside(failed, &concept.coding, &unserved);
            // NOTE: R5 `CodeSystem/$validate-code` echoes the `codeableConcept` and places `issues` on
            // its codings; `system` and `version` belong to a `code` or `coding` input (#1757).
            answer.codeable_concept = Some(concept.clone());
            answer.system = None;
            answer.version = None;
            return Ok(answer);
        }
    };
    let outcome = check_codeable_concept(
        registry,
        &resolved.provider,
        &concept.coding,
        &input.concept_extensions,
        language,
    )?;
    let mut outcome = unknown::beside(outcome, &concept.coding, &unserved);
    outcome.codeable_concept = Some(concept.clone());
    Ok(outcome)
}

/// Runs `$validate-code` for a `coding` input.
///
/// # Errors
///
/// Returns [`OperationError`] for a `coding.system` that contradicts `url`,
/// or a provider failure.
fn validate_coding(
    registry: &Registry,
    invocation: &Invocation,
    input: &ValidateCodeInput,
    coding: &CodingRef,
) -> Result<ValidationOutcome, OperationError> {
    let url = input.url.as_deref();
    let version = input.version.as_deref();
    let language = input.display_language.as_deref();
    if let (Some(url), Some(system)) = (url, coding.system.as_deref())
        && url != system
    {
        return Err(OperationError::Invalid(format!(
            "`coding.system` `{system}` does not match `url` `{url}`"
        )));
    }
    let Some(code) = coding.code.as_deref() else {
        return Ok(incomplete(
            coding.system.clone(),
            vec![super::codeless(coding, "coding")],
        ));
    };
    if url.is_none() && coding.system.is_none() && matches!(invocation, Invocation::Type) {
        let mut outcome = incomplete(
            None,
            super::incomplete_coding(coding, "coding")
                .into_iter()
                .collect(),
        );
        outcome.code = Some(code.to_owned());
        return Ok(outcome);
    }
    let resolved = match resolve_for(
        registry,
        invocation,
        url.or(coding.system.as_deref()),
        coding.version.as_deref().or(version),
        Some(code),
        "coding",
    )? {
        Ok(resolved) => resolved,
        Err(unserved) => return Ok(unserved),
    };
    let outcome = check(
        &resolved.provider,
        code,
        coding.display.as_deref().or(input.display.as_deref()),
        language,
        input.lenient_display,
        "coding",
    )?;
    let outcome = with_notes(
        outcome,
        super::version_needed(
            resolved.provider.as_ref(),
            coding.version.is_some(),
            "coding",
        ),
    );
    let sent = Sent::coding(code, &input.coding_extensions);
    let faults = faults_in(registry, &resolved.provider, sent)?;
    Ok(with_faults(outcome, faults))
}

/// The answer for a `CodeableConcept` that identifies no code system to check:
/// with no `url` and no instance, none of its codings names both a system and
/// a code (<https://hl7.org/fhir/R4B/codesystem-operation-validate-code.html>).
fn unidentified(
    invocation: &Invocation,
    url: Option<&str>,
    concept: &CodeableConceptRef,
) -> Option<ValidationOutcome> {
    let identified = concept
        .coding
        .iter()
        .any(|coding| coding.system.is_some() && coding.code.is_some());
    if url.is_some() || !matches!(invocation, Invocation::Type) || identified {
        return None;
    }
    let issues = concept
        .coding
        .iter()
        .enumerate()
        .filter_map(|(index, coding)| {
            super::incomplete_coding(coding, &format!("CodeableConcept.coding[{index}]"))
        })
        .collect();
    let mut outcome = incomplete(None, issues);
    outcome.codeable_concept = Some(concept.clone());
    Some(outcome)
}

/// A coding the operation cannot check, not a valid code, with the warnings
/// that say why.
fn incomplete(system: Option<String>, issues: Vec<Issue>) -> ValidationOutcome {
    ValidationOutcome {
        result: false,
        message: issues.first().map(|issue| issue.text.clone()),
        display: None,
        code: None,
        normalized_code: None,
        classification_code: None,
        system,
        version: None,
        issues,
        unknown_systems: Vec::new(),
        x_unknown_systems: Vec::new(),
        codeable_concept: None,
        inactive: None,
        status: None,
    }
}

/// Validates the codings of a `CodeableConcept` that name the system: the
/// first valid one answers, else the failures are joined.
fn check_codeable_concept(
    registry: &Registry,
    provider: &std::sync::Arc<dyn CodeSystemProvider>,
    codings: &[CodingRef],
    extensions: &[Vec<CodingExtension>],
    language: Option<&str>,
) -> Result<ValidationOutcome, OperationError> {
    let identity = provider.identity();
    let target = identity.url.clone();
    let mut messages = Vec::new();
    let mut any = false;
    let mut issues = Vec::new();
    let mut found: Option<ValidationOutcome> = None;
    for (index, coding) in codings.iter().enumerate() {
        if coding.system.as_deref().is_some_and(|s| s != target) {
            continue;
        }
        let Some(code) = coding.code.as_deref() else {
            continue;
        };
        any = true;
        let base = format!("CodeableConcept.coding[{index}]");
        let outcome = check(
            provider,
            code,
            coding.display.as_deref(),
            language,
            false,
            &base,
        )?;
        let outcome = with_notes(
            outcome,
            super::version_needed(provider.as_ref(), coding.version.is_some(), &base),
        );
        let sent = Sent::in_concept(code, extensions, index, &base);
        let faults = faults_in(registry, provider, sent)?;
        let outcome = with_faults(outcome, faults);
        if outcome.result {
            return Ok(outcome);
        }
        if let Some(message) = outcome.message.clone() {
            messages.push(message);
        }
        issues.extend(outcome.issues.iter().cloned());
        if found.is_none() && provider.locate(code)?.is_some() {
            found = Some(outcome);
        }
    }
    if any {
        // NOTE: each coding's issues stand at its own path
        // (<https://hl7.org/fhir/R5/codesystem-operation-validate-code.html>, `issues`), and the
        // code, display and system are those of the first coding the system has, if any (#1731).
        let message = messages.join("; ");
        return Ok(match found {
            Some(first) => ValidationOutcome {
                result: false,
                message: Some(message),
                issues,
                ..first
            },
            None => ValidationOutcome {
                result: false,
                message: Some(message),
                display: None,
                code: None,
                normalized_code: None,
                classification_code: None,
                system: None,
                version: None,
                issues,
                unknown_systems: Vec::new(),
                x_unknown_systems: Vec::new(),
                codeable_concept: None,
                inactive: None,
                status: None,
            },
        });
    }
    let message = format!("no coding of the CodeableConcept is in code system `{target}`");
    Ok(ValidationOutcome {
        result: false,
        message: Some(message.clone()),
        display: None,
        code: None,
        normalized_code: None,
        classification_code: None,
        system: Some(target),
        version: Some(identity.version.clone()),
        issues: vec![Issue {
            severity: "error",
            code: "code-invalid",
            kind: "invalid-code",
            message: Some(if identity.version.is_empty() {
                super::message_id::MessageId::UnknownCodeIn
            } else {
                super::message_id::MessageId::UnknownCodeInVersion
            }),
            text: message,
            expression: None,
        }],
        unknown_systems: Vec::new(),
        x_unknown_systems: Vec::new(),
        codeable_concept: None,
        inactive: None,
        status: None,
    })
}

/// `outcome` with the warning `note` after its issues and in its message.
fn with_notes(mut outcome: ValidationOutcome, note: Option<Issue>) -> ValidationOutcome {
    let Some(note) = note else {
        return outcome;
    };
    outcome.message = Some(match outcome.message.take() {
        Some(message) => format!("{message}; {}", note.text),
        None => note.text.clone(),
    });
    outcome.issues.push(note);
    outcome
}

/// `outcome` with the errors the coding's extensions raise in front: each
/// makes the coding invalid and speaks first in the message.
fn with_faults(mut outcome: ValidationOutcome, faults: Vec<Issue>) -> ValidationOutcome {
    if faults.is_empty() {
        return outcome;
    }
    outcome.result = false;
    let message = faults
        .iter()
        .map(|issue| issue.text.as_str())
        .chain(outcome.message.as_deref())
        .collect::<Vec<_>>()
        .join("; ");
    outcome.message = Some(message);
    outcome.issues.splice(0..0, faults);
    outcome
}

/// The validation of a code the system does not have: an `invalid-code`
/// error, a warning in a fragment, and the grammar's detail beside it.
fn unknown(
    provider: &dyn CodeSystemProvider,
    code: &str,
    version: Option<String>,
    expression: &str,
) -> ValidationOutcome {
    let identity = provider.identity();
    let (id, text) = super::display::unknown_code(provider, code);
    // A `fragment` resource carries "a subset of the code system concepts"
    // (<https://hl7.org/fhir/R4B/codesystem-content-mode.html>), so a code
    // it does not carry is one the server cannot call invalid.
    let fragment = provider.declaration().content == ContentMode::Fragment;
    let detail = super::display::rejection(provider, code, super::at(expression, "code"));
    let message = match &detail {
        Some(detail) => format!("{text} - {}", detail.text),
        None => text.clone(),
    };
    ValidationOutcome {
        result: fragment,
        message: (!fragment).then_some(message),
        display: None,
        code: Some(code.to_owned()),
        normalized_code: None,
        classification_code: None,
        system: Some(identity.url.clone()),
        version,
        issues: std::iter::once(Issue {
            severity: if fragment { "warning" } else { "error" },
            code: "code-invalid",
            kind: "invalid-code",
            message: Some(id),
            text,
            expression: super::at(expression, "code"),
        })
        .chain(detail)
        .collect(),
        unknown_systems: Vec::new(),
        x_unknown_systems: Vec::new(),
        codeable_concept: None,
        inactive: None,
        status: None,
    }
}

/// Checks one code against a system: found, its display matches when one was
/// asserted, and inactive is a warning, never a `false`.
fn check(
    provider: &std::sync::Arc<dyn CodeSystemProvider>,
    code: &str,
    display: Option<&str>,
    language: Option<&str>,
    lenient: bool,
    expression: &str,
) -> Result<ValidationOutcome, OperationError> {
    let identity = provider.identity();
    let version = Some(identity.version.clone()).filter(|v| !v.is_empty());
    let Some(located) = provider.locate(code)? else {
        return Ok(unknown(provider.as_ref(), code, version, expression));
    };
    let concept = located.concept;
    let requested_language = language;
    let language = language::for_provider(provider.as_ref(), language);
    let language = language.as_deref();
    let preferred = provider.spelled_display(concept, code, language)?;
    let mut messages = Vec::new();
    let mut issues = Vec::new();
    let mut result = true;
    if let Some(note) =
        super::display::case_note(provider, code, &located.code, super::at(expression, "code"))
    {
        issues.push(note);
    }
    if let Some(display) = display
        && let Some(issue) = super::display::judge(
            provider,
            concept,
            super::display::Asserted {
                system: &identity.url,
                code: &located.code,
                sent: code,
                given: display,
                requested: requested_language,
                lenient,
            },
            super::at(expression, "display"),
        )?
    {
        if issue.severity == "error" {
            result = false;
        }
        messages.push(issue.text.clone());
        issues.push(issue);
    }
    let status = provider.status(concept)?;
    let mut inactive = None;
    let mut status_code = None;
    if let Some((note, code_status)) =
        super::inactive_note(&located.code, &status, super::whole(expression))
    {
        messages.push(note.text.clone());
        issues.push(note);
        inactive = Some(true);
        status_code = code_status;
    } else if let Some((note, code_status)) =
        super::deprecated_note(&located.code, &status, super::whole(expression))
    {
        messages.push(note.text.clone());
        issues.push(note);
        status_code = Some(code_status);
    }
    // NOTE: R4 and R5 `CodeSystem/$validate-code` make `message` on result = true optional ("carries
    // hints and warnings"); a code-rule advisory is itemised in `issues` alone, as the ValueSet form does.
    issues.extend(super::display::advisories(
        provider.as_ref(),
        concept,
        code,
        expression,
    )?);
    issues.extend(super::standing_note(
        "CodeSystem",
        format_args!("{}|{}", identity.url, identity.version),
        &provider.standing(),
    ));
    Ok(ValidationOutcome {
        result,
        message: (!messages.is_empty()).then(|| messages.join("; ")),
        display: preferred,
        code: Some(code.to_owned()),
        normalized_code: (located.code != code).then(|| located.code.clone()),
        classification_code: classification_code(provider.as_ref(), concept, code)?,
        system: Some(identity.url.clone()),
        version,
        issues,
        unknown_systems: Vec::new(),
        x_unknown_systems: Vec::new(),
        codeable_concept: None,
        inactive,
        status: status_code,
    })
}

/// The concept property that holds the short form of a code (`icd-11.md`, Properties).
const CLASSIFICATION_CODE: &str = "classificationCode";

/// The `classificationCode` output of `concept` validated as `sent`: its
/// `classificationCode` property, unless `sent` is written in that spelling,
/// in any order.
///
/// The ecosystem IG's ICD-11 page: "`$validate-code` also returns a
/// `classificationCode` output parameter when the code was given with entity
/// ids, whether or not in normal form [...] A code given with classification
/// codes gets none" (`icd-11.md` at `9c2bbce`, ICD-11 Codes).
///
/// # Errors
///
/// Returns [`ProviderError`] when the provider cannot be read.
pub(super) fn classification_code(
    provider: &dyn CodeSystemProvider,
    concept: Concept,
    sent: &str,
) -> Result<Option<String>, ProviderError> {
    if !provider
        .declaration()
        .properties
        .iter()
        .any(|p| p.code == CLASSIFICATION_CODE)
    {
        return Ok(None);
    }
    Ok(provider
        .properties(concept)?
        .into_iter()
        .find(|p| p.code == CLASSIFICATION_CODE)
        .and_then(|p| match p.value {
            Some(PropertyValue::Code(code)) => Some(code),
            _ => None,
        })
        .filter(|code| parts(code) != parts(sent)))
}

/// The codes an expression is written with, in no order: the parts between
/// its separators (`&`, `/`, `.`, `+`), each once.
// NOTE: tx-ecosystem IG `icd-11.md` at 9c2bbce, Post Coordination Expressions: the order of the
// codes in a group and of the `/` members "carries no meaning", and duplicates are deleted.
fn parts(code: &str) -> BTreeSet<&str> {
    code.split(['&', '/', '.', '+']).collect()
}

#[cfg(test)]
mod tests {
    use super::parts;

    /// A classification-code spelling written out of order is still that
    /// spelling (the ecosystem's `cs-validate-nf-short-codes`), and an
    /// entity-id spelling shares no part with it.
    #[test]
    fn a_spelling_is_its_parts_in_any_order() {
        assert_eq!(
            parts("NA00.2&XJ9NV&XK8G/PG50&XE266&XE3HC"),
            parts("NA00.2&XK8G&XJ9NV/PG50&XE3HC&XE266")
        );
        assert_ne!(parts("257068234&194483911"), parts("1A00&XN8P1"));
        assert_eq!(parts("1A00&XN8P1&XN8P1"), parts("1A00&XN8P1"));
    }
}
