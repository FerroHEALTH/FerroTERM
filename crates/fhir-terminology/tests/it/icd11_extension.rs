// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The ICD-11 `classificationCode` extension on an input `Coding`, over the
//! testkit's synthetic artifacts, as the HL7 terminology ecosystem IG's ICD-11
//! page defines it (`HL7/fhir-tx-ecosystem-ig` at `9c2bbce`,
//! `input/pagecontent/icd-11.md`, "The classificationCode extension").

use std::sync::Arc;

use ferroterm_testkit::icd11::{BLOCK, CHOLERA, CLASSICAL, write_artifacts};
use fhir_terminology::fhir_codesystem::load::FhirVersion;
use fhir_terminology::fhir_codesystem::provider::FhirCodeSystem;
use fhir_terminology::icd11::Icd11Provider;
use fhir_terminology::icd11::extension::CLASSIFICATION_CODE;
use fhir_terminology::operations::validate_code::{
    ValidateCodeInput, ValidationOutcome, validate_code,
};
use fhir_terminology::operations::{
    CodeableConceptRef, CodingExtension, CodingRef, Invocation, Issue,
};
use fhir_terminology::registry::Registry;

const MMS: &str = "http://id.who.int/icd/release/11/mms";
const FOUNDATION: &str = "http://id.who.int/icd/entity";
/// A code system of no ICD-11 family.
const OTHER: &str = "http://example.org/fhir/CodeSystem/other";

/// The three ICD-11 systems and one other, registered.
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn registry() -> (tempfile::TempDir, Registry) {
    let dir = tempfile::tempdir().expect("tempdir");
    write_artifacts(dir.path()).expect("builds");
    let mut registry = Registry::default();
    for name in ["mms", "icf", "entity"] {
        registry
            .register(Arc::new(
                Icd11Provider::open(&dir.path().join(name)).expect("opens"),
            ))
            .expect("registers");
    }
    let path = dir.path().join("CodeSystem-other.json");
    let resource = serde_json::json!({
        "resourceType": "CodeSystem",
        "url": OTHER,
        "version": "1.0.0",
        "status": "active",
        "content": "complete",
        "caseSensitive": true,
        "concept": [{"code": "code1", "display": "Display 1"}]
    });
    std::fs::write(&path, resource.to_string()).expect("writes");
    let model = fhir_terminology::fhir_codesystem::load::load_file(&path, FhirVersion::R5)
        .expect("loads the resource");
    registry
        .register(Arc::new(FhirCodeSystem::new(model).expect("builds")))
        .expect("registers");
    (dir, registry)
}

/// A coding of `code` in `system`.
fn coding(system: &str, code: &str) -> CodingRef {
    CodingRef {
        system: Some(system.to_owned()),
        code: Some(code.to_owned()),
        ..CodingRef::default()
    }
}

/// The `classificationCode` extension carrying `value`.
fn extension(value: &str) -> Vec<CodingExtension> {
    vec![CodingExtension {
        url: CLASSIFICATION_CODE.to_owned(),
        value_code: Some(value.to_owned()),
    }]
}

/// `CodeSystem/$validate-code` of `code` in `system`, the extension carrying `value`.
fn validate(registry: &Registry, system: &str, code: &str, value: &str) -> ValidationOutcome {
    validate_code(
        registry,
        &Invocation::Type,
        &ValidateCodeInput {
            coding: Some(coding(system, code)),
            coding_extensions: extension(value),
            ..ValidateCodeInput::default()
        },
    )
    .expect("validates")
}

/// The extension's error: its message id, its text, its place.
fn fault(outcome: &ValidationOutcome) -> &Issue {
    let issue = outcome
        .issues
        .first()
        .expect("the extension's error comes first");
    assert_eq!(
        (issue.severity, issue.code, issue.kind),
        ("error", "invalid", "invalid-data"),
        "{outcome:?}"
    );
    assert_eq!(
        issue.expression.as_deref(),
        Some("Coding.extension[0]"),
        "{outcome:?}"
    );
    assert!(!outcome.result, "{outcome:?}");
    assert_eq!(
        outcome.message.as_deref(),
        Some(issue.text.as_str()),
        "the extension's error is the message"
    );
    issue
}

#[test]
fn the_classification_code_of_an_entity_id_holds() {
    let (_dir, registry) = registry();
    let outcome = validate(&registry, MMS, CHOLERA, "1A00");
    assert!(outcome.result, "{outcome:?}");
    assert!(outcome.issues.is_empty(), "{outcome:?}");
    let expression = validate(
        &registry,
        MMS,
        &format!("{CHOLERA}&{CLASSICAL}"),
        "1A00&XN8P1",
    );
    assert!(expression.result, "{expression:?}");
}

