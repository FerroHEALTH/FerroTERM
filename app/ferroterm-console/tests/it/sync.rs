// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The releases list, a release's page, the import, the stop, the sync runs
//! list and a run's page, over a terminology server and a sync service that
//! answer invented releases and runs.

use axum::body::Body;
use ferrohealth_session::config::oidc::OidcSection;
use http::header::{CONTENT_DISPOSITION, CONTENT_TYPE, COOKIE, REFERER};
use http::{Method, Request, StatusCode};
use serde_json::{Value, json};
use wiremock::matchers::{body_bytes, header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

use crate::concepts::server_section;
use crate::provider::{Provider, console, get, location, page_props, send};
use crate::sign_in::signed_in;

/// The scopes that let a reader import, stop, run and activate.
const SYNCER: &[&str] = &["openid", "__ferroterm.sync"];

/// The canonical of the invented code system the releases carry.
const FINDINGS: &str = "https://terminology.example/findings";

/// The id of the invented run that imports an archive.
const IMPORT_RUN: &str = "20261219T090000Z";

/// The id of the invented scheduled run.
const SCHEDULED_RUN: &str = "20261218T030000Z";

/// The SHA-256 the invented archive is said to carry.
const SHA256: &str = "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08";

/// The bytes of the invented archive.
const ARCHIVE: &[u8] = b"an invented release archive";

/// The problem document the sync service answers for a refusal of `kind`.
#[expect(
    clippy::disallowed_types,
    reason = "the service's answers are JSON on the wire"
)]
pub(crate) fn problem(kind: &str, status: u16) -> Value {
    json!({
        "type": format!("https://ferroterm.eu/docs/operate/problems.html#{kind}"),
        "title": "refused",
        "status": status,
    })
}

/// The service's summary of the import that is building its archive.
#[expect(
    clippy::disallowed_types,
    reason = "the service's answers are JSON on the wire"
)]
fn importing() -> Value {
    json!({
        "id": IMPORT_RUN,
        "trigger": "import",
        "started": "2026-12-19T09:00:00Z",
        "finished": "2026-12-19T09:00:00Z",
        "duration_ms": 0,
        "outcome": "running",
        "entries_taken": 0,
        "errors": [],
        "import": {
            "file": "findings-2026-12.zip",
            "lane": "rf2",
            "when": "stage",
            "sha256": SHA256,
            "bytes": 3_100_000_000_u64,
            "steps": ["upload", "verify", "build", "stage"],
            "step": "build",
            "release": null,
            "canonical": null,
            "version": null,
            "files": [],
            "build": { "stage": "index", "index": 3, "of": 4, "percent": 62 }
        }
    })
}

/// The service's summary of a finished scheduled run.
#[expect(
    clippy::disallowed_types,
    reason = "the service's answers are JSON on the wire"
)]
fn scheduled() -> Value {
    json!({
        "id": SCHEDULED_RUN,
        "trigger": "schedule",
        "started": "2026-12-18T03:00:00Z",
        "finished": "2026-12-18T03:11:00Z",
        "duration_ms": 660_000,
        "outcome": "ok",
        "entries_taken": 1,
        "errors": []
    })
}

