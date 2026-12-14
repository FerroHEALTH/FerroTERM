// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! Which supplements apply to a value set and the value sets it imports, in
//! the shapes of the ecosystem's `supplement-scope` cases (tx-ecosystem IG
//! CHANGELOG at c624672).

use fhir_terminology::operations::expand::ExpandInput;
use fhir_terminology::operations::value_set_validate_code::ValueSetValidateInput;
use fhir_terminology::operations::{expand, value_set_validate_code};
use serde_json::{Value, json};

use super::World;

const SYSTEM: &str = "http://example.org/fhir/CodeSystem/scope";
const DUTCH: &str = "http://example.org/fhir/CodeSystem/scope-nl";
const CHILD: &str = "http://example.org/fhir/ValueSet/scope-child";
const PARENT: &str = "http://example.org/fhir/ValueSet/scope-parent";
const DIRECT: &str = "http://example.org/fhir/ValueSet/scope-direct";
const PARAMETER: &str = "http://example.org/fhir/ValueSet/scope-parameter";
const FILTERED: &str = "http://example.org/fhir/ValueSet/scope-filtered";
const IMPORTS_FILTERED: &str = "http://example.org/fhir/ValueSet/scope-imports-filtered";

#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn value_set(url: &str, asks: bool, compose: &Value) -> Value {
    if asks {
        json!({"resourceType": "ValueSet", "url": url, "version": "1.0.0", "status": "active",
            "extension": [{
                "url": "http://hl7.org/fhir/StructureDefinition/valueset-supplement",
                "valueCanonical": DUTCH
            }],
            "compose": compose})
    } else {
        json!({"resourceType": "ValueSet", "url": url, "version": "1.0.0", "status": "active",
            "compose": compose})
    }
}

#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn world() -> World {
    World::of(&[
        (
            "CodeSystem-scope.json",
            json!({"resourceType": "CodeSystem", "url": SYSTEM, "version": "1.0.0",
                "status": "active", "content": "complete", "language": "en",
                "concept": [{"code": "c1", "display": "Code One"}, {"code": "c2", "display": "Code Two"}]}),
        ),
        (
            "CodeSystem-scope-nl.json",
            json!({"resourceType": "CodeSystem", "url": DUTCH, "version": "1.0.0",
            "status": "active", "content": "supplement", "supplements": SYSTEM,
            "property": [{"code": "band", "type": "code"}],
            "concept": [
                {"code": "c1", "designation": [{"language": "nl", "value": "Code Een"}],
                 "property": [{"code": "band", "valueCode": "urgent"}]},
                {"code": "c2", "designation": [{"language": "nl", "value": "Code Twee"}],
                 "property": [{"code": "band", "valueCode": "routine"}]}
            ]}),
        ),
        (
            "ValueSet-child.json",
            value_set(CHILD, true, &json!({"include": [{"system": SYSTEM}]})),
        ),
        (
            "ValueSet-parent.json",
            value_set(PARENT, false, &json!({"include": [{"valueSet": [CHILD]}]})),
        ),
        (
            "ValueSet-direct.json",
            value_set(
                DIRECT,
                false,
                &json!({"include": [{"system": SYSTEM}, {"valueSet": [CHILD]}]}),
            ),
        ),
        (
            "ValueSet-parameter.json",
            value_set(
                PARAMETER,
                false,
                &json!({
                    "extension": [{
                        "url": "http://hl7.org/fhir/StructureDefinition/valueset-expansion-parameter",
                        "extension": [{"url": "name", "valueCode": "useSupplement"},
                                      {"url": "value", "valueCanonical": DUTCH}]
                    }],
                    "include": [{"system": SYSTEM}]
                }),
            ),
        ),
        (
            "ValueSet-filtered.json",
            value_set(
                FILTERED,
                true,
                &json!({"include": [{"system": SYSTEM,
                "filter": [{"property": "band", "op": "=", "value": "urgent"}]}]}),
            ),
        ),
        (
            "ValueSet-imports-filtered.json",
            value_set(
                IMPORTS_FILTERED,
                false,
                &json!({"include": [{"valueSet": [FILTERED]}]}),
            ),
        ),
    ])
}

fn validate(world: &World, url: &str, code: &str, display: &str) -> bool {
    value_set_validate_code::validate_code(
        &world.sources(),
        &ValueSetValidateInput {
            url: Some(url.to_owned()),
            system: Some(SYSTEM.to_owned()),
            code: Some(code.to_owned()),
            display: Some(display.to_owned()),
            ..ValueSetValidateInput::default()
        },
    )
    .expect("validates")
    .result
}

#[test]
fn a_supplement_an_imported_value_set_asks_for_applies_to_the_code_it_admits() {
    let world = world();
    assert!(validate(&world, CHILD, "c1", "Code Een"));
    assert!(
        validate(&world, PARENT, "c1", "Code Een"),
        "the code reached only through the import takes the supplement"
    );
    assert!(
        !validate(&world, DIRECT, "c1", "Code Een"),
        "the parent's own include does not take a supplement the import asks for"
    );
}

#[test]
fn a_use_supplement_expansion_parameter_asks_for_the_supplement() {
    assert!(validate(&world(), PARAMETER, "c1", "Code Een"));
}

#[test]
fn an_imported_value_set_filters_on_the_property_its_supplement_defines() {
    let world = world();
    assert!(validate(&world, IMPORTS_FILTERED, "c1", "Code One"));
    assert!(!validate(&world, IMPORTS_FILTERED, "c2", "Code Two"));
}

#[test]
fn an_expansion_reports_the_supplement_an_imported_value_set_applied() {
    let outcome = expand::expand(
        &world().sources(),
        &ExpandInput {
            url: Some(PARENT.to_owned()),
            ..ExpandInput::default()
        },
    )
    .expect("expands");
    let used: Vec<_> = outcome
        .parameters
        .iter()
        .filter(|p| p.name == "used-supplement")
        .map(|p| format!("{:?}", p.value))
        .collect();
    assert_eq!(used.len(), 1, "{:?}", outcome.parameters);
    assert!(used[0].contains(DUTCH), "{used:?}");
}
