// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The server page, the API usage, a client's page, the audit trail and an
//! event's page, over a terminology server, its admin listener and a sync
//! service that answer invented figures and events.

#![expect(
    clippy::disallowed_types,
    reason = "the listeners' answers and the page props are JSON on the wire"
)]

use http::StatusCode;
use http::header::CONTENT_DISPOSITION;
use serde_json::{Value, json};
use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

use crate::concepts::server_section;
use crate::provider::{console, get, location, page_props, send};
use crate::sync::{signed_in_over, visit};

/// The scopes that let a reader reload the served set.
const ADMIN: &[&str] = &["openid", "__ferroterm.admin"];

/// The id of the invented reload event.
const RELOAD_EVENT: &str = "0193e0a1-0000-7000-8000-000000000001";

/// The settings that point the console at `server`, `admin` and `sync`.
pub(crate) fn sections(server: &MockServer, admin: &MockServer, sync: &MockServer) -> String {
    format!(
        "{}[ferroterm.sync]\nurl = \"{}/\"\n[ferroterm.admin]\nurl = \"{}/\"\n",
        server_section(server),
        sync.uri(),
        admin.uri()
    )
}

/// The admin listener's answer to `GET /usage`: one token client and the
/// anonymous row.
pub(crate) fn usage() -> Value {
    json!({
        "from": "2026-12-12T10:00:00Z", "to": "2026-12-19T10:00:00Z", "hours": 168,
        "totals": {"requests": 40, "refused": 3, "failed": 1, "p95_ms": 7},
        "operations": [{"operation": "lookup", "requests": 40, "refused": 3, "failed": 1, "p95_ms": 7}],
        "clients": [
            {"kind": "token", "client_id": "ward-app", "requests": 30, "refused": 3, "failed": 0,
             "p95_ms": 5, "top_operation": "lookup", "first_seen": "2026-12-12T10:04:00Z",
             "last_call": "2026-12-19T09:58:00Z", "versions": ["r4"], "scopes": ["system/*.rs"],
             "operations": [{"operation": "lookup", "requests": 30, "refused": 3, "failed": 0, "p95_ms": 5}]},
            {"kind": "anonymous", "requests": 10, "refused": 0, "failed": 1, "p95_ms": 7,
             "top_operation": "lookup", "versions": [], "scopes": [], "operations": []}
        ],
        "hourly": [{"start": "2026-12-19T09:00:00Z", "requests": 40, "refused": 3, "failed": 1,
                    "operations": {"lookup": 40}}]
    })
}

/// The server's reload event.
pub(crate) fn reload_event() -> Value {
    json!({
        "id": RELOAD_EVENT, "recorded": "2026-12-19T08:00:00Z", "service": "ferroterm",
        "kind": "reload", "action": "execute", "outcome": "success", "status": 200,
        "actor": {"client_id": "ferroterm-console"}, "source": "admin", "target": {},
        "request_id": "req-1", "delivery": {"state": "sent", "at": "2026-12-19T08:00:01Z"}
    })
}

/// The sync service's run event.
fn run_event() -> Value {
    json!({
        "id": "0193e0a1-0000-7000-8000-000000000002", "recorded": "2026-12-19T09:00:00Z",
        "service": "ferroterm-sync", "kind": "sync_run", "action": "execute", "outcome": "failed",
        "actor": {}, "source": "schedule", "target": {"run": "20261219T090000Z"},
        "delivery": {"state": "not_configured"}
    })
}

/// A problem document of `status`.
pub(crate) fn problem(status: u16) -> Value {
    json!({ "type": "about:blank", "title": "refused", "status": status })
}

/// A listener that answers `GET {route}` with `status` and `body`.
async fn answering(route: &str, status: u16, body: Value) -> MockServer {
    let listener = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(route))
        .respond_with(ResponseTemplate::new(status).set_body_json(body))
        .mount(&listener)
        .await;
    listener
}

#[tokio::test]
async fn the_usage_page_draws_the_clients_of_the_window() {
    let (server, sync) = (MockServer::start().await, MockServer::start().await);
    let admin = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/usage"))
        .and(query_param("hours", "168"))
        .respond_with(ResponseTemplate::new(200).set_body_json(usage()))
        .expect(1)
        .mount(&admin)
        .await;
    let state = console(None, &sections(&server, &admin, &sync)).await;
    let props = page_props(&state, "/usage", &[]).await;
    assert_eq!(json!("ready"), props["usage"]["state"], "{props}");
    let view = &props["usage"]["value"];
    assert_eq!(json!(2), view["seen"]);
    assert_eq!(json!(1), view["tokens"]);
    assert_eq!(json!("ward-app"), view["clients"]["rows"][0]["key"]["id"]);
    assert_eq!(json!(36), view["hourly"][0]["answered"]);
    assert_eq!(json!(168), props["hours"]);
}