/// The service's record of the finished scheduled run.
#[expect(
    clippy::disallowed_types,
    reason = "the service's answers are JSON on the wire"
)]
fn scheduled_record() -> Value {
    json!({
        "id": SCHEDULED_RUN,
        "trigger": "schedule",
        "started": "2026-12-18T03:00:00Z",
        "finished": "2026-12-18T03:11:00Z",
        "duration_ms": 660_000,
        "outcome": "ok",
        "sources": [{
            "source": "nts",
            "feed_url": "https://feed.example/atom",
            "entries_seen": 40,
            "fhir_api_url": null,
            "api_entries_seen": 0,
            "not_visible": [],
            "taken": [{
                "entry_id": "e1", "title": "Synthetic findings", "origin": "feed",
                "canonical": FINDINGS, "version": "2026-12", "category": "x", "lane": "rf2",
                "bytes": 612_000_000, "download_ms": 10, "build_ms": 20, "staged": null,
                "fixups": [], "outcome": "ok", "error": null
            }],
            "skipped": [],
            "not_subscribed": [],
            "errors": []
        }],
        "activation": {
            "mode": "auto", "activated": [], "staged": 0, "reloads": [],
            "rolled_back": false, "error": null
        },
        "retention": [],
        "revalidation": {
            "resources": 3, "checked_resources": [], "checked": 9,
            "findings": [{
                "resource": "CodeSystem/colours", "system": FINDINGS, "code": "NF-204",
                "kind": "inactive", "release": "2026-12"
            }],
            "statement": "3 resources read, 1 finding", "skipped": null
        },
        "bytes_used": 1,
        "bytes_staged": 0,
        "entries_taken": 1,
        "errors": []
    })
}

/// The service's listing: two served releases of one system and one staged
/// import.
#[expect(
    clippy::disallowed_types,
    reason = "the service's answers are JSON on the wire"
)]
pub(crate) fn releases() -> Value {
    json!({
        "served": [
            { "name": "findings-2026-12", "system": FINDINGS, "version": "2026-12",
              "release_date": "20261201", "bytes": 612_000_000 },
            { "name": "findings-2026-06", "system": FINDINGS, "version": "2026-06",
              "release_date": "20260601", "bytes": 598_000_000 }
        ],
        "staged": [
            { "source": "import", "lane": "resource",
              "canonical": "https://terminology.example/CodeSystem/shapes", "version": "1" }
        ]
    })
}

/// A sync service answering the listing, the runs and the scheduled run's
/// record.
async fn sync_service() -> MockServer {
    let sync = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/releases"))
        .respond_with(ResponseTemplate::new(200).set_body_json(releases()))
        .mount(&sync)
        .await;
    Mock::given(method("GET"))
        .and(path("/runs"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([importing(), scheduled()])))
        .mount(&sync)
        .await;
    Mock::given(method("GET"))
        .and(path(format!("/runs/{SCHEDULED_RUN}")))
        .respond_with(ResponseTemplate::new(200).set_body_json(scheduled_record()))
        .mount(&sync)
        .await;
    sync
}

/// The settings that point the console at `server` and at `sync`.
fn sections(server: &MockServer, sync: &MockServer) -> String {
    format!(
        "{}[ferroterm.sync]\nurl = \"{}/\"\n",
        server_section(server),
        sync.uri()
    )
}

/// The console reading `server` and `sync`, for a visitor.
async fn reading(server: &MockServer, sync: &MockServer) -> app::state::ConsoleState {
    console(None, &sections(server, sync)).await
}

/// The console reading `server` and `sync`, signed in at a fresh provider
/// with `scopes`.
async fn signed_in_as(
    server: &MockServer,
    sync: &MockServer,
    scopes: &[&str],
) -> (app::state::ConsoleState, String, Provider) {
    signed_in_over(&sections(server, sync), scopes).await
}

/// The console under `settings`, signed in at a fresh provider with
/// `scopes`.
pub(crate) async fn signed_in_over(
    settings: &str,
    scopes: &[&str],
) -> (app::state::ConsoleState, String, Provider) {
    let provider = Provider::start().await;
    let oidc = OidcSection {
        scopes: scopes.iter().map(|scope| (*scope).to_owned()).collect(),
        ..provider.oidc()
    };
    let state = console(Some(oidc), settings).await;
    let session = signed_in(&state, &provider).await;
    (state, session, provider)
}

