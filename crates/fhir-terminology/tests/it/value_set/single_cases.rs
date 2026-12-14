// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! Single behaviours test cases 1.12.0 add outside the larger clusters: the
//! spelling of a case-insensitive code, a value set's own `system-version`,
//! a global pack that matched the text filter, an unknown system the value
//! set names with no version, and a supplement with its code system's url
//! (`case-ci-include-other-case`, `expand-sysver-vs`,
//! `search-lang-supplement-only`, `unknown-system-version`,
//! `supplement-url-expand-v2`, `supplement-url-validate-v2`).

#![expect(
    clippy::disallowed_types,
    reason = "the tests' fixtures and wire assertions are JSON"
)]

use fhir_terminology::operations::expand::ExpandInput;
use fhir_terminology::operations::value_set_validate_code::{self, ValueSetValidateInput};
use fhir_terminology::operations::{CodingRef, Issue, OperationError, expand};
use fhir_terminology::valueset::expansion::{ExpansionOutcome, ParameterValue};
use serde_json::{Value, json};

use super::World;

const CASE: &str = "http://example.org/fhir/CodeSystem/case-free";
const TIERS: &str = "http://example.org/fhir/CodeSystem/tiered";
const WORDS: &str = "http://example.org/fhir/CodeSystem/words";
const SHARED: &str = "http://example.org/fhir/CodeSystem/shared";

#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn code_system(url: &str, version: &str, extra: &Value, concepts: &Value) -> Value {
    let mut resource = json!({
        "resourceType": "CodeSystem", "url": url, "version": version, "status": "active",
        "content": "complete", "concept": concepts
    });
    if let (Some(object), Some(extra)) = (resource.as_object_mut(), extra.as_object()) {
        object.extend(extra.clone());
    }
    resource
}

#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn value_set(id: &str, compose: &Value) -> (String, Value) {
    (
        format!("ValueSet-{id}.json"),
        json!({
            "resourceType": "ValueSet", "url": format!("http://example.org/fhir/ValueSet/{id}"),
            "version": "1.0.0", "status": "active", "compose": compose
        }),
    )
}

#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn world() -> World {
    let concept = |code: &str, display: &str| json!({"code": code, "display": display});
    let mut files = vec![
        (
            String::from("CodeSystem-case-free.json"),
            code_system(
                CASE,
                "1.0.0",
                &json!({"caseSensitive": false}),
                &json!([concept("Alpha", "Alpha")]),
            ),
        ),
        (
            String::from("CodeSystem-tiered-1.json"),
            code_system(TIERS, "1.0.0", &json!({}), &json!([concept("one", "One")])),
        ),
        (
            String::from("CodeSystem-tiered-2.json"),
            code_system(TIERS, "2.0.0", &json!({}), &json!([concept("two", "Two")])),
        ),
        (
            String::from("CodeSystem-words.json"),
            code_system(
                WORDS,
                "1.0.0",
                &json!({"language": "en"}),
                &json!([{"code": "bp", "display": "Blood pressure",
                         "designation": [{"language": "es", "value": "Tensión arterial"}]}]),
            ),
        ),
        (
            String::from("CodeSystem-words-pack.json"),
            json!({
                "resourceType": "CodeSystem", "url": "http://example.org/fhir/CodeSystem/words-es",
                "version": "1.0.0", "status": "active", "content": "supplement",
                "supplements": WORDS,
                "extension": [{"url": "http://hl7.org/fhir/StructureDefinition/codesystem-supplement-global",
                               "valueBoolean": true}],
                "concept": [{"code": "bp", "designation": [{"language": "es", "value": "Presión sanguínea"}]}]
            }),
        ),
        (
            String::from("CodeSystem-shared.json"),
            code_system(SHARED, "1.0.0", &json!({}), &json!([concept("a", "A")])),
        ),
        (
            String::from("CodeSystem-shared-supplement.json"),
            json!({
                "resourceType": "CodeSystem", "url": SHARED, "version": "2.0.0", "status": "active",
                "content": "supplement", "supplements": SHARED,
                "concept": [{"code": "a", "designation": [{"language": "da", "value": "A (da)"}]}]
            }),
        ),
    ];
    files.push(value_set(
        "case-lower",
        &json!({"include": [{"system": CASE, "concept": [{"code": "alpha"}]}]}),
    ));
    files.push(value_set(
        "tiered-default",
        &json!({
            "extension": [{"url": "http://hl7.org/fhir/StructureDefinition/valueset-expansion-parameter",
                           "extension": [{"url": "name", "valueCode": "system-version"},
                                         {"url": "value", "valueCanonical": format!("{TIERS}|1.0.0")}]}],
            "include": [{"system": TIERS}]
        }),
    ));
    files.push(value_set("words", &json!({"include": [{"system": WORDS}]})));
    files.push(value_set(
        "unknown",
        &json!({"include": [{"system": "http://example.org/fhir/CodeSystem/absent"}]}),
    ));
    files.push(value_set(
        "shared-v2",
        &json!({"include": [{"system": SHARED, "version": "2.0.0", "concept": [{"code": "a"}]}]}),
    ));
    let borrowed: Vec<(&str, Value)> = files
        .iter()
        .map(|(name, value)| (name.as_str(), value.clone()))
        .collect();
    World::of(&borrowed)
}

fn expanded(world: &World, id: &str, input: ExpandInput) -> ExpansionOutcome {
    expand::expand(
        &world.sources(),
        &ExpandInput {
            url: Some(format!("http://example.org/fhir/ValueSet/{id}")),
            ..input
        },
    )
    .expect("expands")
}

