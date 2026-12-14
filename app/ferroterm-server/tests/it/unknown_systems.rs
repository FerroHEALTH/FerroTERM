// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The code systems a `CodeableConcept`'s codings name that the server does
//! not serve, on every version: each coding gets an issue at its own `system`,
//! each system is named once (<https://hl7.org/fhir/uv/tx-ecosystem/requirements.html>,
//! the `$validate-code` return parameters), and `CodeSystem/$validate-code`
//! with no `url` validates against the first served one, since "the server
//! returns true if one of the coding values is in the code system"
//! (<https://hl7.org/fhir/R5/codesystem-operation-validate-code.html>).

#![expect(
    clippy::disallowed_types,
    reason = "the tests' fixtures and wire assertions are JSON"
)]

use ferroterm_testkit::fhir::ANIMALS;
use http::StatusCode;
use serde_json::{Value, json};

use crate::fixture::{Server, parameter};

const VERSIONS: [&str; 4] = ["r4", "r4b", "r5", "r6"];
const NONE_X: &str = "http://example.org/fhir/CodeSystem/none-x";
const NONE_Y: &str = "http://example.org/fhir/CodeSystem/none-y";

/// The values of every parameter of `body` named `name`, in order.
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn canonicals(body: &Value, name: &str) -> Vec<String> {
    body["parameter"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|p| p["name"] == name)
        .filter_map(|p| p["valueCanonical"].as_str().map(str::to_owned))
        .collect()
}

/// The issues of `body` as (severity, `tx-issue-type` code, first expression).
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn issues(body: &Value) -> Vec<(String, String, String)> {
    let text = |issue: &Value, pointer: &str| {
        issue
            .pointer(pointer)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    parameter(body, "issues")
        .and_then(|issues| issues.pointer("/resource/issue"))
        .and_then(Value::as_array)
        .expect("an issue list")
        .iter()
        .map(|issue| {
            (
                text(issue, "/severity"),
                text(issue, "/details/coding/0/code"),
                text(issue, "/expression/0"),
            )
        })
        .collect()
}

fn row(severity: &str, kind: &str, expression: &str) -> (String, String, String) {
    (severity.to_owned(), kind.to_owned(), expression.to_owned())
}

#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn result(body: &Value) -> bool {
    parameter(body, "result").expect("a result")["valueBoolean"] == true
}

#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn concept(codings: &[(&str, &str)]) -> Value {
    let coding: Vec<Value> = codings
        .iter()
        .map(|(system, code)| json!({"system": system, "code": code}))
        .collect();
    json!({"name": "codeableConcept", "valueCodeableConcept": {"coding": coding}})
}

#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
async fn code_system(server: &Server, version: &str, codings: &[(&str, &str)]) -> Value {
    let request = json!({"resourceType": "Parameters", "parameter": [concept(codings)]});
    let (status, body) = server
        .post(&format!("/{version}/CodeSystem/$validate-code"), &request)
        .await;
    assert_eq!(status, StatusCode::OK, "{version}: {body}");
    body
}

#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
async fn value_set(server: &Server, version: &str, codings: &[(&str, &str)]) -> Value {
    let request = json!({"resourceType": "Parameters", "parameter": [
        {"name": "valueSet", "resource": {
            "resourceType": "ValueSet",
            "url": "http://example.org/fhir/ValueSet/unknown-systems",
            "status": "active",
            "compose": {"include": [{"system": NONE_X}, {"system": NONE_Y}]}
        }},
        concept(codings)
    ]});
    let (status, body) = server
        .post(&format!("/{version}/ValueSet/$validate-code"), &request)
        .await;
    assert_eq!(status, StatusCode::OK, "{version}: {body}");
    body
}