/// A post of `body` as `content_type` the console's pages send as an
/// Inertia visit, from `referer`.
fn post(
    uri: &str,
    referer: &str,
    content_type: &str,
    body: Vec<u8>,
    cookies: &[String],
) -> Request<Body> {
    Request::builder()
        .method(Method::POST)
        .uri(uri)
        .header(CONTENT_TYPE, content_type)
        .header("sec-fetch-site", "same-origin")
        .header("x-inertia", "true")
        .header(REFERER, format!("https://console.example.org{referer}"))
        .header(COOKIE, cookies.join("; "))
        .body(Body::from(body))
        .expect("a request")
}

/// A JSON post of `body` from `referer`.
#[expect(
    clippy::disallowed_types,
    reason = "the bodies the page sends are JSON on the wire"
)]
pub(crate) fn visit(uri: &str, referer: &str, body: &Value, cookies: &[String]) -> Request<Body> {
    post(
        uri,
        referer,
        "application/json",
        body.to_string().into_bytes(),
        cookies,
    )
}

/// The boundary of the import sheet's multipart form.
const BOUNDARY: &str = "invented-boundary-7f3a";

/// The import sheet's multipart form: its fields and the archive.
fn import_form(sha256: &str) -> Vec<u8> {
    let mut body = Vec::new();
    for (name, value) in [("lane", "rf2"), ("when", "stage"), ("sha256", sha256)] {
        body.extend_from_slice(
            format!(
                "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n"
            )
            .as_bytes(),
        );
    }
    body.extend_from_slice(
        format!(
            "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"findings-2026-12.zip\"\r\nContent-Type: application/zip\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(ARCHIVE);
    body.extend_from_slice(format!("\r\n--{BOUNDARY}--\r\n").as_bytes());
    body
}

/// The import sheet's post of `form`.
fn import(form: Vec<u8>, cookies: &[String]) -> Request<Body> {
    post(
        "/releases",
        "/releases",
        &format!("multipart/form-data; boundary={BOUNDARY}"),
        form,
        cookies,
    )
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the service's answers are JSON on the wire"
)]
async fn the_releases_list_holds_the_served_and_the_staged_led_by_the_build() {
    let server = MockServer::start().await;
    let sync = sync_service().await;
    let state = reading(&server, &sync).await;
    let props = page_props(&state, "/releases", &[]).await;
    assert_eq!(json!("ready"), props["releases"]["state"], "{props}");
    assert_eq!(json!(3), props["releases"]["value"]["page"]["total"]);
    let building = &props["building"]["value"];
    assert_eq!(json!(IMPORT_RUN), building["id"], "{props}");
    assert_eq!(json!("now"), building["import"]["steps"][2]["state"]);
    assert_eq!(
        json!({ "stage": "index", "percent": 62 }),
        building["import"]["build"],
        "the stage and share the build reports"
    );
    let props = page_props(&state, "/releases?state=staged", &[]).await;
    let rows = &props["releases"]["value"]["rows"];
    assert_eq!(json!(1), props["releases"]["value"]["page"]["total"]);
    assert_eq!(json!("import"), rows[0]["source"]);
}

#[tokio::test]
async fn a_listing_the_service_refuses_is_the_list_s_failure_with_its_problem() {
    let server = MockServer::start().await;
    let sync = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/releases"))
        .respond_with(ResponseTemplate::new(500).set_body_json(problem("releases-unreadable", 500)))
        .mount(&sync)
        .await;
    let state = reading(&server, &sync).await;
    let props = page_props(&state, "/releases", &[]).await;
    assert_eq!(json!("failed"), props["releases"]["state"], "{props}");
    assert_eq!(json!(500), props["releases"]["failure"]["status"]);
    assert_eq!(
        json!("releases-unreadable"),
        props["releases"]["failure"]["problem"]
    );
}

#[tokio::test]
async fn an_unreachable_service_is_the_list_s_failure_never_an_empty_list() {
    let server = MockServer::start().await;
    let state = console(
        None,
        &format!(
            "{}[ferroterm.sync]\nurl = \"http://127.0.0.1:9/\"\n",
            server_section(&server)
        ),
    )
    .await;
    let props = page_props(&state, "/releases", &[]).await;
    assert_eq!(json!("failed"), props["releases"]["state"]);
    assert_eq!(json!("unreachable"), props["releases"]["failure"]["kind"]);
    let props = page_props(&state, "/sync-runs", &[]).await;
    assert_eq!(json!("failed"), props["runs"]["state"]);
}

#[tokio::test]
async fn a_release_s_page_counts_the_other_releases_of_its_system() {
    let server = MockServer::start().await;
    let sync = sync_service().await;
    let state = reading(&server, &sync).await;
    let props = page_props(&state, "/release?name=findings-2026-12", &[]).await;
    let release = &props["release"]["value"];
    assert_eq!(json!("ready"), props["release"]["state"], "{props}");
    assert_eq!(json!("2026-12"), release["version"]);
    assert_eq!(json!(612_000_000), release["bytes"]);
    assert_eq!(json!(1), release["others"]);
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the service's answers are JSON on the wire"
)]
async fn a_release_s_page_lists_the_files_its_import_read() {
    let server = MockServer::start().await;
    let sync = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/releases"))
        .respond_with(ResponseTemplate::new(200).set_body_json(releases()))
        .mount(&sync)
        .await;
    let mut imported = importing();
    imported["outcome"] = json!("ok");
    imported["import"]["step"] = json!("stage");
    imported["import"]["release"] = json!("findings-2026-12");
    imported["import"]["files"] = json!([
        { "path": "Snapshot/Terminology/sct2_Concept.txt", "rows": 104_882,
          "bytes": 4_200_000, "sha256": SHA256 }
    ]);
    Mock::given(method("GET"))
        .and(path("/runs"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([imported])))
        .mount(&sync)
        .await;
    let state = reading(&server, &sync).await;
    let props = page_props(&state, "/release?name=findings-2026-12", &[]).await;
    assert_eq!(
        json!([{ "path": "Snapshot/Terminology/sct2_Concept.txt", "rows": 104_882, "sha256": SHA256 }]),
        props["release"]["value"]["imported"]["import"]["files"],
        "the files its import read, each with its rows and sha256: {props}"
    );
}

