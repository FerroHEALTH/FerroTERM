// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! `$expand` from the expansion a value set carries, when its compose cannot
//! be expanded: synthetic value sets in the shapes of the ecosystem's
//! `stored-expansion` cases (test cases 1.12.0).

#![expect(
    clippy::disallowed_types,
    reason = "the tests' fixtures and wire assertions are JSON"
)]

use fhir_terminology::operations::expand::ExpandInput;
use fhir_terminology::operations::value_set_validate_code::{self, ValueSetValidateInput};
use fhir_terminology::operations::{OperationError, expand};
use fhir_terminology::valueset::expansion::{Contains, ExpansionOutcome, ParameterValue};
use fhir_terminology::valueset::model::ValueSetModel;
use fhir_terminology::valueset::stored_expansion::StoredRefusal;
use fhir_types::codec::Json;
use serde_json::{Value, json};

use super::World;

const SYSTEM: &str = "http://example.org/fhir/CodeSystem/stored";
const SET: &str = "http://example.org/fhir/ValueSet/stored";

/// A stored entry of `SYSTEM` at version 1.0.0.
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn entry(code: &str, display: &str) -> Value {
    json!({"system": SYSTEM, "version": "1.0.0", "code": code, "display": display})
}

/// The stored expansion of the suite's shape: `a`, an inactive `b`, and an
/// abstract `c` holding `c1`, made from `SYSTEM` 1.0.0 with `made` recorded.
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn stored(made: &[Value]) -> Value {
    let b = json!({"system": SYSTEM, "version": "1.0.0", "code": "b", "display": "Beta",
        "inactive": true});
    let c = json!({"system": SYSTEM, "version": "1.0.0", "code": "c", "display": "Gamma",
        "abstract": true, "contains": [entry("c1", "Gamma one")]});
    let mut parameter =
        vec![json!({"name": "used-codesystem", "valueUri": format!("{SYSTEM}|1.0.0")})];
    parameter.extend(made.iter().cloned());
    json!({
      "identifier": "urn:uuid:4f2a8c1e-9b3d-4e6f-a1c2-7d8e9f0a1b2c",
      "timestamp": "2026-12-01T00:00:00Z",
      "total": 4,
      "parameter": parameter,
      "contains": [entry("a", "Alpha"), b, c]
    })
}

/// An R5 value set with no compose and `expansion`.
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn value_set(expansion: &Value) -> Value {
    json!({
      "resourceType": "ValueSet", "url": SET, "version": "1.0.0",
      "name": "Stored", "status": "active", "expansion": expansion
    })
}

/// `resource` read as an R5 `ValueSet` and reduced to the model.
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn model(resource: &Value) -> ValueSetModel {
    let parsed: fhir_types::codec::Value =
        serde_json::from_str(&resource.to_string()).expect("the document parses");
    let resource = fhir_types::r5::value_set::ValueSet::from_json(
        parsed.as_object().expect("object"),
        &mut fhir_types::codec::Path::root("ValueSet"),
    )
    .expect("an R5 ValueSet");
    fhir_terminology::valueset::convert::r5::convert(&resource).expect("converts")
}

/// `$expand` of `resource` inline, with `request` filling the rest.
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn run(
    world: &World,
    resource: &Value,
    request: ExpandInput,
) -> Result<ExpansionOutcome, OperationError> {
    expand::expand(
        &world.sources(),
        &ExpandInput {
            inline_value_set: Some(Ok(model(resource))),
            ..request
        },
    )
}

#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn expanded(resource: &Value, request: ExpandInput) -> ExpansionOutcome {
    run(&World::of(&[]), resource, request).expect("expands")
}

#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn refusal(resource: &Value, request: ExpandInput) -> (StoredRefusal, String) {
    match run(&World::of(&[]), resource, request) {
        Err(OperationError::StoredExpansion { reason, message }) => (reason, message),
        other => panic!("a stored expansion refusal, got {other:?}"),
    }
}

