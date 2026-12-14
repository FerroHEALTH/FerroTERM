// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! ICD-11 `$lookup` in a display language WHO does not publish: the display
//! in English and a `warning` saying so, on every release the server mounts
//! (tx-ecosystem IG, `icd-11.md`, Display Language; the ecosystem's
//! `lookup-mms-zxx`).

#![expect(
    clippy::disallowed_types,
    reason = "the tests' fixtures and wire assertions are JSON"
)]

use ferroterm_server::config::{Config, TerminologySection};
use http::StatusCode;
use serde_json::Value;

use crate::fixture::Server;

const MMS: &str = "http://id.who.int/icd/release/11/mms";

#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn warnings(body: &Value) -> Vec<&str> {
    body["parameter"]
        .as_array()
        .expect("parameters")
        .iter()
        .filter(|p| p["name"] == "warning")
        .map(|p| p["valueString"].as_str().expect("a string warning"))
        .collect()
}

fn icd11_server() -> Server {
    let dir = tempfile::tempdir().expect("tempdir");
    ferroterm_testkit::icd11::write_artifacts(dir.path()).expect("builds");
    let config = Config {
        terminology: TerminologySection {
            index: vec![dir.path().join("mms"), dir.path().join("entity")],
            ..TerminologySection::default()
        },
        ..Config::default()
    };
    Server::start_with_config(dir, config)
}

#[tokio::test]
async fn an_unpublished_display_language_answers_a_warning_on_every_version() {
    let server = icd11_server();
    let cholera = ferroterm_testkit::icd11::CHOLERA;
    for version in ["r4", "r4b", "r5", "r6"] {
        let lookup = format!("/{version}/CodeSystem/$lookup?system={MMS}&code={cholera}");
        let (status, body) = server.get(&format!("{lookup}&displayLanguage=zxx")).await;
        assert_eq!(status, StatusCode::OK, "{version}: {body}");
        let found = warnings(&body);
        assert_eq!(found.len(), 1, "{version}: one warning: {body}");
        assert!(found.iter().all(|w| w.contains("zxx")), "{version}: {body}");

        let (status, body) = server.get(&format!("{lookup}&displayLanguage=fr")).await;
        assert_eq!(status, StatusCode::OK, "{version}: {body}");
        assert!(
            warnings(&body).is_empty(),
            "{version}: French is published: {body}"
        );
    }
}