#[tokio::test]
async fn a_window_the_page_does_not_offer_reads_seven_days() {
    let (server, sync) = (MockServer::start().await, MockServer::start().await);
    let admin = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/usage"))
        .and(query_param("hours", "168"))
        .respond_with(ResponseTemplate::new(200).set_body_json(usage()))
        .expect(1)
        .mount(&admin)
        .await;
    let state = console(None, &sections(&server, &admin, &sync)).await;
    let props = page_props(&state, "/usage?hours=5000", &[]).await;
    assert_eq!(json!(168), props["hours"], "{props}");
}

#[tokio::test]
async fn a_usage_read_the_listener_refuses_is_the_page_s_failure_never_an_empty_list() {
    let (server, sync) = (MockServer::start().await, MockServer::start().await);
    let admin = answering("/usage", 403, problem(403)).await;
    let state = console(None, &sections(&server, &admin, &sync)).await;
    let props = page_props(&state, "/usage", &[]).await;
    assert_eq!(json!("failed"), props["usage"]["state"], "{props}");
    assert_eq!(json!(403), props["usage"]["failure"]["status"]);
    let props = page_props(&state, "/usage/client?id=ward-app", &[]).await;
    assert_eq!(json!("failed"), props["client"]["state"], "{props}");
}

#[tokio::test]
async fn a_console_with_no_admin_listener_draws_the_usage_as_a_failure() {
    let (server, sync) = (MockServer::start().await, MockServer::start().await);
    let state = console(
        None,
        &format!(
            "{}[ferroterm.sync]\nurl = \"{}/\"\n",
            server_section(&server),
            sync.uri()
        ),
    )
    .await;
    let props = page_props(&state, "/usage", &[]).await;
    assert_eq!(json!("failed"), props["usage"]["state"], "{props}");
    assert_eq!(json!("unreachable"), props["usage"]["failure"]["kind"]);
}

#[tokio::test]
async fn a_client_s_page_finds_its_row_by_id_or_kind() {
    let (server, sync) = (MockServer::start().await, MockServer::start().await);
    let admin = answering("/usage", 200, usage()).await;
    let state = console(None, &sections(&server, &admin, &sync)).await;
    let props = page_props(&state, "/usage/client?id=ward-app&hours=168", &[]).await;
    let client = &props["client"]["value"];
    assert_eq!(json!(30), client["client"]["requests"], "{props}");
    assert_eq!(json!("lookup"), client["operations"][0]["operation"]);
    assert_eq!(json!("ward-app"), props["named"]["id"]);
    let props = page_props(&state, "/usage/client?kind=anonymous", &[]).await;
    assert_eq!(
        json!(10),
        props["client"]["value"]["client"]["requests"],
        "{props}"
    );
    let props = page_props(&state, "/usage/client?id=gone", &[]).await;
    assert_eq!(json!("ready"), props["client"]["state"], "{props}");
    assert_eq!(Value::Null, props["client"]["value"]);
}

#[tokio::test]
async fn the_audit_trail_merges_both_services_newest_first() {
    let server = MockServer::start().await;
    let admin = answering("/audit", 200, json!({ "events": [reload_event()] })).await;
    let sync = answering("/audit", 200, json!({ "events": [run_event()] })).await;
    let state = console(None, &sections(&server, &admin, &sync)).await;
    let props = page_props(&state, "/audit", &[]).await;
    let rows = &props["events"]["rows"];
    assert_eq!(json!("ferroterm-sync"), rows[0]["service"], "{props}");
    assert_eq!(json!(RELOAD_EVENT), rows[1]["id"]);
    assert_eq!(json!([]), props["unread"]);
    let props = page_props(&state, "/audit?outcome=success&service=ferroterm", &[]).await;
    assert_eq!(json!(1), props["events"]["page"]["total"], "{props}");
}

#[tokio::test]
async fn a_trail_that_cannot_be_read_is_its_service_s_failure_beside_the_other_s_events() {
    let server = MockServer::start().await;
    let admin = answering("/audit", 200, json!({ "events": [reload_event()] })).await;
    let sync = answering("/audit", 503, problem(503)).await;
    let state = console(None, &sections(&server, &admin, &sync)).await;
    let props = page_props(&state, "/audit", &[]).await;
    assert_eq!(json!(1), props["events"]["page"]["total"], "{props}");
    assert_eq!(json!("ferroterm-sync"), props["unread"][0]["service"]);
    assert_eq!(json!(503), props["unread"][0]["failure"]["status"]);
}

#[tokio::test]
async fn an_event_s_page_shows_the_event_and_its_document() {
    let (server, sync) = (MockServer::start().await, MockServer::start().await);
    let admin = answering(&format!("/audit/{RELOAD_EVENT}"), 200, reload_event()).await;
    let state = console(None, &sections(&server, &admin, &sync)).await;
    let props = page_props(
        &state,
        &format!("/audit/event?service=ferroterm&id={RELOAD_EVENT}"),
        &[],
    )
    .await;
    assert_eq!(json!("ready"), props["event"]["state"], "{props}");
    assert_eq!(json!("reload"), props["event"]["value"]["kind"]);
    assert_eq!(
        json!({"state": "sent", "at": "2026-12-19T08:00:01Z"}),
        props["event"]["value"]["delivery"]
    );
    let document: Value =
        serde_json::from_str(props["json"].as_str().expect("the document")).expect("JSON");
    assert_eq!(reload_event(), document);
}

