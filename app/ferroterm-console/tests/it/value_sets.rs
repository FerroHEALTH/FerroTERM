// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The value sets list, a value set's page with its expansion, the composer,
//! its preview, and the delete, over a terminology server that answers the
//! recorded R4B `TerminologyCapabilities` and one invented value set.

use axum::body::Body;
use http::header::{ACCEPT, CONTENT_TYPE, COOKIE, IF_MATCH, LOCATION, REFERER};
use http::{Method, Request, StatusCode};
use serde_json::{Value, json};
use wiremock::matchers::{body_string_contains, header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

use crate::concepts::{outcome, server_section, signed_in_with_scopes};
use crate::provider::{Provider, console, get, location, page_props, send};

/// The recorded R4B `TerminologyCapabilities`.
const R4B: &str = include_str!("../../fixtures/terminology-capabilities-r4b.json");

/// The canonical of the invented code system the clauses read.
const ANIMALS: &str = "http://example.org/fhir/CodeSystem/animals";

/// The canonical of the invented value set.
const PETS: &str = "http://example.org/fhir/ValueSet/pets";

/// The scopes that let a reader write value sets.
const WRITER: &[&str] = &["openid", "user/ValueSet.cud"];

/// The invented value set as the server stores it at `version_id`.
#[expect(
    clippy::disallowed_types,
    reason = "the server's answers are JSON on the wire"
)]
fn stored(version_id: &str) -> Value {
    json!({
        "resourceType": "ValueSet",
        "id": "pets",
        "url": PETS,
        "name": "Pets",
        "title": "Pets",
        "status": "draft",
        "publisher": "Example Publisher",
        "compose": {
            "include": [
                { "system": ANIMALS, "concept": [{ "code": "cat", "display": "Cat" }] },
                { "system": ANIMALS, "filter": [{ "property": "concept", "op": "is-a", "value": "mammal" }] }
            ],
            "exclude": [{ "system": ANIMALS, "concept": [{ "code": "dog" }] }]
        },
        "meta": { "versionId": version_id, "lastUpdated": "2026-12-01T10:00:00Z" }
    })
}

/// The narrowed search of every value set: the stored one and a loaded one.
#[expect(
    clippy::disallowed_types,
    reason = "the server's answers are JSON on the wire"
)]
fn listed() -> Value {
    json!({
        "resourceType": "Bundle",
        "type": "searchset",
        "entry": [
            { "resource": stored("2") },
            { "resource": {
                "resourceType": "ValueSet",
                "id": "colours",
                "url": "http://example.org/fhir/ValueSet/colours",
                "title": "Colours",
                "status": "active"
            }}
        ]
    })
}

/// The expansion of the invented value set: one page of two codes out of three.
#[expect(
    clippy::disallowed_types,
    reason = "the server's answers are JSON on the wire"
)]
fn expanded() -> Value {
    json!({
        "resourceType": "ValueSet",
        "status": "active",
        "expansion": {
            "timestamp": "2026-12-01T10:00:00Z",
            "total": 3,
            "offset": 0,
            "parameter": [{ "name": "used-codesystem", "valueUri": format!("{ANIMALS}|2.0") }],
            "contains": [
                { "system": ANIMALS, "code": "cat", "display": "Cat" },
                { "system": ANIMALS, "code": "mammal", "display": "Mammal", "inactive": true }
            ]
        }
    })
}

/// A terminology server answering the capabilities, the list and the read.
async fn server() -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/r4b/metadata"))
        .and(query_param("mode", "terminology"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(R4B, "application/fhir+json"))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/r4b/ValueSet"))
        .respond_with(ResponseTemplate::new(200).set_body_json(listed()))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/r4b/ValueSet/pets"))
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
fn visit(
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

/// The draft the composer sends: the opened value set with one code added.
#[expect(
    clippy::disallowed_types,
    reason = "the bodies the page sends are JSON on the wire"
)]
fn draft() -> Value {
    json!({
        "id": "pets",
        "versionId": "2",
        "url": PETS,
        "name": "Pets",
        "title": "Pets",
        "version": "",
        "status": "draft",
        "publisher": "Example Publisher",
        "clauses": [
            { "included": true, "system": ANIMALS, "version": "", "valueSets": [], "filters": [],
              "concepts": [{ "code": "cat", "display": "Cat" }, { "code": "hamster", "display": "Hamster" }] },
            { "included": true, "system": ANIMALS, "version": "", "valueSets": [], "concepts": [],
              "filters": [{ "property": "concept", "op": "is-a", "value": "mammal" }] },
            { "included": false, "system": ANIMALS, "version": "", "valueSets": [], "filters": [],
              "concepts": [{ "code": "dog", "display": "" }] }
        ]
    })
}

