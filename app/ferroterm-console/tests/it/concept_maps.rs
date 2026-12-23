// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The concept maps list, a concept map's mappings, graph and JSON, the
//! editor and the delete, over a terminology server that answers the
//! recorded R4B `TerminologyCapabilities` and one invented concept map.

use axum::body::Body;
use http::header::{CONTENT_TYPE, COOKIE, IF_MATCH, REFERER};
use http::{Method, Request, StatusCode};
use serde_json::{Value, json};
use wiremock::matchers::{body_string_contains, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use crate::concepts::{outcome, server_section, signed_in_with_scopes};
use crate::provider::{Provider, console, get, location, page_props, send};

/// The recorded R4B `TerminologyCapabilities`.
const R4B: &str = include_str!("../../fixtures/terminology-capabilities-r4b.json");

/// The canonical of the invented code system the map maps from.
const COLOURS: &str = "http://example.org/fhir/CodeSystem/colours";

/// The canonical of the invented code system the map maps to.
const PAINTS: &str = "http://example.org/fhir/CodeSystem/paints";

/// The scopes that let a reader write concept maps.
const WRITER: &[&str] = &["openid", "user/ConceptMap.cud"];

/// The invented concept map as the server stores it at `version_id`.
#[expect(
    clippy::disallowed_types,
    reason = "the server's answers are JSON on the wire"
)]
fn stored(version_id: &str) -> Value {
    json!({
        "resourceType": "ConceptMap",
        "id": "colours-to-paints",
        "url": "http://example.org/fhir/ConceptMap/colours-to-paints",
        "title": "Colours to paints",
        "status": "draft",
        "publisher": "Example Publisher",
        "group": [{
            "source": COLOURS,
            "target": PAINTS,
            "element": [
                { "code": "red", "display": "Red", "target": [
                    { "code": "vermilion", "display": "Vermilion", "equivalence": "equivalent" },
                    { "code": "crimson", "equivalence": "wider" }
                ]},
                { "code": "blue", "target": [{ "code": "ultramarine", "equivalence": "equivalent" }] },
                { "code": "green" }
            ]
        }],
        "meta": { "versionId": version_id, "lastUpdated": "2026-12-01T10:00:00Z" }
    })
}

/// The search of every concept map: the stored one and a loaded one.
#[expect(
    clippy::disallowed_types,
    reason = "the server's answers are JSON on the wire"
)]
fn searched() -> Value {
    json!({
        "resourceType": "Bundle",
        "type": "searchset",
        "total": 2,
        "entry": [
            { "resource": stored("2") },
            { "resource": {
                "resourceType": "ConceptMap",
                "id": "shapes",
                "url": "http://example.org/fhir/ConceptMap/shapes",
                "title": "Shapes",
                "status": "active"
            }}
        ]
    })
}

/// A terminology server answering the capabilities, the search and the read.
async fn server() -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/r4b/metadata"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(R4B, "application/fhir+json"))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/r4b/ConceptMap"))
        .respond_with(ResponseTemplate::new(200).set_body_json(searched()))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/r4b/ConceptMap/colours-to-paints"))
        .respond_with(ResponseTemplate::new(200).set_body_json(stored("2")))
        .mount(&server)
        .await;
    server
}

/// The console reading `server`, with no sign-in.
async fn reading(server: &MockServer) -> app::state::ConsoleState {
    console(None, &server_section(server)).await
}

/// A write the console's own pages send as an Inertia visit, from `referer`.
#[expect(
    clippy::disallowed_types,
    reason = "the bodies the page sends are JSON on the wire"
)]
pub(crate) fn visit(
    method: Method,
    uri: &str,
    referer: &str,
    body: &Value,
    cookies: &[String],
) -> Request<Body> {
    Request::builder()
        .method(method)
        .uri(uri)
        .header(CONTENT_TYPE, "application/json")
        .header("sec-fetch-site", "same-origin")
        .header("x-inertia", "true")
        .header(REFERER, format!("https://console.example.org{referer}"))
        .header(COOKIE, cookies.join("; "))
        .body(Body::from(body.to_string()))
        .expect("a request")
}

