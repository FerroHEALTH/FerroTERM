// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The operation runners, translate and the command menu's records, over a
//! terminology server that answers the recorded R4B
//! `TerminologyCapabilities` and invented concepts.

use http::StatusCode;
use serde_json::{Value, json};
use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

use crate::concepts::{outcome, server_section};
use crate::provider::{console, get, page_props, send};

/// The recorded R4B `TerminologyCapabilities`.
const R4B: &str = include_str!("../../fixtures/terminology-capabilities-r4b.json");

/// The canonical of the invented code system.
const ANIMALS: &str = "http://example.org/fhir/CodeSystem/animals";

/// The canonical, percent-encoded for a query string.
/// The resource type of a code system.
const CODE_SYSTEM_TYPE: &str = "CodeSystem";

const ANIMALS_QUERY: &str = "http%3A%2F%2Fexample.org%2Ffhir%2FCodeSystem%2Fanimals";

/// A `Parameters` resource of `parameter`.
#[expect(
    clippy::disallowed_types,
    reason = "the server's answers are JSON on the wire"
)]
fn parameters(parameter: &Value) -> Value {
    json!({ "resourceType": "Parameters", "parameter": parameter })
}

/// A server answering the capabilities and the searches the pages read.
#[expect(
    clippy::disallowed_types,
    reason = "the server's answers are JSON on the wire"
)]
async fn server() -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/r4b/metadata"))
        .and(query_param("mode", "terminology"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(R4B, "application/fhir+json"))
        .mount(&server)
        .await;
    let animals = json!({
        "resourceType": "CodeSystem",
        "id": "animals",
        "url": ANIMALS,
        "title": "Animals",
        "status": "active",
        "content": "complete"
    });
    let listed = [(CODE_SYSTEM_TYPE, animals)].into_iter().chain(
        [
            (
                "ValueSet",
                "pets",
                "http://example.org/fhir/ValueSet/pets",
                "Pets",
            ),
            (
                "ConceptMap",
                "animals-to-pets",
                "http://example.org/fhir/ConceptMap/animals-to-pets",
                "Animals to pets",
            ),
        ]
        .map(|(resource_type, id, url, title)| {
            (
                resource_type,
                json!({
                    "resourceType": resource_type,
                    "id": id,
                    "url": url,
                    "title": title,
                    "status": "active"
                }),
            )
        }),
    );
    for (resource_type, resource) in listed {
        Mock::given(method("GET"))
            .and(path(format!("/r4b/{resource_type}")))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "resourceType": "Bundle",
                "type": "searchset",
                "entry": [{ "resource": resource }]
            })))
            .mount(&server)
            .await;
    }
    server
}

/// The console reading `server`.
async fn reading(server: &MockServer) -> app::state::ConsoleState {
    console(None, &server_section(server)).await
}

/// The runner's answer to `query`, its `result` and `request` props.
#[expect(
    clippy::disallowed_types,
    reason = "the page props are JSON on the wire"
)]
async fn ran(server: &MockServer, query: &str) -> Value {
    let state = reading(server).await;
    page_props(&state, &format!("/operations?{query}"), &[]).await
}

#[tokio::test]
async fn a_runner_asked_too_little_sends_nothing() {
    let server = server().await;
    let props = ran(&server, "op=lookup&code=cat").await;
    assert_eq!(json!(null), props["result"], "{props}");
    assert_eq!(json!("lookup"), props["asked"]["op"]);
}

#[tokio::test]
async fn an_operation_the_runner_does_not_offer_is_refused() {
    let server = server().await;
    let state = reading(&server).await;
    let answer = send(&state, get("/operations?op=closure", &[])).await;
    assert_eq!(StatusCode::BAD_REQUEST, answer.status());
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the server's answers are JSON on the wire"
)]
async fn a_lookup_lists_the_concept_s_outputs_and_properties() {
    let server = server().await;
    Mock::given(path("/r4b/CodeSystem/$lookup"))
        .respond_with(ResponseTemplate::new(200).set_body_json(parameters(&json!([
            { "name": "name", "valueString": "Animals" },
            { "name": "display", "valueString": "Cat" },
            { "name": "property", "part": [
                { "name": "code", "valueCode": "legs" },
                { "name": "value", "valueInteger": 4 }
            ]}
        ]))))
        .expect(1)
        .mount(&server)
        .await;
    let props = ran(
        &server,
        &format!("op=lookup&system={ANIMALS_QUERY}&code=cat"),
    )
    .await;
    let result = &props["result"]["value"];
    assert_eq!(json!("ready"), props["result"]["state"], "{props}");
    assert_eq!(json!("found"), result["verdict"]);
    assert!(
        props["request"]
            .as_str()
            .is_some_and(|request| request.contains("$lookup")),
        "the request a reader can repeat: {props}"
    );
    let lines = result["lines"].as_array().expect("lines");
    assert!(
        lines
            .iter()
            .any(|line| line["key"] == json!("display") && line["value"] == json!("Cat"))
    );
    assert!(
        lines
            .iter()
            .any(|line| line["kind"] == json!("property") && line["key"] == json!("legs"))
    );
}