/// The server's vread of the version the composer opened.
async fn opened_version(server: &MockServer) {
    Mock::given(method("GET"))
        .and(path("/r4b/ValueSet/pets/_history/2"))
        .respond_with(ResponseTemplate::new(200).set_body_json(stored("2")))
        .mount(server)
        .await;
}

#[tokio::test]
async fn the_list_holds_every_value_set_with_its_origin_and_publisher() {
    let server = server().await;
    let state = reading(&server).await;
    let props = page_props(&state, "/value-sets", &[]).await;
    assert_eq!(json!("ready"), props["valueSets"]["state"], "{props}");
    let rows = props["valueSets"]["value"]["rows"]
        .as_array()
        .expect("rows");
    assert_eq!(2, rows.len());
    let pets = rows
        .iter()
        .find(|row| row["id"] == json!("pets"))
        .expect("the stored value set is listed");
    assert_eq!(json!("stored"), pets["source"]);
    assert_eq!(json!("Example Publisher"), pets["publisher"]);
    assert_eq!(json!(["Example Publisher"]), props["publishers"]);
    let props = page_props(&state, "/value-sets?source=loaded", &[]).await;
    assert_eq!(json!(1), props["valueSets"]["value"]["page"]["total"]);
}

#[tokio::test]
async fn a_status_the_list_does_not_offer_is_refused() {
    let server = server().await;
    let state = reading(&server).await;
    let answer = send(&state, get("/value-sets?status=pending", &[])).await;
    assert_eq!(StatusCode::BAD_REQUEST, answer.status());
}

#[tokio::test]
async fn an_unreachable_server_is_the_list_s_failure_never_an_empty_list() {
    let state = console(None, "[ferroterm.server]\nurl = \"http://127.0.0.1:9/\"\n").await;
    let props = page_props(&state, "/value-sets", &[]).await;
    assert_eq!(json!("failed"), props["valueSets"]["state"]);
    assert_eq!(json!("unreachable"), props["valueSets"]["failure"]["kind"]);
}

#[tokio::test]
async fn a_value_set_s_page_draws_its_clauses_includes_before_excludes() {
    let server = server().await;
    let state = reading(&server).await;
    let props = page_props(&state, "/value-set?id=pets", &[]).await;
    let page = &props["valueSet"]["value"];
    assert_eq!(json!("ready"), props["valueSet"]["state"], "{props}");
    assert_eq!(json!("Pets"), page["name"]);
    assert_eq!(json!("2"), page["versionId"]);
    assert_eq!(json!(3), json!(page["clauses"].as_array().map(Vec::len)));
    assert_eq!(json!("is-a"), page["clauses"][1]["filters"][0]["op"]);
    assert_eq!(json!(false), page["clauses"][2]["included"]);
    assert_eq!(
        json!(null),
        props["expansion"],
        "the definition tab reads no expansion"
    );
}

#[tokio::test]
async fn an_id_the_server_does_not_hold_is_the_page_s_failure() {
    let server = server().await;
    Mock::given(method("GET"))
        .and(path("/r4b/ValueSet/none"))
        .respond_with(ResponseTemplate::new(404).set_body_json(outcome("not-found")))
        .mount(&server)
        .await;
    let state = reading(&server).await;
    let props = page_props(&state, "/value-set?id=none", &[]).await;
    assert_eq!(json!("failed"), props["valueSet"]["state"], "{props}");
    assert_eq!(json!(404), props["valueSet"]["failure"]["status"]);
}

#[tokio::test]
async fn the_expansion_tab_pages_the_expansion_and_names_what_it_ran_against() {
    let server = server().await;
    Mock::given(path("/r4b/ValueSet/$expand"))
        .respond_with(ResponseTemplate::new(200).set_body_json(expanded()))
        .expect(1)
        .mount(&server)
        .await;
    let state = reading(&server).await;
    let props = page_props(&state, "/value-set?id=pets&tab=expansion", &[]).await;
    let expansion = &props["expansion"]["value"];
    assert_eq!(json!("ready"), props["expansion"]["state"], "{props}");
    assert_eq!(json!(3), expansion["rows"]["page"]["total"]);
    assert_eq!(json!("cat"), expansion["rows"]["rows"][0]["code"]);
    assert_eq!(json!(true), expansion["rows"]["rows"][1]["inactive"]);
    assert!(
        expansion["against"][0]
            .as_str()
            .is_some_and(|said| said.ends_with("2.0")),
        "the version the server expanded against: {expansion}"
    );
}

