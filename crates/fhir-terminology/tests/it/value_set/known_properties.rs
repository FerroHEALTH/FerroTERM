// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! Filters on the built-in concept properties `notSelectable`, `status`,
//! `inactive` and `deprecated`, over a synthetic code system in the shape of
//! the ecosystem's `known-properties` cases (test cases 1.12.0).

#![expect(
    clippy::disallowed_types,
    reason = "the tests' fixtures and wire assertions are JSON"
)]

use fhir_terminology::operations::expand;
use fhir_terminology::operations::expand::ExpandInput;
use fhir_terminology::valueset::expansion::ExpansionOutcome;
use serde_json::{Value, json};

use super::World;

const SYSTEM: &str = "http://example.org/fhir/CodeSystem/known";

/// The code system: `notSelectable` declared under the local code
/// `abstract`, concepts with a `status`, with only an `inactive` or a
/// `deprecated` boolean, and one with no properties.
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn world() -> World {
    let concept = |code: &str, properties: Value| json!({"code": code, "display": code, "property": properties});
    World::of(&[(
        "CodeSystem-known.json",
        json!({
          "resourceType": "CodeSystem", "url": SYSTEM, "version": "1.0.0", "name": "Known",
          "status": "active", "content": "complete",
          "property": [
            {"code": "abstract", "uri": "http://hl7.org/fhir/concept-properties#notSelectable", "type": "boolean"},
            {"code": "status", "uri": "http://hl7.org/fhir/concept-properties#status", "type": "code"},
            {"code": "inactive", "uri": "http://hl7.org/fhir/concept-properties#inactive", "type": "boolean"},
            {"code": "deprecated", "uri": "http://hl7.org/fhir/concept-properties#deprecated", "type": "boolean"}
          ],
          "concept": [
            concept("active", json!([{"code": "abstract", "valueBoolean": false}, {"code": "status", "valueCode": "active"}])),
            concept("abstract", json!([{"code": "abstract", "valueBoolean": true}, {"code": "status", "valueCode": "active"}])),
            concept("retired", json!([{"code": "status", "valueCode": "retired"}])),
            concept("deprecated", json!([{"code": "status", "valueCode": "deprecated"}])),
            concept("flagged-inactive", json!([{"code": "inactive", "valueBoolean": true}])),
            concept("flagged-deprecated", json!([{"code": "deprecated", "valueBoolean": true}])),
            {"code": "plain", "display": "plain"}
          ]
        }),
    )])
}

/// The codes `property op value` selects, sorted.
fn selected(world: &World, property: &str, op: &str, value: &str) -> Vec<String> {
    let outcome = expanded(world, property, op, value);
    let mut codes: Vec<String> = outcome.contains.iter().map(|c| c.code.clone()).collect();
    codes.sort();
    codes
}

#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn expanded(world: &World, property: &str, op: &str, value: &str) -> ExpansionOutcome {
    let resource = json!({
      "resourceType": "ValueSet", "url": "http://example.org/fhir/ValueSet/known", "status": "active",
      "compose": {"include": [{"system": SYSTEM, "filter": [{"property": property, "op": op, "value": value}]}]}
    });
    let parsed: fhir_types::codec::Value =
        serde_json::from_str(&resource.to_string()).expect("the document parses");
    let resource = <fhir_types::r5::value_set::ValueSet as fhir_types::codec::Json>::from_json(
        parsed.as_object().expect("object"),
        &mut fhir_types::codec::Path::root("ValueSet"),
    )
    .expect("an R5 ValueSet");
    let model = fhir_terminology::valueset::convert::r5::convert(&resource).expect("converts");
    expand::expand(
        &world.sources(),
        &ExpandInput {
            inline_value_set: Some(Ok(model)),
            ..ExpandInput::default()
        },
    )
    .expect("expands")
}

fn codes(list: &[&str]) -> Vec<String> {
    let mut out: Vec<String> = list.iter().map(|c| (*c).to_owned()).collect();
    out.sort();
    out
}

const ALL: [&str; 7] = [
    "abstract",
    "active",
    "deprecated",
    "flagged-deprecated",
    "flagged-inactive",
    "plain",
    "retired",
];

