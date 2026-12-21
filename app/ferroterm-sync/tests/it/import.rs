// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! Importing a release through the admin listener, cancelling its build,
//! reading its build log, listing the releases and stopping one.
//!
//! No FHIR specification governs these routes, so these are our own design
//! (#1891). Each route has its success case and a case per refusal.

#![expect(
    clippy::disallowed_types,
    reason = "the tests' fixtures and wire assertions are JSON"
)]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use axum::Router;
use axum::body::{Body, Bytes};
use axum::http::{Request, StatusCode, header};
use ferroterm_sync::record::{Outcome, RecordStore, RunRecord, Trigger};
use ferroterm_sync::run::Service;
use serde_json::Value;
use sha2::Digest as _;
use tower::ServiceExt as _;

use crate::support::{Harness, TestClock, hex};

/// The archive every RF2 import sends: the fake build reads the edition and
/// the release date from it.
const ARCHIVE: &[u8] = b"11000146104 20260930\n";

/// One answer: its status, its headers and its body as JSON, or as text in
/// a JSON string when it is not JSON.
async fn send(router: &Router, request: Request<Body>) -> (StatusCode, header::HeaderMap, Value) {
    let response = router
        .clone()
        .oneshot(request)
        .await
        .expect("the listener answers");
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = axum::body::to_bytes(response.into_body(), 1 << 20)
        .await
        .expect("the body");
    let body = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes)
            .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).into_owned()))
    };
    (status, headers, body)
}

/// The SHA-256 of `bytes`, as an import gives it.
fn sha256(bytes: &[u8]) -> String {
    hex(&sha2::Sha256::digest(bytes))
}

/// `POST /releases` with `query` and `body`.
fn upload(query: &str, body: Body) -> Request<Body> {
    Request::post(format!("/releases?{query}"))
        .body(body)
        .expect("a request")
}

/// The query of an import of `file` through `lane`, `when` it is built.
fn query(lane: &str, when: &str, digest: &str, file: &str) -> String {
    format!("lane={lane}&when={when}&sha256={digest}&file={file}")
}

/// A POST to `uri` with no body.
fn post(uri: &str) -> Request<Body> {
    Request::post(uri).body(Body::empty()).expect("a request")
}

/// A GET of `uri`.
fn get(uri: &str) -> Request<Body> {
    Request::get(uri).body(Body::empty()).expect("a request")
}

/// Writes an executable script at `path`.
fn script(path: &Path, text: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt as _;
    std::fs::write(path, text).expect("the script");
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
        .expect("the script is executable");
    path.to_path_buf()
}

/// An offline build that reads `<edition> <date>` from the archive and
/// writes the release that names.
fn reading_build(root: &Path) -> PathBuf {
    script(
        &root.join("import-build"),
        r#"#!/bin/sh
set -eu
rf2=""
out=""
report=/dev/null
while [ "$#" -gt 0 ]; do
  case "$1" in
    --rf2) rf2="$2"; shift 2 ;;
    --out) out="$2"; shift 2 ;;
    --report) report="$2"; shift 2 ;;
    *) shift ;;
  esac
done
read -r edition date < "$rf2"
echo "reading the release of $edition at $date"
cat > "$report" <<EOF
{"event":"stage","stage":"files","index":1,"of":4,"percent":0}
{"event":"file","path":"Snapshot/Terminology/sct2_Description.txt","rows":9,"bytes":1010,"sha256":"c9046f7a37ad0ea7cee73355984fa5428982f8b37c8f7bcec91f7ac71a7cd104","percent":12}
{"event":"file","path":"Snapshot/Terminology/sct2_Concept.txt","rows":4,"bytes":548,"sha256":"da5e11efa36720a4211ac89acf1479952e99b35636f006a70bcede07495289d6","percent":25}
{"event":"stage","stage":"read","index":2,"of":4,"percent":25}
{"event":"stage","stage":"index","index":3,"of":4,"percent":50}
{"event":"stage","stage":"manifest","index":4,"of":4,"percent":75}
{"event":"done","percent":100}
EOF
mkdir -p "$out"
printf 'an index' > "$out/store.redb"
cat > "$out/manifest.json" <<EOF
{"manifest":1,
 "system":"http://snomed.info/sct",
 "edition":"http://snomed.info/sct/$edition",
 "version":"http://snomed.info/sct/$edition/version/$date",
 "releaseDate":"$date"}