#[tokio::test]
async fn an_expansion_the_server_refuses_is_the_tab_s_failure_never_an_empty_list() {
    let server = server().await;
    Mock::given(path("/r4b/ValueSet/$expand"))
        .respond_with(ResponseTemplate::new(422).set_body_json(outcome("too-costly")))
        .mount(&server)
        .await;
    let state = reading(&server).await;
    let props = page_props(&state, "/value-set?id=pets&tab=expansion", &[]).await;
    assert_eq!(json!("failed"), props["expansion"]["state"], "{props}");
    assert_eq!(json!(422), props["expansion"]["failure"]["status"]);
}

#[tokio::test]
async fn a_visitor_is_sent_to_sign_in_before_the_composer() {
    let server = server().await;
    let state = reading(&server).await;
    let answer = send(&state, get("/value-set/new", &[])).await;
    assert!(
        answer.status().is_redirection() || answer.status() == StatusCode::UNAUTHORIZED,
        "{}",
        answer.status()
    );
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the server's answers and the bodies the page sends are JSON on the wire"
)]
async fn a_reader_whose_token_cannot_write_a_value_set_may_not_compose_or_delete() {
    let server = server().await;
    let provider = Provider::start().await;
    let (state, session) = signed_in_with_scopes(&server, &provider, &["openid"]).await;
    let answer = send(
        &state,
        get("/value-set/new", std::slice::from_ref(&session)),
    )
    .await;
    assert_eq!(StatusCode::FORBIDDEN, answer.status());
    let answer = send(
        &state,
        visit(
            Method::DELETE,
            "/value-set",
            "/value-set?id=pets",
            &json!({ "id": "pets" }),
            &[session],
        ),
    )
    .await;
    assert_eq!(StatusCode::FORBIDDEN, answer.status());
}

#[tokio::test]
async fn a_new_value_set_opens_seeded_with_the_concept_it_was_asked_from() {
    let server = server().await;
    let provider = Provider::start().await;
    let (state, session) = signed_in_with_scopes(&server, &provider, WRITER).await;
    let props = page_props(
        &state,
        "/value-set/new?system=http%3A%2F%2Fexample.org%2Ffhir%2FCodeSystem%2Fanimals&code=cat",
        &[session],
    )
    .await;
    let draft = &props["draft"]["value"];
    assert_eq!(json!("ready"), props["draft"]["state"], "{props}");
    assert_eq!(json!(""), draft["id"]);
    assert_eq!(json!(ANIMALS), draft["clauses"][0]["system"]);
    assert_eq!(json!("cat"), draft["clauses"][0]["concepts"][0]["code"]);
}

#[tokio::test]
async fn the_composer_opens_the_stored_value_set_on_its_version() {
    let server = server().await;
    let provider = Provider::start().await;
    let (state, session) = signed_in_with_scopes(&server, &provider, WRITER).await;
    let props = page_props(&state, "/value-set/edit?id=pets", &[session]).await;
    let draft = &props["draft"]["value"];
    assert_eq!(json!("ready"), props["draft"]["state"], "{props}");
    assert_eq!(json!("2"), draft["versionId"]);
    assert_eq!(json!("Example Publisher"), draft["publisher"]);
    assert_eq!(json!("mammal"), draft["clauses"][1]["filters"][0]["value"]);
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the server's answers and the bodies the page sends are JSON on the wire"
)]
async fn a_loaded_value_set_is_not_opened_in_the_composer() {
    let server = server().await;
    Mock::given(method("GET"))
        .and(path("/r4b/ValueSet/colours"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "resourceType": "ValueSet",
            "id": "colours",
            "url": "http://example.org/fhir/ValueSet/colours",
            "status": "active"
        })))
        .mount(&server)
        .await;
    let provider = Provider::start().await;
    let (state, session) = signed_in_with_scopes(&server, &provider, WRITER).await;
    let answer = send(&state, get("/value-set/edit?id=colours", &[session])).await;
    assert_eq!(StatusCode::CONFLICT, answer.status());
}

