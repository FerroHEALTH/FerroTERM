// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! `ConceptMap/$translate` on the wire
//! (<https://hl7.org/fhir/R4B/conceptmap-operation-translate.html>).

use http::StatusCode;
use serde_json::{Value, json};

use crate::fixture::Server;
use ferroterm_testkit::fhir::{ANIMALS, CM_ANIMALS_COLOURS, COLOURS};

#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn param<'a>(body: &'a Value, name: &str) -> Option<&'a Value> {
    body["parameter"]
        .as_array()?
        .iter()
        .find(|p| p["name"] == name)
}

#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn part<'a>(m: &'a Value, name: &str) -> Option<&'a Value> {
    m["part"].as_array()?.iter().find(|p| p["name"] == name)
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
async fn translate_by_get_and_post_answers_matches() {
    let server = Server::start_with_resources();
    let (status, body) = server
        .get(&format!(
            "/r4b/ConceptMap/$translate?url={CM_ANIMALS_COLOURS}&system={ANIMALS}&code=cat"
        ))
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        param(&body, "result").expect("result")["valueBoolean"],
        true
    );
    let m = param(&body, "match").expect("match");
    assert_eq!(
        part(m, "equivalence").expect("equivalence")["valueCode"],
        "equivalent"
    );
    assert_eq!(
        part(m, "concept").expect("concept")["valueCoding"]["code"],
        "RED"
    );
    assert_eq!(
        part(m, "concept").expect("concept")["valueCoding"]["system"],
        COLOURS
    );
    // The ecosystem answers `source` as a canonical (`url|version`).
    assert_eq!(
        part(m, "source").expect("source")["valueCanonical"],
        format!("{CM_ANIMALS_COLOURS}|1.0")
    );
    let (status, body) = server
        .post(
            "/r4b/ConceptMap/$translate",
            &json!({"resourceType": "Parameters", "parameter": [
                {"name": "coding", "valueCoding": {"system": ANIMALS, "code": "fish"}},
                {"name": "targetsystem", "valueUri": COLOURS}
            ]}),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    // An explicit `noMap` is a match that translates nothing: `result` false
    // (R4B `$translate`, "can only be true if at least one returned match has
    // an equivalence which is not unmatched or disjoint"), the overlay's
    // `noMap` part, no `equivalence`, and no message.
    assert_eq!(
        param(&body, "result").expect("result")["valueBoolean"],
        false
    );
    let m = param(&body, "match").expect("match");
    assert!(part(m, "equivalence").is_none(), "{body}");
    assert_eq!(part(m, "noMap").expect("noMap")["valueBoolean"], true);
    assert_eq!(
        part(m, "sourceComment").expect("sourceComment")["valueString"],
        "fish have no colour"
    );
    assert_eq!(
        part(m, "sourceConcept").expect("sourceConcept")["valueCoding"]["code"],
        "fish"
    );
    assert_eq!(
        part(m, "originMap").expect("originMap")["valueCanonical"],
        format!("{CM_ANIMALS_COLOURS}|1.0"),
        "originMap is pre-adopted from R6 as a canonical"
    );
    assert!(param(&body, "message").is_none(), "{body}");
}