fn parameter(outcome: &ExpansionOutcome, name: &str) -> Vec<String> {
    outcome
        .parameters
        .iter()
        .filter(|p| p.name == name)
        .filter_map(|p| match &p.value {
            ParameterValue::Uri(value) | ParameterValue::String(value) => Some(value.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_case_insensitive_code_listed_in_another_case_expands_as_the_system_spells_it() {
    let outcome = expanded(&world(), "case-lower", ExpandInput::default());
    let codes: Vec<&str> = outcome.contains.iter().map(|c| c.code.as_str()).collect();
    assert_eq!(codes, ["Alpha"]);
}

#[test]
fn a_value_sets_own_system_version_applies_and_the_request_wins_over_it() {
    let world = world();
    let own = expanded(&world, "tiered-default", ExpandInput::default());
    let codes: Vec<&str> = own.contains.iter().map(|c| c.code.as_str()).collect();
    assert_eq!(codes, ["one"]);
    assert_eq!(
        parameter(&own, "system-version"),
        [format!("{TIERS}|1.0.0")]
    );
    assert_eq!(
        parameter(&own, "used-codesystem"),
        [format!("{TIERS}|1.0.0")]
    );
    let asked = expanded(
        &world,
        "tiered-default",
        ExpandInput {
            system_version: vec![format!("{TIERS}|2.0.0")],
            ..ExpandInput::default()
        },
    );
    let codes: Vec<&str> = asked.contains.iter().map(|c| c.code.as_str()).collect();
    assert_eq!(codes, ["two"], "the request's system-version wins");
}

#[test]
fn a_global_pack_whose_designation_the_filter_matched_is_a_used_supplement() {
    let world = world();
    let matched = expanded(
        &world,
        "words",
        ExpandInput {
            filter: Some(String::from("presión")),
            display_language: Some(String::from("es")),
            ..ExpandInput::default()
        },
    );
    assert_eq!(matched.contains.len(), 1);
    assert_eq!(
        matched.contains.first().and_then(|c| c.display.as_deref()),
        Some("Tensión arterial"),
        "the code system's own Spanish designation is the display"
    );
    assert_eq!(
        parameter(&matched, "used-supplement"),
        ["http://example.org/fhir/CodeSystem/words-es|1.0.0"]
    );
    let own = expanded(
        &world,
        "words",
        ExpandInput {
            filter: Some(String::from("tensión")),
            display_language: Some(String::from("es")),
            ..ExpandInput::default()
        },
    );
    assert!(
        parameter(&own, "used-supplement").is_empty(),
        "the pack decided nothing"
    );
}

#[test]
fn an_unknown_system_the_value_set_names_without_a_version_is_unknown_as_a_whole() {
    let world = world();
    let outcome = value_set_validate_code::validate_code(
        &world.sources(),
        &ValueSetValidateInput {
            url: Some(String::from("http://example.org/fhir/ValueSet/unknown")),
            coding: Some(CodingRef {
                system: Some(String::from("http://example.org/fhir/CodeSystem/absent")),
                version: Some(String::from("1.0")),
                code: Some(String::from("code1")),
                ..CodingRef::default()
            }),
            ..ValueSetValidateInput::default()
        },
    )
    .expect("validates");
    assert!(!outcome.result);
    let messages: Vec<_> = outcome
        .issues
        .iter()
        .filter_map(Issue::message_id)
        .collect();
    assert_eq!(messages, ["UNKNOWN_CODESYSTEM"]);
    assert_eq!(outcome.version.as_deref(), Some("1.0"));
}

#[test]
fn a_supplement_with_its_systems_url_is_warned_about_where_its_version_is_asked_for() {
    let world = world();
    let error = expand::expand(
        &world.sources(),
        &ExpandInput {
            url: Some(String::from("http://example.org/fhir/ValueSet/shared-v2")),
            ..ExpandInput::default()
        },
    )
    .expect_err("2.0.0 is no version of the code system");
    assert!(
        matches!(&error, OperationError::UnknownVersion { supplement: Some(s), .. } if *s == format!("{SHARED}|2.0.0")),
        "{error:?}"
    );
    let warnings = error.warnings();
    assert_eq!(warnings.len(), 1);
    assert_eq!(
        warnings.first().and_then(Issue::message_id),
        Some("CODESYSTEM_CS_SUPP_SAME_URL")
    );
    let outcome = value_set_validate_code::validate_code(
        &world.sources(),
        &ValueSetValidateInput {
            url: Some(String::from("http://example.org/fhir/ValueSet/shared-v2")),
            coding: Some(CodingRef {
                system: Some(SHARED.to_owned()),
                version: Some(String::from("2.0.0")),
                code: Some(String::from("a")),
                ..CodingRef::default()
            }),
            ..ValueSetValidateInput::default()
        },
    )
    .expect("validates");
    assert!(!outcome.result);
    let messages: Vec<_> = outcome
        .issues
        .iter()
        .filter_map(Issue::message_id)
        .collect();
    assert_eq!(
        messages,
        [
            "CODESYSTEM_CS_NO_SUPPLEMENT",
            "UNKNOWN_CODESYSTEM_VERSION",
            "CODESYSTEM_CS_SUPP_SAME_URL"
        ]
    );
    assert_eq!(outcome.version.as_deref(), Some("2.0.0"));
    assert_eq!(outcome.display, None);
    assert_eq!(outcome.unknown_systems, [format!("{SHARED}|2.0.0")]);
}