#[tokio::test]
async fn a_release_the_server_does_not_serve_has_no_page() {
    let server = MockServer::start().await;
    let sync = sync_service().await;
    let state = reading(&server, &sync).await;
    let answer = send(&state, get("/release?name=none", &[])).await;
    assert_eq!(StatusCode::NOT_FOUND, answer.status());
}

#[tokio::test]
async fn an_import_streams_the_archive_and_opens_its_run() {
    let server = MockServer::start().await;
    let sync = sync_service().await;
    Mock::given(method("POST"))
        .and(path("/releases"))
        .and(query_param("lane", "rf2"))
        .and(query_param("when", "stage"))
        .and(query_param("sha256", SHA256))
        .and(query_param("file", "findings-2026-12.zip"))
        .and(header("content-length", ARCHIVE.len().to_string().as_str()))
        .and(body_bytes(ARCHIVE))
        .respond_with(
            ResponseTemplate::new(202)
                .insert_header("location", format!("/runs/{IMPORT_RUN}").as_str())
                .set_body_json(importing()),
        )
        .expect(1)
        .mount(&sync)
        .await;
    let (state, session, _provider) = signed_in_as(&server, &sync, SYNCER).await;
    let answer = send(&state, import(import_form(SHA256), &[session])).await;
    assert!(answer.status().is_redirection(), "{}", answer.status());
    assert_eq!(format!("/sync-run?id={IMPORT_RUN}"), location(&answer));
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the session's errors are JSON on the wire"
)]
async fn an_import_whose_digest_differs_goes_back_with_the_problem_on_its_field() {
    let server = MockServer::start().await;
    let sync = sync_service().await;
    Mock::given(method("POST"))
        .and(path("/releases"))
        .respond_with(ResponseTemplate::new(422).set_body_json(problem("digest-mismatch", 422)))
        .expect(1)
        .mount(&sync)
        .await;
    let (state, session, _provider) = signed_in_as(&server, &sync, SYNCER).await;
    let answer = send(&state, import(import_form(SHA256), &[session])).await;
    assert!(answer.status().is_redirection(), "{}", answer.status());
    answer.assert_session_where("errors", |errors: Value| {
        errors == json!({ "default": { "sha256": ["digest-mismatch"] } })
    });
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the session's errors are JSON on the wire"
)]
async fn an_import_the_service_finds_too_large_goes_back_with_the_problem_on_the_file() {
    let server = MockServer::start().await;
    let sync = sync_service().await;
    Mock::given(method("POST"))
        .and(path("/releases"))
        .respond_with(ResponseTemplate::new(413).set_body_json(problem("import-too-large", 413)))
        .expect(1)
        .mount(&sync)
        .await;
    let (state, session, _provider) = signed_in_as(&server, &sync, SYNCER).await;
    let answer = send(&state, import(import_form(SHA256), &[session])).await;
    answer.assert_session_where("errors", |errors: Value| {
        errors == json!({ "default": { "file": ["import-too-large"] } })
    });
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the session's errors are JSON on the wire"
)]
async fn an_import_while_a_run_is_in_progress_goes_back_with_the_problem() {
    let server = MockServer::start().await;
    let sync = sync_service().await;
    Mock::given(method("POST"))
        .and(path("/releases"))
        .respond_with(ResponseTemplate::new(409).set_body_json(problem("run-in-progress", 409)))
        .expect(1)
        .mount(&sync)
        .await;
    let (state, session, _provider) = signed_in_as(&server, &sync, SYNCER).await;
    let answer = send(&state, import(import_form(SHA256), &[session])).await;
    answer.assert_session_where("errors", |errors: Value| {
        errors == json!({ "default": { "import": ["run-in-progress"] } })
    });
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the session's errors are JSON on the wire"
)]
async fn an_import_with_a_malformed_digest_sends_nothing() {
    let server = MockServer::start().await;
    let sync = sync_service().await;
    Mock::given(method("POST"))
        .and(path("/releases"))
        .respond_with(ResponseTemplate::new(202))
        .expect(0)
        .mount(&sync)
        .await;
    let (state, session, _provider) = signed_in_as(&server, &sync, SYNCER).await;
    let answer = send(&state, import(import_form("not-a-digest"), &[session])).await;
    assert!(answer.status().is_redirection(), "{}", answer.status());
    answer.assert_session_where("errors", |errors: Value| {
        errors["default"]["sha256"] == json!(["sha256"])
    });
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the bodies the page sends and the service answers are JSON on the wire"
)]
async fn a_reader_whose_token_carries_no_sync_scope_may_not_import_stop_run_or_cancel() {
    let server = MockServer::start().await;
    let sync = sync_service().await;
    let (state, session, _provider) = signed_in_as(&server, &sync, &["openid"]).await;
    let cookies = std::slice::from_ref(&session);
    let answer = send(&state, import(import_form(SHA256), cookies)).await;
    assert_eq!(StatusCode::FORBIDDEN, answer.status());
    for (uri, body) in [
        ("/release/stop", json!({ "name": "findings-2026-12" })),
        ("/sync-runs", json!({})),
        ("/activation", json!({})),
        ("/sync-run/cancel", json!({ "id": IMPORT_RUN })),
    ] {
        let answer = send(&state, visit(uri, "/releases", &body, cookies)).await;
        assert_eq!(StatusCode::FORBIDDEN, answer.status(), "{uri}");
    }
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the bodies the page sends and the service answers are JSON on the wire"
)]
async fn a_stop_opens_the_run_that_took_the_release_out() {
    let server = MockServer::start().await;
    let sync = sync_service().await;
    Mock::given(method("POST"))
        .and(path("/releases/findings-2026-06/stop"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "20261219T100000Z", "trigger": "stop-serving", "outcome": "ok"
        })))
        .expect(1)
        .mount(&sync)
        .await;
    let (state, session, _provider) = signed_in_as(&server, &sync, SYNCER).await;
    let answer = send(
        &state,
        visit(
            "/release/stop",
            "/release?name=findings-2026-06",
            &json!({ "name": "findings-2026-06" }),
            &[session],
        ),
    )
    .await;
    assert!(answer.status().is_redirection(), "{}", answer.status());
    assert_eq!("/sync-run?id=20261219T100000Z", location(&answer));
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the session's errors are JSON on the wire"
)]
async fn a_stop_of_the_last_served_release_goes_back_with_the_service_s_refusal() {
    let server = MockServer::start().await;
    let sync = sync_service().await;
    Mock::given(method("POST"))
        .and(path("/releases/findings-2026-12/stop"))
        .respond_with(ResponseTemplate::new(409).set_body_json(problem("last-served-release", 409)))
        .expect(1)
        .mount(&sync)
        .await;
    let (state, session, _provider) = signed_in_as(&server, &sync, SYNCER).await;
    let answer = send(
        &state,
        visit(
            "/release/stop",
            "/release?name=findings-2026-12",
            &json!({ "name": "findings-2026-12" }),
            &[session],
        ),
    )
    .await;
    assert!(answer.status().is_redirection(), "{}", answer.status());
    answer.assert_session_where("errors", |errors: Value| {
        errors == json!({ "default": { "stop": ["last-served-release"] } })
    });
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the session's errors are JSON on the wire"
)]
async fn a_stop_of_a_release_the_service_does_not_know_goes_back_with_its_problem() {
    let server = MockServer::start().await;
    let sync = sync_service().await;
    Mock::given(method("POST"))
        .and(path("/releases/gone/stop"))
        .respond_with(ResponseTemplate::new(404).set_body_json(problem("release-not-found", 404)))
        .expect(1)
        .mount(&sync)
        .await;
    let (state, session, _provider) = signed_in_as(&server, &sync, SYNCER).await;
    let answer = send(
        &state,
        visit(
            "/release/stop",
            "/releases",
            &json!({ "name": "gone" }),
            &[session],
        ),
    )
    .await;
    answer.assert_session_where("errors", |errors: Value| {
        errors == json!({ "default": { "stop": ["release-not-found"] } })
    });
}