#[tokio::test]
async fn translate_on_r4b_accepts_the_pre_adopted_r6_names() {
    let server = Server::start_with_resources();
    let (status, body) = server
        .get(&format!(
            "/r4b/ConceptMap/$translate?url={CM_ANIMALS_COLOURS}&sourceSystem={ANIMALS}&sourceCode=cat&targetSystem={COLOURS}"
        ))
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        param(&body, "result").expect("result")["valueBoolean"],
        true
    );
    let m = param(&body, "match").expect("match");
    assert_eq!(
        part(m, "concept").expect("concept")["valueCoding"]["code"],
        "RED"
    );
    // A `targetCode` reads the map in reverse, as R5 defines it; the match is
    // reported source to target.
    let (status, body) = server
        .get(&format!(
            "/r4b/ConceptMap/$translate?url={CM_ANIMALS_COLOURS}&system={COLOURS}&targetCode=RED"
        ))
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let m = param(&body, "match").expect("match");
    assert_eq!(
        part(m, "concept").expect("concept")["valueCoding"]["code"],
        "RED"
    );
    assert_eq!(
        part(m, "sourceConcept").expect("sourceConcept")["valueCoding"]["code"],
        "cat"
    );
    // NOTE: R4 and R4B $translate: `reverse` returns "all the codes that might be mapped to this
    // code", and `match.concept` is "The translation outcome"; `sourceConcept` is the sent Coding.
    for version in ["r4", "r4b"] {
        let (status, body) = server
            .get(&format!(
                "/{version}/ConceptMap/$translate?system={COLOURS}&code=RED&reverse=true&targetsystem={ANIMALS}"
            ))
            .await;
        assert_eq!(status, StatusCode::OK, "{version}: {body}");
        let m = param(&body, "match").expect("match");
        assert_eq!(
            part(m, "concept").expect("concept")["valueCoding"]["code"],
            "cat",
            "{version}: {body}"
        );
        assert_eq!(
            part(m, "concept").expect("concept")["valueCoding"]["system"],
            ANIMALS,
            "{version}: {body}"
        );
        assert_eq!(
            part(m, "sourceConcept").expect("sourceConcept")["valueCoding"]["code"],
            "RED",
            "{version}: {body}"
        );
        // A reverse read that finds nothing names both systems.
        let (status, body) = server
            .get(&format!(
                "/{version}/ConceptMap/$translate?url={CM_ANIMALS_COLOURS}&system={ANIMALS}&code=cat&reverse=true&targetsystem={COLOURS}"
            ))
            .await;
        assert_eq!(status, StatusCode::OK, "{version}: {body}");
        let message = param(&body, "message").expect("message")["valueString"]
            .as_str()
            .expect("a message");
        assert!(
            message.contains(ANIMALS) && message.contains(COLOURS),
            "{version}: {message}"
        );
    }
    // NOTE: tx-ecosystem IG, requirements, Reverse translation: an R4 server
    // supports the `targetcode` form, whose `targetsystem` names that code's system.
    for version in ["r4", "r4b"] {
        let (status, body) = server
            .get(&format!(
                "/{version}/ConceptMap/$translate?url={CM_ANIMALS_COLOURS}&targetcode=RED&targetsystem={COLOURS}&system={ANIMALS}"
            ))
            .await;
        assert_eq!(status, StatusCode::OK, "{version}: {body}");
        let m = param(&body, "match").expect("match");
        assert_eq!(
            part(m, "concept").expect("concept")["valueCoding"]["code"],
            "RED",
            "{version}: {body}"
        );
        assert_eq!(
            part(m, "sourceConcept").expect("sourceConcept")["valueCoding"]["code"],
            "cat",
            "{version}: {body}"
        );
    }
    // R5 declares no `reverse`; the refusal names the target inputs.
    let (status, body) = server
        .get(&format!(
            "/r5/ConceptMap/$translate?url={CM_ANIMALS_COLOURS}&system={ANIMALS}&sourceCode=cat&reverse=true"
        ))
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(body["issue"][0]["code"], "not-supported");
}

#[tokio::test]
async fn translate_refuses_what_it_cannot_answer() {
    let server = Server::start_with_resources();
    let (status, body) = server
        .get(&format!(
            "/r4b/ConceptMap/$translate?url={CM_ANIMALS_COLOURS}&code=cat"
        ))
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(body["issue"][0]["code"], "invalid");
    let (status, body) = server
        .get(&format!("/r4b/ConceptMap/$translate?url=http://example.org/fhir/ConceptMap/nowhere&system={ANIMALS}&code=cat"))
        .await;
    // NOTE: tx-ecosystem IG requirements.md at c624672, `$translate`: "A map the server does not
    // know is therefore *not* a 4xx"; the answer says why in `issues`.
    assert_eq!(status, StatusCode::OK, "{body}");
    let parameter = |name: &str| {
        body["parameter"]
            .as_array()
            .expect("parameters")
            .iter()
            .find(|p| p["name"] == name)
            .cloned()
            .unwrap_or_else(|| panic!("no {name}: {body}"))
    };
    assert_eq!(parameter("result")["valueBoolean"], false, "{body}");
    let issue = &parameter("issues")["resource"]["issue"][0];
    assert_eq!(issue["code"], "not-found", "{body}");
    assert_eq!(issue["details"]["coding"][0]["code"], "not-found", "{body}");
    assert_eq!(
        issue["extension"][0]["valueString"], "TRANSLATE_CONCEPTMAP_UNKNOWN",
        "{body}"
    );
    let (status, body) = server.get("/r4b/metadata").await;
    assert_eq!(status, StatusCode::OK);
    let concept_map = body["rest"][0]["resource"]
        .as_array()
        .expect("resources")
        .iter()
        .find(|r| r["type"] == "ConceptMap")
        .expect("ConceptMap");
    assert_eq!(concept_map["operation"][0]["name"], "translate");
}