EOF
"#,
    )
}

/// An offline build that runs until it is ended.
fn endless_build(root: &Path) -> PathBuf {
    script(&root.join("endless-build"), "#!/bin/sh\nexec sleep 600\n")
}

/// A harness whose build reads the archive, and its service and router.
async fn harness(build: fn(&Path) -> PathBuf) -> (Harness, Arc<Service>, Router) {
    let mut harness = Harness::new().await;
    harness.config.build_command = build(harness.dir.path());
    harness.reloads_with(200).await;
    harness.accepts_webhooks().await;
    let service = harness.service(Vec::new(), TestClock::new("2026-10-01T03:00:00Z", 0));
    let router = ferroterm_sync::admin::router(Arc::clone(&service));
    (harness, service, router)
}

/// Writes a built release of `edition` at `date` under the index root.
fn served(harness: &Harness, edition: &str, date: &str) -> String {
    let name = format!("snomed-{edition}-{date}");
    let dir = harness.index_root().join(&name);
    std::fs::create_dir_all(&dir).expect("the release directory");
    std::fs::write(
        dir.join("manifest.json"),
        format!(
            r#"{{"manifest":1,"system":"http://snomed.info/sct","edition":"http://snomed.info/sct/{edition}","version":"http://snomed.info/sct/{edition}/version/{date}","releaseDate":"{date}"}}"#
        ),
    )
    .expect("the manifest");
    name
}

/// The identifier of the run `record` names.
fn id_of(record: &Value) -> String {
    record["id"].as_str().expect("a run id").to_owned()
}

#[tokio::test]
async fn an_archive_staged_on_import_waits_for_activation() {
    let (harness, service, router) = harness(reading_build).await;

    let (status, headers, started) = send(
        &router,
        upload(
            &query("rf2", "stage", &sha256(ARCHIVE), "release.zip"),
            Body::from(ARCHIVE),
        ),
    )
    .await;

    assert_eq!(status, StatusCode::ACCEPTED, "the build starts: {started}");
    let id = id_of(&started);
    assert_eq!(
        headers.get(header::LOCATION).and_then(|v| v.to_str().ok()),
        Some(format!("/runs/{id}").as_str()),
        "the answer names the run record"
    );
    assert_eq!(started["outcome"], "running", "the record says it runs");
    assert_eq!(started["import"]["step"], "build", "and that it builds");
    assert_eq!(
        started["import"]["bytes"],
        ARCHIVE.len(),
        "with what arrived"
    );

    service.settled(&id).await;
    let (status, _, record) = send(&router, get(&format!("/runs/{id}"))).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(record["outcome"], "ok", "the import finished: {record}");
    assert_eq!(record["trigger"], "import");
    assert_eq!(record["import"]["step"], "stage", "it ends staged");
    assert_eq!(
        record["import"]["release"], "snomed-11000146104-20260930",
        "under the name its manifest gives"
    );
    assert_eq!(
        record["import"]["files"],
        serde_json::json!([
            {"path": "Snapshot/Terminology/sct2_Concept.txt", "rows": 4, "bytes": 548,
             "sha256": "da5e11efa36720a4211ac89acf1479952e99b35636f006a70bcede07495289d6"},
            {"path": "Snapshot/Terminology/sct2_Description.txt", "rows": 9, "bytes": 1010,
             "sha256": "c9046f7a37ad0ea7cee73355984fa5428982f8b37c8f7bcec91f7ac71a7cd104"},
        ]),
        "the record keeps the files the build read, sorted by path"
    );
    assert_eq!(
        record["import"]["build"],
        serde_json::json!({"stage": "done", "index": 4, "of": 4, "percent": 100}),
        "and the build's last word"
    );
    assert!(
        !harness
            .config
            .records
            .join(format!("{id}.build.jsonl"))
            .exists(),
        "the record alone carries the account once the build ended"
    );
    let (_, _, releases) = send(&router, get("/releases")).await;
    assert_eq!(
        releases["staged"][0]["version"], "http://snomed.info/sct/11000146104/version/20260930",
        "the release waits in staging: {releases}"
    );
    assert_eq!(
        harness.reload_requests().await,
        0,
        "nothing reached the server"
    );
}