#[tokio::test]
async fn the_runs_list_holds_every_run_and_filters_by_trigger() {
    let server = MockServer::start().await;
    let sync = sync_service().await;
    let state = reading(&server, &sync).await;
    let props = page_props(&state, "/sync-runs", &[]).await;
    assert_eq!(json!("ready"), props["runs"]["state"], "{props}");
    assert_eq!(json!(2), props["runs"]["value"]["page"]["total"]);
    assert_eq!(json!(1), props["staged"]["value"], "{props}");
    let props = page_props(&state, "/sync-runs?trigger=import", &[]).await;
    let rows = &props["runs"]["value"]["rows"];
    assert_eq!(json!(1), props["runs"]["value"]["page"]["total"]);
    assert_eq!(json!("findings-2026-12.zip"), rows[0]["file"]);
}

#[tokio::test]
async fn a_runs_list_the_service_refuses_is_the_list_s_failure() {
    let server = MockServer::start().await;
    let sync = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/runs"))
        .respond_with(ResponseTemplate::new(500).set_body_json(problem("records-unreadable", 500)))
        .mount(&sync)
        .await;
    let state = reading(&server, &sync).await;
    let props = page_props(&state, "/sync-runs", &[]).await;
    assert_eq!(json!("failed"), props["runs"]["state"], "{props}");
    assert_eq!(
        json!("records-unreadable"),
        props["runs"]["failure"]["problem"]
    );
}

