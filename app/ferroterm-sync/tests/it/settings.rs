// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The runtime settings on the admin listener: `GET /settings` and a JSON
//! Merge Patch (RFC 7396) through `PATCH /settings`, with every refusal.
//!
//! No FHIR specification governs these routes: our own design (#1894).

#![expect(
    clippy::disallowed_types,
    reason = "the tests' fixtures and wire assertions are JSON"
)]

use std::collections::BTreeMap;
use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use ferroterm_sync::config::Config;
use ferroterm_sync::run::Service;
use serde_json::Value;
use tower::ServiceExt as _;

use crate::support::{Entry, Harness, TestClock};

/// One request, answered as JSON.
async fn json(router: &Router, request: Request<Body>) -> (StatusCode, Value) {
    let response = router
        .clone()
        .oneshot(request)
        .await
        .expect("the listener answers");
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), 1 << 20)
        .await
        .expect("the body");
    let body = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).expect("JSON")
    };
    (status, body)
}

/// `GET /settings`.
fn read() -> Request<Body> {
    Request::get("/settings")
        .body(Body::empty())
        .expect("a request")
}

/// `PATCH /settings` with `body` as a merge patch.
fn change(body: &str) -> Request<Body> {
    Request::patch("/settings")
        .header("content-type", "application/merge-patch+json")
        .body(Body::from(body.to_owned()))
        .expect("a request")
}

/// The service of `harness` reading its source at 03:00.
fn service(harness: &Harness) -> Arc<Service> {
    harness.service(
        vec![harness.source()],
        TestClock::new("2026-10-01T03:00:00Z", 0),
    )
}

/// The problem type slug of a problem document.
fn slug(problem: &Value) -> &str {
    problem["type"]
        .as_str()
        .and_then(|uri| uri.rsplit('#').next())
        .unwrap_or_default()
}

#[tokio::test]
async fn the_settings_answer_each_value_with_its_source() {
    let harness = Harness::new().await;
    let router = ferroterm_sync::admin::router(service(&harness));
    let (status, settings) = json(&router, read()).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(settings["activation"], "auto");
    assert_eq!(settings["retention"], 2);
    assert_eq!(settings["timezone"], "UTC");
    assert_eq!(settings["schedule"]["every"], Value::Null);
    assert!(
        settings["webhook"]["url"]
            .as_str()
            .is_some_and(|url| url.starts_with("http://127.0.0.1:")),
        "the harness webhook is answered by its origin: {settings}"
    );
    assert!(
        settings["subscriptions"]["reference"]["categories"]
            .as_array()
            .is_some_and(|terms| terms.iter().any(|term| term == "SCT_RF2_SNAPSHOT")),
        "the source's subscription is answered by its name: {settings}"
    );
    for key in [
        "activation",
        "schedule.every",
        "schedule.at",
        "timezone",
        "retention",
        "webhook.url",
        "subscriptions.reference.systems",
        "subscriptions.reference.categories",
    ] {
        assert_eq!(settings["sources"][key], "default", "{key}: {settings}");
    }
}