#[tokio::test]
async fn a_lookup_the_server_refuses_draws_its_outcome() {
    let server = server().await;
    Mock::given(path("/r4b/CodeSystem/$lookup"))
        .respond_with(ResponseTemplate::new(404).set_body_json(outcome("not-found")))
        .mount(&server)
        .await;
    let props = ran(
        &server,
        &format!("op=lookup&system={ANIMALS_QUERY}&code=none"),
    )
    .await;
    assert_eq!(json!("failed"), props["result"]["state"], "{props}");
    assert_eq!(json!(404), props["result"]["failure"]["status"]);
    assert_eq!(
        json!("refused"),
        props["result"]["failure"]["issues"][0]["text"],
        "the outcome's own words: {props}"
    );
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the server's answers are JSON on the wire"
)]
async fn a_validation_answers_valid_or_invalid_with_its_message() {
    let server = server().await;
    Mock::given(path("/r4b/CodeSystem/$validate-code"))
        .respond_with(ResponseTemplate::new(200).set_body_json(parameters(&json!([
            { "name": "result", "valueBoolean": false },
            { "name": "message", "valueString": "Unknown code" }
        ]))))
        .expect(1)
        .mount(&server)
        .await;
    let props = ran(
        &server,
        &format!("op=validate-code&system={ANIMALS_QUERY}&code=unicorn"),
    )
    .await;
    let result = &props["result"]["value"];
    assert_eq!(json!("invalid"), result["verdict"], "{props}");
    assert_eq!(json!("message"), result["lines"][0]["key"]);
}

#[tokio::test]
async fn a_validation_the_server_refuses_draws_its_outcome() {
    let server = server().await;
    Mock::given(path("/r4b/CodeSystem/$validate-code"))
        .respond_with(ResponseTemplate::new(400).set_body_json(outcome("invalid")))
        .mount(&server)
        .await;
    let props = ran(
        &server,
        &format!("op=validate-code&system={ANIMALS_QUERY}&code=x"),
    )
    .await;
    assert_eq!(json!("failed"), props["result"]["state"], "{props}");
    assert_eq!(json!(400), props["result"]["failure"]["status"]);
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the server's answers are JSON on the wire"
)]
async fn a_subsumption_answers_its_outcome() {
    let server = server().await;
    Mock::given(path("/r4b/CodeSystem/$subsumes"))
        .respond_with(ResponseTemplate::new(200).set_body_json(parameters(&json!([
            { "name": "outcome", "valueCode": "subsumes" }
        ]))))
        .expect(1)
        .mount(&server)
        .await;
    let props = ran(
        &server,
        &format!("op=subsumes&system={ANIMALS_QUERY}&code=mammal&codeB=cat"),
    )
    .await;
    assert_eq!(
        json!("subsumes"),
        props["result"]["value"]["verdict"],
        "{props}"
    );
}

#[tokio::test]
async fn a_subsumption_the_server_refuses_draws_its_outcome() {
    let server = server().await;
    Mock::given(path("/r4b/CodeSystem/$subsumes"))
        .respond_with(ResponseTemplate::new(422).set_body_json(outcome("not-supported")))
        .mount(&server)
        .await;
    let props = ran(
        &server,
        &format!("op=subsumes&system={ANIMALS_QUERY}&code=mammal&codeB=cat"),
    )
    .await;
    assert_eq!(json!("failed"), props["result"]["state"], "{props}");
    assert_eq!(json!(422), props["result"]["failure"]["status"]);
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the server's answers are JSON on the wire"
)]
async fn an_expansion_lists_its_total_and_its_codes() {
    let server = server().await;
    Mock::given(path("/r4b/ValueSet/$expand"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "resourceType": "ValueSet",
            "status": "active",
            "expansion": {
                "timestamp": "2026-12-01T10:00:00Z",
                "total": 1,
                "contains": [{ "system": ANIMALS, "code": "cat", "display": "Cat" }]
            }
        })))
        .expect(1)
        .mount(&server)
        .await;
    let props = ran(
        &server,
        "op=expand&url=http%3A%2F%2Fexample.org%2Ffhir%2FValueSet%2Fpets",
    )
    .await;
    let result = &props["result"]["value"];
    assert_eq!(json!("expanded"), result["verdict"], "{props}");
    assert_eq!(json!("total"), result["lines"][0]["key"]);
    assert_eq!(json!("cat"), result["lines"][1]["key"]);
}