#[tokio::test]
async fn a_run_s_page_shows_what_it_took_and_the_codes_it_changed() {
    let server = MockServer::start().await;
    let sync = sync_service().await;
    let state = reading(&server, &sync).await;
    let props = page_props(&state, &format!("/sync-run?id={SCHEDULED_RUN}"), &[]).await;
    let run = &props["run"]["value"];
    assert_eq!(json!("ready"), props["run"]["state"], "{props}");
    assert_eq!(json!("served"), run["taken"][0]["state"]);
    assert_eq!(json!("NF-204"), run["findings"][0]["code"]);
    assert_eq!(json!(null), run["import"]);
}

#[tokio::test]
async fn a_run_the_service_does_not_hold_is_the_page_s_failure() {
    let server = MockServer::start().await;
    let sync = sync_service().await;
    Mock::given(method("GET"))
        .and(path("/runs/none"))
        .respond_with(ResponseTemplate::new(404).set_body_json(problem("run-not-found", 404)))
        .mount(&sync)
        .await;
    let state = reading(&server, &sync).await;
    let props = page_props(&state, "/sync-run?id=none", &[]).await;
    assert_eq!(json!("failed"), props["run"]["state"], "{props}");
    assert_eq!(json!("run-not-found"), props["run"]["failure"]["problem"]);
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the bodies the page sends and the service answers are JSON on the wire"
)]
async fn a_cancel_goes_back_to_the_run() {
    let server = MockServer::start().await;
    let sync = sync_service().await;
    Mock::given(method("POST"))
        .and(path(format!("/runs/{IMPORT_RUN}/cancel")))
        .respond_with(ResponseTemplate::new(200).set_body_json(importing()))
        .expect(1)
        .mount(&sync)
        .await;
    let (state, session, _provider) = signed_in_as(&server, &sync, SYNCER).await;
    let referer = format!("/sync-run?id={IMPORT_RUN}");
    let answer = send(
        &state,
        visit(
            "/sync-run/cancel",
            &referer,
            &json!({ "id": IMPORT_RUN }),
            &[session],
        ),
    )
    .await;
    assert!(answer.status().is_redirection(), "{}", answer.status());
    assert_eq!(referer, location(&answer));
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the session's errors are JSON on the wire"
)]
async fn a_cancel_of_a_run_that_has_ended_goes_back_with_the_problem() {
    let server = MockServer::start().await;
    let sync = sync_service().await;
    Mock::given(method("POST"))
        .and(path(format!("/runs/{SCHEDULED_RUN}/cancel")))
        .respond_with(ResponseTemplate::new(409).set_body_json(problem("run-not-running", 409)))
        .expect(1)
        .mount(&sync)
        .await;
    let (state, session, _provider) = signed_in_as(&server, &sync, SYNCER).await;
    let answer = send(
        &state,
        visit(
            "/sync-run/cancel",
            &format!("/sync-run?id={SCHEDULED_RUN}"),
            &json!({ "id": SCHEDULED_RUN }),
            &[session],
        ),
    )
    .await;
    answer.assert_session_where("errors", |errors: Value| {
        errors == json!({ "default": { "cancel": ["run-not-running"] } })
    });
}