/// The draft the editor sends: the opened map with `green` mapped.
#[expect(
    clippy::disallowed_types,
    reason = "the bodies the page sends are JSON on the wire"
)]
fn draft(green_relationship: &str) -> Value {
    json!({
        "id": "colours-to-paints",
        "versionId": "2",
        "url": "http://example.org/fhir/ConceptMap/colours-to-paints",
        "title": "Colours to paints",
        "name": "",
        "version": "",
        "status": "draft",
        "sourceScope": "",
        "targetScope": "",
        "groups": [{
            "source": COLOURS, "sourceVersion": "", "target": PAINTS, "targetVersion": "",
            "rows": [
                { "code": "red", "display": "Red", "target": "vermilion", "targetDisplay": "Vermilion",
                  "relationship": "equivalent", "comment": "" },
                { "code": "red", "display": "Red", "target": "crimson", "targetDisplay": "",
                  "relationship": "wider", "comment": "" },
                { "code": "blue", "display": "", "target": "ultramarine", "targetDisplay": "",
                  "relationship": "equivalent", "comment": "" },
                { "code": "green", "display": "", "target": "viridian", "targetDisplay": "",
                  "relationship": green_relationship, "comment": "" }
            ]
        }]
    })
}

/// The server's vread of the version the editor opened.
async fn opened_version(server: &MockServer) {
    Mock::given(method("GET"))
        .and(path("/r4b/ConceptMap/colours-to-paints/_history/2"))
        .respond_with(ResponseTemplate::new(200).set_body_json(stored("2")))
        .mount(server)
        .await;
}

#[tokio::test]
async fn the_list_holds_every_concept_map_with_its_systems_and_mappings() {
    let server = server().await;
    let state = reading(&server).await;
    let props = page_props(&state, "/concept-maps", &[]).await;
    assert_eq!(json!("ready"), props["conceptMaps"]["state"], "{props}");
    let rows = &props["conceptMaps"]["value"]["rows"];
    assert_eq!(json!("Colours to paints"), rows[0]["name"]);
    assert_eq!(json!(4), rows[0]["mappings"]);
    assert_eq!(json!("stored"), rows[0]["source"]);
    assert_eq!(json!([COLOURS]), rows[0]["from"]);
    let props = page_props(&state, "/concept-maps?source=loaded", &[]).await;
    assert_eq!(json!(1), props["conceptMaps"]["value"]["page"]["total"]);
}

#[tokio::test]
async fn an_unreachable_server_is_the_list_s_failure_never_an_empty_list() {
    let state = console(None, "[ferroterm.server]\nurl = \"http://127.0.0.1:9/\"\n").await;
    let props = page_props(&state, "/concept-maps", &[]).await;
    assert_eq!(json!("failed"), props["conceptMaps"]["state"]);
    assert_eq!(
        json!("unreachable"),
        props["conceptMaps"]["failure"]["kind"]
    );
}

#[tokio::test]
async fn a_search_the_server_refuses_is_the_list_s_failure() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/r4b/ConceptMap"))
        .respond_with(ResponseTemplate::new(500).set_body_json(outcome("exception")))
        .mount(&server)
        .await;
    let state = reading(&server).await;
    let props = page_props(&state, "/concept-maps", &[]).await;
    assert_eq!(json!("failed"), props["conceptMaps"]["state"], "{props}");
    assert_eq!(json!(500), props["conceptMaps"]["failure"]["status"]);
}

#[tokio::test]
async fn a_map_s_page_lists_its_mappings_and_counts_what_maps_to_nothing() {
    let server = server().await;
    let state = reading(&server).await;
    let props = page_props(&state, "/concept-map?id=colours-to-paints", &[]).await;
    let page = &props["conceptMap"]["value"];
    assert_eq!(json!("ready"), props["conceptMap"]["state"], "{props}");
    assert_eq!(json!(4), page["mappings"]);
    assert_eq!(json!(1), page["unmapped"]);
    assert_eq!(json!(COLOURS), page["translateSystem"]);
    assert_eq!(json!(4), props["mappings"]["rows"]["page"]["total"]);
    assert_eq!(
        json!(null),
        props["graph"],
        "the mappings tab draws no graph"
    );
    let props = page_props(
        &state,
        "/concept-map?id=colours-to-paints&relationship=wider",
        &[],
    )
    .await;
    assert_eq!(
        json!("crimson"),
        props["mappings"]["rows"]["rows"][0]["targetCode"]
    );
    assert_eq!(json!(1), props["mappings"]["rows"]["page"]["total"]);
}

