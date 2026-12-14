// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! Request-scoped resources: `tx-resource`, `$cache-control` with
//! `X-Cache-Id`, `$versions`, and the `ValueSet` read and search
//! (<https://build.fhir.org/ig/HL7/fhir-tx-ecosystem-ig/requirements.html>).

#![expect(
    clippy::disallowed_types,
    reason = "the tests' fixtures and wire assertions are JSON"
)]

use axum::body::Body;
use http::{Request, StatusCode};
use serde_json::{Value, json};
use tower::ServiceExt;

use crate::fixture::{Server, base_of, json as read_json};
use ferroterm_testkit::fhir::{ANIMALS, VS_PETS};

const INLINE_CS: &str = "http://example.org/fhir/CodeSystem/inline";
const INLINE_VS: &str = "http://example.org/fhir/ValueSet/inline";
const BROKEN_VS: &str = "http://example.org/fhir/ValueSet/broken";

/// A `ValueSet` stating no `status`, which is 1..1
/// (<https://hl7.org/fhir/R4B/valueset-definitions.html#ValueSet.status>).
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn value_set_without_status() -> Value {
    json!({"resourceType": "ValueSet", "url": INLINE_VS,
        "compose": {"include": [{"system": INLINE_CS, "concept": [{"code": "x"}]}]}})
}

/// A `ValueSet` whose filter states no `value`, which is 1..1 through R5
/// (<https://hl7.org/fhir/R4B/valueset-definitions.html#ValueSet.compose.include.filter.value>).
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn value_set_with_a_valueless_filter() -> Value {
    json!({"resourceType": "ValueSet", "url": BROKEN_VS, "status": "active",
        "compose": {"include": [{"system": INLINE_CS,
            "filter": [{"property": "concept", "op": "is-a"}]}]}})
}

#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn inline_code_system() -> Value {
    json!({"resourceType": "CodeSystem", "url": INLINE_CS, "version": "1", "status": "active",
        "content": "complete", "concept": [{"code": "x", "display": "Ex"}, {"code": "y", "display": "Why"}]})
}

#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn inline_value_set() -> Value {
    json!({"resourceType": "ValueSet", "url": INLINE_VS, "status": "active",
        "compose": {"include": [{"system": INLINE_CS, "concept": [{"code": "x"}]}]}})
}

#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn param<'a>(body: &'a Value, name: &str) -> Option<&'a Value> {
    body["parameter"]
        .as_array()?
        .iter()
        .find(|p| p["name"] == name)
}

#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
async fn post_with(
    server: &Server,
    uri: &str,
    cache: Option<&str>,
    body: &Value,
) -> (StatusCode, Value) {
    let mut request =
        Request::post(uri).header(http::header::CONTENT_TYPE, "application/fhir+json");
    if let Some(cache) = cache {
        request = request.header("X-Cache-Id", cache);
    }
    let request = request.body(Body::from(body.to_string())).expect("request");
    read_json(server.router().oneshot(request).await.expect("response")).await
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
async fn tx_resources_serve_a_request_and_only_that_request() {
    let server = Server::start();
    let (status, body) = server
        .post(
            "/r4b/ValueSet/$expand",
            &json!({"resourceType": "Parameters", "parameter": [
                {"name": "url", "valueUri": INLINE_VS},
                {"name": "tx-resource", "resource": inline_code_system()},
                {"name": "tx-resource", "resource": inline_value_set()}
            ]}),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["expansion"]["contains"][0]["code"], "x");
    assert_eq!(body["expansion"]["contains"][0]["display"], "Ex");
    let (status, body) = server
        .post(
            "/r4b/CodeSystem/$lookup",
            &json!({"resourceType": "Parameters", "parameter": [
                {"name": "system", "valueUri": INLINE_CS},
                {"name": "code", "valueCode": "y"},
                {"name": "tx-resource", "resource": inline_code_system()}
            ]}),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        param(&body, "display").expect("display")["valueString"],
        "Why"
    );
    let (status, _) = server
        .get(&format!(
            "/r4b/CodeSystem/$lookup?system={INLINE_CS}&code=y"
        ))
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "gone after the request");
}

