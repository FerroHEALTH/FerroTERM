// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The audit trail on the admin listener: every reload and write is an
//! event, listed by `GET /audit` and read by `GET /audit/{id}`.
//!
//! No specification governs the read: our own design (#1893). The events
//! are sent to an Audit Record Repository as IHE ITI-20 messages, which the
//! `ferroterm-audit` crate's own tests deliver to a listener.

#![expect(
    clippy::disallowed_types,
    reason = "the tests' wire assertions are JSON"
)]

use axum::Router;
use axum::body::Body;
use http::{Request, StatusCode};
use serde_json::Value;
use tower::ServiceExt;

use crate::fixture::Server;

/// One admin request, its status and its JSON body.
async fn admin(router: &Router, request: Request<Body>) -> (StatusCode, Value) {
    let response = router.clone().oneshot(request).await.expect("response");
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), 1 << 22)
        .await
        .expect("body");
    let body = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).expect("json")
    };
    (status, body)
}

fn get(uri: &str) -> Request<Body> {
    Request::get(uri).body(Body::empty()).expect("request")
}

#[tokio::test]
async fn a_reload_is_on_the_trail_and_read_back_by_id() {
    let server = Server::start();
    let router = server.admin_router();
    let reload = Request::post("/reload")
        .body(Body::empty())
        .expect("request");
    let (status, _) = admin(&router, reload).await;
    assert_eq!(status, StatusCode::OK);

    let (status, trail) = admin(&router, get("/audit")).await;
    assert_eq!(status, StatusCode::OK);
    let events = trail["events"].as_array().expect("events");
    assert_eq!(events.len(), 1, "{trail}");
    let event = events.first().expect("the reload");
    assert_eq!(event["kind"], "reload");
    assert_eq!(event["service"], "ferroterm");
    assert_eq!(event["source"], "admin");
    assert_eq!(event["outcome"], "success");
    assert_eq!(event["status"], 200);
    assert_eq!(event["delivery"]["state"], "not_configured");

    let id = event["id"].as_str().expect("an id");
    let (status, one) = admin(&router, get(&format!("/audit/{id}"))).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(one["id"], id);
}

#[tokio::test]
async fn an_event_the_trail_does_not_keep_is_a_problem() {
    let server = Server::start();
    let response = server
        .admin_router()
        .oneshot(get("/audit/no-such-event"))
        .await
        .expect("response");
    let (status, problem) = crate::fixture::problem(response).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(problem["status"], 404);
}

#[tokio::test]
async fn the_fhir_listener_never_serves_the_trail() {
    let server = Server::start();
    let response = server.send(get("/audit")).await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}