/// The tree as `code` lines, a `>` per level, `!` inactive, `~` abstract.
fn tree(entries: &[Contains]) -> Vec<String> {
    fn walk(entries: &[Contains], depth: usize, out: &mut Vec<String>) {
        for entry in entries {
            let mut line = ">".repeat(depth);
            line.push_str(&entry.code);
            if entry.inactive {
                line.push('!');
            }
            if entry.abstract_concept {
                line.push('~');
            }
            out.push(line);
            walk(&entry.contains, depth + 1, out);
        }
    }
    let mut out = Vec::new();
    walk(entries, 0, &mut out);
    out
}

fn uri_parameters<'a>(outcome: &'a ExpansionOutcome, name: &str) -> Vec<&'a str> {
    outcome
        .parameters
        .iter()
        .filter(|p| p.name == name)
        .filter_map(|p| match &p.value {
            ParameterValue::Uri(uri) => Some(uri.as_str()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_value_set_without_a_compose_expands_from_the_expansion_it_carries() {
    let outcome = expanded(&value_set(&stored(&[])), ExpandInput::default());
    assert_eq!(outcome.total, 4);
    assert_eq!(tree(&outcome.contains), ["a", "b!", "c~", ">c1"]);
    assert!(
        outcome
            .contains
            .iter()
            .all(|c| c.stated_version && c.version == "1.0.0")
    );
    assert_eq!(
        uri_parameters(&outcome, "used-codesystem"),
        [format!("{SYSTEM}|1.0.0").as_str()]
    );
}

#[test]
fn the_request_narrows_the_stored_expansion() {
    let resource = value_set(&stored(&[]));
    let active = expanded(
        &resource,
        ExpandInput {
            active_only: Some(true),
            ..ExpandInput::default()
        },
    );
    assert_eq!(
        (active.total, tree(&active.contains)),
        (
            3,
            vec![String::from("a"), String::from("c~"), String::from(">c1")]
        )
    );
    let selectable = expanded(
        &resource,
        ExpandInput {
            exclude_not_for_ui: Some(true),
            ..ExpandInput::default()
        },
    );
    assert_eq!(
        tree(&selectable.contains),
        ["a", "b!", "c1"],
        "a code under a dropped abstract code moves up"
    );
    let filtered = expanded(
        &resource,
        ExpandInput {
            filter: Some(String::from("gamma")),
            ..ExpandInput::default()
        },
    );
    assert_eq!(
        (filtered.total, tree(&filtered.contains)),
        (2, vec![String::from("c~"), String::from(">c1")])
    );
    let flat = expanded(
        &resource,
        ExpandInput {
            exclude_nested: Some(true),
            ..ExpandInput::default()
        },
    );
    assert_eq!(tree(&flat.contains), ["a", "b!", "c~", "c1"]);
    let page = expanded(
        &resource,
        ExpandInput {
            offset: Some(1),
            count: Some(2),
            ..ExpandInput::default()
        },
    );
    assert_eq!(
        (page.total, page.offset, tree(&page.contains)),
        (4, Some(1), vec![String::from("b!"), String::from("c~")])
    );
    let none = expanded(
        &resource,
        ExpandInput {
            count: Some(0),
            ..ExpandInput::default()
        },
    );
    assert_eq!((none.total, none.contains.len()), (4, 0));
}

#[test]
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn what_the_expansion_was_made_with_must_be_asked_for_again() {
    let made_active = value_set(&stored(&[
        json!({"name": "activeOnly", "valueBoolean": true}),
    ]));
    let asked = expanded(
        &made_active,
        ExpandInput {
            active_only: Some(true),
            ..ExpandInput::default()
        },
    );
    assert_eq!(tree(&asked.contains), ["a", "c~", ">c1"]);
    let (reason, message) = refusal(&made_active, ExpandInput::default());
    assert_eq!(reason, StoredRefusal::Parameter);
    assert!(message.contains("activeOnly"), "{message}");
    let made_filtered = value_set(&stored(&[
        json!({"name": "filter", "valueString": "gamma"}),
    ]));
    assert_eq!(
        refusal(&made_filtered, ExpandInput::default()).0,
        StoredRefusal::Parameter
    );
    assert_eq!(
        refusal(
            &made_filtered,
            ExpandInput {
                filter: Some(String::from("alpha")),
                ..ExpandInput::default()
            }
        )
        .0,
        StoredRefusal::Parameter
    );
    let plain = value_set(&stored(&[]));
    let (reason, message) = refusal(
        &plain,
        ExpandInput {
            include_designations: Some(true),
            ..ExpandInput::default()
        },
    );
    assert_eq!(reason, StoredRefusal::Parameter);
    assert!(message.contains("includeDesignations"), "{message}");
}

#[test]
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn the_display_language_is_the_one_the_expansion_was_made_in() {
    let plain = value_set(&stored(&[]));
    for language in ["en", "en-US"] {
        expanded(
            &plain,
            ExpandInput {
                display_language: Some(language.to_owned()),
                ..ExpandInput::default()
            },
        );
    }
    let (reason, message) = refusal(
        &plain,
        ExpandInput {
            display_language: Some(String::from("de")),
            ..ExpandInput::default()
        },
    );
    assert_eq!(reason, StoredRefusal::Parameter);
    assert!(message.contains("displayLanguage"), "{message}");
    let mut german = value_set(&stored(&[]));
    german["language"] = json!("de");
    expanded(
        &german,
        ExpandInput {
            display_language: Some(String::from("de")),
            ..ExpandInput::default()
        },
    );
    assert_eq!(
        refusal(
            &german,
            ExpandInput {
                display_language: Some(String::from("en")),
                ..ExpandInput::default()
            }
        )
        .0,
        StoredRefusal::Parameter
    );
    let french = value_set(&stored(&[
        json!({"name": "displayLanguage", "valueCode": "fr"}),
    ]));
    expanded(
        &french,
        ExpandInput {
            display_language: Some(String::from("fr")),
            ..ExpandInput::default()
        },
    );
}

#[test]
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn content_the_expansion_does_not_carry_is_missing() {
    let plain = value_set(&stored(&[]));
    for property in ["inactive", "*"] {
        let (reason, message) = refusal(
            &plain,
            ExpandInput {
                property: vec![property.to_owned()],
                ..ExpandInput::default()
            },
        );
        assert_eq!(reason, StoredRefusal::Missing);
        assert!(message.contains(property), "{message}");
    }
    let (reason, message) = refusal(
        &plain,
        ExpandInput {
            designation: vec![String::from("urn:ietf:bcp:47|de")],
            ..ExpandInput::default()
        },
    );
    assert_eq!(reason, StoredRefusal::Missing);
    assert!(message.contains("urn:ietf:bcp:47|de"), "{message}");
    let supplement = "http://example.org/fhir/CodeSystem/stored-supplement";
    let (reason, message) = refusal(
        &plain,
        ExpandInput {
            use_supplement: vec![supplement.to_owned()],
            ..ExpandInput::default()
        },
    );
    assert_eq!(reason, StoredRefusal::Missing);
    assert!(message.contains(supplement), "{message}");
    let mut declared = stored(&[]);
    declared["property"] =
        json!([{"code": "inactive", "uri": "http://hl7.org/fhir/concept-properties#inactive"}]);
    expanded(
        &value_set(&declared),
        ExpandInput {
            property: vec![String::from("inactive")],
            ..ExpandInput::default()
        },
    );
}

#[test]
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn a_part_of_an_expansion_answers_nothing() {
    let mut short = stored(&[]);
    short["total"] = json!(10);
    let mut paged = stored(&[]);
    paged["offset"] = json!(2);
    let mut counted = stored(&[json!({"name": "count", "valueInteger": 4})]);
    counted.as_object_mut().expect("object").remove("total");
    for expansion in [short, paged, counted] {
        assert_eq!(
            refusal(&value_set(&expansion), ExpandInput::default()).0,
            StoredRefusal::Partial
        );
    }
}

#[test]
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn a_version_rule_must_name_the_version_the_expansion_was_made_from() {
    let plain = value_set(&stored(&[]));
    for (force, check, default) in [
        (vec![format!("{SYSTEM}|2.0.0")], Vec::new(), Vec::new()),
        (Vec::new(), vec![format!("{SYSTEM}|2.0.0")], Vec::new()),
        (Vec::new(), Vec::new(), vec![format!("{SYSTEM}|2.0.0")]),
    ] {
        let (reason, message) = refusal(
            &plain,
            ExpandInput {
                force_system_version: force,
                check_system_version: check,
                system_version: default,
                ..ExpandInput::default()
            },
        );
        assert_eq!(reason, StoredRefusal::Version);
        assert!(
            message.contains("2.0.0") && message.contains(&format!("{SET}|1.0.0")),
            "{message}"
        );
    }
    let same = expanded(
        &plain,
        ExpandInput {
            force_system_version: vec![format!("{SYSTEM}|1.0.0")],
            ..ExpandInput::default()
        },
    );
    assert!(
        same.parameters
            .iter()
            .all(|p| p.name != "force-system-version"),
        "a version rule is no parameter of the answer"
    );
    expanded(
        &plain,
        ExpandInput {
            system_version: vec![String::from(
                "http://snomed.info/sct|http://snomed.info/sct/32506021000036107/version/20261130",
            )],
            ..ExpandInput::default()
        },
    );
    let unrecorded = value_set(&json!({
      "timestamp": "2026-12-01T00:00:00Z", "total": 1,
      "contains": [{"system": SYSTEM, "code": "a", "display": "Alpha"}]
    }));
    assert_eq!(
        refusal(
            &unrecorded,
            ExpandInput {
                force_system_version: vec![format!("{SYSTEM}|1.0.0")],
                ..ExpandInput::default()
            }
        )
        .0,
        StoredRefusal::Version
    );
}

#[test]
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn a_snomed_edition_names_every_version_of_it() {
    let sct = value_set(&json!({
      "timestamp": "2026-12-01T00:00:00Z", "total": 1,
      "parameter": [{"name": "used-codesystem",
        "valueUri": "http://snomed.info/sct|http://snomed.info/sct/32506021000036107/version/20261130"}],
      "contains": [{"system": "http://snomed.info/sct",
        "version": "http://snomed.info/sct/32506021000036107/version/20261130",
        "code": "22298006", "display": "Myocardial infarction"}]
    }));
    expanded(
        &sct,
        ExpandInput {
            system_version: vec![String::from(
                "http://snomed.info/sct|http://snomed.info/sct/32506021000036107",
            )],
            ..ExpandInput::default()
        },
    );
    assert_eq!(
        refusal(
            &sct,
            ExpandInput {
                system_version: vec![String::from(
                    "http://snomed.info/sct|http://snomed.info/sct/900000000000207008"
                )],
                ..ExpandInput::default()
            }
        )
        .0,
        StoredRefusal::Version
    );
}

#[test]
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn a_compose_over_a_code_system_the_server_lacks_falls_back_to_the_stored_expansion() {
    let mut pinned = value_set(&stored(&[]));
    pinned["compose"] = json!({"include": [{"system": SYSTEM, "version": "1.0.0"}]});
    let outcome = expanded(
        &pinned,
        ExpandInput {
            system_version: vec![format!("{SYSTEM}|2.0.0")],
            ..ExpandInput::default()
        },
    );
    assert_eq!(
        outcome.total, 4,
        "the version the compose pins wins over system-version"
    );
    let mut open = value_set(&stored(&[
        json!({"name": "activeOnly", "valueBoolean": true}),
    ]));
    open["compose"] = json!({"include": [{"system": SYSTEM}]});
    assert_eq!(
        refusal(&open, ExpandInput::default()).0,
        StoredRefusal::Parameter
    );
}

#[test]
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn a_compose_that_can_be_expanded_is_expanded() {
    let world = World::of(&[(
        "CodeSystem-stored.json",
        json!({
          "resourceType": "CodeSystem", "url": SYSTEM, "version": "1.0.0", "name": "Stored",
          "status": "active", "content": "complete",
          "concept": [{"code": "a", "display": "Alpha"}, {"code": "d", "display": "Delta"}]
        }),
    )]);
    let mut resource = value_set(&stored(&[
        json!({"name": "activeOnly", "valueBoolean": true}),
    ]));
    resource["compose"] = json!({"include": [{"system": SYSTEM}]});
    let outcome = run(&world, &resource, ExpandInput::default()).expect("expands");
    assert_eq!(tree(&outcome.contains), ["a", "d"]);
}

#[test]
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn an_r4_value_set_carries_its_expansion_properties_in_the_cross_version_extensions() {
    let resource = json!({
      "resourceType": "ValueSet", "url": SET, "status": "active",
      "expansion": {
        "extension": [{
          "url": "http://hl7.org/fhir/5.0/StructureDefinition/extension-ValueSet.expansion.property",
          "extension": [{"url": "code", "valueCode": "status"},
                        {"url": "uri", "valueUri": "http://hl7.org/fhir/concept-properties#status"}]
        }],
        "timestamp": "2026-12-01T00:00:00Z", "total": 1,
        "contains": [{
          "extension": [{
            "url": "http://hl7.org/fhir/5.0/StructureDefinition/extension-ValueSet.expansion.contains.property",
            "extension": [{"url": "code", "valueCode": "status"}, {"url": "value", "valueCode": "retired"}]
          }],
          "system": SYSTEM, "code": "a", "display": "Alpha"
        }]
      }
    });
    let parsed: fhir_types::codec::Value =
        serde_json::from_str(&resource.to_string()).expect("the document parses");
    let resource = fhir_types::r4::value_set::ValueSet::from_json(
        parsed.as_object().expect("object"),
        &mut fhir_types::codec::Path::root("ValueSet"),
    )
    .expect("an R4 ValueSet");
    let model = fhir_terminology::valueset::convert::r4::convert(&resource).expect("converts");
    let outcome = expand::expand(
        &World::of(&[]).sources(),
        &ExpandInput {
            inline_value_set: Some(Ok(model)),
            property: vec![String::from(
                "http://hl7.org/fhir/concept-properties#status",
            )],
            ..ExpandInput::default()
        },
    )
    .expect("expands");
    let entry = outcome.contains.first().expect("one entry");
    assert_eq!(
        entry.properties.first().map(|p| p.code.as_str()),
        Some("status")
    );
    assert_eq!(
        outcome.properties.first().and_then(|p| p.uri.as_deref()),
        Some("http://hl7.org/fhir/concept-properties#status")
    );
}

/// A world serving `SYSTEM` 1.0.0 with `a`, an inactive `b`, `c`, `c1` and a
/// `d` the stored expansion leaves out.
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn served() -> World {
    World::of(&[(
        "CodeSystem-stored.json",
        json!({
          "resourceType": "CodeSystem", "url": SYSTEM, "version": "1.0.0", "name": "Stored",
          "status": "active", "content": "complete",
          "concept": [
            {"code": "a", "display": "Alpha"},
            {"code": "b", "display": "Beta",
             "property": [{"code": "status", "valueCode": "retired"}]},
            {"code": "c", "display": "Gamma", "concept": [{"code": "c1", "display": "Gamma one"}]},
            {"code": "d", "display": "Delta"}
          ]
        }),
    )])
}

#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn validated(
    resource: &Value,
    request: ValueSetValidateInput,
) -> Result<value_set_validate_code::Validation, OperationError> {
    value_set_validate_code::validate_code(
        &served().sources(),
        &ValueSetValidateInput {
            inline_value_set: Some(Ok(model(resource))),
            system: Some(SYSTEM.to_owned()),
            ..request
        },
    )
}

#[test]
fn membership_is_answered_from_the_stored_codes_by_the_code_system() {
    let plain = value_set(&stored(&[]));
    let member = validated(
        &plain,
        ValueSetValidateInput {
            code: Some(String::from("a")),
            ..ValueSetValidateInput::default()
        },
    )
    .expect("validates");
    assert!(member.result, "{member:?}");
    assert_eq!(member.display.as_deref(), Some("Alpha"));
    let outside = validated(
        &plain,
        ValueSetValidateInput {
            code: Some(String::from("d")),
            ..ValueSetValidateInput::default()
        },
    )
    .expect("validates");
    assert!(
        !outside.result,
        "a code of the system the stored expansion leaves out is no member"
    );
    let language = validated(
        &plain,
        ValueSetValidateInput {
            code: Some(String::from("a")),
            display_language: Some(String::from("de")),
            ..ValueSetValidateInput::default()
        },
    )
    .expect("validates");
    assert!(
        language.result,
        "displays are the code system's, so the display language decides nothing"
    );
}

#[test]
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn a_membership_question_is_refused_on_what_decides_membership() {
    let refused =
        |resource: &Value, request: ValueSetValidateInput| match validated(resource, request) {
            Err(OperationError::StoredExpansion { reason, .. }) => reason,
            other => panic!("a stored expansion refusal, got {other:?}"),
        };
    let mut short = stored(&[]);
    short["total"] = json!(10);
    assert_eq!(
        refused(
            &value_set(&short),
            ValueSetValidateInput {
                code: Some(String::from("a")),
                ..ValueSetValidateInput::default()
            }
        ),
        StoredRefusal::Partial
    );
    let made_active = value_set(&stored(&[
        json!({"name": "activeOnly", "valueBoolean": true}),
    ]));
    assert_eq!(
        refused(
            &made_active,
            ValueSetValidateInput {
                code: Some(String::from("a")),
                ..ValueSetValidateInput::default()
            }
        ),
        StoredRefusal::Parameter
    );
    assert_eq!(
        refused(
            &value_set(&stored(&[])),
            ValueSetValidateInput {
                code: Some(String::from("a")),
                force_system_version: vec![format!("{SYSTEM}|2.0.0")],
                ..ValueSetValidateInput::default()
            }
        ),
        StoredRefusal::Version
    );
}

/// A world holding the stored value set alone, and an outer value set
/// importing it.
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn importing(expansion: &Value) -> (World, Value) {
    let world = World::of(&[("ValueSet-stored.json", value_set(expansion))]);
    let outer = json!({
      "resourceType": "ValueSet", "url": "http://example.org/fhir/ValueSet/outer",
      "version": "1.0.0", "name": "Outer", "status": "active",
      "compose": {"include": [{"valueSet": [SET]}]}
    });
    (world, outer)
}

#[test]
fn an_import_of_a_value_set_defined_by_its_stored_expansion_takes_its_codes() {
    let (world, outer) = importing(&stored(&[]));
    let all = run(&world, &outer, ExpandInput::default()).expect("expands");
    assert_eq!(
        tree(&all.contains),
        ["a", "b!", "c~", "c1"],
        "an import is flat"
    );
    assert!(
        all.contains
            .iter()
            .all(|c| c.stated_version && c.properties.is_empty())
    );
    assert_eq!(
        uri_parameters(&all, "used-codesystem"),
        [format!("{SYSTEM}|1.0.0").as_str()]
    );
    let active = run(
        &world,
        &outer,
        ExpandInput {
            active_only: Some(true),
            ..ExpandInput::default()
        },
    )
    .expect("expands");
    assert_eq!(tree(&active.contains), ["a", "c~", "c1"]);
    let filtered = run(
        &world,
        &outer,
        ExpandInput {
            filter: Some(String::from("gamma")),
            ..ExpandInput::default()
        },
    )
    .expect("expands");
    assert_eq!(
        (filtered.total, tree(&filtered.contains)),
        (2, vec![String::from("c~"), String::from("c1")])
    );
    let page = run(
        &world,
        &outer,
        ExpandInput {
            count: Some(2),
            ..ExpandInput::default()
        },
    )
    .expect("expands");
    assert_eq!(
        (page.total, tree(&page.contains)),
        (4, vec![String::from("a"), String::from("b!")])
    );
}

#[test]
fn an_import_the_stored_expansion_cannot_answer_is_refused() {
    let (world, outer) = importing(&stored(&[]));
    match run(
        &world,
        &outer,
        ExpandInput {
            display_language: Some(String::from("de")),
            ..ExpandInput::default()
        },
    ) {
        Err(OperationError::StoredExpansion { reason, .. }) => {
            assert_eq!(reason, StoredRefusal::Parameter);
        }
        other => panic!("a refusal, got {other:?}"),
    }
    let mut short = stored(&[]);
    short["total"] = json!(10);
    let (world, outer) = importing(&short);
    match run(&world, &outer, ExpandInput::default()) {
        Err(OperationError::StoredExpansion { reason, .. }) => {
            assert_eq!(reason, StoredRefusal::Partial);
        }
        other => panic!("a refusal, got {other:?}"),
    }
}