#[test]
fn another_classification_code_is_wrong() {
    let (_dir, registry) = registry();
    let outcome = validate(&registry, MMS, CHOLERA, "1A01");
    let issue = fault(&outcome);
    assert_eq!(
        issue
            .message
            .map(fhir_terminology::operations::message_id::MessageId::key),
        Some("ICD11_CLASSIFICATION_CODE_WRONG")
    );
    assert_eq!(
        issue.text,
        format!(
            "The classificationCode extension says '1A01', but the classification code of '{CHOLERA}' is '1A00'"
        )
    );
    assert_eq!(outcome.display.as_deref(), Some("Cholera"));
}

#[test]
fn a_code_without_a_classification_code_takes_none() {
    let (_dir, registry) = registry();
    let outcome = validate(&registry, MMS, BLOCK, "1A00-1A0Z");
    let issue = fault(&outcome);
    assert_eq!(
        issue
            .message
            .map(fhir_terminology::operations::message_id::MessageId::key),
        Some("ICD11_CLASSIFICATION_CODE_NONE")
    );
    assert_eq!(
        issue.text,
        format!(
            "The classificationCode extension says '1A00-1A0Z', but '{BLOCK}' has no classification code"
        )
    );
}

#[test]
fn a_code_given_as_its_classification_code_takes_none() {
    let (_dir, registry) = registry();
    let outcome = validate(&registry, MMS, "1A00", "1A00");
    let issue = fault(&outcome);
    assert_eq!(
        issue
            .message
            .map(fhir_terminology::operations::message_id::MessageId::key),
        Some("ICD11_CLASSIFICATION_CODE_NOT_ID")
    );
    assert_eq!(
        issue.text,
        format!(
            "The classificationCode extension is only used when the code is an entity id, and '1A00' is not one (the entity id is '{CHOLERA}')"
        )
    );
    assert_eq!(outcome.normalized_code.as_deref(), Some(CHOLERA));
    assert!(
        outcome
            .issues
            .iter()
            .any(|i| i.severity == "information" && i.expression.as_deref() == Some("Coding.code")),
        "the normal-form note stays behind the error: {outcome:?}"
    );
}

#[test]
fn the_extension_on_another_system_is_an_error() {
    let (_dir, registry) = registry();
    let foundation = validate(
        &registry,
        FOUNDATION,
        &format!("{FOUNDATION}/{CHOLERA}"),
        "1A00",
    );
    let issue = fault(&foundation);
    assert_eq!(
        issue
            .message
            .map(fhir_terminology::operations::message_id::MessageId::key),
        Some("ICD11_CLASSIFICATION_CODE_SYSTEM")
    );
    assert_eq!(
        issue.text,
        format!(
            "The classificationCode extension is only defined for ICD-11 MMS and ICF codings, not {FOUNDATION}"
        )
    );
    let other = validate(&registry, OTHER, "code1", "1A00");
    let issue = fault(&other);
    assert!(issue.text.ends_with(&format!("not {OTHER}")), "{other:?}");
}

#[test]
fn an_extension_no_system_defines_is_left_alone() {
    let (_dir, registry) = registry();
    let outcome = validate_code(
        &registry,
        &Invocation::Type,
        &ValidateCodeInput {
            coding: Some(coding(MMS, CHOLERA)),
            coding_extensions: vec![CodingExtension {
                url: String::from("http://example.org/StructureDefinition/note"),
                value_code: Some(String::from("anything")),
            }],
            ..ValidateCodeInput::default()
        },
    )
    .expect("validates");
    assert!(outcome.result, "{outcome:?}");
}

#[test]
fn a_codeable_concept_coding_is_checked_at_its_own_place() {
    let (_dir, registry) = registry();
    let outcome = validate_code(
        &registry,
        &Invocation::Type,
        &ValidateCodeInput {
            url: Some(MMS.to_owned()),
            codeable_concept: Some(CodeableConceptRef {
                coding: vec![coding(MMS, CHOLERA)],
                text: None,
            }),
            concept_extensions: vec![extension("1A01")],
            ..ValidateCodeInput::default()
        },
    )
    .expect("validates");
    assert!(!outcome.result, "{outcome:?}");
    assert!(
        outcome
            .message
            .as_deref()
            .is_some_and(|m| m.contains("says '1A01'")),
        "{outcome:?}"
    );
}