// NOTE: test cases 1.12.0 changelog: "A concept with no value for the property is selected by
// `not-in` and `exists false`, and by nothing else; `notSelectable` and `status` have a value only
// when something says what it is, while `inactive` and `deprecated` always have one".
#[test]
fn not_selectable_is_read_through_its_uri_and_has_a_value_only_where_stated() {
    let world = world();
    assert_eq!(
        selected(&world, "notSelectable", "=", "true"),
        codes(&["abstract"])
    );
    assert_eq!(
        selected(&world, "notSelectable", "in", "false,true"),
        codes(&["abstract", "active"])
    );
    assert_eq!(
        selected(&world, "notSelectable", "exists", "true"),
        codes(&["abstract", "active"])
    );
    assert_eq!(
        selected(&world, "notSelectable", "exists", "false"),
        codes(&[
            "deprecated",
            "flagged-deprecated",
            "flagged-inactive",
            "plain",
            "retired"
        ])
    );
    assert_eq!(
        selected(&world, "notSelectable", "not-in", "true"),
        codes(&[
            "active",
            "deprecated",
            "flagged-deprecated",
            "flagged-inactive",
            "plain",
            "retired"
        ])
    );
}

#[test]
fn status_falls_back_to_what_inactive_and_deprecated_say() {
    let world = world();
    assert_eq!(
        selected(&world, "status", "in", "active,deprecated"),
        codes(&["abstract", "active", "deprecated", "flagged-deprecated"])
    );
    assert_eq!(
        selected(&world, "status", "exists", "true"),
        codes(&[
            "abstract",
            "active",
            "deprecated",
            "flagged-deprecated",
            "flagged-inactive",
            "retired"
        ])
    );
    assert_eq!(
        selected(&world, "status", "exists", "false"),
        codes(&["plain"])
    );
    assert_eq!(
        selected(&world, "status", "not-in", "active"),
        codes(&[
            "deprecated",
            "flagged-deprecated",
            "flagged-inactive",
            "plain",
            "retired"
        ])
    );
}

#[test]
fn inactive_and_deprecated_always_have_a_value() {
    let world = world();
    assert_eq!(
        selected(&world, "inactive", "=", "true"),
        codes(&["flagged-inactive", "retired"])
    );
    assert!(
        selected(&world, "inactive", "=", "TRUE").is_empty(),
        "values are case sensitive"
    );
    assert_eq!(selected(&world, "inactive", "exists", "true"), codes(&ALL));
    assert_eq!(
        selected(&world, "inactive", "exists", "false"),
        Vec::<String>::new()
    );
    assert_eq!(
        selected(&world, "deprecated", "=", "true"),
        codes(&["deprecated", "flagged-deprecated"]),
        "a retired concept is inactive, not deprecated"
    );
    assert_eq!(
        selected(&world, "deprecated", "in", "true,false"),
        codes(&ALL)
    );
    assert_eq!(
        selected(&world, "deprecated", "not-in", "true"),
        codes(&["abstract", "active", "flagged-inactive", "plain", "retired"])
    );
    assert_eq!(
        selected(&world, "deprecated", "exists", "false"),
        Vec::<String>::new()
    );
}

#[test]
fn an_expansion_states_the_status_of_a_deprecated_concept() {
    let world = world();
    let outcome = expanded(&world, "deprecated", "=", "true");
    for entry in &outcome.contains {
        let status: Vec<String> = entry
            .properties
            .iter()
            .filter(|p| p.code == "status")
            .filter_map(|p| {
                p.value
                    .as_ref()
                    .map(fhir_terminology::provider::PropertyValue::as_text)
            })
            .collect();
        assert_eq!(status, ["deprecated"], "{}", entry.code);
    }
}

#[test]
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn a_deprecated_boolean_makes_the_concept_deprecated_in_a_validation() {
    let world = world();
    let resource = json!({
      "resourceType": "ValueSet", "url": "http://example.org/fhir/ValueSet/all-known", "status": "active",
      "compose": {"include": [{"system": SYSTEM}]}
    });
    let parsed: fhir_types::codec::Value =
        serde_json::from_str(&resource.to_string()).expect("the document parses");
    let resource = <fhir_types::r5::value_set::ValueSet as fhir_types::codec::Json>::from_json(
        parsed.as_object().expect("object"),
        &mut fhir_types::codec::Path::root("ValueSet"),
    )
    .expect("an R5 ValueSet");
    let model = fhir_terminology::valueset::convert::r5::convert(&resource).expect("converts");
    let outcome = fhir_terminology::operations::value_set_validate_code::validate_code(
        &world.sources(),
        &fhir_terminology::operations::value_set_validate_code::ValueSetValidateInput {
            inline_value_set: Some(Ok(model)),
            system: Some(SYSTEM.to_owned()),
            code: Some(String::from("flagged-deprecated")),
            ..Default::default()
        },
    )
    .expect("validates");
    assert!(outcome.result, "{outcome:?}");
    assert_eq!(outcome.status.as_deref(), Some("deprecated"));
    assert!(
        outcome
            .issues
            .iter()
            .any(|i| i.message_id() == Some("DEPRECATED_CONCEPT_FOUND")),
        "{:?}",
        outcome.issues
    );
}
