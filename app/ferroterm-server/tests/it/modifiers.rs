// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! A modifier extension the server does not understand refuses the request
//! that relies on it: "Implementations SHALL ensure that they do not process
//! data containing unrecognized modifier extensions"
//! (<https://hl7.org/fhir/R5/extensibility.html#modifierExtension>).

use http::StatusCode;
use serde_json::{Value, json};

use crate::fixture::Server;

const CS: &str = "http://example.org/fhir/CodeSystem/modified";
const SUPPLEMENT: &str = "http://example.org/fhir/CodeSystem/modified-supplement";
const MODIFIER: &str = "http://example.org/fhir/StructureDefinition/unknown-modifier";

#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn modifier() -> Value {
    json!([{"url": MODIFIER, "valueString": "changes the meaning"}])
}

#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn code_system(modified_concept: bool) -> Value {
    let b = if modified_concept {
        json!({"code": "b", "display": "Bee", "modifierExtension": modifier()})
    } else {
        json!({"code": "b", "display": "Bee"})
    };
    json!({"resourceType": "CodeSystem", "url": CS, "version": "1", "status": "active",
        "content": "complete", "concept": [{"code": "a", "display": "Ay"}, b]})
}

/// The one issue of a refusal: its code, tx-issue-type, expression and text.
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn issue(body: &Value) -> (String, String, String, String) {
    let at = |pointer: &str| {
        body.pointer(pointer)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    (
        at("/issue/0/code"),
        at("/issue/0/details/coding/0/code"),
        at("/issue/0/expression/0"),
        at("/issue/0/details/text"),
    )
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
async fn a_modified_parameter_refuses_the_request_before_its_name_is_judged() {
    let server = Server::start();
    let (status, body) = server
        .post(
            "/r4b/CodeSystem/$lookup",
            &json!({"resourceType": "Parameters", "parameter": [
                {"name": "system", "valueUri": CS},
                {"name": "x-unknown", "valueString": "x", "modifierExtension": modifier()},
                {"name": "tx-resource", "resource": code_system(false)}
            ]}),
        )
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    let (code, kind, expression, text) = issue(&body);
    assert_eq!(
        (code.as_str(), kind.as_str(), expression.as_str()),
        ("business-rule", "business-rule", "Parameters.parameter[1]")
    );
    assert!(text.contains(MODIFIER), "{text}");
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
async fn an_inline_value_set_is_refused_at_the_modified_element() {
    let server = Server::start();
    let (status, body) = server
        .post(
            "/r4b/ValueSet/$expand",
            &json!({"resourceType": "Parameters", "parameter": [
                {"name": "valueSet", "resource": {"resourceType": "ValueSet", "status": "active",
                    "expansion": {"timestamp": "2026-01-01", "contains": [
                        {"system": CS, "code": "a"},
                        {"system": CS, "code": "b", "modifierExtension": modifier()}]}}},
                {"name": "tx-resource", "resource": code_system(false)}
            ]}),
        )
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    let (code, kind, expression, _) = issue(&body);
    assert_eq!(
        (code.as_str(), kind.as_str(), expression.as_str()),
        (
            "business-rule",
            "vs-invalid",
            "ValueSet.expansion.contains[1]"
        )
    );
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
async fn a_modified_tx_resource_refuses_only_the_requests_that_use_it() {
    let server = Server::start();
    let validate = json!({"resourceType": "Parameters", "parameter": [
        {"name": "url", "valueUri": CS},
        {"name": "code", "valueCode": "a"},
        {"name": "tx-resource", "resource": code_system(true)}
    ]});
    let (status, body) = server
        .post("/r4b/CodeSystem/$validate-code", &validate)
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    let (code, _, expression, _) = issue(&body);
    assert_eq!(
        (code.as_str(), expression.as_str()),
        ("business-rule", "CodeSystem.concept[1]")
    );
    let unused = json!({"resourceType": "Parameters", "parameter": [
        {"name": "url", "valueUri": "http://example.org/fhir/CodeSystem/animals"},
        {"name": "code", "valueCode": "cat"},
        {"name": "tx-resource", "resource": code_system(true)}
    ]});
    let (status, body) = server.post("/r4b/CodeSystem/$validate-code", &unused).await;
    assert_eq!(
        status,
        StatusCode::OK,
        "an unused resource costs nothing: {body}"
    );
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
async fn a_modified_supplement_refuses_the_request_that_names_it() {
    let server = Server::start();
    let supplement = json!({"resourceType": "CodeSystem", "url": SUPPLEMENT, "version": "1",
        "status": "active", "content": "supplement", "supplements": format!("{CS}|1"),
        "concept": [{"code": "a", "modifierExtension": modifier(),
            "designation": [{"language": "nl", "value": "A"}]}]});
    let (status, body) = server
        .post(
            "/r4b/CodeSystem/$lookup",
            &json!({"resourceType": "Parameters", "parameter": [
                {"name": "system", "valueUri": CS},
                {"name": "code", "valueCode": "a"},
                {"name": "useSupplement", "valueCanonical": SUPPLEMENT},
                {"name": "tx-resource", "resource": code_system(false)},
                {"name": "tx-resource", "resource": supplement}
            ]}),
        )
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    let (code, _, expression, _) = issue(&body);
    assert_eq!(
        (code.as_str(), expression.as_str()),
        ("business-rule", "CodeSystem.concept[0]")
    );
}

const RULES: &str = "http://example.org/fhir/implicit-rules/unknown";

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
async fn implicit_rules_the_server_does_not_understand_refuse_the_request() {
    let server = Server::start();
    let (status, body) = server
        .post(
            "/r4b/CodeSystem/$lookup",
            &json!({"resourceType": "Parameters", "implicitRules": RULES, "parameter": [
                {"name": "system", "valueUri": CS},
                {"name": "code", "valueCode": "a"},
                {"name": "tx-resource", "resource": code_system(false)}
            ]}),
        )
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    let (code, _, expression, text) = issue(&body);
    assert_eq!(
        (code.as_str(), expression.as_str()),
        ("business-rule", "Parameters.implicitRules")
    );
    assert!(text.contains(RULES), "{text}");
    let mut ruled = code_system(false);
    ruled["implicitRules"] = json!(RULES);
    let (status, body) = server
        .post(
            "/r4b/ValueSet/$expand",
            &json!({"resourceType": "Parameters", "parameter": [
                {"name": "valueSet", "resource": {"resourceType": "ValueSet", "status": "active",
                    "compose": {"include": [{"system": CS}]}}},
                {"name": "tx-resource", "resource": ruled}
            ]}),
        )
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    let (code, _, expression, text) = issue(&body);
    assert_eq!(
        (code.as_str(), expression.as_str()),
        ("business-rule", "CodeSystem.implicitRules")
    );
    assert!(text.contains(RULES), "{text}");
}
