// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! Code system supplements under the value set operations.

use ferroterm_testkit::fhir::{ANIMALS, ANIMALS_NL, VS_ALL};
use fhir_terminology::operations::expand::ExpandInput;
use fhir_terminology::operations::value_set_validate_code::ValueSetValidateInput;
use fhir_terminology::operations::{OperationError, expand, value_set_validate_code};
use fhir_terminology::provider::PropertyValue;
use fhir_terminology::valueset;
use fhir_terminology::valueset::expansion::ExpansionOutcome;
use fhir_types::r4b::extension::{Extension, ExtensionValue};
use fhir_types::r4b::value_set::{ValueSet, ValueSetCompose, ValueSetComposeInclude};

use super::World;

// NOTE: a loaded supplement applies only when the request names it in
// `useSupplement` or the value set asks for it (the ecosystem's requirements,
// #184); a supplement is never a code system of its own.
#[test]
fn supplements_apply_only_when_named() {
    let world = World::load();
    let kat = |supplements: Vec<String>| ValueSetValidateInput {
        url: Some(VS_ALL.to_owned()),
        code: Some(String::from("cat")),
        system: Some(ANIMALS.to_owned()),
        display: Some(String::from("Kat")),
        use_supplement: supplements,
        ..ValueSetValidateInput::default()
    };
    let dormant = value_set_validate_code::validate_code(&world.sources(), &kat(Vec::new()))
        .expect("validates");
    assert!(
        !dormant.result,
        "the Dutch designation comes from the supplement: {dormant:?}"
    );
    assert_eq!(dormant.issues[0].kind, "invalid-display");
    let applied =
        value_set_validate_code::validate_code(&world.sources(), &kat(vec![ANIMALS_NL.to_owned()]))
            .expect("validates");
    assert!(applied.result, "{applied:?}");
    let versioned = value_set_validate_code::validate_code(
        &world.sources(),
        &kat(vec![format!("{ANIMALS_NL}|1")]),
    )
    .expect("validates");
    assert!(versioned.result);
    let unknown = value_set_validate_code::validate_code(
        &world.sources(),
        &kat(vec![String::from(
            "http://example.org/fhir/CodeSystem/no-such-supplement",
        )]),
    )
    .expect_err("refused");
    assert!(
        matches!(unknown, OperationError::UnknownSupplement(_)),
        "{unknown:?}"
    );
    assert_eq!(unknown.issue_code(), "not-found");
    assert_eq!(
        unknown.to_string(),
        "Required supplement not found: http://example.org/fhir/CodeSystem/no-such-supplement"
    );
}