#[tokio::test]
async fn a_save_writes_over_the_opened_version_with_if_match() {
    let server = server().await;
    opened_version(&server).await;
    Mock::given(method("PUT"))
        .and(path("/r4b/ValueSet/pets"))
        .and(header(IF_MATCH, "W/\"2\""))
        .and(body_string_contains("hamster"))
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
            "/value-set",
            "/value-set/edit?id=pets",
            &draft(),
            &[session],
        ),
    )
    .await;
    assert!(answer.status().is_redirection(), "{}", answer.status());
    assert_eq!("/value-set?id=pets", location(&answer));
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the session's errors are JSON on the wire"
)]
async fn a_save_someone_overtook_goes_back_naming_the_newer_version() {
    let server = server().await;
    opened_version(&server).await;
    Mock::given(method("PUT"))
        .and(path("/r4b/ValueSet/pets"))
        .respond_with(ResponseTemplate::new(412).set_body_json(outcome("conflict")))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/r4b/ValueSet/pets"))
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
            "/value-set",
            "/value-set/edit?id=pets",
            &draft(),
            &[session],
        ),
    )
    .await;
    assert!(answer.status().is_redirection(), "{}", answer.status());
    assert!(
        location(&answer).contains("/value-set/edit"),
        "back to the composer"
    );
    answer.assert_session_where("errors", |errors: Value| {
        errors == json!({ "default": { "conflict": ["3"] } })
    });
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the session's errors are JSON on the wire"
)]
async fn a_canonical_another_resource_has_is_named_on_its_field() {
    let server = server().await;
    opened_version(&server).await;
    Mock::given(method("PUT"))
        .and(path("/r4b/ValueSet/pets"))
        .respond_with(ResponseTemplate::new(409).set_body_json(outcome("duplicate")))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/r4b/ValueSet/pets"))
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
            "/value-set",
            "/value-set/edit?id=pets",
            &draft(),
            &[session],
        ),
    )
    .await;
    assert!(answer.status().is_redirection(), "{}", answer.status());
    assert!(
        location(&answer).contains("/value-set/edit"),
        "back to the composer"
    );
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
        .and(path("/r4b/ValueSet/pets"))
        .respond_with(ResponseTemplate::new(422).set_body_json(outcome("invariant")))
        .mount(&server)
        .await;
    let provider = Provider::start().await;
    let (state, session) = signed_in_with_scopes(&server, &provider, WRITER).await;
    let answer = send(
        &state,
        visit(
            Method::PUT,
            "/value-set",
            "/value-set/edit?id=pets",
            &draft(),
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
    reason = "the session's errors are JSON on the wire"
)]
async fn a_draft_that_breaks_an_invariant_is_refused_before_the_server_is_asked() {
    let server = server().await;
    let provider = Provider::start().await;
    let (state, session) = signed_in_with_scopes(&server, &provider, WRITER).await;
    let mut broken = draft();
    broken["id"] = json!("");
    broken["versionId"] = json!("");
    broken["clauses"] = json!([
        { "included": true, "system": "", "version": "", "valueSets": [], "filters": [],
          "concepts": [{ "code": "cat", "display": "" }] }
    ]);
    let answer = send(
        &state,
        visit(
            Method::POST,
            "/value-set",
            "/value-set/new",
            &broken,
            &[session],
        ),
    )
    .await;
    assert!(answer.status().is_redirection(), "{}", answer.status());
    answer.assert_session_where("errors", |errors: Value| {
        errors["default"]["clauses.0"] == json!(["vsd-1"])
    });
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the server's answers and the bodies the page sends are JSON on the wire"
)]
async fn a_create_follows_the_id_the_server_assigned() {
    let server = server().await;
    Mock::given(method("POST"))
        .and(path("/r4b/ValueSet"))
        .respond_with(
            ResponseTemplate::new(201)
                .insert_header(
                    LOCATION,
                    format!("{}/r4b/ValueSet/made/_history/1", server.uri()),
                )
                .set_body_json(json!({
                    "resourceType": "ValueSet",
                    "id": "made",
                    "url": PETS,
                    "status": "draft",
                    "meta": { "versionId": "1" }
                })),
        )
        .expect(1)
        .mount(&server)
        .await;
    let provider = Provider::start().await;
    let (state, session) = signed_in_with_scopes(&server, &provider, WRITER).await;
    let mut created = draft();
    created["id"] = json!("");
    created["versionId"] = json!("");
    let answer = send(
        &state,
        visit(
            Method::POST,
            "/value-set",
            "/value-set/new",
            &created,
            &[session],
        ),
    )
    .await;
    assert!(answer.status().is_redirection(), "{}", answer.status());
    assert_eq!("/value-set?id=made", location(&answer));
}

