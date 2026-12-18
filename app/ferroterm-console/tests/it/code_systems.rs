// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The code systems list and a code system's page, over a terminology
//! server that answers the recorded R4B `TerminologyCapabilities`.

use http::StatusCode;
use serde_json::{Value, json};
use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

use crate::provider::{console, get, page_props, send};

/// The recorded R4B `TerminologyCapabilities`.
const R4B: &str = include_str!("../../fixtures/terminology-capabilities-r4b.json");

/// The canonical of the invented system the store holds.
const ANIMALS: &str = "http://example.org/fhir/CodeSystem/animals";

/// The narrowed search: the invented system written through the API.
#[expect(
    clippy::disallowed_types,
    reason = "the server's answers are JSON on the wire"
)]
fn named() -> Value {
    json!({
        "resourceType": "Bundle",
        "type": "searchset",
        "entry": [{ "resource": {
            "resourceType": "CodeSystem",
            "id": "animals",
            "url": ANIMALS,
            "title": "Animals",
            "status": "active",
            "content": "complete",
            "meta": { "versionId": "2", "lastUpdated": "2026-12-01T10:00:00Z" }
        }}]
    })
}

/// The search of the invented system by its canonical.
#[expect(
    clippy::disallowed_types,
    reason = "the server's answers are JSON on the wire"
)]
fn published() -> Value {
    json!({
        "resourceType": "Bundle",
        "type": "searchset",
        "total": 1,
        "entry": [{ "resource": {
            "resourceType": "CodeSystem",
            "id": "animals",
            "url": ANIMALS,
            "title": "Animals",
            "status": "active",
            "content": "complete",
            "publisher": "Example Publisher",
            "hierarchyMeaning": "is-a",
            "count": 3,
            "property": [{ "code": "legs", "type": "integer", "description": "How many legs" }],
            "meta": { "versionId": "2" }
        }}]
    })
}

/// A terminology server answering the capabilities and both searches.
async fn server() -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/r4b/metadata"))
        .and(query_param("mode", "terminology"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(R4B, "application/fhir+json"))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/r4b/CodeSystem"))
        .and(query_param("url", ANIMALS))
        .respond_with(ResponseTemplate::new(200).set_body_json(published()))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/r4b/CodeSystem"))
        .respond_with(ResponseTemplate::new(200).set_body_json(named()))
        .mount(&server)
        .await;
    server
}

/// The console reading `server`.
async fn reading(server: &MockServer) -> app::state::ConsoleState {
    console(
        None,
        &format!("[ferroterm.server]\nurl = \"{}/\"\n", server.uri()),
    )
    .await
}

#[tokio::test]
async fn the_list_holds_every_declared_system_named_from_its_published_resource() {
    let server = server().await;
    let state = reading(&server).await;
    let props = page_props(&state, "/code-systems", &[]).await;
    let window = &props["codeSystems"]["value"];
    assert_eq!(json!("ready"), props["codeSystems"]["state"], "{props}");
    assert_eq!(json!(10), window["page"]["total"], "every declared system");
    let animals = window["rows"]
        .as_array()
        .and_then(|rows| rows.iter().find(|row| row["url"] == json!(ANIMALS)))
        .expect("the invented system is listed");
    assert_eq!(json!("Animals"), animals["name"]);
    assert_eq!(json!("stored"), animals["source"]);
    assert_eq!(json!("2026-12-01T10:00:00Z"), animals["updated"]);
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the page props are JSON on the wire"
)]
async fn the_search_and_the_source_filter_narrow_the_list() {
    let server = server().await;
    let state = reading(&server).await;
    let props = page_props(&state, "/code-systems?q=anim", &[]).await;
    assert_eq!(json!(1), props["codeSystems"]["value"]["page"]["total"]);
    let props = page_props(&state, "/code-systems?source=stored", &[]).await;
    assert_eq!(json!(1), props["codeSystems"]["value"]["page"]["total"]);
    assert_eq!(json!(["stored"]), props["source"]);
    let props = page_props(&state, "/code-systems?sort=name&desc=true&size=50", &[]).await;
    assert_eq!(
        json!([{ "id": "name", "desc": true }]),
        props["codeSystems"]["value"]["sorting"]
    );
}

#[tokio::test]
async fn a_page_size_or_a_source_the_list_does_not_offer_is_refused() {
    let server = server().await;
    let state = reading(&server).await;
    for query in ["size=30", "source=ward"] {
        let answer = send(&state, get(&format!("/code-systems?{query}"), &[])).await;
        assert_eq!(StatusCode::BAD_REQUEST, answer.status(), "{query}");
    }
}

#[tokio::test]
async fn a_code_system_s_page_reads_its_published_resource_beside_its_editions() {
    let server = server().await;
    let state = reading(&server).await;
    let props = page_props(
        &state,
        "/code-system?url=http%3A%2F%2Fexample.org%2Ffhir%2FCodeSystem%2Fanimals",
        &[],
    )
    .await;
    let page = &props["codeSystem"]["value"];
    assert_eq!(json!("Animals"), page["name"]);
    assert_eq!(json!("stored"), page["source"]);
    assert_eq!(json!("Example Publisher"), page["details"]["publisher"]);
    assert_eq!(json!(3), page["details"]["count"]);
    assert_eq!(json!("legs"), page["properties"][0]["code"]);
    assert_eq!(json!("2.0"), page["editions"][0]["code"]);
    assert!(
        page["json"]
            .as_str()
            .is_some_and(|text| text.contains("Example Publisher")),
        "the JSON tab holds the published resource"
    );
}

#[tokio::test]
async fn a_canonical_the_root_does_not_declare_is_not_found() {
    let server = server().await;
    let state = reading(&server).await;
    let answer = send(
        &state,
        get("/code-system?url=https%3A%2F%2Fexample.org%2Fnone", &[]),
    )
    .await;
    assert_eq!(StatusCode::NOT_FOUND, answer.status());
}

#[tokio::test]
async fn an_unreachable_server_is_the_list_s_failure_never_an_empty_list() {
    let state = console(None, "[ferroterm.server]\nurl = \"http://127.0.0.1:9/\"\n").await;
    let props = page_props(&state, "/code-systems", &[]).await;
    assert_eq!(json!("failed"), props["codeSystems"]["state"]);
    assert_eq!(
        json!("unreachable"),
        props["codeSystems"]["failure"]["kind"]
    );
}
