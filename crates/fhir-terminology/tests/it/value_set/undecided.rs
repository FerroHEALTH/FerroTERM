// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! An include of a version the server does not hold decides nothing while
//! another include can, in the shapes of the ecosystem's
//! `validation-include-unknown-*` and `validation-group-unknown-*` cases
//! (suite c624672).

use fhir_terminology::operations::value_set_validate_code::{
    self, Validation, ValueSetValidateInput,
};
use serde_json::{Value, json};

use super::World;

const SYSTEM: &str = "http://example.org/fhir/CodeSystem/held";
const OTHER: &str = "http://example.org/fhir/CodeSystem/other";

#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn value_set(url: &str, include: &Value) -> Value {
    json!({"resourceType": "ValueSet", "url": url, "version": "1.0.0", "status": "active",
        "compose": {"include": include}})
}

#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn world() -> World {
    World::of(&[
        (
            "CodeSystem-held.json",
            json!({"resourceType": "CodeSystem", "url": SYSTEM, "version": "0.1.0", "status": "active",
                "content": "complete", "concept": [{"code": "code1", "display": "Display 1"}]}),
        ),
        (
            "CodeSystem-held-2.json",
            json!({"resourceType": "CodeSystem", "url": SYSTEM, "version": "0.2.0", "status": "active",
                "content": "complete", "concept": [{"code": "code1", "display": "Display 1"},
                    {"code": "code2", "display": "Display 2"}]}),
        ),
        (
            "ValueSet-pinned-child.json",
            value_set(
                "http://example.org/fhir/ValueSet/pinned-child",
                &json!([{"system": SYSTEM, "version": "0.1.0"}]),
            ),
        ),
        (
            "ValueSet-imports-pinned.json",
            value_set(
                "http://example.org/fhir/ValueSet/imports-pinned",
                &json!([{"valueSet": ["http://example.org/fhir/ValueSet/pinned-child"]}]),
            ),
        ),
        (
            "CodeSystem-other.json",
            json!({"resourceType": "CodeSystem", "url": OTHER, "version": "1.0.0", "status": "active",
                "content": "complete", "concept": [{"code": "x", "display": "X"}]}),
        ),
        (
            "ValueSet-unknown-first.json",
            value_set(
                "http://example.org/fhir/ValueSet/unknown-first",
                &json!([{"system": SYSTEM, "version": "9.9.9"}, {"system": SYSTEM}]),
            ),
        ),
        (
            "ValueSet-unknown-last.json",
            value_set(
                "http://example.org/fhir/ValueSet/unknown-last",
                &json!([{"system": SYSTEM}, {"system": SYSTEM, "version": "9.9.9"}]),
            ),
        ),
        (
            "ValueSet-unknown-child.json",
            value_set(
                "http://example.org/fhir/ValueSet/unknown-child",
                &json!([{"system": SYSTEM, "version": "9.9.9"}]),
            ),
        ),
        (
            "ValueSet-other-child.json",
            value_set(
                "http://example.org/fhir/ValueSet/other-child",
                &json!([{"system": OTHER}]),
            ),
        ),
        (
            "ValueSet-group.json",
            value_set(
                "http://example.org/fhir/ValueSet/group",
                &json!([{"valueSet": ["http://example.org/fhir/ValueSet/other-child"]},
                       {"valueSet": ["http://example.org/fhir/ValueSet/unknown-child"]}]),
            ),
        ),
    ])
}

fn validate(world: &World, value_set: &str, code: &str) -> Validation {
    value_set_validate_code::validate_code(
        &world.sources(),
        &ValueSetValidateInput {
            url: Some(format!("http://example.org/fhir/ValueSet/{value_set}")),
            system: Some(SYSTEM.to_owned()),
            code: Some(code.to_owned()),
            ..ValueSetValidateInput::default()
        },
    )
    .expect("validates")
}

#[test]
fn another_include_that_holds_the_code_decides_whatever_the_order() {
    let world = world();
    for value_set in ["unknown-first", "unknown-last"] {
        let validation = validate(&world, value_set, "code1");
        assert!(validation.result, "{value_set}: {validation:?}");
        assert!(
            validation.issues.is_empty(),
            "{value_set}: {:?}",
            validation.issues
        );
    }
}

#[test]
fn a_code_no_include_can_hold_is_caused_by_the_unknown_version() {
    let world = world();
    for value_set in ["unknown-first", "unknown-last"] {
        let validation = validate(&world, value_set, "code99");
        assert!(!validation.result);
        let kinds: Vec<_> = validation.issues.iter().map(|i| i.kind).collect();
        assert_eq!(kinds, ["invalid-code", "not-found"], "{value_set}");
        assert_eq!(validation.unknown_systems, [format!("{SYSTEM}|9.9.9")]);
    }
}

#[test]
fn an_import_of_an_unknown_version_leaves_the_answer_undecided() {
    let validation = validate(&world(), "group", "code1");
    assert!(!validation.result, "{validation:?}");
    let kinds: Vec<_> = validation.issues.iter().map(|i| i.kind).collect();
    assert_eq!(kinds, ["not-found"]);
    assert_eq!(validation.unknown_systems, [format!("{SYSTEM}|9.9.9")]);
}

#[test]
fn a_versionless_code_is_judged_in_the_version_an_import_names() {
    let validation = validate(&world(), "imports-pinned", "code2");
    assert!(!validation.result);
    let unknown = validation
        .issues
        .iter()
        .find(|i| i.kind == "invalid-code")
        .unwrap_or_else(|| panic!("code2 is unknown in 0.1.0: {:?}", validation.issues));
    assert!(unknown.text.contains("0.1.0"), "{}", unknown.text);
}
