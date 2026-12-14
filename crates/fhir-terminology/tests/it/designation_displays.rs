// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! `CodeSystem/$validate-code` of a display, over a code with no display of
//! its own and over designations whose use makes them displays.
//!
//! No FHIR version fixes the wording; the terminology ecosystem's
//! `no-display` and `designation-display` cases (test cases 1.12.0) do.

use std::sync::Arc;

use fhir_terminology::fhir_codesystem::load::{FhirVersion, load_file};
use fhir_terminology::fhir_codesystem::provider::FhirCodeSystem;
use fhir_terminology::operations::validate_code::{
    ValidateCodeInput, ValidationOutcome, validate_code,
};
use fhir_terminology::operations::{CodeableConceptRef, CodingRef, Invocation};
use fhir_terminology::registry::Registry;

const SYSTEM: &str = "http://example.org/fhir/CodeSystem/displays";

/// A synthetic code system: `bare` and `pair` carry only synonyms, `own` has
/// a display and a display-use designation, `alt` only a display-use one.
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn registry() -> (tempfile::TempDir, Registry) {
    let synonym = |language: &str, value: &str| {
        serde_json::json!({
            "language": language,
            "use": {"system": "http://snomed.info/sct", "code": "900000000000013009"},
            "value": value
        })
    };
    let display_use = serde_json::json!({
        "system": "http://terminology.hl7.org/CodeSystem/designation-usage",
        "code": "display"
    });
    let resource = serde_json::json!({
        "resourceType": "CodeSystem",
        "url": SYSTEM,
        "version": "2.0.0",
        "status": "active",
        "content": "complete",
        "caseSensitive": true,
        "concept": [
            {"code": "bare", "designation": [synonym("nl", "Kale term")]},
            {"code": "pair", "designation": [synonym("nl", "Eerste term"), synonym("nl", "Tweede term")]},
            {"code": "own", "display": "Own", "designation": [{"use": display_use, "value": "Own too"}]},
            {"code": "alt", "designation": [{"use": display_use, "value": "Alt only"}]}
        ]
    });
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("CodeSystem-displays.json");
    std::fs::write(&path, resource.to_string()).expect("writes");
    let model = load_file(&path, FhirVersion::R5).expect("loads the resource");
    let mut registry = Registry::default();
    registry
        .register(Arc::new(FhirCodeSystem::new(model).expect("builds")))
        .expect("registers");
    (dir, registry)
}

fn with_display(registry: &Registry, code: &str, display: &str) -> ValidationOutcome {
    let request = ValidateCodeInput {
        url: Some(SYSTEM.to_owned()),
        code: Some(code.to_owned()),
        display: Some(display.to_owned()),
        ..ValidateCodeInput::default()
    };
    validate_code(registry, &Invocation::Type, &request).expect("validates")
}

#[test]
fn a_wrong_display_of_a_code_with_no_display_names_its_designations() {
    let (_dir, registry) = registry();
    let one = with_display(&registry, "bare", "Wrong");
    assert!(!one.result);
    assert_eq!(one.issues.len(), 1);
    assert_eq!(one.issues[0].kind, "invalid-display");
    assert_eq!(one.issues[0].message_id(), Some("NO_KNOWN_DISPLAY"));
    assert_eq!(
        one.message.as_deref(),
        Some(
            "Wrong Display Name 'Wrong' for http://example.org/fhir/CodeSystem/displays#bare. There is no known display for this code (for the language(s) '--'), only the designation 'Kale term' (nl)"
        )
    );
    let two = with_display(&registry, "pair", "Wrong");
    assert_eq!(two.issues[0].message_id(), Some("NO_KNOWN_DISPLAY"));
    assert_eq!(
        two.message.as_deref(),
        Some(
            "Wrong Display Name 'Wrong' for http://example.org/fhir/CodeSystem/displays#pair. There is no known display for this code (for the language(s) '--'), only 2 designations: 'Eerste term' (nl) or 'Tweede term' (nl)"
        )
    );
}

#[test]
fn a_synonym_of_a_code_with_no_display_is_a_valid_display() {
    let (_dir, registry) = registry();
    let outcome = with_display(&registry, "bare", "Kale term");
    assert!(outcome.result);
    assert_eq!(outcome.issues.len(), 0, "no issues");
}

#[test]
fn a_display_use_designation_is_a_valid_display_named_among_the_choices() {
    let (_dir, registry) = registry();
    assert!(with_display(&registry, "own", "Own too").result);
    let wrong = with_display(&registry, "own", "Wrong");
    assert_eq!(
        wrong.issues[0].message_id(),
        Some("Display_Name_for__should_be_one_of__instead_of")
    );
    assert_eq!(
        wrong.message.as_deref(),
        Some(
            "Wrong Display Name 'Wrong' for http://example.org/fhir/CodeSystem/displays#own. Valid display is one of 2 choices: 'Own' or 'Own too' (for the language(s) '--')"
        )
    );
    // NOTE: a display-use designation is a display, so a code with only that
    // one has a known display (the ecosystem's `designation-display-only-wrong`).
    let only = with_display(&registry, "alt", "Wrong");
    assert_eq!(
        only.message.as_deref(),
        Some(
            "Wrong Display Name 'Wrong' for http://example.org/fhir/CodeSystem/displays#alt. Valid display is 'Alt only' (for the language(s) '--')"
        )
    );
}

fn concept(code: &str, display: &str) -> ValidateCodeInput {
    ValidateCodeInput {
        codeable_concept: Some(CodeableConceptRef {
            coding: vec![CodingRef {
                system: Some(SYSTEM.to_owned()),
                code: Some(code.to_owned()),
                display: Some(display.to_owned()),
                ..CodingRef::default()
            }],
            ..CodeableConceptRef::default()
        }),
        ..ValidateCodeInput::default()
    }
}

#[test]
fn a_codeable_concept_without_url_names_its_system_and_keeps_its_issue_paths() {
    let (_dir, registry) = registry();
    let outcome =
        validate_code(&registry, &Invocation::Type, &concept("bare", "Wrong")).expect("validates");
    assert!(!outcome.result);
    assert_eq!(outcome.issues.len(), 1);
    assert_eq!(outcome.issues[0].message_id(), Some("NO_KNOWN_DISPLAY"));
    assert_eq!(
        outcome.issues[0].expression.as_deref(),
        Some("CodeableConcept.coding[0].display")
    );
    assert_eq!(outcome.code.as_deref(), Some("bare"));
    assert_eq!(outcome.system.as_deref(), Some(SYSTEM));
    assert_eq!(outcome.version.as_deref(), Some("2.0.0"));
    assert!(
        validate_code(&registry, &Invocation::Type, &concept("own", "Own"))
            .expect("validates")
            .result
    );
}

#[test]
fn a_codeable_concept_of_an_unknown_code_names_no_code_or_system() {
    let (_dir, registry) = registry();
    let outcome = validate_code(&registry, &Invocation::Type, &concept("absent", "Wrong"))
        .expect("validates");
    assert!(!outcome.result);
    assert_eq!(outcome.issues.len(), 1);
    assert_eq!(outcome.issues[0].kind, "invalid-code");
    assert_eq!(
        outcome.issues[0].expression.as_deref(),
        Some("CodeableConcept.coding[0].code")
    );
    assert_eq!(outcome.code, None);
    assert_eq!(outcome.system, None);
}