#[tokio::test]
async fn the_graph_tab_sends_the_nodes_and_edges_with_the_page() {
    let server = server().await;
    let state = reading(&server).await;
    let props = page_props(&state, "/concept-map?id=colours-to-paints&tab=graph", &[]).await;
    let graph = &props["graph"];
    assert_eq!(json!(3), graph["shown"], "{props}");
    assert_eq!(json!(6), json!(graph["nodes"].as_array().map(Vec::len)));
    assert_eq!(json!(3), json!(graph["edges"].as_array().map(Vec::len)));
    assert_eq!(json!(null), props["mappings"]);
}

#[tokio::test]
async fn an_id_the_server_does_not_hold_is_the_page_s_failure() {
    let server = server().await;
    Mock::given(method("GET"))
        .and(path("/r4b/ConceptMap/none"))
        .respond_with(ResponseTemplate::new(404).set_body_json(outcome("not-found")))
        .mount(&server)
        .await;
    let state = reading(&server).await;
    let props = page_props(&state, "/concept-map?id=none", &[]).await;
    assert_eq!(json!("failed"), props["conceptMap"]["state"], "{props}");
    assert_eq!(json!(404), props["conceptMap"]["failure"]["status"]);
}

#[tokio::test]
async fn a_visitor_is_sent_to_sign_in_before_the_editor() {
    let server = server().await;
    let state = reading(&server).await;
    let answer = send(&state, get("/concept-map/new", &[])).await;
    assert!(
        answer.status().is_redirection() || answer.status() == StatusCode::UNAUTHORIZED,
        "{}",
        answer.status()
    );
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the bodies the page sends are JSON on the wire"
)]
async fn a_reader_whose_token_cannot_write_a_concept_map_may_not_edit_or_delete() {
    let server = server().await;
    let provider = Provider::start().await;
    let (state, session) = signed_in_with_scopes(&server, &provider, &["openid"]).await;
    let answer = send(
        &state,
        get("/concept-map/new", std::slice::from_ref(&session)),
    )
    .await;
    assert_eq!(StatusCode::FORBIDDEN, answer.status());
    let answer = send(
        &state,
        visit(
            Method::DELETE,
            "/concept-map",
            "/concept-map?id=colours-to-paints",
            &json!({ "id": "colours-to-paints" }),
            &[session],
        ),
    )
    .await;
    assert_eq!(StatusCode::FORBIDDEN, answer.status());
}

#[tokio::test]
async fn the_editor_opens_the_stored_map_one_row_per_target_and_the_version_s_codes() {
    let server = server().await;
    let provider = Provider::start().await;
    let (state, session) = signed_in_with_scopes(&server, &provider, WRITER).await;
    let props = page_props(&state, "/concept-map/edit?id=colours-to-paints", &[session]).await;
    let draft = &props["draft"]["value"];
    assert_eq!(json!("ready"), props["draft"]["state"], "{props}");
    assert_eq!(json!("2"), draft["versionId"]);
    assert_eq!(
        json!(4),
        json!(draft["groups"][0]["rows"].as_array().map(Vec::len))
    );
    assert_eq!(json!("crimson"), draft["groups"][0]["rows"][1]["target"]);
    assert_eq!(json!(""), draft["groups"][0]["rows"][3]["target"]);
    assert_eq!(json!("wider"), props["spelling"]["relationships"][3]);
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the server's answers are JSON on the wire"
)]
async fn a_loaded_map_is_not_opened_in_the_editor() {
    let server = server().await;
    Mock::given(method("GET"))
        .and(path("/r4b/ConceptMap/shapes"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "resourceType": "ConceptMap",
            "id": "shapes",
            "status": "active"
        })))
        .mount(&server)
        .await;
    let provider = Provider::start().await;
    let (state, session) = signed_in_with_scopes(&server, &provider, WRITER).await;
    let answer = send(&state, get("/concept-map/edit?id=shapes", &[session])).await;
    assert_eq!(StatusCode::CONFLICT, answer.status());
}

