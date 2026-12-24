// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! A laboratory's list of test names, from the build's directory under the
//! index root to the answer an HL7 v2 interface reads.

#![expect(
    clippy::disallowed_types,
    reason = "the tests' fixtures and wire assertions are JSON"
)]

use std::path::Path;

use http::StatusCode;
use serde_json::Value;

use crate::fixture::Server;
use ferroterm_server::config::{Config, TerminologySection};
use ferroterm_testkit::lab::{FIRST, MAP, OTHER, ROWS, SECOND, SYSTEM, load};

/// A server over the index root `root`, which also names `packages`.
fn over(dir: tempfile::TempDir, packages: Vec<std::path::PathBuf>) -> Server {
    let config = Config {
        terminology: TerminologySection {
            index: vec![root(dir.path())],
            code_systems: packages,
            ..TerminologySection::default()
        },
        ..Config::default()
    };
    Server::start_with_config(dir, config)
}

/// The index root in `dir`.
fn root(dir: &Path) -> std::path::PathBuf {
    dir.join("index")
}

/// `result` and the LOINC codes the server answers for the instrument's
/// `code`.
async fn loinc(server: &Server, code: &str) -> (bool, Vec<String>) {
    let (status, body) = server
        .get(&format!(
            "/r4/ConceptMap/$translate?url={MAP}&system={SYSTEM}&code={code}\
             &targetsystem=http://loinc.org"
        ))
        .await;
    assert_eq!(status, StatusCode::OK, "{code}: {body}");
    let parameters = body
        .get("parameter")
        .and_then(Value::as_array)
        .expect("parameters");
    let result = parameters
        .iter()
        .find(|held| held["name"] == "result")
        .and_then(|held| held["valueBoolean"].as_bool())
        .expect("a result");
    let codes = parameters
        .iter()
        .filter(|held| held["name"] == "match")
        .filter_map(|held| held["part"].as_array())
        .filter_map(|parts| parts.iter().find(|part| part["name"] == "concept"))
        .filter_map(|part| part.pointer("/valueCoding/code").and_then(Value::as_str))
        .map(str::to_owned)
        .collect();
    (result, codes)
}

#[tokio::test]
async fn a_loaded_list_answers_from_the_index_root_without_a_setting() {
    let dir = tempfile::tempdir().expect("tempdir");
    load(dir.path(), &root(dir.path()), "2099-01", &ROWS).expect("loads");
    let server = over(dir, Vec::new());
    let state = server.state();
    assert!(state.refused().is_empty(), "{:?}", state.refused());
    assert_eq!(loinc(&server, "1070").await, (true, vec![OTHER.to_owned()]));
    assert_eq!(
        loinc(&server, "1069").await,
        (true, vec![FIRST.to_owned(), SECOND.to_owned()]),
        "two codes are both answered"
    );
    assert_eq!(loinc(&server, "1071").await, (false, Vec::new()));
    assert_eq!(loinc(&server, "9").await, (false, Vec::new()));
}

#[tokio::test]
async fn a_new_list_replaces_the_old_one_at_one_reload() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (scratch, index) = (dir.path().to_path_buf(), root(dir.path()));
    load(&scratch, &index, "2099-01", &ROWS).expect("loads");
    let server = over(dir, Vec::new());
    load(&scratch, &index, "2099-02", &ROWS[1..]).expect("loads");
    assert_eq!(
        loinc(&server, "1069").await.1,
        [FIRST, SECOND],
        "the old list answers until the reload"
    );
    server.serving.reload().expect("the new set builds");
    assert_eq!(
        loinc(&server, "1069").await,
        (true, vec![SECOND.to_owned()])
    );
}

#[tokio::test]
async fn what_was_loaded_is_read_over_the_api() {
    let dir = tempfile::tempdir().expect("tempdir");
    let report = load(dir.path(), &root(dir.path()), "2099-01", &ROWS).expect("loads");
    let server = over(dir, Vec::new());
    let (status, body) = server.get(&format!("/r4/ConceptMap?url={MAP}")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        body.pointer("/entry/0/resource/version"),
        Some(&Value::from("2099-01")),
        "{body}"
    );
    let (status, body) = server
        .get(&format!("/r4/Provenance?target={MAP}%7C2099-01"))
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let source = body
        .pointer("/entry/0/resource/entity/0/what")
        .unwrap_or_else(|| panic!("the record of the load: {body}"));
    assert_eq!(source["display"], "list-2099-01.csv");
    assert_eq!(source["identifier"]["value"], report.sha256);
    assert!(
        body.pointer("/entry/0/resource/recorded").is_some(),
        "{body}"
    );
}

#[tokio::test]
async fn a_list_a_setting_names_too_is_read_once() {
    let dir = tempfile::tempdir().expect("tempdir");
    let report = load(dir.path(), &root(dir.path()), "2099-01", &ROWS).expect("loads");
    let server = over(dir, vec![report.dir]);
    assert_eq!(loinc(&server, "1070").await, (true, vec![OTHER.to_owned()]));
}

#[tokio::test]
async fn another_package_under_the_index_root_waits_to_be_named() {
    let dir = tempfile::tempdir().expect("tempdir");
    let report = load(dir.path(), &root(dir.path()), "2099-01", &ROWS).expect("loads");
    let manifest = report.dir.join("package.json");
    let text = std::fs::read_to_string(&manifest).expect("reads");
    std::fs::write(
        &manifest,
        text.replace("eu.ferroterm.lab-tests", "org.example.other"),
    )
    .expect("writes");
    let server = over(dir, Vec::new());
    let (_, body) = server.get(&format!("/r4/ConceptMap?url={MAP}")).await;
    assert_eq!(body["total"], 0, "{body}");
}
