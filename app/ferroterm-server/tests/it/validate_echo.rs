// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The `codeableConcept` output of both `$validate-code` operations echoes the
//! request's own input, every element the client wrote included
//! (<https://hl7.org/fhir/R5/codesystem-operation-validate-code.html>,
//! <https://hl7.org/fhir/R5/valueset-operation-validate-code.html>).

#![expect(
    clippy::disallowed_types,
    reason = "the tests' fixtures and wire assertions are JSON"
)]

use ferroterm_testkit::fhir::{ANIMALS, VS_ALL};
use http::StatusCode;
use serde_json::{Value, json};

use crate::fixture::{Server, parameter};

const VERSIONS: [&str; 4] = ["r4", "r4b", "r5", "r6"];

/// A `codeableConcept` whose coding carries an extension and `userSelected`.
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn concept() -> Value {
    json!({"coding": [{
        "extension": [{"url": "http://example.org/StructureDefinition/note", "valueCode": "sent"}],
        "system": ANIMALS,
        "code": "cat",
        "userSelected": true
    }], "text": "a cat"})
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
async fn the_codeable_concept_comes_back_as_sent_on_every_version() {
    let server = Server::start_with_resources();
    for version in VERSIONS {
        for (operation, target) in [
            (
                "CodeSystem/$validate-code",
                json!({"name": "url", "valueUri": ANIMALS}),
            ),
            (
                "ValueSet/$validate-code",
                json!({"name": "url", "valueUri": VS_ALL}),
            ),
        ] {
            let request = json!({"resourceType": "Parameters", "parameter": [
                target,
                {"name": "codeableConcept", "valueCodeableConcept": concept()}
            ]});
            let (status, body) = server
                .post(&format!("/{version}/{operation}"), &request)
                .await;
            assert_eq!(status, StatusCode::OK, "{version} {operation}: {body}");
            let echoed =
                &parameter(&body, "codeableConcept").expect("echo")["valueCodeableConcept"];
            assert_eq!(echoed, &concept(), "{version} {operation}: {body}");
        }
    }
}
