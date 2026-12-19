// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The Overview page's usage, recent changes and waiting releases, over a
//! terminology server, its admin listener and a sync service that answer
//! invented figures, events and releases.

#![expect(
    clippy::disallowed_types,
    reason = "the listeners' answers and the page props are JSON on the wire"
)]

use serde_json::{Value, json};
use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

use crate::monitoring::{problem, reload_event, sections, usage};
use crate::provider::{console, page_props};
use crate::sync::releases;

/// A write to a stored code system.
fn write_event() -> Value {
    json!({
        "id": "0193e0a1-0000-7000-8000-000000000003", "recorded": "2026-12-19T09:30:00Z",
        "service": "ferroterm", "kind": "write", "action": "update", "outcome": "success",
        "status": 200, "actor": {"client_id": "ferroterm-console"}, "source": "fhir",
        "target": {"resource_type": "CodeSystem", "id": "shapes"},
        "delivery": {"state": "not_configured"}
    })
}

/// Mounts `GET {route}` answering `status` and `body` on `listener`.
async fn answer(listener: &MockServer, route: &str, status: u16, body: Value) {
    Mock::given(method("GET"))
        .and(path(route))
        .respond_with(ResponseTemplate::new(status).set_body_json(body))
        .mount(listener)
        .await;
}

/// The Overview's props over an admin listener that answers `usage_status`
/// and a sync service that answers `releases_status`.
async fn overview(usage_status: u16, releases_status: u16) -> Value {
    let server = MockServer::start().await;
    let (admin, sync) = (MockServer::start().await, MockServer::start().await);
    Mock::given(method("GET"))
        .and(path("/usage"))
        .and(query_param("hours", "24"))
        .respond_with(
            ResponseTemplate::new(usage_status).set_body_json(if usage_status == 200 {
                usage()
            } else {
                problem(usage_status)
            }),
        )
        .mount(&admin)
        .await;
    answer(
        &admin,
        "/audit",
        200,
        json!({ "events": [write_event(), reload_event()] }),
    )
    .await;
    let staged = if releases_status == 200 {
        releases()
    } else {
        problem(releases_status)
    };
    answer(&sync, "/releases", releases_status, staged).await;
    let state = console(None, &sections(&server, &admin, &sync)).await;
    page_props(&state, "/", &[]).await
}

#[tokio::test]
async fn the_overview_reads_the_day_s_calls_the_latest_writes_and_the_waiting_releases() {
    let props = overview(200, 200).await;
    assert_eq!(json!("ready"), props["today"]["state"], "{props}");
    assert_eq!(json!(40), props["today"]["value"]["requests"]);
    assert_eq!(
        json!({"operation": "lookup", "answered": 36, "refused": 3, "failed": 1}),
        props["today"]["value"]["operations"][0]
    );
    let changes = &props["changes"]["value"];
    assert_eq!(
        1,
        changes.as_array().map_or(0, Vec::len),
        "the reload is no change: {props}"
    );
    assert_eq!(json!("shapes"), changes[0]["target"]["id"]);
    assert_eq!(json!(1), changes[0]["count"]);
    assert_eq!(
        json!("https://terminology.example/CodeSystem/shapes"),
        props["releases"]["value"]["staged"][0]["canonical"]
    );
    assert_eq!(json!(2), props["releases"]["value"]["served"]);
}

#[tokio::test]
async fn a_usage_read_the_listener_refuses_is_that_part_s_failure_beside_the_others() {
    let props = overview(503, 200).await;
    assert_eq!(json!("failed"), props["today"]["state"], "{props}");
    assert_eq!(json!("ready"), props["changes"]["state"]);
    assert_eq!(json!("ready"), props["releases"]["state"]);
}

#[tokio::test]
async fn a_releases_read_the_sync_service_refuses_is_a_failure_never_an_empty_list() {
    let props = overview(200, 503).await;
    assert_eq!(json!("failed"), props["releases"]["state"], "{props}");
    assert_eq!(json!("ready"), props["today"]["state"]);
}