#[test]
fn a_value_set_asks_for_its_supplement_and_a_supplement_is_no_code_system() {
    let world = World::load();
    // A value set that asks for the supplement applies it by itself.
    let asking = ValueSet {
        url: Some("http://example.org/inline-asking".into()),
        status: "draft".into(),
        extension: vec![Extension {
            url: "http://hl7.org/fhir/StructureDefinition/valueset-supplement".into(),
            value: Some(ExtensionValue::Canonical(ANIMALS_NL.into())),
            ..Default::default()
        }],
        compose: Some(ValueSetCompose {
            include: vec![ValueSetComposeInclude {
                system: Some(ANIMALS.into()),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let by_value_set = value_set_validate_code::validate_code(
        &world.sources(),
        &ValueSetValidateInput {
            inline_value_set: Some(valueset::convert::r4b::convert(&asking)),
            code: Some(String::from("cat")),
            system: Some(ANIMALS.to_owned()),
            display: Some(String::from("Kat")),
            ..ValueSetValidateInput::default()
        },
    )
    .expect("validates");
    assert!(by_value_set.result, "{by_value_set:?}");
    // The supplement's own URL is no code system.
    let as_system = value_set_validate_code::validate_code(
        &world.sources(),
        &ValueSetValidateInput {
            url: Some(VS_ALL.to_owned()),
            code: Some(String::from("cat")),
            system: Some(ANIMALS_NL.to_owned()),
            ..ValueSetValidateInput::default()
        },
    )
    .expect("a false result");
    assert!(!as_system.result);
    assert_eq!(as_system.issues[0].kind, "invalid-data");
    assert_eq!(
        as_system.issues[0].text,
        format!(
            "CodeSystem {ANIMALS_NL}|1 is a supplement, so can't be used as a value in Coding.system"
        )
    );
    assert_eq!(as_system.unknown_systems, [ANIMALS_NL.to_owned()]);
    // $expand applies a named supplement to the designations it returns.
    let kat_in = |vs: &ExpansionOutcome| {
        vs.contains
            .iter()
            .any(|c| c.designations.iter().any(|d| d.value == "Kat"))
    };
    let expanded = expand::expand(
        &world.sources(),
        &ExpandInput {
            url: Some(VS_ALL.to_owned()),
            include_designations: Some(true),
            use_supplement: vec![ANIMALS_NL.to_owned()],
            ..ExpandInput::default()
        },
    )
    .expect("expands");
    assert!(
        kat_in(&expanded),
        "the named supplement's designation is in the expansion"
    );
    let plain = expand::expand(
        &world.sources(),
        &ExpandInput {
            url: Some(VS_ALL.to_owned()),
            include_designations: Some(true),
            ..ExpandInput::default()
        },
    )
    .expect("expands");
    assert!(!kat_in(&plain), "a dormant supplement adds nothing");
}

#[test]
fn code_system_validate_code_refuses_a_supplement_as_the_system() {
    let world = World::load();
    let input = fhir_terminology::operations::validate_code::ValidateCodeInput {
        url: Some(ANIMALS_NL.to_owned()),
        code: Some(String::from("cat")),
        ..fhir_terminology::operations::validate_code::ValidateCodeInput::default()
    };
    let outcome = fhir_terminology::operations::validate_code::validate_code(
        world.sources().registry,
        &fhir_terminology::operations::Invocation::Type,
        &input,
    )
    .expect("validates");
    assert!(!outcome.result);
    assert_eq!(outcome.issues[0].kind, "invalid-data");
    assert_eq!(
        outcome.issues[0].text,
        format!(
            "CodeSystem {ANIMALS_NL}|1 is a supplement, so can't be used as a value in Coding.system"
        )
    );
    assert_eq!(
        outcome.issues[0].message_id(),
        Some("CODESYSTEM_CS_NO_SUPPLEMENT")
    );
    assert_eq!(outcome.unknown_systems, [ANIMALS_NL]);
    assert_eq!(outcome.code.as_deref(), Some("cat"));
}

const ORGANS: &str = "http://example.org/fhir/CodeSystem/organs";
const ORGANS_NOTES: &str = "http://example.org/fhir/CodeSystem/organs-notes";
const ORGANS_SET: &str = "http://example.org/fhir/ValueSet/organs";
const NOTE_URI: &str = "http://example.org/fhir/property/local-note";
const CATEGORY_URI: &str = "http://example.org/fhir/property/local-category";
const SYSTEM_URI: &str = "http://example.org/fhir/property/system";

/// A synthetic code system with one property of its own, a supplement that
/// defines two more and gives them to some codes, and a value set of all.
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn organs() -> World {
    World::of(&[
        (
            "CodeSystem-organs.json",
            serde_json::json!({
              "resourceType": "CodeSystem", "url": ORGANS, "version": "1",
              "name": "Organs", "status": "active", "content": "complete",
              "property": [{"code": "system", "uri": SYSTEM_URI, "type": "code"}],
              "concept": [
                {"code": "liver", "display": "Liver",
                 "property": [{"code": "system", "valueCode": "digestive"}]},
                {"code": "heart", "display": "Heart",
                 "property": [{"code": "system", "valueCode": "circulatory"}]},
                {"code": "kidney", "display": "Kidney",
                 "property": [{"code": "system", "valueCode": "urinary"}]}
              ]
            }),
        ),
        (
            "CodeSystem-organs-notes.json",
            serde_json::json!({
              "resourceType": "CodeSystem", "url": ORGANS_NOTES, "version": "1",
              "name": "OrgansNotes", "status": "active", "content": "supplement",
              "supplements": ORGANS,
              "property": [
                {"code": "localNote", "uri": NOTE_URI, "type": "string"},
                {"code": "localCategory", "uri": CATEGORY_URI, "type": "code"}
              ],
              "concept": [
                {"code": "liver", "property": [
                  {"code": "localNote", "valueString": "Liver: a local note"},
                  {"code": "localCategory", "valueCode": "anatomy"}
                ]},
                {"code": "kidney", "property": [
                  {"code": "localNote", "valueString": "Kidney: a local note"}
                ]}
              ]
            }),
        ),
        (
            "ValueSet-organs.json",
            serde_json::json!({
              "resourceType": "ValueSet", "url": ORGANS_SET, "version": "1",
              "name": "Organs", "status": "active",
              "compose": {"include": [{"system": ORGANS}]}
            }),
        ),
    ])
}

/// The `$expand` of the organs with the supplement in use and `property` as given.
fn expand_organs(world: &World, property: &[&str]) -> ExpansionOutcome {
    expand::expand(
        &world.sources(),
        &ExpandInput {
            url: Some(ORGANS_SET.to_owned()),
            use_supplement: vec![format!("{ORGANS_NOTES}|1")],
            property: property.iter().map(|p| (*p).to_owned()).collect(),
            ..ExpandInput::default()
        },
    )
    .expect("expands")
}

/// Each code's properties, as sorted `code=value` texts.
fn properties_by_code(outcome: &ExpansionOutcome) -> Vec<(String, Vec<String>)> {
    let mut out: Vec<(String, Vec<String>)> = outcome
        .contains
        .iter()
        .map(|c| {
            let mut properties: Vec<String> = c
                .properties
                .iter()
                .map(|p| {
                    let value = p.value.as_ref().map(PropertyValue::as_text);
                    format!("{}={}", p.code, value.unwrap_or_default())
                })
                .collect();
            properties.sort();
            (c.code.clone(), properties)
        })
        .collect();
    out.sort();
    out
}

/// The declared `expansion.property` entries, sorted by code.
fn declared(outcome: &ExpansionOutcome) -> Vec<(String, Option<String>)> {
    let mut out: Vec<(String, Option<String>)> = outcome
        .properties
        .iter()
        .map(|p| (p.code.clone(), p.uri.clone()))
        .collect();
    out.sort();
    out
}

// NOTE: R5 `$expand` `property` "May be either a code from the code system definition
// [...] or a the formal URI", and a supplement adds "additional designations and
// properties" (<https://hl7.org/fhir/R4B/codesystem.html>), so its own are returned too.
#[test]
fn an_expansion_returns_and_declares_the_properties_a_supplement_in_use_defines() {
    let world = organs();
    let outcome = expand_organs(&world, &["localNote", "localCategory"]);
    assert_eq!(
        properties_by_code(&outcome),
        [
            (String::from("heart"), Vec::new()),
            (
                String::from("kidney"),
                vec![String::from("localNote=Kidney: a local note")]
            ),
            (
                String::from("liver"),
                vec![
                    String::from("localCategory=anatomy"),
                    String::from("localNote=Liver: a local note"),
                ]
            ),
        ]
    );
    assert_eq!(
        declared(&outcome),
        [
            (String::from("localCategory"), Some(CATEGORY_URI.to_owned())),
            (String::from("localNote"), Some(NOTE_URI.to_owned())),
        ],
        "each is declared with the uri the supplement defines it with"
    );
    assert!(
        outcome
            .parameters
            .iter()
            .any(|p| p.name == "used-supplement"),
        "{:?}",
        outcome.parameters
    );
}

#[test]
fn a_supplement_property_is_asked_for_by_its_uri_and_beside_a_system_property() {
    let world = organs();
    let mixed = expand_organs(&world, &["system", NOTE_URI]);
    assert_eq!(
        properties_by_code(&mixed),
        [
            (
                String::from("heart"),
                vec![String::from("system=circulatory")]
            ),
            (
                String::from("kidney"),
                vec![
                    String::from("localNote=Kidney: a local note"),
                    String::from("system=urinary"),
                ]
            ),
            (
                String::from("liver"),
                vec![
                    String::from("localNote=Liver: a local note"),
                    String::from("system=digestive"),
                ]
            ),
        ]
    );
    assert_eq!(
        declared(&mixed),
        [
            (String::from("localNote"), Some(NOTE_URI.to_owned())),
            (String::from("system"), Some(SYSTEM_URI.to_owned())),
        ]
    );
    let not_asked = expand_organs(&world, &["system"]);
    assert_eq!(
        declared(&not_asked),
        [(String::from("system"), Some(SYSTEM_URI.to_owned()))],
        "a supplement property no one asked for is neither returned nor declared"
    );
}
