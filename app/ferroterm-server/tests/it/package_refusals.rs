// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! A package with one invalid `CodeSystem`, `ValueSet` or `ConceptMap` serves
//! the rest, and whatever depends on the refused resource finds it absent.

#![expect(
    clippy::disallowed_types,
    reason = "the tests' fixtures and wire assertions are JSON"
)]

use std::path::Path;

use http::StatusCode;
use serde_json::{Value, json};

use crate::fixture::Server;
use ferroterm_server::config::{Config, TerminologySection};

const GOOD: &str = "http://example.org/fhir/CodeSystem/synthetic-good";
const BAD: &str = "http://example.org/fhir/CodeSystem/synthetic-bad";
const VS_GOOD: &str = "http://example.org/fhir/ValueSet/synthetic-good";
const VS_OVER_BAD: &str = "http://example.org/fhir/ValueSet/synthetic-over-bad";
const CM_OVER_BAD: &str = "http://example.org/fhir/ConceptMap/synthetic-bad-to-good";

/// The resources every package here carries, all valid in R4.
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn valid() -> Vec<(&'static str, Value)> {
    vec![
        (
            "CodeSystem-good.json",
            json!({"resourceType": "CodeSystem", "id": "synthetic-good", "url": GOOD,
                "version": "1", "status": "active", "content": "complete",
                "concept": [{"code": "a", "display": "A"}, {"code": "b", "display": "B"}]}),
        ),
        (
            "ValueSet-good.json",
            json!({"resourceType": "ValueSet", "id": "synthetic-good", "url": VS_GOOD,
                "status": "active", "compose": {"include": [{"system": GOOD}]}}),
        ),
        (
            "ValueSet-over-bad.json",
            json!({"resourceType": "ValueSet", "id": "synthetic-over-bad", "url": VS_OVER_BAD,
                "status": "active", "compose": {"include": [{"system": BAD}]}}),
        ),
        (
            "ConceptMap-bad-to-good.json",
            json!({"resourceType": "ConceptMap", "id": "synthetic-bad-to-good",
                "url": CM_OVER_BAD, "status": "active",
                "group": [{"source": BAD, "target": GOOD, "element": [{"code": "x",
                    "target": [{"code": "a", "equivalence": "equivalent"}]}]}]}),
        ),
    ]
}

/// A `CodeSystem` whose concept states no `code`, which R4 requires (1..1,
/// <https://hl7.org/fhir/R4/codesystem-definitions.html#CodeSystem.concept.code>).
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn invalid_code_system() -> (&'static str, Value) {
    (
        "CodeSystem-bad.json",
        json!({"resourceType": "CodeSystem", "id": "synthetic-bad", "url": BAD,
            "version": "1", "status": "active", "content": "complete",
            "concept": [{"display": "X"}]}),
    )
}

/// A supplement of the invalid `CodeSystem`.
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn supplement_of_bad() -> (&'static str, Value) {
    (
        "CodeSystem-supplement.json",
        json!({"resourceType": "CodeSystem", "id": "synthetic-supplement",
            "url": "http://example.org/fhir/CodeSystem/synthetic-supplement",
            "version": "1", "status": "active", "content": "supplement", "supplements": BAD,
            "concept": [{"code": "x", "designation": [{"language": "nl", "value": "iks"}]}]}),
    )
}

/// A `ValueSet` whose compose has no `include`, which R4 requires (1..*,
/// <https://hl7.org/fhir/R4/valueset-definitions.html#ValueSet.compose.include>).
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn invalid_value_set() -> (&'static str, Value) {
    (
        "ValueSet-invalid.json",
        json!({"resourceType": "ValueSet", "id": "synthetic-invalid",
            "url": "http://example.org/fhir/ValueSet/synthetic-invalid",
            "status": "active", "compose": {"inactive": true}}),
    )
}

/// A `ConceptMap` whose group has no `element`, which R4 requires (1..*,
/// <https://hl7.org/fhir/R4/conceptmap-definitions.html#ConceptMap.group.element>).
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn invalid_concept_map() -> (&'static str, Value) {
    (
        "ConceptMap-invalid.json",
        json!({"resourceType": "ConceptMap", "id": "synthetic-invalid",
            "url": "http://example.org/fhir/ConceptMap/synthetic-invalid", "status": "active",
            "group": [{"source": GOOD, "target": GOOD}]}),
    )
}

/// Writes `resources` as an R4 package directory under `root`.
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn write_package(root: &Path, resources: &[(&str, Value)]) -> std::path::PathBuf {
    let package = root.join("package");
    std::fs::create_dir_all(&package).expect("creates");
    let manifest = json!({"name": "example.synthetic", "version": "1.0.0",
        "fhirVersions": ["4.0.1"]});
    std::fs::write(package.join("package.json"), manifest.to_string()).expect("writes");
    for (name, resource) in resources {
        std::fs::write(package.join(name), resource.to_string()).expect("writes");
    }
    package
}

