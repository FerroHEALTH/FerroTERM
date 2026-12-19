// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The Settings page: the sync service's runtime settings read and changed
//! through the console, and the console's own sign-in shown with where each
//! value came from and no secret.

#![expect(
    clippy::disallowed_types,
    reason = "the service's answers and the page props are JSON on the wire"
)]

use http::{Method, StatusCode};
use serde_json::{Value, json};
use wiremock::matchers::{body_json, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use crate::concept_maps::visit;
use crate::concepts::server_section;
use crate::provider::{console, location, page_props, send};
use crate::sync::{problem, signed_in_over};

/// The scopes that let a reader change the sync settings.
const SYNCER: &[&str] = &["openid", "__ferroterm.sync"];

/// The settings that point the console at `server` and `sync`.
fn sections(server: &MockServer, sync: &MockServer) -> String {
    format!(
        "{}[ferroterm.sync]\nurl = \"{}/\"\n",
        server_section(server),
        sync.uri()
    )
}

/// The sync service's answer to `GET /settings`.
fn answer() -> Value {
    json!({
        "activation": "auto",
        "schedule": { "every": null, "at": "02:00" },
        "timezone": "Europe/Amsterdam",
        "retention": 2,
        "webhook": { "url": "https://hooks.example.org" },
        "subscriptions": {
            "nts": { "systems": ["http://snomed.info/sct/11000146104"], "categories": ["SCT_RF2_SNAPSHOT"] }
        },
        "sources": { "activation": "runtime", "timezone": "file", "schedule.at": "default" }
    })
}

#[tokio::test]
async fn the_synchronisation_tab_shows_each_value_with_its_source() {
    let (server, sync) = (MockServer::start().await, MockServer::start().await);
    Mock::given(method("GET"))
        .and(path("/settings"))
        .respond_with(ResponseTemplate::new(200).set_body_json(answer()))
        .expect(1)
        .mount(&sync)
        .await;
    let state = console(None, &sections(&server, &sync)).await;
    let props = page_props(&state, "/settings", &[]).await;
    assert_eq!(json!("sync"), props["tab"]);
    assert_eq!(json!("ready"), props["sync"]["state"], "{props}");
    let settings = &props["sync"]["value"];
    assert_eq!(json!("file"), settings["sources"]["timezone"]);
    assert_eq!(json!("runtime"), settings["sources"]["activation"]);
    assert_eq!(
        json!("https://hooks.example.org"),
        settings["webhook"]["url"]
    );
}

#[tokio::test]
async fn a_settings_read_the_service_refuses_is_the_tab_s_failure() {
    let (server, sync) = (MockServer::start().await, MockServer::start().await);
    Mock::given(method("GET"))
        .and(path("/settings"))
        .respond_with(ResponseTemplate::new(503).set_body_json(problem("unavailable", 503)))
        .mount(&sync)
        .await;
    let state = console(None, &sections(&server, &sync)).await;
    let props = page_props(&state, "/settings?tab=sync", &[]).await;
    assert_eq!(json!("failed"), props["sync"]["state"], "{props}");
}

#[tokio::test]
async fn the_sign_in_tab_reads_no_sync_setting_and_shows_no_secret() {
    let (server, sync) = (MockServer::start().await, MockServer::start().await);
    Mock::given(method("GET"))
        .and(path("/settings"))
        .respond_with(ResponseTemplate::new(200).set_body_json(answer()))
        .expect(0)
        .mount(&sync)
        .await;
    let (state, session, provider) = signed_in_over(&sections(&server, &sync), SYNCER).await;
    let props = page_props(&state, "/settings?tab=sign-in", &[session]).await;
    assert_eq!(Value::Null, props["sync"]);
    let facts = &props["signIn"]["facts"];
    assert_eq!(json!("oidc.issuer"), facts[0]["key"]);
    assert_eq!(json!(provider.issuer()), facts[0]["value"]);
    assert_eq!(json!("oidc.scopes"), facts[2]["key"]);
    assert_eq!(json!("openid __ferroterm.sync"), facts[2]["value"]);
    assert_eq!(
        Value::Null,
        props["signIn"]["secret"],
        "the invented client has no secret"
    );
}

#[tokio::test]
async fn a_change_goes_to_the_service_as_a_merge_patch_and_back_to_the_tab() {
    let (server, sync) = (MockServer::start().await, MockServer::start().await);
    Mock::given(method("PATCH"))
        .and(path("/settings"))
        .and(header("content-type", "application/merge-patch+json"))
        .and(body_json(
            json!({ "activation": "manual", "schedule": { "every": null } }),
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(answer()))
        .expect(1)
        .mount(&sync)
        .await;
    let (state, session, _provider) = signed_in_over(&sections(&server, &sync), SYNCER).await;
    let change = json!({ "activation": "manual", "cleared": "every" });
    let answer = send(
        &state,
        visit(Method::PUT, "/settings", "/settings", &change, &[session]),
    )
    .await;
    assert!(answer.status().is_redirection(), "{}", answer.status());
    assert_eq!("/settings", location(&answer));
}

#[tokio::test]
async fn a_change_to_a_value_the_deployment_fixes_goes_back_with_the_refusal() {
    let (server, sync) = (MockServer::start().await, MockServer::start().await);
    Mock::given(method("PATCH"))
        .and(path("/settings"))
        .respond_with(ResponseTemplate::new(409).set_body_json(problem("setting-fixed", 409)))
        .expect(1)
        .mount(&sync)
        .await;
    let (state, session, _provider) = signed_in_over(&sections(&server, &sync), SYNCER).await;
    let change = json!({ "timezone": "Europe/London" });
    let answer = send(
        &state,
        visit(Method::PUT, "/settings", "/settings", &change, &[session]),
    )
    .await;
    answer.assert_session_where("errors", |errors: Value| {
        errors == json!({ "default": { "settings": ["setting-fixed"] } })
    });
}

#[tokio::test]
async fn a_reader_whose_token_carries_no_sync_scope_may_not_change_a_setting() {
    let (server, sync) = (MockServer::start().await, MockServer::start().await);
    Mock::given(method("PATCH"))
        .and(path("/settings"))
        .respond_with(ResponseTemplate::new(200))
        .expect(0)
        .mount(&sync)
        .await;
    let (state, session, _provider) = signed_in_over(&sections(&server, &sync), &["openid"]).await;
    let change = json!({ "activation": "manual" });
    let answer = send(
        &state,
        visit(Method::PUT, "/settings", "/settings", &change, &[session]),
    )
    .await;
    assert_eq!(StatusCode::FORBIDDEN, answer.status());
}