#[tokio::test]
async fn a_change_applies_at_once_and_survives_a_restart() {
    let harness = Harness::new().await;
    let router = ferroterm_sync::admin::router(service(&harness));
    let (status, changed) = json(
        &router,
        change(r#"{"activation": "manual", "retention": 5, "schedule": {"every": "12h"}}"#),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{changed}");
    assert_eq!(changed["activation"], "manual");
    assert_eq!(changed["retention"], 5);
    assert_eq!(changed["schedule"]["every"], "12h");
    assert_eq!(changed["sources"]["retention"], "runtime");
    assert_eq!(changed["sources"]["timezone"], "default");

    let (_, read_back) = json(&router, read()).await;
    assert_eq!(
        read_back, changed,
        "GET /settings answers what the change left"
    );

    let restarted = service(&harness);
    assert_eq!(
        serde_json::to_value(restarted.settings()).expect("JSON"),
        changed,
        "a restart keeps the operator's values"
    );
}

#[tokio::test]
async fn a_schedule_set_at_runtime_plans_the_next_run_without_a_restart() {
    let harness = Harness::new().await;
    let service = service(&harness);
    assert_eq!(
        service.next_due().await.expect("computable"),
        None,
        "with no schedule, no run is due"
    );
    let router = ferroterm_sync::admin::router(Arc::clone(&service));
    let (status, _) = json(&router, change(r#"{"schedule": {"at": "04:30"}}"#)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        service.next_due().await.expect("computable"),
        Some("2026-10-01T04:30:00Z".parse().expect("a timestamp")),
        "the daily time is in force for the next wait"
    );
    let (status, _) = json(&router, change(r#"{"schedule": null}"#)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        service.next_due().await.expect("computable"),
        None,
        "null removes the operator's schedule"
    );
}

#[tokio::test]
async fn a_subscription_changed_at_runtime_decides_the_next_run() {
    let harness = Harness::new().await;
    harness
        .publish(&[Entry::rf2(
            "11000146104",
            "20260930",
            "2026-09-30T09:00:00Z",
        )])
        .await;
    harness.reloads_with(200).await;
    harness.accepts_webhooks().await;
    let router = ferroterm_sync::admin::router(service(&harness));
    let (status, changed) = json(
        &router,
        change(r#"{"subscriptions": {"reference": {"categories": ["FHIR_ValueSet"]}}}"#),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{changed}");
    assert_eq!(
        changed["sources"]["subscriptions.reference.categories"],
        "runtime"
    );
    let (status, summary) = json(
        &router,
        Request::post("/run")
            .body(Body::empty())
            .expect("a request"),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        summary["entries_taken"], 0,
        "the snapshot is no longer subscribed: {summary}"
    );
}

#[tokio::test]
async fn a_key_the_deployment_sets_is_answered_from_it_and_refused_a_change() {
    let mut harness = Harness::new().await;
    harness.provenance = ferroterm_sync::config::loader()
        .expect("the loader")
        .load_sources::<Config>(Some("retention = 2\n"), None, &BTreeMap::new())
        .expect("the file loads")
        .into_parts()
        .1;
    let router = ferroterm_sync::admin::router(service(&harness));
    let (_, settings) = json(&router, read()).await;
    assert_eq!(settings["sources"]["retention"], "file");
    let (status, problem) = json(&router, change(r#"{"retention": 7}"#)).await;
    assert_eq!(status, StatusCode::CONFLICT, "{problem}");
    assert_eq!(slug(&problem), "setting-fixed");
    let (_, after) = json(&router, read()).await;
    assert_eq!(after, settings, "a refused change changes nothing");
}

#[tokio::test]
async fn a_change_that_is_no_merge_patch_is_refused() {
    let harness = Harness::new().await;
    let router = ferroterm_sync::admin::router(service(&harness));
    let plain = Request::patch("/settings")
        .header("content-type", "application/json")
        .body(Body::from(r#"{"retention": 3}"#))
        .expect("a request");
    let (status, problem) = json(&router, plain).await;
    assert_eq!(status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
    assert_eq!(slug(&problem), "settings-media-type");
    for body in [
        "not json",
        r#"{"listen": "0.0.0.0:1"}"#,
        r#"{"sources": {}}"#,
        r#"{"retention": "many"}"#,
    ] {
        let (status, problem) = json(&router, change(body)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
        assert_eq!(slug(&problem), "settings-malformed", "{body}");
    }
}

#[tokio::test]
async fn a_change_past_the_settings_limit_is_refused_unread() {
    let harness = Harness::new().await;
    let router = ferroterm_sync::admin::router(service(&harness));
    let (_, before) = json(&router, read()).await;
    let padded = format!(
        r#"{{"retention": 3, "timezone": "{}"}}"#,
        "x".repeat(64 * 1024)
    );
    let (status, problem) = json(&router, change(&padded)).await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE, "{problem}");
    assert_eq!(slug(&problem), "settings-too-large");
    let (_, after) = json(&router, read()).await;
    assert_eq!(after, before, "a refused change changes nothing");
    let (status, changed) = json(&router, change(r#"{"retention": 3}"#)).await;
    assert_eq!(
        status,
        StatusCode::OK,
        "a change under the limit reads: {changed}"
    );
}

#[tokio::test]
async fn a_change_leaving_settings_the_service_cannot_run_under_is_refused() {
    let harness = Harness::new().await;
    let router = ferroterm_sync::admin::router(service(&harness));
    let (_, before) = json(&router, read()).await;
    for body in [
        r#"{"schedule": {"at": "25:99"}}"#,
        r#"{"timezone": "Mars/Olympus"}"#,
        r#"{"webhook": {"url": "http://hooks.example.org/s3cret?token=t"}}"#,
        r#"{"subscriptions": {"mlds": {"systems": []}}}"#,
        r#"{"subscriptions": {"reference": {"categories": ["SCT_RF2_SOMETHING"]}}}"#,
    ] {
        let (status, problem) = json(&router, change(body)).await;
        assert_eq!(
            status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{body}: {problem}"
        );
        assert_eq!(slug(&problem), "settings-invalid", "{body}");
        let text = problem.to_string();
        assert!(
            !text.contains("s3cret") && !text.contains("token"),
            "a refusal never repeats the path or the query of a URL: {text}"
        );
    }
    let (_, after) = json(&router, read()).await;
    assert_eq!(after, before, "a refused change changes nothing");
}

#[tokio::test]
async fn the_webhook_url_is_answered_by_its_origin_alone() {
    let harness = Harness::new().await;
    let router = ferroterm_sync::admin::router(service(&harness));
    let (status, changed) = json(
        &router,
        change(r#"{"webhook": {"url": "https://user:pw@hooks.example.org/s3cret?token=t"}}"#),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{changed}");
    assert_eq!(changed["webhook"]["url"], "https://hooks.example.org");
    let text = changed.to_string();
    for piece in ["pw", "s3cret", "token"] {
        assert!(!text.contains(piece), "{piece} is answered: {text}");
    }
}

#[tokio::test]
async fn a_settings_file_that_cannot_be_written_changes_nothing() {
    use std::os::unix::fs::PermissionsExt as _;
    let harness = Harness::new().await;
    let router = ferroterm_sync::admin::router(service(&harness));
    let (_, before) = json(&router, read()).await;
    let state = harness.config.state.clone();
    std::fs::set_permissions(&state, std::fs::Permissions::from_mode(0o555))
        .expect("the state directory is read-only");
    let (status, problem) = json(&router, change(r#"{"retention": 9}"#)).await;
    std::fs::set_permissions(&state, std::fs::Permissions::from_mode(0o755))
        .expect("the state directory is writable again");
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR, "{problem}");
    assert_eq!(slug(&problem), "settings-unwritable");
    let (_, after) = json(&router, read()).await;
    assert_eq!(after, before, "nothing changed");
}

#[tokio::test]
async fn every_change_is_on_the_audit_trail_with_its_outcome() {
    let harness = Harness::new().await;
    let router = ferroterm_sync::admin::router(service(&harness));
    let (status, _) = json(&router, change(r#"{"retention": 3}"#)).await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = json(&router, change(r#"{"schedule": {"at": "noon"}}"#)).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let (_, trail) = json(
        &router,
        Request::get("/audit")
            .body(Body::empty())
            .expect("a request"),
    )
    .await;
    let events = trail["events"].as_array().expect("events");
    let settings: Vec<&Value> = events
        .iter()
        .filter(|event| event["kind"] == "settings")
        .collect();
    assert_eq!(settings.len(), 2, "{trail}");
    assert!(
        settings
            .iter()
            .any(|event| event["outcome"] == "success" && event["status"] == 200)
    );
    assert!(
        settings
            .iter()
            .any(|event| event["outcome"] == "refused" && event["status"] == 422)
    );
    assert!(settings.iter().all(|event| event["action"] == "update"));
}