#[tokio::test]
async fn an_expansion_the_server_refuses_draws_its_outcome_never_an_empty_list() {
    let server = server().await;
    Mock::given(path("/r4b/ValueSet/$expand"))
        .respond_with(ResponseTemplate::new(422).set_body_json(outcome("too-costly")))
        .mount(&server)
        .await;
    let props = ran(
        &server,
        "op=expand&url=http%3A%2F%2Fexample.org%2Ffhir%2FValueSet%2Fpets",
    )
    .await;
    assert_eq!(json!("failed"), props["result"]["state"], "{props}");
    assert_eq!(json!(422), props["result"]["failure"]["status"]);
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the server's answers are JSON on the wire"
)]
async fn a_translation_lists_each_match_with_its_map() {
    let server = server().await;
    Mock::given(path("/r4b/ConceptMap/$translate"))
        .respond_with(ResponseTemplate::new(200).set_body_json(parameters(&json!([
            { "name": "result", "valueBoolean": true },
            { "name": "match", "part": [
                { "name": "equivalence", "valueCode": "wider" },
                { "name": "concept", "valueCoding": { "system": ANIMALS, "code": "mammal", "display": "Mammal" } },
                { "name": "source", "valueUri": "http://example.org/fhir/ConceptMap/animals-to-pets" }
            ]}
        ]))))
        .expect(1)
        .mount(&server)
        .await;
    let state = reading(&server).await;
    let props = page_props(
        &state,
        &format!("/translate?system={ANIMALS_QUERY}&code=cat"),
        &[],
    )
    .await;
    let result = &props["result"]["value"];
    assert_eq!(json!("ready"), props["result"]["state"], "{props}");
    assert_eq!(json!("mammal"), result["matches"][0]["code"]);
    assert_eq!(json!("wider"), result["matches"][0]["relationship"]);
    assert_eq!(json!("Animals"), result["matches"][0]["systemName"]);
    assert_eq!(json!("Animals to pets"), props["maps"][0]["name"]);
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the server's answers are JSON on the wire"
)]
async fn a_match_keeps_what_it_also_produces_and_a_false_result_stays_false() {
    let server = server().await;
    Mock::given(path("/r4b/ConceptMap/$translate"))
        .respond_with(ResponseTemplate::new(200).set_body_json(parameters(&json!([
            { "name": "result", "valueBoolean": false },
            { "name": "match", "part": [
                { "name": "equivalence", "valueCode": "disjoint" },
                { "name": "concept", "valueCoding": { "system": ANIMALS, "code": "mammal" } },
                { "name": "product", "part": [
                    { "name": "element", "valueUri": "http://example.org/size" },
                    { "name": "concept", "valueCoding": { "system": ANIMALS, "code": "small" } }
                ]}
            ]}
        ]))))
        .mount(&server)
        .await;
    let state = reading(&server).await;
    let props = page_props(
        &state,
        &format!("/translate?system={ANIMALS_QUERY}&code=cat"),
        &[],
    )
    .await;
    let result = &props["result"]["value"];
    assert_eq!(json!(false), result["result"], "{props}");
    let terms = &result["matches"][0]["terms"];
    assert_eq!(
        json!([{ "name": "http://example.org/size", "value": format!("{ANIMALS}|small") }]),
        terms["products"]
    );
    assert_eq!(json!(false), props["unlisted"], "the maps were read");
}

#[tokio::test]
async fn a_translation_the_server_refuses_draws_its_outcome() {
    let server = server().await;
    Mock::given(path("/r4b/ConceptMap/$translate"))
        .respond_with(ResponseTemplate::new(404).set_body_json(outcome("not-found")))
        .mount(&server)
        .await;
    let state = reading(&server).await;
    let props = page_props(
        &state,
        &format!("/translate?system={ANIMALS_QUERY}&code=cat"),
        &[],
    )
    .await;
    assert_eq!(json!("failed"), props["result"]["state"], "{props}");
    assert_eq!(json!(404), props["result"]["failure"]["status"]);
}

#[tokio::test]
#[expect(clippy::disallowed_types, reason = "the answer is JSON on the wire")]
async fn the_command_menu_finds_records_whose_name_holds_the_words() {
    let server = server().await;
    let state = reading(&server).await;
    let answer = send(&state, get("/records?q=pet", &[])).await;
    assert_eq!(StatusCode::OK, answer.status());
    let said: Value = serde_json::from_str(&answer.text()).expect("JSON");
    assert_eq!(
        json!([
            { "kind": "ValueSet", "title": "Pets", "href": "/value-set?id=pets" },
            { "kind": "ConceptMap", "title": "Animals to pets", "href": "/concept-map?id=animals-to-pets" }
        ]),
        said["records"]
    );
}

#[tokio::test]
async fn a_search_the_server_refuses_is_a_failed_answer_never_an_empty_list() {
    let state = console(None, "[ferroterm.server]\nurl = \"http://127.0.0.1:9/\"\n").await;
    let answer = send(&state, get("/records?q=pet", &[])).await;
    assert_eq!(StatusCode::BAD_GATEWAY, answer.status());
}