#[test]
fn value_set_validate_code_checks_the_extension_too() {
    use fhir_terminology::conceptmap::store::ConceptMapStore;
    use fhir_terminology::operations::sources::Sources;
    use fhir_terminology::operations::value_set_validate_code::{
        ValueSetValidateInput, validate_code,
    };
    use fhir_terminology::valueset::store::ValueSetStore;
    use fhir_types::r4b::value_set::{ValueSet, ValueSetCompose, ValueSetComposeInclude};

    let (_dir, registry) = registry();
    let value_sets = ValueSetStore::default();
    let concept_maps = ConceptMapStore::default();
    let sources = Sources {
        registry: &registry,
        value_sets: &value_sets,
        concept_maps: &concept_maps,
    };
    let inline = fhir_terminology::valueset::convert::r4b::convert(&ValueSet {
        url: Some("http://example.org/inline".into()),
        status: "active".into(),
        compose: Some(ValueSetCompose {
            include: vec![ValueSetComposeInclude {
                system: Some(MMS.into()),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });
    let ask = |value: &str| {
        validate_code(
            &sources,
            &ValueSetValidateInput {
                inline_value_set: Some(inline.clone()),
                coding: Some(coding(MMS, CHOLERA)),
                coding_extensions: extension(value),
                ..ValueSetValidateInput::default()
            },
        )
        .expect("validates")
    };
    let good = ask("1A00");
    assert!(good.result, "{good:?}");
    let wrong = ask("1A01");
    assert!(!wrong.result, "{wrong:?}");
    let issue = wrong.issues.first().expect("the extension's error");
    assert_eq!(
        issue
            .message
            .map(fhir_terminology::operations::message_id::MessageId::key),
        Some("ICD11_CLASSIFICATION_CODE_WRONG")
    );
    assert_eq!(issue.expression.as_deref(), Some("Coding.extension[0]"));
    assert_eq!(wrong.message.as_deref(), Some(issue.text.as_str()));
}

/// An MMS expression in id form is a code of MMS ("a postcoordinated
/// expression of entity ids", `icd-11.md` at 9c2bbce, Summary), so a value set
/// that includes the whole system holds it, and `ValueSet/$validate-code`
/// answers it as `CodeSystem/$validate-code` does (the ecosystem's
/// `vs-validate-coding-cc-pc`); a filtered include still admits none.
#[test]
fn an_expression_is_a_member_of_a_value_set_of_its_whole_system() {
    use fhir_terminology::conceptmap::store::ConceptMapStore;
    use fhir_terminology::operations::sources::Sources;
    use fhir_terminology::operations::value_set_validate_code::{
        ValueSetValidateInput, validate_code,
    };
    use fhir_terminology::valueset::store::ValueSetStore;
    use fhir_types::r4b::value_set::{
        ValueSet, ValueSetCompose, ValueSetComposeInclude, ValueSetComposeIncludeFilter,
    };

    let (_dir, registry) = registry();
    let value_sets = ValueSetStore::default();
    let concept_maps = ConceptMapStore::default();
    let sources = Sources {
        registry: &registry,
        value_sets: &value_sets,
        concept_maps: &concept_maps,
    };
    let include = |filter: Vec<ValueSetComposeIncludeFilter>| {
        fhir_terminology::valueset::convert::r4b::convert(&ValueSet {
            url: Some("http://example.org/inline".into()),
            status: "active".into(),
            compose: Some(ValueSetCompose {
                include: vec![ValueSetComposeInclude {
                    system: Some(MMS.into()),
                    filter,
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        })
    };
    let expression = format!("{CHOLERA}&{CLASSICAL}");
    let ask = |inline| {
        validate_code(
            &sources,
            &ValueSetValidateInput {
                inline_value_set: Some(inline),
                coding: Some(coding(MMS, &expression)),
                coding_extensions: extension("1A00&XN8P1"),
                ..ValueSetValidateInput::default()
            },
        )
        .expect("validates")
    };

    let whole = ask(include(Vec::new()));
    assert!(whole.result, "{whole:?}");
    assert!(whole.issues.is_empty(), "{whole:?}");
    assert_eq!(whole.code.as_deref(), Some(expression.as_str()));
    assert_eq!(
        whole.display.as_deref(),
        Some("Cholera [Vibrio cholerae O1, biovar cholerae]"),
        "the display built from the parts"
    );
    assert_eq!(whole.classification_code.as_deref(), Some("1A00&XN8P1"));

    let filtered = ask(include(vec![ValueSetComposeIncludeFilter {
        property: "concept".into(),
        op: "is-a".into(),
        value: CHOLERA.into(),
        ..Default::default()
    }]));
    assert!(
        !filtered.result,
        "a filtered include admits no expression: {filtered:?}"
    );
}