// The ecosystem IG 1.11.0, `$translate`, The result: an invalid target keeps its
// match and adds one `error`, and an unknown target system adds a `note` part
// (<https://hl7.org/fhir/uv/tx-ecosystem/requirements.html>).
#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
async fn translate_checks_every_target_code_on_every_version() {
    let server = Server::start_with_resources();
    let nowhere = "http://example.org/fhir/CodeSystem/nowhere";
    let map = "http://example.org/fhir/ConceptMap/checked";
    for (base, relation, system_in, code_in) in [
        ("r4", "equivalence", "system", "code"),
        ("r4b", "equivalence", "system", "code"),
        ("r5", "relationship", "sourceSystem", "sourceCode"),
        ("r6", "relationship", "sourceSystem", "sourceCode"),
    ] {
        let group = |target: &str, code: &str, to: &str| {
            json!({"source": ANIMALS, "target": target, "element": [
                {"code": code, "target": [{"code": to, (relation): "equivalent"}]}]})
        };
        let concept_map = json!({"resourceType": "ConceptMap", "url": map,
            "version": "1", "status": "draft", "group": [
                group(COLOURS, "dog", "MAUVE"), group(nowhere, "fish", "x")]});
        let ask = |code: &str| {
            json!({"resourceType": "Parameters", "parameter": [
                {"name": "url", "valueUri": map},
                {"name": system_in, "valueUri": ANIMALS},
                {"name": code_in, "valueCode": code},
                {"name": "tx-resource", "resource": concept_map.clone()}]})
        };
        let path = format!("/{base}/ConceptMap/$translate");
        let (status, body) = server.post(&path, &ask("dog")).await;
        assert_eq!(status, StatusCode::OK, "{base}: {body}");
        let m = param(&body, "match").expect("the match stays");
        assert_eq!(
            part(m, "concept").expect("concept")["valueCoding"]["code"],
            "MAUVE",
            "{base}"
        );
        assert_eq!(
            param(&body, "error").expect("error")["valueString"],
            format!("The code 'MAUVE' is not valid in the code system '{COLOURS}'"),
            "{base}: {body}"
        );
        assert!(part(m, "note").is_none(), "{base}: {body}");
        let (status, body) = server.post(&path, &ask("fish")).await;
        assert_eq!(status, StatusCode::OK, "{base}: {body}");
        assert!(param(&body, "error").is_none(), "{base}: {body}");
        let m = param(&body, "match").expect("match");
        assert_eq!(
            part(m, "note").expect("note")["valueString"],
            format!(
                "The code system '{nowhere}' is not known, so the code 'x' has not been validated"
            ),
            "{base}: {body}"
        );
    }
}

// The ecosystem IG, `$translate`: a target not in its code system's normal form
// keeps `concept` as the map states it and adds `normalized-concept`
// (<https://hl7.org/fhir/uv/tx-ecosystem/requirements.html>).
#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
async fn translate_adds_the_normalized_concept_on_every_version() {
    let server = Server::start_with_resources();
    let shades = "http://example.org/fhir/CodeSystem/shades";
    let map = "http://example.org/fhir/ConceptMap/shades";
    let code_system = json!({"resourceType": "CodeSystem", "url": shades, "version": "1",
        "status": "draft", "content": "complete", "caseSensitive": false,
        "concept": [{"code": "Mauve", "display": "Mauve"}]});
    for (base, relation, system_in, code_in) in [
        ("r4", "equivalence", "system", "code"),
        ("r4b", "equivalence", "system", "code"),
        ("r5", "relationship", "sourceSystem", "sourceCode"),
        ("r6", "relationship", "sourceSystem", "sourceCode"),
    ] {
        let concept_map = json!({"resourceType": "ConceptMap", "url": map,
            "version": "1", "status": "draft", "group": [
                {"source": ANIMALS, "target": shades, "element": [
                    {"code": "dog", "target": [{"code": "MAUVE", (relation): "equivalent"}]}]}]});
        let ask = json!({"resourceType": "Parameters", "parameter": [
            {"name": "url", "valueUri": map},
            {"name": system_in, "valueUri": ANIMALS},
            {"name": code_in, "valueCode": "dog"},
            {"name": "tx-resource", "resource": code_system.clone()},
            {"name": "tx-resource", "resource": concept_map}]});
        let (status, body) = server
            .post(&format!("/{base}/ConceptMap/$translate"), &ask)
            .await;
        assert_eq!(status, StatusCode::OK, "{base}: {body}");
        assert!(param(&body, "error").is_none(), "{base}: {body}");
        let m = param(&body, "match").expect("match");
        assert_eq!(
            part(m, "concept").expect("concept")["valueCoding"]["code"],
            "MAUVE",
            "{base}: {body}"
        );
        let normalized = &part(m, "normalized-concept").expect("normalized-concept")["valueCoding"];
        assert_eq!(normalized["code"], "Mauve", "{base}: {body}");
        assert_eq!(normalized["system"], shades, "{base}: {body}");
    }
}
