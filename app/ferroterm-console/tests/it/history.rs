// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The history list, one resource's history compared, and a restore, over a
//! server whose capability statement declares the history interactions.

use axum::body::Body;
use http::header::{CONTENT_TYPE, COOKIE, IF_MATCH, REFERER};
use http::{Request, StatusCode};
use serde_json::{Value, json};
use wiremock::matchers::{body_string_contains, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use crate::concepts::{outcome, server_section, signed_in_with_scopes};
use crate::provider::{Provider, console, get, location, page_props, send};

/// The canonical of the invented value set.
const PETS: &str = "http://example.org/fhir/ValueSet/pets";

/// A capability statement declaring the history of value sets alone.
#[expect(
    clippy::disallowed_types,
    reason = "the server's answers are JSON on the wire"
)]
fn statement() -> Value {
    let interactions = |codes: &[&str]| -> Vec<Value> {
        codes.iter().map(|code| json!({ "code": code })).collect()
    };
    json!({
        "resourceType": "CapabilityStatement",
        "status": "active",
        "date": "2026-12-01",
        "kind": "instance",
        "fhirVersion": "4.3.0",
        "format": ["json"],
        "rest": [{
            "mode": "server",
            "resource": [
                { "type": "ValueSet", "interaction": interactions(&["read", "vread", "update", "history-instance", "history-type"]) },
                { "type": "CodeSystem", "interaction": interactions(&["read"]) }
            ]
        }]
    })
}

/// The invented value set at `version_id`, titled `title`.
#[expect(
    clippy::disallowed_types,
    reason = "the server's answers are JSON on the wire"
)]
fn pets(version_id: &str, title: &str) -> Value {
    json!({
        "resourceType": "ValueSet",
        "id": "pets",
        "url": PETS,
        "title": title,
        "status": "draft",
        "meta": { "versionId": version_id, "lastUpdated": format!("2026-12-0{version_id}T10:00:00Z") }
    })
}

/// A `history` bundle of the invented value set: version 2, then version 1.
#[expect(
    clippy::disallowed_types,
    reason = "the server's answers are JSON on the wire"
)]
fn history() -> Value {
    json!({
        "resourceType": "Bundle",
        "type": "history",
        "entry": [
            {
                "fullUrl": "http://example.org/fhir/ValueSet/pets",
                "resource": pets("2", "Pets"),
                "request": { "method": "PUT", "url": "ValueSet/pets" },
                "response": { "status": "200", "etag": "W/\"2\"" }
            },
            {
                "fullUrl": "http://example.org/fhir/ValueSet/pets",
                "resource": pets("1", "Pets draft"),
                "request": { "method": "POST", "url": "ValueSet" },
                "response": { "status": "201", "etag": "W/\"1\"" }
            }
        ]
    })
}

/// A server answering the capability statement and the value set's history.
async fn server() -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/r4b/metadata"))
        .respond_with(ResponseTemplate::new(200).set_body_json(statement()))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/r4b/ValueSet/_history"))
        .respond_with(ResponseTemplate::new(200).set_body_json(history()))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/r4b/ValueSet/pets/_history"))
        .respond_with(ResponseTemplate::new(200).set_body_json(history()))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/r4b/ValueSet/pets/_history/1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(pets("1", "Pets draft")))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/r4b/ValueSet/pets"))
        .respond_with(ResponseTemplate::new(200).set_body_json(pets("2", "Pets")))
        .mount(&server)
        .await;
    server
}

/// The restore the history page posts, as an Inertia visit.
#[expect(
    clippy::disallowed_types,
    reason = "the bodies the page sends are JSON on the wire"
)]
fn restore(cookies: &[String]) -> Request<Body> {
    let body = json!({ "type": "ValueSet", "id": "pets", "at": "1", "current": "2" });
    Request::post("/history/restore")
        .header(CONTENT_TYPE, "application/json")
        .header("sec-fetch-site", "same-origin")
        .header("x-inertia", "true")
        .header(
            REFERER,
            "https://console.example.org/history/resource?type=ValueSet&id=pets&at=1",
        )
        .header(COOKIE, cookies.join("; "))
        .body(Body::from(body.to_string()))
        .expect("a request")
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the page props are JSON on the wire"
)]
async fn the_list_holds_every_revision_of_each_type_that_declares_a_history_newest_first() {
    let server = server().await;
    let state = console(None, &server_section(&server)).await;
    let props = page_props(&state, "/history", &[]).await;
    assert_eq!(json!("ready"), props["revisions"]["state"], "{props}");
    let rows = props["revisions"]["value"]["rows"]
        .as_array()
        .expect("rows");
    let seen: Vec<(Value, Value)> = rows
        .iter()
        .map(|row| (row["revision"].clone(), row["interaction"].clone()))
        .collect();
    assert_eq!(
        vec![(json!("2"), json!("update")), (json!("1"), json!("create"))],
        seen
    );
    assert_eq!(json!("ValueSet"), rows[0]["resourceType"]);
    assert_eq!(json!("pets"), rows[0]["id"]);
    let props = page_props(&state, "/history?interaction=create", &[]).await;
    assert_eq!(json!(1), props["revisions"]["value"]["page"]["total"]);
}