/// A server over the valid resources and `extra`.
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn server_with(extra: Vec<(&'static str, Value)>) -> Server {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut resources = valid();
    resources.extend(extra);
    let package = write_package(dir.path(), &resources);
    let config = Config {
        terminology: TerminologySection {
            code_systems: vec![package],
            ..TerminologySection::default()
        },
        ..Config::default()
    };
    Server::start_with_config(dir, config)
}

/// The type, id and rule of every refusal, in the order the load met them.
fn refusals(server: &Server) -> Vec<(&'static str, Option<String>, String)> {
    server
        .state()
        .refused()
        .iter()
        .map(|refused| {
            (
                refused.resource_type,
                refused.id.clone(),
                refused.rule.clone(),
            )
        })
        .collect()
}

/// The rest of the package is served whatever was refused beside it.
async fn assert_valid_served(server: &Server) {
    let (status, body) = server
        .get(&format!("/r4/CodeSystem/$lookup?system={GOOD}&code=a"))
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (status, body) = server
        .get(&format!("/r4/ValueSet/$expand?url={VS_GOOD}"))
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body.pointer("/expansion/total"), Some(&json!(2)), "{body}");
    let (status, body) = server.get("/r4/ConceptMap/synthetic-bad-to-good").await;
    assert_eq!(status, StatusCode::OK, "{body}");
}

#[tokio::test]
async fn an_invalid_code_system_is_refused_alone() {
    let server = server_with(vec![invalid_code_system()]);
    assert_eq!(
        refusals(&server),
        [(
            "CodeSystem",
            Some(String::from("synthetic-bad")),
            String::from("CodeSystem.concept[0].code: required property is missing"),
        )]
    );
    assert_valid_served(&server).await;
    let (status, body) = server.get("/r4/CodeSystem/synthetic-bad").await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
}

#[tokio::test]
async fn an_invalid_value_set_is_refused_alone() {
    let server = server_with(vec![invalid_value_set()]);
    assert_eq!(
        refusals(&server),
        [(
            "ValueSet",
            Some(String::from("synthetic-invalid")),
            String::from("ValueSet.compose.include: required property is missing"),
        )]
    );
    assert_valid_served(&server).await;
    let (status, body) = server.get("/r4/ValueSet/synthetic-invalid").await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
}

#[tokio::test]
async fn an_invalid_concept_map_is_refused_alone() {
    let server = server_with(vec![invalid_concept_map()]);
    assert_eq!(
        refusals(&server),
        [(
            "ConceptMap",
            Some(String::from("synthetic-invalid")),
            String::from("ConceptMap.group[0].element: required property is missing"),
        )]
    );
    assert_valid_served(&server).await;
    let (status, body) = server.get("/r4/ConceptMap/synthetic-invalid").await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
async fn a_value_set_over_a_refused_system_answers_as_over_an_absent_one() {
    let refused = server_with(vec![invalid_code_system()]);
    let absent = server_with(Vec::new());
    for query in [
        format!("/r4/ValueSet/$expand?url={VS_OVER_BAD}"),
        format!("/r4/ValueSet/$validate-code?url={VS_OVER_BAD}&system={BAD}&code=x"),
    ] {
        let (status, body) = refused.get(&query).await;
        assert_eq!(
            (status, body.clone()),
            absent.get(&query).await,
            "{query}: the refused system is absent"
        );
        let issues = body["issue"].as_array().cloned().unwrap_or_else(|| {
            body.get("parameter")
                .and_then(Value::as_array)
                .and_then(|parameters| {
                    parameters
                        .iter()
                        .find(|p| p["name"] == "issues")
                        .and_then(|p| p.pointer("/resource/issue"))
                        .and_then(Value::as_array)
                        .cloned()
                })
                .unwrap_or_default()
        });
        assert!(
            issues.iter().any(|issue| issue["code"] == "not-found"
                && issue.pointer("/details/coding/0")
                    == Some(
                        &json!({"system": "http://hl7.org/fhir/tools/CodeSystem/tx-issue-type",
                        "code": "not-found"})
                    )),
            "{query}: an unknown system is not-found with its tx-issue-type: {body}"
        );
    }
}

#[tokio::test]
async fn a_concept_map_over_a_refused_system_translates_as_over_an_absent_one() {
    let refused = server_with(vec![invalid_code_system()]);
    let absent = server_with(Vec::new());
    let query = format!("/r4/ConceptMap/$translate?url={CM_OVER_BAD}&system={BAD}&code=x");
    let answer = refused.get(&query).await;
    assert_eq!(answer, absent.get(&query).await, "{query}");
}

#[tokio::test]
async fn a_supplement_of_a_refused_system_is_refused_naming_it() {
    let server = server_with(vec![invalid_code_system(), supplement_of_bad()]);
    let refused = refusals(&server);
    assert_eq!(refused.len(), 2, "{refused:?}");
    assert_eq!(
        refused.get(1),
        Some(&(
            "CodeSystem",
            Some(String::from("synthetic-supplement")),
            format!("it supplements `{BAD}`, a CodeSystem the load refused"),
        ))
    );
    assert_valid_served(&server).await;
    let (status, body) = server.get("/r4/CodeSystem/synthetic-supplement").await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
}