#[tokio::test]
async fn code_system_validation_with_no_url_checks_the_first_served_coding_in_either_order() {
    let server = Server::start_with_resources();
    for version in VERSIONS {
        for (codings, unserved) in [
            ([(NONE_X, "code1"), (ANIMALS, "cat")], 0),
            ([(ANIMALS, "cat"), (NONE_X, "code1")], 1),
        ] {
            let body = code_system(&server, version, &codings).await;
            assert!(result(&body), "{version}: {body}");
            assert_eq!(parameter(&body, "system").unwrap()["valueUri"], ANIMALS);
            assert_eq!(parameter(&body, "code").unwrap()["valueCode"], "cat");
            assert_eq!(
                issues(&body),
                [row(
                    "warning",
                    "not-found",
                    &format!("CodeableConcept.coding[{unserved}].system")
                )],
                "{version}: {body}"
            );
            assert!(
                parameter(&body, "message").unwrap()["valueString"]
                    .as_str()
                    .is_some_and(|m| m.contains(NONE_X)),
                "{version}: {body}"
            );
            assert_eq!(
                canonicals(&body, "x-caused-by-unknown-system"),
                Vec::<String>::new()
            );
            assert_eq!(canonicals(&body, "x-unknown-system"), Vec::<String>::new());
        }
    }
}

#[tokio::test]
async fn code_system_validation_reports_every_unserved_coding_and_each_system_once() {
    let server = Server::start_with_resources();
    for version in VERSIONS {
        let body = code_system(&server, version, &[(NONE_X, "code1"), (NONE_Y, "code1")]).await;
        assert!(!result(&body), "{version}: {body}");
        assert_eq!(
            issues(&body),
            [
                row("error", "not-found", "CodeableConcept.coding[0].system"),
                row("error", "not-found", "CodeableConcept.coding[1].system"),
            ],
            "{version}: {body}"
        );
        assert_eq!(
            canonicals(&body, "x-caused-by-unknown-system"),
            [NONE_X, NONE_Y]
        );
        assert!(parameter(&body, "system").is_none(), "{version}: {body}");

        let body = code_system(&server, version, &[(NONE_X, "code1"), (NONE_X, "code2")]).await;
        assert_eq!(issues(&body).len(), 2, "{version}: {body}");
        assert_eq!(canonicals(&body, "x-caused-by-unknown-system"), [NONE_X]);
    }
}

#[tokio::test]
async fn an_unserved_system_beside_an_unknown_code_is_not_the_cause() {
    let server = Server::start_with_resources();
    for version in VERSIONS {
        let body = code_system(&server, version, &[(NONE_X, "code1"), (ANIMALS, "nope")]).await;
        assert!(!result(&body), "{version}: {body}");
        assert_eq!(
            issues(&body),
            [
                row("error", "invalid-code", "CodeableConcept.coding[1].code"),
                row("error", "not-found", "CodeableConcept.coding[0].system"),
            ],
            "{version}: {body}"
        );
        assert_eq!(canonicals(&body, "x-unknown-system"), [NONE_X]);
        assert_eq!(
            canonicals(&body, "x-caused-by-unknown-system"),
            Vec::<String>::new()
        );
    }
}

#[tokio::test]
async fn a_value_set_over_unserved_systems_judges_no_membership_of_their_codings() {
    let server = Server::start_with_resources();
    for version in VERSIONS {
        let body = value_set(&server, version, &[(NONE_X, "code1"), (NONE_Y, "code1")]).await;
        assert!(!result(&body), "{version}: {body}");
        assert_eq!(
            issues(&body),
            [
                row("error", "not-found", "CodeableConcept.coding[0].system"),
                row("error", "not-found", "CodeableConcept.coding[1].system"),
            ],
            "{version}: {body}"
        );
        assert_eq!(
            canonicals(&body, "x-caused-by-unknown-system"),
            [NONE_X, NONE_Y]
        );

        let body = value_set(&server, version, &[(NONE_X, "code1"), (ANIMALS, "cat")]).await;
        assert!(!result(&body), "{version}: {body}");
        assert_eq!(
            issues(&body),
            [
                row("error", "not-found", "CodeableConcept.coding[0].system"),
                row(
                    "information",
                    "this-code-not-in-vs",
                    "CodeableConcept.coding[1].code"
                ),
            ],
            "{version}: {body}"
        );
        assert_eq!(canonicals(&body, "x-caused-by-unknown-system"), [NONE_X]);
        assert!(
            parameter(&body, "message").unwrap()["valueString"]
                .as_str()
                .is_some_and(|m| m.contains(NONE_X)),
            "{version}: {body}"
        );
    }
}
