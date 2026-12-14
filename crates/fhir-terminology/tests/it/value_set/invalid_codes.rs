// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! A value set that names codes its code system lacks, and the issues an
//! expansion reports about itself, in the shapes of the ecosystem's
//! `simple-*-invalid` and `supplement-url` cases (test cases 1.12.0).

use fhir_terminology::operations::expand::ExpandInput;
use fhir_terminology::operations::value_set_validate_code::{self, ValueSetValidateInput};
use fhir_terminology::operations::{OperationError, expand};
use fhir_terminology::valueset::model::ValueSetModel;
use fhir_types::codec::Json;
use serde_json::{Value, json};

use super::World;

const SYSTEM: &str = "http://example.org/fhir/CodeSystem/small";

#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn world() -> World {
    World::of(&[(
        "CodeSystem-small.json",
        json!({
          "resourceType": "CodeSystem", "url": SYSTEM, "version": "1.0.0", "name": "Small",
          "status": "active", "content": "complete", "hierarchyMeaning": "is-a",
          "concept": [{"code": "code1", "display": "Display 1"}, {"code": "code2", "display": "Display 2"}]
        }),
    )])
}

#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn model(include: &Value) -> ValueSetModel {
    let resource = json!({
      "resourceType": "ValueSet", "url": "http://example.org/fhir/ValueSet/small", "version": "1.0.0",
      "status": "active", "compose": {"include": [include]}
    });
    let parsed: fhir_types::codec::Value =
        serde_json::from_str(&resource.to_string()).expect("the document parses");
    let resource = fhir_types::r5::value_set::ValueSet::from_json(
        parsed.as_object().expect("object"),
        &mut fhir_types::codec::Path::root("ValueSet"),
    )
    .expect("an R5 ValueSet");
    fhir_terminology::valueset::convert::r5::convert(&resource).expect("converts")
}

#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn enumerated() -> Value {
    json!({"system": SYSTEM, "concept": [{"code": "code1"}, {"code": "xxxx"}]})
}

#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn is_a_unknown() -> Value {
    json!({"system": SYSTEM, "filter": [{"property": "concept", "op": "is-a", "value": "xxxx"}]})
}

#[test]
fn an_enumerated_code_the_system_lacks_leaves_the_expansion_with_a_warning() {
    let outcome = expand::expand(
        &world().sources(),
        &ExpandInput {
            inline_value_set: Some(Ok(model(&enumerated()))),
            ..ExpandInput::default()
        },
    )
    .expect("expands");
    assert_eq!(outcome.total, 1);
    assert_eq!(outcome.issues.len(), 1, "{:?}", outcome.issues);
    let issue = &outcome.issues[0];
    assert_eq!(
        (issue.severity, issue.code, issue.kind, issue.message_id),
        (
            "warning",
            "code-invalid",
            "invalid-code",
            "VALUESET_EXPANSION_INCLUDE_UNKNOWN_CODE"
        )
    );
    assert!(issue.text.contains("xxxx"), "{}", issue.text);
}

#[test]
fn a_filter_on_a_code_the_system_lacks_is_refused_as_an_invalid_code() {
    let error = expand::expand(
        &world().sources(),
        &ExpandInput {
            inline_value_set: Some(Ok(model(&is_a_unknown()))),
            ..ExpandInput::default()
        },
    )
    .expect_err("refused");
    assert!(
        matches!(&error, OperationError::UnknownFilterCode(code) if code == "xxxx"),
        "{error:?}"
    );
    assert_eq!(
        (
            error.issue_code(),
            error.tx_issue_type(),
            error.message_id()
        ),
        (
            "code-invalid",
            "invalid-code",
            "VALUESET_EXPANSION_FILTER_UNKNOWN_CODE_ERROR"
        )
    );
    assert!(error.status().is_client_error());
}