#[tokio::test]
async fn an_event_the_trail_no_longer_keeps_is_the_page_s_failure() {
    let (server, admin) = (MockServer::start().await, MockServer::start().await);
    let sync = answering("/audit/gone", 404, problem(404)).await;
    let state = console(None, &sections(&server, &admin, &sync)).await;
    let props = page_props(&state, "/audit/event?service=ferroterm-sync&id=gone", &[]).await;
    assert_eq!(json!("failed"), props["event"]["state"], "{props}");
    assert_eq!(json!(404), props["event"]["failure"]["status"]);
    assert_eq!(Value::Null, props["json"]);
}

#[tokio::test]
async fn an_event_downloads_as_the_service_recorded_it() {
    let (server, sync) = (MockServer::start().await, MockServer::start().await);
    let admin = answering(&format!("/audit/{RELOAD_EVENT}"), 200, reload_event()).await;
    let state = console(None, &sections(&server, &admin, &sync)).await;
    let answer = send(
        &state,
        get(
            &format!("/audit/event/record?service=ferroterm&id={RELOAD_EVENT}"),
            &[],
        ),
    )
    .await;
    assert_eq!(StatusCode::OK, answer.status());
    let disposition = answer
        .headers()
        .get(CONTENT_DISPOSITION)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_owned();
    assert!(
        disposition.contains(&format!("{RELOAD_EVENT}.json")),
        "{disposition}"
    );
    let document: Value = serde_json::from_str(&answer.text()).expect("JSON");
    assert_eq!(reload_event(), document);
}

#[tokio::test]
async fn the_server_page_draws_each_root_on_its_own() {
    let server = answering(
        "/r4/metadata",
        200,
        json!({
            "resourceType": "CapabilityStatement", "status": "active", "date": "2026-12-19",
            "kind": "instance", "fhirVersion": "4.0.1", "format": ["json"],
            "software": {"name": "FerroTERM", "version": "0.7.0"}
        }),
    )
    .await;
    Mock::given(method("GET"))
        .and(path("/health"))
        .respond_with(ResponseTemplate::new(200))
        .mount(&server)
        .await;
    let admin = MockServer::start().await;
    let sync = answering("/releases", 200, json!({ "served": [], "staged": [] })).await;
    let state = console(None, &sections(&server, &admin, &sync)).await;
    let props = page_props(&state, "/server", &[]).await;
    let roots = &props["roots"];
    assert_eq!(json!("R4"), roots[0]["version"], "{props}");
    assert_eq!(json!("ready"), roots[0]["facts"]["state"]);
    assert_eq!(json!("4.0.1"), roots[0]["facts"]["value"]["fhirVersion"]);
    assert_eq!(
        json!("FerroTERM 0.7.0"),
        roots[0]["facts"]["value"]["software"]
    );
    assert_eq!(json!("failed"), roots[1]["facts"]["state"]);
    assert_eq!(json!(404), roots[1]["facts"]["failure"]["status"]);
    assert_eq!(json!(200), props["health"]);
    assert_eq!(
        json!({"served": 0, "staged": 0}),
        props["releases"]["value"]
    );
}

#[tokio::test]
async fn a_reload_goes_back_to_the_server_page_with_its_notice() {
    let (server, sync) = (MockServer::start().await, MockServer::start().await);
    let admin = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/reload"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "loaded": 2 })))
        .expect(1)
        .mount(&admin)
        .await;
    let (state, session, _provider) =
        signed_in_over(&sections(&server, &admin, &sync), ADMIN).await;
    let answer = send(
        &state,
        visit("/server/reload", "/server", &json!({}), &[session]),
    )
    .await;
    assert!(answer.status().is_redirection(), "{}", answer.status());
    assert_eq!("/server", location(&answer));
}

#[tokio::test]
async fn a_reload_the_listener_refuses_goes_back_with_its_status() {
    let (server, sync) = (MockServer::start().await, MockServer::start().await);
    let admin = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/reload"))
        .respond_with(ResponseTemplate::new(503).set_body_json(problem(503)))
        .expect(1)
        .mount(&admin)
        .await;
    let (state, session, _provider) =
        signed_in_over(&sections(&server, &admin, &sync), ADMIN).await;
    let answer = send(
        &state,
        visit("/server/reload", "/server", &json!({}), &[session]),
    )
    .await;
    answer.assert_session_where("errors", |errors: Value| {
        errors == json!({ "default": { "reload": ["503"] } })
    });
}

#[tokio::test]
async fn a_reader_whose_token_carries_no_admin_scope_may_not_reload() {
    let (server, sync) = (MockServer::start().await, MockServer::start().await);
    let admin = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/reload"))
        .respond_with(ResponseTemplate::new(200))
        .expect(0)
        .mount(&admin)
        .await;
    let (state, session, _provider) =
        signed_in_over(&sections(&server, &admin, &sync), &["openid"]).await;
    let answer = send(
        &state,
        visit("/server/reload", "/server", &json!({}), &[session]),
    )
    .await;
    assert_eq!(StatusCode::FORBIDDEN, answer.status());
}