/// Cardinality is an aspect of validating a resource, which a server performs
/// at its discretion (<https://hl7.org/fhir/R4B/validation.html>), so a
/// supplied value set stating no `status` still serves the request.
#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
async fn a_supplied_resource_missing_a_required_element_still_serves_the_request() {
    let server = Server::start();
    let (status, body) = server
        .post(
            "/r4b/ValueSet/$expand",
            &json!({"resourceType": "Parameters", "parameter": [
                {"name": "url", "valueUri": INLINE_VS},
                {"name": "tx-resource", "resource": inline_code_system()},
                {"name": "tx-resource", "resource": value_set_without_status()}
            ]}),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["expansion"]["contains"][0]["code"], "x");
    // NOTE: `status` is 1..1, and `unknown` is the `PublicationStatus` code for
    // a resource whose status is undetermined
    // (<https://hl7.org/fhir/R4B/codesystem-publication-status.html>).
    assert_eq!(body["status"], "unknown");
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
async fn a_tx_resource_the_request_never_resolves_does_not_refuse_it() {
    let server = Server::start();
    let (status, body) = server
        .post(
            "/r4b/ValueSet/$expand",
            &json!({"resourceType": "Parameters", "parameter": [
                {"name": "url", "valueUri": INLINE_VS},
                {"name": "tx-resource", "resource": inline_code_system()},
                {"name": "tx-resource", "resource": inline_value_set()},
                {"name": "tx-resource", "resource": value_set_with_a_valueless_filter()}
            ]}),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["expansion"]["contains"][0]["code"], "x");
}

/// A value set whose one filter carries a modifier extension.
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn value_set_with_a_filter_modifier() -> Value {
    json!({"resourceType": "ValueSet", "url": INLINE_VS, "status": "active",
        "compose": {"include": [{"system": INLINE_CS, "filter": [{
            "modifierExtension": [{"url": "http://example.org/unknown-modifier", "valueString": "child-of"}],
            "property": "concept", "op": "is-a", "value": "x"}]}]}})
}

// An implementation SHALL NOT process an element carrying a modifier extension
// it does not understand (<https://hl7.org/fhir/R4B/extensibility.html#modifierExtension>).
#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
async fn a_value_set_with_an_unknown_modifier_extension_is_refused() {
    let server = Server::start();
    for (operation, coded) in [("$expand", false), ("$validate-code", true)] {
        let mut parameter = vec![json!({"name": "url", "valueUri": INLINE_VS})];
        if coded {
            parameter.push(json!({"name": "system", "valueUri": INLINE_CS}));
            parameter.push(json!({"name": "code", "valueCode": "x"}));
        }
        parameter.push(json!({"name": "tx-resource", "resource": inline_code_system()}));
        parameter
            .push(json!({"name": "tx-resource", "resource": value_set_with_a_filter_modifier()}));
        let (status, body) = server
            .post(
                &format!("/r4b/ValueSet/{operation}"),
                &json!({"resourceType": "Parameters", "parameter": parameter}),
            )
            .await;
        assert_eq!(
            status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{operation}: {body}"
        );
        let issue = &body["issue"][0];
        assert_eq!(issue["code"], "business-rule", "{operation}");
        assert_eq!(
            issue["details"]["coding"][0]["code"], "vs-invalid",
            "{operation}"
        );
        assert_eq!(
            issue["expression"][0], "ValueSet.compose.include[0].filter[0]",
            "{operation}"
        );
        assert!(
            issue["details"]["text"]
                .as_str()
                .is_some_and(|text| text.contains("http://example.org/unknown-modifier")),
            "{operation}: {issue}"
        );
    }
}

// `inferSystem` needs the one system of the value set that holds the code, and
// a whole code system the server does not hold may hold it (terminology
// ecosystem IG test cases 1.11.0, `infer-unknown-system`).
#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
async fn infer_system_past_an_unheld_code_system_is_refused_naming_it() {
    let server = Server::start();
    let unheld = "http://example.org/fhir/CodeSystem/unheld";
    let value_set = json!({"resourceType": "ValueSet", "url": INLINE_VS, "status": "active",
        "compose": {"include": [{"system": INLINE_CS}, {"system": unheld}]}});
    let (status, body) = server
        .post(
            "/r4b/ValueSet/$validate-code",
            &json!({"resourceType": "Parameters", "parameter": [
                {"name": "url", "valueUri": INLINE_VS},
                {"name": "code", "valueCode": "x"},
                {"name": "inferSystem", "valueBoolean": true},
                {"name": "tx-resource", "resource": inline_code_system()},
                {"name": "tx-resource", "resource": value_set}
            ]}),
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    let issue = &body["issue"][0];
    assert_eq!(issue["code"], "not-found");
    assert_eq!(issue["details"]["coding"][0]["code"], "not-found");
    assert!(
        issue["details"]["text"]
            .as_str()
            .is_some_and(|text| text.contains(unheld)),
        "{issue}"
    );
}

/// A supplement for a version of `INLINE_CS` the request does not hold.
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn supplement_of_another_version() -> Value {
    json!({"resourceType": "CodeSystem", "url": "http://example.org/fhir/CodeSystem/inline-fr",
        "version": "1", "status": "active", "content": "supplement", "language": "fr",
        "supplements": format!("{INLINE_CS}|0.9"), "concept": [{"code": "x", "display": "Ixe"}]})
}

// The terminology ecosystem IG: a supplement applies only to the code system
// version it names (<https://hl7.org/fhir/uv/tx-ecosystem/requirements.html>),
// so one for a version the request does not hold leaves the request served,
// and a request that requires it is refused as naming a missing supplement.
#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
async fn a_supplied_supplement_of_an_unheld_version_applies_to_nothing() {
    let server = Server::start();
    let request = |extra: Vec<Value>| {
        let mut parameter = vec![
            json!({"name": "url", "valueUri": INLINE_VS}),
            json!({"name": "tx-resource", "resource": inline_code_system()}),
            json!({"name": "tx-resource", "resource": inline_value_set()}),
            json!({"name": "tx-resource", "resource": supplement_of_another_version()}),
        ];
        parameter.extend(extra);
        json!({"resourceType": "Parameters", "parameter": parameter})
    };
    let (status, body) = server
        .post("/r4b/ValueSet/$expand", &request(Vec::new()))
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["expansion"]["contains"][0]["display"], "Ex");

    let required = vec![json!({"name": "useSupplement",
        "valueCanonical": "http://example.org/fhir/CodeSystem/inline-fr"})];
    let (status, body) = server
        .post("/r4b/ValueSet/$expand", &request(required))
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    assert_eq!(
        body["issue"][0]["details"]["text"],
        "Required supplement not found: http://example.org/fhir/CodeSystem/inline-fr"
    );
}

/// `invalid` is "content invalid against the specification or a profile" in
/// the `IssueType` code system, where `structure` is for content the server
/// cannot parse (<https://hl7.org/fhir/R4B/codesystem-issue-type.html>).
#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
async fn a_tx_resource_the_request_resolves_refuses_it_by_the_element_at_fault() {
    let server = Server::start();
    let (status, body) = server
        .post(
            "/r4b/ValueSet/$expand",
            &json!({"resourceType": "Parameters", "parameter": [
                {"name": "url", "valueUri": BROKEN_VS},
                {"name": "tx-resource", "resource": inline_code_system()},
                {"name": "tx-resource", "resource": value_set_with_a_valueless_filter()}
            ]}),
        )
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["issue"][0]["code"], "invalid");
    assert_eq!(
        body["issue"][0]["details"]["coding"][0]["code"],
        "vs-invalid"
    );
    assert_eq!(
        body["issue"][0]["expression"][0],
        "ValueSet.compose.include[0].filter[0]"
    );
    assert_eq!(
        body["issue"][0]["details"]["text"],
        format!("The system {INLINE_CS} filter with property = concept, op = is-a has no value")
    );
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
async fn a_tx_resource_of_another_type_is_refused() {
    let server = Server::start();
    let (status, body) = server
        .post(
            "/r4b/ValueSet/$validate-code",
            &json!({"resourceType": "Parameters", "parameter": [
                {"name": "url", "valueUri": VS_PETS},
                {"name": "code", "valueCode": "cat"},
                {"name": "system", "valueUri": ANIMALS},
                {"name": "tx-resource", "resource": {"resourceType": "Parameters"}}
            ]}),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(body["issue"][0]["code"], "not-supported");
    assert!(
        body["issue"][0]["details"]["text"]
            .as_str()
            .is_some_and(|d| d.contains("Parameters"))
    );
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
async fn a_cache_front_loads_resources_and_ends() {
    let server = Server::start();
    let (status, body) = server
        .post(
            "/r4b/$cache-control?mode=start",
            &json!({"resourceType": "Parameters", "parameter": [
                {"name": "tx-resource", "resource": inline_code_system()},
                {"name": "tx-resource", "resource": inline_value_set()}
            ]}),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let id = param(&body, "cache-id").expect("cache-id")["valueId"]
        .as_str()
        .expect("id")
        .to_owned();
    let validate = json!({"resourceType": "Parameters", "parameter": [
        {"name": "url", "valueUri": INLINE_VS},
        {"name": "code", "valueCode": "x"},
        {"name": "system", "valueUri": INLINE_CS}
    ]});
    let (status, body) = post_with(
        &server,
        "/r4b/ValueSet/$validate-code",
        Some(&id),
        &validate,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        param(&body, "result").expect("result")["valueBoolean"],
        true
    );
    let (status, body) = post_with(&server, "/r4b/ValueSet/$validate-code", None, &validate).await;
    assert_eq!(
        status,
        StatusCode::NOT_FOUND,
        "without the cache the value set is unknown: {body}"
    );
    let (status, _) = post_with(
        &server,
        "/r4b/$cache-control?mode=end",
        Some(&id),
        &json!({"resourceType": "Parameters"}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, body) = post_with(
        &server,
        "/r4b/ValueSet/$validate-code",
        Some(&id),
        &validate,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    assert!(
        body["issue"][0]["details"]["text"]
            .as_str()
            .is_some_and(|d| d.contains("cache"))
    );
    let (status, body) = server
        .post(
            "/r4b/$cache-control?mode=sideways",
            &json!({"resourceType": "Parameters"}),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
}

#[tokio::test]
async fn versions_and_the_capability_statement_carry_what_the_runner_reads() {
    let server = Server::start_with_resources();
    let (status, body) = server.get("/r4b/$versions").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        param(&body, "default").expect("default")["valueCode"],
        "4.3"
    );
    assert_eq!(
        param(&body, "version").expect("version")["valueCode"],
        "4.3"
    );
    let (status, body) = server.get("/r4b/metadata").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body["instantiates"][0],
        "http://hl7.org/fhir/CapabilityStatement/terminology-server"
    );
    assert!(body["url"].as_str().is_some());
    let definitions: Vec<&str> = body["extension"]
        .as_array()
        .expect("features")
        .iter()
        .filter_map(|f| f["extension"][0]["valueCanonical"].as_str())
        .collect();
    assert_eq!(definitions.len(), 2);
    assert!(
        definitions
            .iter()
            .any(|d| d.ends_with("/CodeSystemAsParameter"))
    );
    let system_ops: Vec<&str> = body["rest"][0]["operation"]
        .as_array()
        .expect("operations")
        .iter()
        .filter_map(|o| o["name"].as_str())
        .collect();
    assert_eq!(system_ops, ["versions", "cache-control", "closure"]);
    let value_set = body["rest"][0]["resource"]
        .as_array()
        .expect("resources")
        .iter()
        .find(|r| r["type"] == "ValueSet")
        .expect("ValueSet")
        .clone();
    let interactions: Vec<&str> = value_set["interaction"]
        .as_array()
        .expect("interactions")
        .iter()
        .filter_map(|i| i["code"].as_str())
        .collect();
    assert_eq!(interactions, ["read", "search-type"]);
    let (status, body) = server.get("/r4b/metadata?mode=terminology").await;
    assert_eq!(status, StatusCode::OK);
    let parameters: Vec<&str> = body["expansion"]["parameter"]
        .as_array()
        .expect("parameters")
        .iter()
        .filter_map(|p| p["name"].as_str())
        .collect();
    assert!(parameters.contains(&"tx-resource"));
    assert!(parameters.contains(&"displayLanguage"));
    assert_eq!(body["name"], "FerroTERM");
}

#[tokio::test]
async fn value_sets_read_and_search_by_url() {
    let server = Server::start_with_resources();
    let (status, body) = server.get(&format!("/r4b/ValueSet?url={VS_PETS}")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["resourceType"], "Bundle");
    assert_eq!(body["type"], "searchset");
    assert_eq!(body["total"], 1);
    let entry = &body["entry"][0];
    assert_eq!(entry["resource"]["url"], VS_PETS);
    assert_eq!(entry["search"]["mode"], "match");
    let id = entry["fullUrl"]
        .as_str()
        .and_then(|u| u.strip_prefix(&format!("{}/ValueSet/", base_of("r4b"))))
        .expect("id")
        .to_owned();
    let (status, body) = server.get(&format!("/r4b/ValueSet/{id}")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["resourceType"], "ValueSet");
    assert_eq!(body["url"], VS_PETS);
    assert_eq!(body["compose"]["include"][0]["filter"][0]["op"], "is-a");
    let (status, body) = server
        .get("/r4b/ValueSet?url=http://example.org/fhir/ValueSet/animals-all&version=1.0")
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["total"], 1);
    let (status, body) = server.get("/r4b/ValueSet").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["total"], 8);
    let (status, _) = server.get("/r4b/ValueSet/nowhere").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = server.get("/r4b/ValueSet?name=pets").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}
