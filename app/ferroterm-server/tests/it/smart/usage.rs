// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! `GET /usage` on the admin listener: the requests per token client and
//! operation, and who may read them.
//!
//! No FHIR or SMART specification governs the read: our own design (#1892).

#![expect(
    clippy::disallowed_types,
    reason = "the tests' wire assertions are JSON"
)]

use axum::Router;
use axum::body::Body;
use http::header::AUTHORIZATION;
use http::{Request, StatusCode};
use serde_json::Value;
use tower::ServiceExt;

use super::{SigningKey, challenge, claims, issuer, put_colours};
use crate::fixture::Server;

/// A `GET` of `uri` on `admin`, with `token` as its bearer when given.
async fn read(admin: &Router, uri: &str, token: Option<&str>) -> (StatusCode, String) {
    let mut request = Request::get(uri);
    if let Some(token) = token {
        request = request.header(AUTHORIZATION, format!("Bearer {token}"));
    }
    let request = request.body(Body::empty()).expect("request");
    let response = admin.clone().oneshot(request).await.expect("response");
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), 1 << 22)
        .await
        .expect("body");
    (status, String::from_utf8(bytes.to_vec()).expect("utf-8"))
}

fn parsed(body: &str) -> Value {
    serde_json::from_str(body).expect("json")
}

#[tokio::test]
async fn a_request_without_a_verified_credential_is_the_anonymous_row() {
    let server = Server::start();
    let request = Request::get(format!(
        "/r4b/CodeSystem/$lookup?system=http://snomed.info/sct&code={}",
        ferroterm_testkit::snomed::sctid(ferroterm_testkit::snomed::item(
            ferroterm_testkit::snomed::CAT
        ))
    ))
    .body(Body::empty())
    .expect("request");
    let response = server.send(request).await;
    assert_eq!(response.status(), StatusCode::OK);
    let health = Request::get("/health")
        .body(Body::empty())
        .expect("request");
    server.send(health).await;

    let (status, body) = read(&server.admin_router(), "/usage", None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let usage = parsed(&body);
    assert_eq!(usage["hours"], 24);
    assert_eq!(usage["totals"]["requests"], 1, "health is not counted");
    let clients = usage["clients"].as_array().expect("clients");
    assert_eq!(clients.len(), 1);
    let anonymous = clients.first().expect("a row");
    assert_eq!(anonymous["kind"], "anonymous");
    assert_eq!(anonymous["client_id"], Value::Null);
    assert_eq!(anonymous["top_operation"], "lookup");
    assert_eq!(anonymous["versions"], serde_json::json!(["r4b"]));
    assert_eq!(usage["operations"][0]["operation"], "lookup");
    assert_eq!(usage["hourly"].as_array().expect("hours").len(), 24);
}

#[tokio::test]
async fn a_verified_client_is_counted_by_its_client_id_and_no_token_or_subject_reaches_the_answer()
{
    let key = SigningKey::generate("k1");
    let mock = issuer(&key).await;
    let server = Server::start_persisting_with_smart(&mock.uri(), None, None).await;
    let mut writer = claims(&mock.uri(), "system/CodeSystem.cud", 300);
    writer["sub"] = serde_json::json!("subject-who-never-appears");
    writer["client_id"] = serde_json::json!("acme-ehr");
    let token = key.sign(&writer);
    let response = put_colours(&server, Some(&token)).await;
    assert!(response.status().is_success(), "{}", response.status());

    let admin_token = key.sign(&claims(&mock.uri(), "__ferroterm.admin", 300));
    let (status, body) = read(
        &server.admin_router(),
        "/usage?hours=336",
        Some(&admin_token),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(!body.contains(&token), "the token never reaches the answer");
    assert!(!body.contains(&admin_token), "nor the reader's token");
    assert!(
        !body.contains("subject-who-never-appears"),
        "the subject never reaches the answer"
    );
    let usage = parsed(&body);
    assert_eq!(usage["hours"], 336);
    let client = usage["clients"]
        .as_array()
        .expect("clients")
        .iter()
        .find(|client| client["client_id"] == "acme-ehr")
        .expect("the writer is named by its client id");
    assert_eq!(client["kind"], "token");
    assert_eq!(client["requests"], 1);
    assert_eq!(client["top_operation"], "write");
    assert_eq!(
        client["scopes"],
        serde_json::json!(["system/CodeSystem.cud"])
    );
    assert!(client["last_call"].is_string());
}

#[tokio::test]
async fn the_read_needs_a_credential_with_the_admin_scope() {
    let key = SigningKey::generate("k1");
    let mock = issuer(&key).await;
    let server = Server::start_persisting_with_smart(&mock.uri(), None, None).await;
    let admin = server.admin_router();

    let request = Request::get("/usage").body(Body::empty()).expect("request");
    let response = admin.clone().oneshot(request).await.expect("response");
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    assert!(challenge(&response).starts_with("Bearer realm="));

    let writer = key.sign(&claims(&mock.uri(), "system/CodeSystem.cud", 300));
    let (status, _) = read(&admin, "/usage", Some(&writer)).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn a_window_outside_one_to_336_hours_or_another_parameter_is_refused() {
    let server = Server::start();
    let admin = server.admin_router();
    for query in [
        "hours=0",
        "hours=337",
        "hours=-1",
        "hours=day",
        "hours=",
        "days=7",
        "hours",
    ] {
        let (status, body) = read(&admin, &format!("/usage?{query}"), None).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{query}");
        assert!(body.contains("hours"), "{query}: {body}");
    }
    let (status, _) = read(&admin, "/usage?hours=1", None).await;
    assert_eq!(status, StatusCode::OK);
}