#[tokio::test]
async fn a_run_s_build_log_downloads_as_text() {
    let server = MockServer::start().await;
    let sync = sync_service().await;
    Mock::given(method("GET"))
        .and(path(format!("/runs/{IMPORT_RUN}/log")))
        .respond_with(ResponseTemplate::new(200).set_body_raw("read 12 files\n", "text/plain"))
        .expect(1)
        .mount(&sync)
        .await;
    let state = reading(&server, &sync).await;
    let answer = send(&state, get(&format!("/sync-run/log?id={IMPORT_RUN}"), &[])).await;
    assert_eq!(StatusCode::OK, answer.status());
    let disposition = answer
        .headers()
        .get(CONTENT_DISPOSITION)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_owned();
    assert!(
        disposition.contains(&format!("{IMPORT_RUN}.log")),
        "{disposition}"
    );
    assert_eq!("read 12 files\n", answer.text());
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the session's errors are JSON on the wire"
)]
async fn a_run_with_no_build_log_goes_back_with_the_problem() {
    let server = MockServer::start().await;
    let sync = sync_service().await;
    Mock::given(method("GET"))
        .and(path(format!("/runs/{SCHEDULED_RUN}/log")))
        .respond_with(ResponseTemplate::new(404).set_body_json(problem("build-log-not-found", 404)))
        .expect(1)
        .mount(&sync)
        .await;
    let state = reading(&server, &sync).await;
    let answer = send(
        &state,
        get(&format!("/sync-run/log?id={SCHEDULED_RUN}"), &[]),
    )
    .await;
    assert!(answer.status().is_redirection(), "{}", answer.status());
    answer.assert_session_where("errors", |errors: Value| {
        errors == json!({ "default": { "log": ["build-log-not-found"] } })
    });
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the bodies the page sends and the service answers are JSON on the wire"
)]
async fn a_run_now_opens_the_run_once_it_has_finished() {
    let server = MockServer::start().await;
    let sync = sync_service().await;
    Mock::given(method("POST"))
        .and(path("/run"))
        .respond_with(ResponseTemplate::new(200).set_body_json(scheduled()))
        .expect(1)
        .mount(&sync)
        .await;
    let (state, session, _provider) = signed_in_as(&server, &sync, SYNCER).await;
    let answer = send(
        &state,
        visit("/sync-runs", "/sync-runs", &json!({}), &[session]),
    )
    .await;
    assert!(answer.status().is_redirection(), "{}", answer.status());
    assert_eq!(format!("/sync-run?id={SCHEDULED_RUN}"), location(&answer));
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the session's errors are JSON on the wire"
)]
async fn a_run_now_while_a_run_is_in_progress_goes_back_with_the_problem() {
    let server = MockServer::start().await;
    let sync = sync_service().await;
    Mock::given(method("POST"))
        .and(path("/run"))
        .respond_with(ResponseTemplate::new(409).set_body_json(problem("run-in-progress", 409)))
        .expect(1)
        .mount(&sync)
        .await;
    let (state, session, _provider) = signed_in_as(&server, &sync, SYNCER).await;
    let answer = send(
        &state,
        visit("/sync-runs", "/sync-runs", &json!({}), &[session]),
    )
    .await;
    answer.assert_session_where("errors", |errors: Value| {
        errors == json!({ "default": { "run": ["run-in-progress"] } })
    });
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the session's errors are JSON on the wire"
)]
async fn an_activation_the_service_refuses_goes_back_with_its_status() {
    let server = MockServer::start().await;
    let sync = sync_service().await;
    Mock::given(method("POST"))
        .and(path("/activate"))
        .respond_with(ResponseTemplate::new(502))
        .expect(1)
        .mount(&sync)
        .await;
    let (state, session, _provider) = signed_in_as(&server, &sync, SYNCER).await;
    let answer = send(
        &state,
        visit("/activation", "/sync-runs", &json!({}), &[session]),
    )
    .await;
    answer.assert_session_where("errors", |errors: Value| {
        errors == json!({ "default": { "activate": ["502"] } })
    });
}

#[tokio::test]
async fn a_release_says_when_the_runs_could_not_be_read() {
    let server = MockServer::start().await;
    let sync = sync_service().await;
    Mock::given(method("GET"))
        .and(path("/runs"))
        .respond_with(ResponseTemplate::new(500).set_body_json(problem("records-unreadable", 500)))
        .with_priority(1)
        .mount(&sync)
        .await;
    let state = reading(&server, &sync).await;
    let props = page_props(&state, "/release?name=findings-2026-12", &[]).await;
    let release = &props["release"]["value"];
    assert_eq!(json!(null), release["imported"], "{props}");
    assert_eq!(
        json!("records-unreadable"),
        release["runsFailure"]["problem"]
    );
}