#[tokio::test]
async fn a_save_writes_over_the_opened_version_with_if_match() {
    let server = server().await;
    opened_version(&server).await;
    Mock::given(method("PUT"))
        .and(path("/r4b/ConceptMap/colours-to-paints"))
        .and(header(IF_MATCH, "W/\"2\""))
        .and(body_string_contains("viridian"))
        .and(body_string_contains("Example Publisher"))
        .respond_with(ResponseTemplate::new(200).set_body_json(stored("3")))
        .expect(1)
        .mount(&server)
        .await;
    let provider = Provider::start().await;
    let (state, session) = signed_in_with_scopes(&server, &provider, WRITER).await;
    let answer = send(
        &state,
        visit(
            Method::PUT,
            "/concept-map",
            "/concept-map/edit?id=colours-to-paints",
            &draft("equivalent"),
            &[session],
        ),
    )
    .await;
    assert!(answer.status().is_redirection(), "{}", answer.status());
    assert_eq!("/concept-map?id=colours-to-paints", location(&answer));
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the session's errors are JSON on the wire"
)]
async fn a_target_without_a_relationship_is_named_on_its_row_before_the_server_is_asked() {
    let server = server().await;
    opened_version(&server).await;
    let provider = Provider::start().await;
    let (state, session) = signed_in_with_scopes(&server, &provider, WRITER).await;
    let answer = send(
        &state,
        visit(
            Method::PUT,
            "/concept-map",
            "/concept-map/edit?id=colours-to-paints",
            &draft(""),
            &[session],
        ),
    )
    .await;
    assert!(answer.status().is_redirection(), "{}", answer.status());
    answer.assert_session_where("errors", |errors: Value| {
        errors["default"]["groups.0.rows.3"] == json!(["relationship"])
    });
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the server's answers and the session's errors are JSON on the wire"
)]
async fn a_save_someone_overtook_goes_back_naming_the_newer_version() {
    let server = server().await;
    opened_version(&server).await;
    Mock::given(method("PUT"))
        .and(path("/r4b/ConceptMap/colours-to-paints"))
        .respond_with(ResponseTemplate::new(412).set_body_json(outcome("conflict")))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/r4b/ConceptMap/colours-to-paints"))
        .respond_with(ResponseTemplate::new(200).set_body_json(stored("3")))
        .with_priority(1)
        .mount(&server)
        .await;
    let provider = Provider::start().await;
    let (state, session) = signed_in_with_scopes(&server, &provider, WRITER).await;
    let answer = send(
        &state,
        visit(
            Method::PUT,
            "/concept-map",
            "/concept-map/edit?id=colours-to-paints",
            &draft("equivalent"),
            &[session],
        ),
    )
    .await;
    assert!(answer.status().is_redirection(), "{}", answer.status());
    answer.assert_session_where("errors", |errors: Value| {
        errors == json!({ "default": { "conflict": ["3"] } })
    });
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the server's answers and the session's errors are JSON on the wire"
)]
async fn a_canonical_another_resource_has_is_named_on_its_field() {
    let server = server().await;
    opened_version(&server).await;
    Mock::given(method("PUT"))
        .and(path("/r4b/ConceptMap/colours-to-paints"))
        .respond_with(ResponseTemplate::new(409).set_body_json(outcome("duplicate")))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/r4b/ConceptMap/colours-to-paints"))
        .respond_with(ResponseTemplate::new(200).set_body_json(stored("3")))
        .with_priority(1)
        .mount(&server)
        .await;
    let provider = Provider::start().await;
    let (state, session) = signed_in_with_scopes(&server, &provider, WRITER).await;
    let answer = send(
        &state,
        visit(
            Method::PUT,
            "/concept-map",
            "/concept-map/edit?id=colours-to-paints",
            &draft("equivalent"),
            &[session],
        ),
    )
    .await;
    assert!(answer.status().is_redirection(), "{}", answer.status());
    answer.assert_session_where("errors", |errors: Value| {
        errors == json!({ "default": { "url": ["taken"] } })
    });
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the session's errors are JSON on the wire"
)]
async fn a_save_the_server_refuses_goes_back_with_its_status() {
    let server = server().await;
    opened_version(&server).await;
    Mock::given(method("PUT"))
        .and(path("/r4b/ConceptMap/colours-to-paints"))
        .respond_with(ResponseTemplate::new(422).set_body_json(outcome("invariant")))
        .mount(&server)
        .await;
    let provider = Provider::start().await;
    let (state, session) = signed_in_with_scopes(&server, &provider, WRITER).await;
    let answer = send(
        &state,
        visit(
            Method::PUT,
            "/concept-map",
            "/concept-map/edit?id=colours-to-paints",
            &draft("equivalent"),
            &[session],
        ),
    )
    .await;
    assert!(answer.status().is_redirection(), "{}", answer.status());
    answer.assert_session_where("errors", |errors: Value| {
        errors == json!({ "default": { "save": ["422"] } })
    });
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the server's answers and the bodies the page sends are JSON on the wire"
)]
async fn a_new_map_is_created_and_opened_on_the_id_the_server_named() {
    let server = server().await;
    Mock::given(method("POST"))
        .and(path("/r4b/ConceptMap"))
        .and(body_string_contains("viridian"))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({
            "resourceType": "ConceptMap", "id": "fresh", "status": "draft",
            "meta": { "versionId": "1" }
        })))
        .expect(1)
        .mount(&server)
        .await;
    let provider = Provider::start().await;
    let (state, session) = signed_in_with_scopes(&server, &provider, WRITER).await;
    let mut fresh = draft("equivalent");
    fresh["id"] = json!("");
    fresh["versionId"] = json!("");
    let answer = send(
        &state,
        visit(
            Method::POST,
            "/concept-map",
            "/concept-map/new",
            &fresh,
            &[session],
        ),
    )
    .await;
    assert!(answer.status().is_redirection(), "{}", answer.status());
    assert_eq!("/concept-map?id=fresh", location(&answer));
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the bodies the page sends and the session's errors are JSON on the wire"
)]
async fn a_delete_the_server_refuses_goes_back_with_its_status() {
    let server = server().await;
    Mock::given(method("DELETE"))
        .and(path("/r4b/ConceptMap/colours-to-paints"))
        .respond_with(ResponseTemplate::new(409).set_body_json(outcome("conflict")))
        .expect(1)
        .mount(&server)
        .await;
    let provider = Provider::start().await;
    let (state, session) = signed_in_with_scopes(&server, &provider, WRITER).await;
    let answer = send(
        &state,
        visit(
            Method::DELETE,
            "/concept-map",
            "/concept-map?id=colours-to-paints",
            &json!({ "id": "colours-to-paints" }),
            &[session],
        ),
    )
    .await;
    assert!(answer.status().is_redirection(), "{}", answer.status());
    answer.assert_session_where("errors", |errors: Value| {
        errors == json!({ "default": { "delete": ["409"] } })
    });
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the bodies the page sends are JSON on the wire"
)]
async fn a_delete_goes_back_to_the_list() {
    let server = server().await;
    Mock::given(method("DELETE"))
        .and(path("/r4b/ConceptMap/colours-to-paints"))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&server)
        .await;
    let provider = Provider::start().await;
    let (state, session) = signed_in_with_scopes(&server, &provider, WRITER).await;
    let answer = send(
        &state,
        visit(
            Method::DELETE,
            "/concept-map",
            "/concept-map?id=colours-to-paints",
            &json!({ "id": "colours-to-paints" }),
            &[session],
        ),
    )
    .await;
    assert!(answer.status().is_redirection(), "{}", answer.status());
    assert_eq!("/concept-maps", location(&answer));
}