#[tokio::test]
async fn a_history_the_server_refuses_is_the_list_s_failure_never_an_empty_list() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/r4b/metadata"))
        .respond_with(ResponseTemplate::new(200).set_body_json(statement()))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/r4b/ValueSet/_history"))
        .respond_with(ResponseTemplate::new(403).set_body_json(outcome("forbidden")))
        .mount(&server)
        .await;
    let state = console(None, &server_section(&server)).await;
    let props = page_props(&state, "/history", &[]).await;
    assert_eq!(json!("failed"), props["revisions"]["state"], "{props}");
    assert_eq!(json!(403), props["revisions"]["failure"]["status"]);
}

#[tokio::test]
async fn a_resource_s_history_compares_the_newest_earlier_version_with_the_current() {
    let server = server().await;
    let state = console(None, &server_section(&server)).await;
    let props = page_props(&state, "/history/resource?type=ValueSet&id=pets", &[]).await;
    let history = &props["history"]["value"];
    assert_eq!(json!("ready"), props["history"]["state"], "{props}");
    assert_eq!(json!("2"), history["current"]);
    assert_eq!(json!("1"), history["chosen"]);
    assert_eq!(json!("differences"), history["comparison"]["state"]);
    assert!(
        history["comparison"]["rows"]
            .as_array()
            .is_some_and(|rows| rows.iter().any(|row| row["path"] == json!("title"))),
        "the title differs: {history}"
    );
}

#[tokio::test]
async fn a_type_the_history_does_not_offer_is_refused() {
    let server = server().await;
    let state = console(None, &server_section(&server)).await;
    let answer = send(&state, get("/history/resource?type=Patient&id=pets", &[])).await;
    assert_eq!(StatusCode::BAD_REQUEST, answer.status());
}

#[tokio::test]
async fn a_reader_whose_token_cannot_write_the_type_may_not_restore() {
    let server = server().await;
    let provider = Provider::start().await;
    let (state, session) = signed_in_with_scopes(&server, &provider, &["openid"]).await;
    let answer = send(&state, restore(&[session])).await;
    assert_eq!(StatusCode::FORBIDDEN, answer.status());
}

#[tokio::test]
async fn a_restore_writes_the_chosen_version_over_the_current_with_if_match() {
    let server = server().await;
    Mock::given(method("PUT"))
        .and(path("/r4b/ValueSet/pets"))
        .and(header(IF_MATCH, "W/\"2\""))
        .and(body_string_contains("Pets draft"))
        .respond_with(ResponseTemplate::new(200).set_body_json(pets("3", "Pets draft")))
        .expect(1)
        .mount(&server)
        .await;
    let provider = Provider::start().await;
    let (state, session) =
        signed_in_with_scopes(&server, &provider, &["openid", "user/ValueSet.cu"]).await;
    let answer = send(&state, restore(&[session])).await;
    assert!(answer.status().is_redirection(), "{}", answer.status());
    assert_eq!("/history/resource?type=ValueSet&id=pets", location(&answer));
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the session's errors are JSON on the wire"
)]
async fn a_restore_someone_overtook_goes_back_with_a_conflict() {
    let server = server().await;
    Mock::given(method("PUT"))
        .and(path("/r4b/ValueSet/pets"))
        .respond_with(ResponseTemplate::new(412).set_body_json(outcome("conflict")))
        .mount(&server)
        .await;
    let provider = Provider::start().await;
    let (state, session) =
        signed_in_with_scopes(&server, &provider, &["openid", "user/ValueSet.cu"]).await;
    let answer = send(&state, restore(&[session])).await;
    assert!(answer.status().is_redirection(), "{}", answer.status());
    answer.assert_session_where("errors", |errors: Value| {
        errors == json!({ "default": { "conflict": ["conflict"] } })
    });
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the session's errors are JSON on the wire"
)]
async fn a_version_the_server_cannot_read_is_a_refused_restore() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/r4b/ValueSet/pets/_history/1"))
        .respond_with(ResponseTemplate::new(410).set_body_json(outcome("deleted")))
        .mount(&server)
        .await;
    let provider = Provider::start().await;
    let (state, session) =
        signed_in_with_scopes(&server, &provider, &["openid", "user/ValueSet.cu"]).await;
    let answer = send(&state, restore(&[session])).await;
    assert!(answer.status().is_redirection(), "{}", answer.status());
    answer.assert_session_where("errors", |errors: Value| {
        errors == json!({ "default": { "restore": ["410"] } })
    });
}