#[test]
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn a_validation_against_an_invalid_value_set_says_it_is_invalid() {
    for include in [enumerated(), is_a_unknown()] {
        let outcome = value_set_validate_code::validate_code(
            &world().sources(),
            &ValueSetValidateInput {
                inline_value_set: Some(Ok(model(&include))),
                system: Some(SYSTEM.to_owned()),
                code: Some(String::from("yyyy")),
                ..ValueSetValidateInput::default()
            },
        )
        .expect("validates");
        assert!(!outcome.result);
        let invalid = outcome
            .issues
            .iter()
            .find(|i| i.message_id() == Some("VALUESET_INVALID_FOR_VALIDATION"))
            .unwrap_or_else(|| panic!("the value set is reported invalid: {:?}", outcome.issues));
        assert_eq!(
            (invalid.severity, invalid.code, invalid.kind),
            ("error", "invalid", "vs-invalid")
        );
        assert!(
            invalid.text.contains("xxxx") && invalid.expression.is_none(),
            "{invalid:?}"
        );
        assert!(
            outcome
                .message
                .as_deref()
                .is_some_and(|m| m.contains("xxxx"))
        );
    }
    let valid = value_set_validate_code::validate_code(
        &world().sources(),
        &ValueSetValidateInput {
            inline_value_set: Some(Ok(model(&json!({"system": SYSTEM})))),
            system: Some(SYSTEM.to_owned()),
            code: Some(String::from("code1")),
            ..ValueSetValidateInput::default()
        },
    )
    .expect("validates");
    assert!(
        valid.result,
        "a value set naming only known codes adds nothing: {valid:?}"
    );
}

#[test]
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn a_supplement_sharing_its_code_system_url_is_warned_about_in_the_expansion() {
    let world = World::of(&[
        (
            "CodeSystem-small.json",
            json!({
              "resourceType": "CodeSystem", "url": SYSTEM, "version": "1.0.0", "name": "Small",
              "status": "active", "content": "complete", "concept": [{"code": "code1", "display": "Display 1"}]
            }),
        ),
        (
            "CodeSystem-small-supplement.json",
            json!({
              "resourceType": "CodeSystem", "url": SYSTEM, "version": "2.0.0", "name": "SmallSupplement",
              "status": "active", "content": "supplement", "supplements": format!("{SYSTEM}|1.0.0"),
              "concept": [{"code": "code1", "designation": [{"language": "da", "value": "Visning 1"}]}]
            }),
        ),
    ]);
    let outcome = expand::expand(
        &world.sources(),
        &ExpandInput {
            inline_value_set: Some(Ok(model(&json!({"system": SYSTEM, "version": "1.0.0"})))),
            ..ExpandInput::default()
        },
    )
    .expect("expands");
    let issue = outcome
        .issues
        .iter()
        .find(|i| i.message_id == "CODESYSTEM_CS_SUPP_SAME_URL")
        .unwrap_or_else(|| panic!("the supplement is warned about: {:?}", outcome.issues));
    assert!(
        issue.text.contains(&format!("{SYSTEM}|2.0.0")),
        "{}",
        issue.text
    );
}

#[test]
fn a_member_of_an_invalid_value_set_stays_valid_with_a_warning() {
    let outcome = value_set_validate_code::validate_code(
        &world().sources(),
        &ValueSetValidateInput {
            inline_value_set: Some(Ok(model(&enumerated()))),
            system: Some(SYSTEM.to_owned()),
            code: Some(String::from("code1")),
            ..ValueSetValidateInput::default()
        },
    )
    .expect("validates");
    assert!(outcome.result, "a member stays valid: {outcome:?}");
    let invalid = outcome
        .issues
        .iter()
        .find(|i| i.message_id() == Some("VALUESET_INVALID_FOR_VALIDATION"))
        .unwrap_or_else(|| panic!("the value set is reported defective: {:?}", outcome.issues));
    assert_eq!(
        (invalid.severity, invalid.code, invalid.kind),
        ("warning", "invalid", "vs-invalid")
    );
}

#[test]
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn a_filter_on_a_code_the_system_lacks_selects_no_code_it_holds() {
    for op in ["is-a", "is-not-a", "descendent-of"] {
        let include = json!({"system": SYSTEM, "filter": [{"property": "concept", "op": op, "value": "xxxx"}]});
        let outcome = value_set_validate_code::validate_code(
            &world().sources(),
            &ValueSetValidateInput {
                inline_value_set: Some(Ok(model(&include))),
                system: Some(SYSTEM.to_owned()),
                code: Some(String::from("code2")),
                ..ValueSetValidateInput::default()
            },
        )
        .expect("validates");
        assert!(!outcome.result, "{op} selects nothing: {outcome:?}");
        let kinds: Vec<_> = outcome.issues.iter().map(|i| i.kind).collect();
        assert_eq!(
            kinds,
            ["not-in-vs", "vs-invalid"],
            "{op}: {:?}",
            outcome.issues
        );
    }
}
