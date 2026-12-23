// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! A nested code system through the editor: untouched, with a concept moved
//! and with a lifecycle changed.

#![expect(
    clippy::disallowed_types,
    reason = "the fixtures and what a save sends are compared as JSON"
)]

use serde_json::json;

use super::*;

/// `stored` as the editor opens it at R4B.
fn opened(stored: &Value) -> Draft {
    FhirVersion::R4B
        .decode(&stored.to_string())
        .expect("the server's own answer decodes at R4B")
}

/// `draft` as R4B writes it.
fn body_of(draft: &Draft) -> Value {
    body_at(draft, FhirVersion::R4B)
}

/// A code system of 400 concepts three levels deep, as the server holds it:
/// with no word on case, a `status` property of its own meaning, concepts
/// that state no lifecycle and one that states its own.
fn nested() -> Value {
    let note = json!([{"url": "urn:note", "valueString": "kept"}]);
    let wards: Vec<Value> = (0..100)
        .map(|at| {
            json!({
                "code": format!("w{at}"),
                "display": format!("Ward {at}"),
                "_display": {"extension": note},
                "extension": note,
                "designation": [{"extension": note, "language": "nl", "value": format!("Afdeling {at}"), "_value": {"id": "v"}}],
                "property": [
                    {"extension": note, "code": "beds", "valueInteger": at},
                    {"code": "status", "valueCode": "open"},
                ],
                "concept": [
                    {"code": format!("w{at}-a"), "concept": [{"code": format!("w{at}-a-1"), "definition": "A room"}]},
                    {"code": format!("w{at}-b"), "property": [
                        {"code": "inactive", "valueBoolean": true},
                        {"code": "status", "valueCode": "retired"},
                    ]},
                ],
            })
        })
        .collect();
    json!({
        "resourceType": "CodeSystem",
        "id": "wards",
        "meta": {"versionId": "5"},
        "url": "https://terminology.example/wards",
        "title": "Wards",
        "_title": {"extension": [{"url": "urn:note", "valueString": "kept"}]},
        "status": "active",
        "hierarchyMeaning": "is-a",
        "content": "complete",
        "property": [
            {"extension": note, "code": "beds", "type": "integer", "description": "How many beds"},
            {"code": "status", "type": "code", "description": "Open or closed"},
        ],
        "concept": wards,
    })
}

/// `draft` as `version` writes it.
fn body_at(draft: &Draft, version: FhirVersion) -> Value {
    serde_json::from_str(&draft.body(version).expect("the draft writes")).expect("JSON")
}

#[test]
fn a_nested_code_system_nobody_changed_is_written_as_it_was() {
    for version in FhirVersion::ALL {
        let draft: Draft = version.decode(&nested().to_string()).expect("it reads");
        assert_eq!(400, draft.concepts.len(), "every level is a row");
        assert_eq!("open", draft.concepts[0].own_status);
        assert_eq!("", draft.concepts[1].own_status);
        assert_eq!(nested(), body_at(&draft, version), "{version}");
    }
}

#[test]
fn a_concept_moves_under_another_with_what_stands_under_it() {
    let mut draft = opened(&nested());
    let moved = draft
        .concepts
        .iter_mut()
        .find(|concept| concept.code == "w0-a")
        .expect("the concept");
    moved.parent = "w1".to_owned();
    let mut expected = nested();
    let taken = expected["concept"][0]["concept"]
        .as_array_mut()
        .expect("concepts")
        .remove(0);
    expected["concept"][1]["concept"]
        .as_array_mut()
        .expect("concepts")
        .insert(0, taken);
    assert_eq!(expected, body_of(&draft));
}

#[test]
fn retiring_one_concept_leaves_the_status_of_every_other() {
    let mut draft = opened(&nested());
    draft.concepts[0].lifecycle = Lifecycle::Retired {
        on: "2026-12-23".to_owned(),
    };
    let body = body_of(&draft);
    assert_eq!(
        body["concept"][0]["property"],
        json!([
            {"code": "status", "valueCode": "retired"},
            {"code": "inactive", "valueBoolean": true},
            {"code": "retirementDate", "valueDateTime": "2026-12-23"},
            nested()["concept"][0]["property"][0],
        ])
    );
    assert_eq!(nested()["concept"][1], body["concept"][1]);
    let declared: Vec<(&str, Option<&str>)> = body["property"]
        .as_array()
        .expect("declarations")
        .iter()
        .filter_map(|held| Some((held["code"].as_str()?, held["description"].as_str())))
        .collect();
    assert_eq!(
        vec![
            ("inactive", None),
            ("deprecationDate", None),
            ("retirementDate", None),
            ("beds", Some("How many beds")),
            ("status", Some("Open or closed")),
        ],
        declared,
        "what the lifecycle needs is added, and the system's own words stay"
    );
}

#[test]
fn a_property_declared_twice_keeps_both_declarations() {
    let mut stored = nested();
    stored["property"] = json!([
        {"code": "beds", "uri": "urn:first", "type": "integer"},
        {"code": "beds", "uri": "urn:second", "type": "integer", "description": "Again"},
    ]);
    let draft = opened(&stored);
    assert_eq!(stored, body_of(&draft));
}