/// The preview's own fetch: a JSON `POST` from the composer.
#[expect(
    clippy::disallowed_types,
    reason = "the bodies the page sends are JSON on the wire"
)]
fn preview(body: &Value, cookies: &[String]) -> Request<Body> {
    Request::post("/value-set/preview?offset=0")
        .header(CONTENT_TYPE, "application/json")
        .header(ACCEPT, "application/json")
        .header("sec-fetch-site", "same-origin")
        .header(COOKIE, cookies.join("; "))
        .body(Body::from(body.to_string()))
        .expect("a request")
}

#[tokio::test]
#[expect(clippy::disallowed_types, reason = "the answer is JSON on the wire")]
async fn the_preview_expands_the_unsaved_draft_inline() {
    let server = server().await;
    Mock::given(method("POST"))
        .and(path("/r4b/ValueSet/$expand"))
        .and(body_string_contains("hamster"))
        .respond_with(ResponseTemplate::new(200).set_body_json(expanded()))
        .expect(1)
        .mount(&server)
        .await;
    let provider = Provider::start().await;
    let (state, session) = signed_in_with_scopes(&server, &provider, WRITER).await;
    let answer = send(&state, preview(&draft(), &[session])).await;
    assert_eq!(StatusCode::OK, answer.status());
    let said: Value = serde_json::from_str(&answer.text()).expect("JSON");
    assert_eq!(json!([]), said["broken"]);
    assert_eq!(json!("ready"), said["expansion"]["state"], "{said}");
    assert_eq!(json!(3), said["expansion"]["value"]["total"]);
}

#[tokio::test]
#[expect(clippy::disallowed_types, reason = "the answer is JSON on the wire")]
async fn a_preview_the_server_refuses_is_a_failure_never_an_empty_list() {
    let server = server().await;
    Mock::given(method("POST"))
        .and(path("/r4b/ValueSet/$expand"))
        .respond_with(ResponseTemplate::new(400).set_body_json(outcome("invalid")))
        .mount(&server)
        .await;
    let provider = Provider::start().await;
    let (state, session) = signed_in_with_scopes(&server, &provider, WRITER).await;
    let answer = send(&state, preview(&draft(), &[session])).await;
    let said: Value = serde_json::from_str(&answer.text()).expect("JSON");
    assert_eq!(json!("failed"), said["expansion"]["state"], "{said}");
    assert_eq!(json!(400), said["expansion"]["failure"]["status"]);
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the server's answers and the bodies the page sends are JSON on the wire"
)]
async fn a_delete_removes_the_value_set_and_returns_to_the_list() {
    let server = server().await;
    Mock::given(method("DELETE"))
        .and(path("/r4b/ValueSet/pets"))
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
            "/value-set",
            "/value-set?id=pets",
            &json!({ "id": "pets" }),
            &[session],
        ),
    )
    .await;
    assert!(answer.status().is_redirection(), "{}", answer.status());
    assert_eq!("/value-sets", location(&answer));
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the session's errors are JSON on the wire"
)]
async fn a_delete_the_server_refuses_goes_back_with_its_status() {
    let server = server().await;
    Mock::given(method("DELETE"))
        .and(path("/r4b/ValueSet/pets"))
        .respond_with(ResponseTemplate::new(409).set_body_json(outcome("conflict")))
        .mount(&server)
        .await;
    let provider = Provider::start().await;
    let (state, session) = signed_in_with_scopes(&server, &provider, WRITER).await;
    let answer = send(
        &state,
        visit(
            Method::DELETE,
            "/value-set",
            "/value-set?id=pets",
            &json!({ "id": "pets" }),
            &[session],
        ),
    )
    .await;
    assert!(answer.status().is_redirection(), "{}", answer.status());
    answer.assert_session_where("errors", |errors: Value| {
        errors == json!({ "default": { "delete": ["409"] } })
    });
}