#[tokio::test]
async fn an_archive_served_on_import_reaches_the_server() {
    let (harness, service, router) = harness(reading_build).await;

    let (status, _, started) = send(
        &router,
        upload(
            &query("rf2", "serve", &sha256(ARCHIVE), "release.zip"),
            Body::from(ARCHIVE),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::ACCEPTED, "{started}");
    let id = id_of(&started);
    service.settled(&id).await;

    let (_, _, record) = send(&router, get(&format!("/runs/{id}"))).await;
    assert_eq!(record["outcome"], "ok", "{record}");
    assert_eq!(record["import"]["step"], "serve", "it ends served");
    assert!(
        harness
            .index_root()
            .join("snomed-11000146104-20260930")
            .join("manifest.json")
            .is_file(),
        "the release sits under the index root"
    );
    assert_eq!(
        harness.reload_requests().await,
        1,
        "the server reloaded once"
    );
    let (_, _, releases) = send(&router, get("/releases")).await;
    assert_eq!(
        releases["served"][0]["name"], "snomed-11000146104-20260930",
        "the listing shows it served: {releases}"
    );
}

#[tokio::test]
async fn the_build_log_of_an_import_downloads() {
    let (_harness, service, router) = harness(reading_build).await;
    let (_, _, started) = send(
        &router,
        upload(
            &query("rf2", "stage", &sha256(ARCHIVE), "release.zip"),
            Body::from(ARCHIVE),
        ),
    )
    .await;
    let id = id_of(&started);
    service.settled(&id).await;

    let (status, headers, log) = send(&router, get(&format!("/runs/{id}/log"))).await;

    assert_eq!(status, StatusCode::OK, "the log answers");
    assert_eq!(
        headers
            .get(header::CONTENT_DISPOSITION)
            .and_then(|v| v.to_str().ok()),
        Some(format!("attachment; filename=\"{id}.log\"").as_str()),
        "as a download"
    );
    assert_eq!(
        log,
        Value::String(String::from(
            "reading the release of 11000146104 at 20260930\n"
        )),
        "carrying what the build wrote"
    );
}

#[tokio::test]
async fn a_fhir_resource_served_on_import_is_written_where_the_server_reads() {
    let (harness, service, router) = harness(reading_build).await;
    let resource =
        br#"{"resourceType":"ValueSet","url":"https://example.invalid/ValueSet/a","version":"2"}"#;

    let (status, _, started) = send(
        &router,
        upload(
            &query("fhir", "serve", &sha256(resource), "a.json"),
            Body::from(&resource[..]),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::ACCEPTED, "{started}");
    let id = id_of(&started);
    service.settled(&id).await;

    let (_, _, record) = send(&router, get(&format!("/runs/{id}"))).await;
    assert_eq!(record["outcome"], "ok", "{record}");
    assert_eq!(
        record["import"]["steps"],
        serde_json::json!(["upload", "verify", "read", "stage", "serve"]),
        "a resource is read, never built"
    );
    let written = harness
        .resources()
        .join("https-example-invalid-valueset-a-2.json");
    assert_eq!(
        std::fs::read(&written).expect("the resource is served"),
        resource,
        "the resource is served as it arrived"
    );

    let (status, _, problem) = send(&router, get(&format!("/runs/{id}/log"))).await;
    assert_eq!(
        status,
        StatusCode::NOT_FOUND,
        "a run that built nothing has no log"
    );
    assert!(
        problem["type"]
            .as_str()
            .is_some_and(|kind| kind.ends_with("#build-log-not-found")),
        "{problem}"
    );
}

/// Asserts that `answer` is the problem `kind` with `status`.
fn refused(answer: &(StatusCode, header::HeaderMap, Value), status: StatusCode, kind: &str) {
    assert_eq!(answer.0, status, "{}", answer.2);
    assert!(
        answer.2["type"]
            .as_str()
            .is_some_and(|found| found.ends_with(&format!("#{kind}"))),
        "the problem is {kind}: {}",
        answer.2
    );
}

#[tokio::test]
async fn an_archive_that_does_not_carry_the_digest_is_refused_and_never_built() {
    let (harness, _service, router) = harness(reading_build).await;

    let answer = send(
        &router,
        upload(
            &query("rf2", "serve", &sha256(b"another archive"), "release.zip"),
            Body::from(ARCHIVE),
        ),
    )
    .await;

    refused(&answer, StatusCode::UNPROCESSABLE_ENTITY, "digest-mismatch");
    let (_, _, runs) = send(&router, get("/runs")).await;
    assert_eq!(
        runs[0]["outcome"], "failed",
        "the run record says so: {runs}"
    );
    assert!(
        std::fs::read_dir(harness.index_root())
            .expect("the index root")
            .next()
            .is_none(),
        "nothing was built"
    );
}

#[tokio::test]
async fn an_import_without_its_query_is_refused() {
    let (_harness, _service, router) = harness(reading_build).await;
    let digest = sha256(ARCHIVE);
    for bad in [
        String::from("lane=rf2&when=serve&file=release.zip"),
        query("loinc", "serve", &digest, "release.zip"),
        query("rf2", "later", &digest, "release.zip"),
        query("rf2", "serve", "abc", "release.zip"),
        query("rf2", "serve", &digest, "..%2Frelease.zip"),
    ] {
        let answer = send(&router, upload(&bad, Body::from(ARCHIVE))).await;
        refused(&answer, StatusCode::BAD_REQUEST, "import-invalid");
    }
}

#[tokio::test]
async fn an_archive_past_the_download_limit_is_refused() {
    let mut harness = Harness::new().await;
    harness.config.download_limit = ferrohealth_config::units::ByteSize::from_bytes(8);
    let service = harness.service(Vec::new(), TestClock::new("2026-10-01T03:00:00Z", 0));
    let router = ferroterm_sync::admin::router(service);
    let (mut sender, body) = http_body_util::Channel::<Bytes, std::io::Error>::new(2);
    sender
        .send_data(Bytes::from_static(ARCHIVE))
        .await
        .expect("the bytes go");
    drop(sender);

    let streamed = send(
        &router,
        upload(
            &query("rf2", "serve", &sha256(ARCHIVE), "release.zip"),
            Body::new(body),
        ),
    )
    .await;
    let announced = send(
        &router,
        upload(
            &query("rf2", "serve", &sha256(ARCHIVE), "release.zip"),
            Body::from(ARCHIVE),
        ),
    )
    .await;

    refused(&streamed, StatusCode::PAYLOAD_TOO_LARGE, "import-too-large");
    refused(
        &announced,
        StatusCode::PAYLOAD_TOO_LARGE,
        "import-too-large",
    );
}

#[tokio::test]
async fn an_archive_cut_off_is_refused() {
    let (_harness, _service, router) = harness(reading_build).await;
    let (mut sender, body) = http_body_util::Channel::<Bytes, std::io::Error>::new(1);
    sender
        .send_data(Bytes::from_static(b"11000146104"))
        .await
        .expect("the first bytes go");
    sender.abort(std::io::Error::other("the connection closed"));

    let answer = send(
        &router,
        upload(
            &query("rf2", "serve", &sha256(ARCHIVE), "release.zip"),
            Body::new(body),
        ),
    )
    .await;

    refused(&answer, StatusCode::BAD_REQUEST, "import-interrupted");
}

#[tokio::test]
async fn a_file_that_is_no_terminology_resource_is_refused_on_the_fhir_lane() {
    let (_harness, _service, router) = harness(reading_build).await;
    let patient = br#"{"resourceType":"Patient","id":"example"}"#;

    let answer = send(
        &router,
        upload(
            &query("fhir", "serve", &sha256(patient), "p.json"),
            Body::from(&patient[..]),
        ),
    )
    .await;

    refused(&answer, StatusCode::UNPROCESSABLE_ENTITY, "not-a-resource");
}

#[tokio::test]
async fn an_archive_that_cannot_be_written_is_refused() {
    let mut harness = Harness::new().await;
    let blocked = harness.dir.path().join("not-a-directory");
    std::fs::write(&blocked, b"a file where staging should be").expect("the file");
    harness.config.staging = blocked;
    let service = harness.service(Vec::new(), TestClock::new("2026-10-01T03:00:00Z", 0));
    let router = ferroterm_sync::admin::router(service);

    let answer = send(
        &router,
        upload(
            &query("rf2", "serve", &sha256(ARCHIVE), "release.zip"),
            Body::from(ARCHIVE),
        ),
    )
    .await;

    refused(
        &answer,
        StatusCode::INTERNAL_SERVER_ERROR,
        "upload-unwritable",
    );
}

#[tokio::test]
async fn a_build_is_cancelled_and_a_second_import_waits_its_turn() {
    let (harness, _service, router) = harness(endless_build).await;
    let (status, _, started) = send(
        &router,
        upload(
            &query("rf2", "serve", &sha256(ARCHIVE), "release.zip"),
            Body::from(ARCHIVE),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::ACCEPTED, "{started}");
    let id = id_of(&started);

    let busy = send(
        &router,
        upload(
            &query("rf2", "serve", &sha256(ARCHIVE), "release.zip"),
            Body::from(ARCHIVE),
        ),
    )
    .await;
    refused(&busy, StatusCode::CONFLICT, "run-in-progress");
    let name = served(&harness, "1", "20260101");
    served(&harness, "1", "20260201");
    let busy = send(&router, post(&format!("/releases/{name}/stop"))).await;
    refused(&busy, StatusCode::CONFLICT, "run-in-progress");

    let (status, _, record) = send(&router, post(&format!("/runs/{id}/cancel"))).await;
    assert_eq!(
        status,
        StatusCode::OK,
        "the cancel answers once the build ended"
    );
    assert_eq!(record["outcome"], "cancelled", "{record}");
    assert_eq!(
        record["import"]["step"], "build",
        "at the step it was cancelled in"
    );
    assert!(
        !harness.config.staging.join(format!("import-{id}")).exists(),
        "what the build wrote is removed"
    );

    let again = send(&router, post(&format!("/runs/{id}/cancel"))).await;
    refused(&again, StatusCode::CONFLICT, "run-not-running");
    let unknown = send(&router, post("/runs/20260101T000000Z-9999/cancel")).await;
    refused(&unknown, StatusCode::NOT_FOUND, "run-not-found");
    let unknown = send(&router, get("/runs/20260101T000000Z-9999/log")).await;
    refused(&unknown, StatusCode::NOT_FOUND, "run-not-found");
}

#[tokio::test]
async fn a_running_build_shows_the_account_it_has_written_so_far() {
    let (harness, _service, router) = harness(endless_build).await;
    let (_, _, started) = send(
        &router,
        upload(
            &query("rf2", "stage", &sha256(ARCHIVE), "release.zip"),
            Body::from(ARCHIVE),
        ),
    )
    .await;
    let id = id_of(&started);
    let (_, _, before) = send(&router, get(&format!("/runs/{id}"))).await;
    assert_eq!(
        before["import"]["files"],
        serde_json::json!([]),
        "a build that has said nothing shows nothing: {before}"
    );
    assert_eq!(before["import"]["build"], Value::Null);

    // The account as the build leaves it mid-run: a line it is still writing
    // after the last whole one.
    std::fs::write(
        harness.config.records.join(format!("{id}.build.jsonl")),
        concat!(
            r#"{"event":"stage","stage":"files","index":1,"of":4,"percent":0}"#,
            "\n",
            r#"{"event":"file","path":"Snapshot/Terminology/sct2_Concept.txt","rows":4,"bytes":548,"sha256":"da5e11efa36720a4211ac89acf1479952e99b35636f006a70bcede07495289d6","percent":12}"#,
            "\n",
            r#"{"event":"file","path":"Snapshot/Termi"#,
        ),
    )
    .expect("the account");
    let (status, _, running) = send(&router, get(&format!("/runs/{id}"))).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(running["outcome"], "running");
    assert_eq!(
        running["import"]["files"][0]["path"], "Snapshot/Terminology/sct2_Concept.txt",
        "the file read so far shows: {running}"
    );
    assert_eq!(
        running["import"]["files"].as_array().map(Vec::len),
        Some(1),
        "and the line still being written does not"
    );
    assert_eq!(
        running["import"]["build"],
        serde_json::json!({"stage": "files", "index": 1, "of": 4, "percent": 12}),
        "with the stage and the share done"
    );
    let (_, _, runs) = send(&router, get("/runs")).await;
    assert_eq!(
        runs[0]["import"]["build"]["percent"], 12,
        "the run list shows the running import's share as well: {runs}"
    );

    let (_, _, cancelled) = send(&router, post(&format!("/runs/{id}/cancel"))).await;
    assert_eq!(cancelled["outcome"], "cancelled", "{cancelled}");
    assert_eq!(
        cancelled["import"]["build"]["percent"], 12,
        "a cancelled build keeps the account it wrote"
    );
}

#[tokio::test]
async fn a_release_is_stopped_and_kept_out_of_the_served_set() {
    let (harness, _service, router) = harness(reading_build).await;
    let older = served(&harness, "1", "20260101");
    let newer = served(&harness, "1", "20260201");

    let (status, _, summary) = send(&router, post(&format!("/releases/{older}/stop"))).await;

    assert_eq!(status, StatusCode::OK, "{summary}");
    assert_eq!(summary["outcome"], "ok");
    assert_eq!(summary["trigger"], "stop-serving");
    assert!(
        !harness.index_root().join(&older).exists(),
        "it left the index root"
    );
    assert_eq!(harness.reload_requests().await, 1, "the server reloaded");
    let kept: Vec<_> = std::fs::read_dir(harness.config.staging.join("retired"))
        .expect("the retired releases")
        .collect();
    assert_eq!(kept.len(), 1, "the release is kept, never deleted");

    let last = send(&router, post(&format!("/releases/{newer}/stop"))).await;
    refused(&last, StatusCode::CONFLICT, "last-served-release");
    assert!(
        harness.index_root().join(&newer).exists(),
        "the last release stays served"
    );
    let unknown = send(&router, post("/releases/snomed-9-20260101/stop")).await;
    refused(&unknown, StatusCode::NOT_FOUND, "release-not-found");
}

#[tokio::test]
async fn a_refused_reload_puts_a_stopped_release_back() {
    let harness = Harness::new().await;
    harness.reloads_with(500).await;
    harness.accepts_webhooks().await;
    let older = served(&harness, "1", "20260101");
    served(&harness, "1", "20260201");
    let service = harness.service(Vec::new(), TestClock::new("2026-10-01T03:00:00Z", 0));
    let router = ferroterm_sync::admin::router(service);

    let (status, _, summary) = send(&router, post(&format!("/releases/{older}/stop"))).await;

    assert_eq!(status, StatusCode::OK, "the record answers how it ended");
    assert_eq!(summary["outcome"], "failed", "{summary}");
    assert!(
        harness
            .index_root()
            .join(&older)
            .join("manifest.json")
            .is_file(),
        "the release is served again"
    );
}

#[tokio::test]
async fn an_index_root_that_does_not_list_is_refused() {
    let mut harness = Harness::new().await;
    let blocked = harness.dir.path().join("index-file");
    std::fs::write(&blocked, b"a file where the index root should be").expect("the file");
    harness.config.index_root = blocked;
    let service = harness.service(Vec::new(), TestClock::new("2026-10-01T03:00:00Z", 0));
    let router = ferroterm_sync::admin::router(service);

    let answer = send(&router, get("/releases")).await;

    refused(
        &answer,
        StatusCode::INTERNAL_SERVER_ERROR,
        "releases-unreadable",
    );
}

#[tokio::test]
async fn a_run_still_marked_running_at_start_is_settled_as_failed() {
    let harness = Harness::new().await;
    let store = RecordStore::new(harness.config.records.clone());
    let started: jiff::Timestamp = "2026-09-30T03:00:00Z".parse().expect("a time");
    let mut record = RunRecord::new(
        ferroterm_sync::record::identifier(started, 1),
        Trigger::Import,
        started,
    );
    record.outcome = Outcome::Running;
    store.write(&record).expect("the record is written");

    let service = harness.service(Vec::new(), TestClock::new("2026-10-01T03:00:00Z", 0));

    let settled = service
        .records()
        .read(&record.id)
        .expect("the record reads");
    assert_eq!(
        settled.outcome,
        Outcome::Failed,
        "a run the service stopped during failed"
    );
}
