// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The HL7 version 2 content the image carries (`share/hl7v2`), loaded from
//! the files themselves and asked as an HL7 v2 interface asks: the codes of a
//! message in one `batch`, the names of its code systems one by one
//! (<https://hl7.org/fhir/R4/conceptmap-operation-translate.html>,
//! <https://hl7.org/fhir/R4/namingsystem.html#search>).

#![expect(
    clippy::disallowed_types,
    reason = "the tests' fixtures and wire assertions are JSON"
)]

use std::path::{Path, PathBuf};

use http::StatusCode;
use serde_json::{Value, json};

use crate::fixture::Server;
use ferroterm_server::config::{Config, TerminologySection};

/// The base of the canonicals of HL7's v2-to-FHIR maps.
const GUIDE: &str = "http://hl7.org/fhir/uv/v2mappings/ConceptMap";
/// The base of the canonicals of the corrected maps of table 0202.
const CORRECTED: &str = "https://ferrobridge.eu/fhir/v2mappings/ConceptMap";
/// The base of the version 2 tables' canonicals.
const TABLE: &str = "http://terminology.hl7.org/CodeSystem";

/// A server whose one configured path is `path`.
fn over(path: PathBuf) -> Server {
    let config = Config {
        terminology: TerminologySection {
            code_systems: vec![path],
            ..TerminologySection::default()
        },
        ..Config::default()
    };
    Server::start_with_config(tempfile::tempdir().expect("tempdir"), config)
}

/// A server over the directory the image carries, named as one path.
fn shipped() -> Server {
    over(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../share/hl7v2"))
}

/// The query of a `$translate` of `code` in `system` through `map`.
fn translate(map: &str, system: &str, code: &str, target: &str) -> String {
    format!("ConceptMap/$translate?url={map}&system={system}&code={code}&targetsystem={target}")
}

/// The value of the parameter `name` of a `Parameters` body.
fn parameter<'a>(body: &'a Value, name: &str) -> Option<&'a Value> {
    let held = body
        .get("parameter")?
        .as_array()?
        .iter()
        .find(|held| held["name"] == name)?;
    held.as_object()?
        .iter()
        .find(|(key, _)| key.starts_with("value"))
        .map(|(_, value)| value)
}

/// The system and code of every match of a `$translate` answer.
fn matches(body: &Value) -> Vec<(String, String)> {
    let text = |coding: &Value, name: &str| coding[name].as_str().unwrap_or_default().to_owned();
    body["parameter"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|held| held["name"] == "match")
        .filter_map(|held| {
            let concept = held["part"]
                .as_array()?
                .iter()
                .find(|part| part["name"] == "concept")?;
            let coding = concept.get("valueCoding")?;
            Some((text(coding, "system"), text(coding, "code")))
        })
        .collect()
}

#[test]
fn every_shipped_resource_is_served() {
    let server = shipped();
    let state = server.state();
    let refused: Vec<String> = state
        .refused()
        .iter()
        .map(|refused| format!("{}: {}", refused.file.display(), refused.rule))
        .collect();
    assert!(refused.is_empty(), "{refused:#?}");
}

#[tokio::test]
async fn the_codes_of_a_message_translate_in_one_batch() {
    let server = shipped();
    let (gender, phone, usage) = (
        "http://hl7.org/fhir/administrative-gender",
        "http://hl7.org/fhir/contact-point-system",
        "http://hl7.org/fhir/contact-point-use",
    );
    let (report, observation, flag) = (
        "http://hl7.org/fhir/diagnostic-report-status",
        "http://hl7.org/fhir/observation-status",
        "http://terminology.hl7.org/CodeSystem/v3-ObservationInterpretation",
    );
    // Each: the map, the source system, the code sent, the target and its code.
    let asked = [
        (
            format!("{GUIDE}/table-hl70001-to-administrative-gender"),
            format!("{TABLE}/v2-0001"),
            "F",
            gender,
            "female",
        ),
        (
            format!("{CORRECTED}/table-hl70202-equipment-to-contact-point-system"),
            format!("{TABLE}/v2-0202"),
            "CP",
            phone,
            "phone",
        ),
        (
            format!("{CORRECTED}/table-hl70202-to-contact-point-use"),
            format!("{TABLE}/v2-0202"),
            "CP",
            usage,
            "mobile",
        ),
        (
            format!("{GUIDE}/table-hl70123-queries-to-diagnostic-report-status"),
            format!("{TABLE}/v2-0123"),
            "F",
            report,
            "final",
        ),
        (
            format!("{GUIDE}/table-hl70085-to-observation-status"),
            format!("{TABLE}/v2-0085"),
            "C",
            observation,
            "corrected",
        ),
        (
            format!("{GUIDE}/table-hl70078-to-v3-observationinterpretation"),
            flag.to_owned(),
            "HH",
            flag,
            "HH",
        ),
    ];
    let entries: Vec<Value> = asked
        .iter()
        .map(|(map, system, code, target, _)| {
            json!({"request": {"method": "GET", "url": translate(map, system, code, target)}})
        })
        .collect();
    let (status, body) = server
        .post(
            "/r4",
            &json!({"resourceType": "Bundle", "type": "batch", "entry": entries}),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let answers = body["entry"].as_array().expect("entries");
    assert_eq!(answers.len(), asked.len(), "{body}");
    for (answer, (map, _, code, target, expected)) in answers.iter().zip(&asked) {
        let answer = &answer["resource"];
        assert_eq!(
            parameter(answer, "result"),
            Some(&json!(true)),
            "{map} {code}: {answer}"
        );
        assert_eq!(
            matches(answer),
            [((*target).to_owned(), (*expected).to_owned())],
            "{map} {code}"
        );
    }
}

/// The answer to a `$translate` of the result status `code` of table 0085
/// through FerroTERM's correction of HL7's map.
async fn status_of(server: &Server, code: &str) -> Value {
    let query = translate(
        "https://ferroterm.eu/fhir/v2mappings/ConceptMap/table-hl70085-result-to-observation-status",
        &format!("{TABLE}/v2-0085"),
        code,
        "http://hl7.org/fhir/observation-status",
    );
    let (status, body) = server.get(&format!("/r4/{query}")).await;
    assert_eq!(status, StatusCode::OK, "{code}: {body}");
    body
}

#[tokio::test]
async fn a_result_nobody_verified_is_preliminary_and_a_pending_one_registered() {
    let server = shipped();
    for (code, expected) in [
        ("R", "preliminary"),
        ("S", "preliminary"),
        ("I", "registered"),
        ("V", "final"),
        ("B", "amended"),
        // HL7's own rows stand as HL7 wrote them.
        ("A", "amended"),
        ("C", "corrected"),
        ("D", "entered-in-error"),
        ("F", "final"),
        ("P", "preliminary"),
        ("W", "entered-in-error"),
        ("X", "cancelled"),
    ] {
        let body = status_of(&server, code).await;
        assert_eq!(
            parameter(&body, "result"),
            Some(&json!(true)),
            "{code}: {body}"
        );
        assert_eq!(
            matches(&body),
            [(
                String::from("http://hl7.org/fhir/observation-status"),
                expected.to_owned()
            )],
            "{code}"
        );
    }
}

#[tokio::test]
async fn what_is_no_result_has_no_status_in_the_correction_either() {
    let server = shipped();
    for code in ["N", "O", "U"] {
        let body = status_of(&server, code).await;
        assert_eq!(
            parameter(&body, "result"),
            Some(&json!(false)),
            "{code}: {body}"
        );
        assert_eq!(matches(&body), [], "{code}: {body}");
    }
}

#[tokio::test]
async fn a_code_hl7_maps_to_nothing_says_so_and_names_no_code() {
    let server = shipped();
    let query = translate(
        &format!("{GUIDE}/table-hl70085-to-observation-status"),
        &format!("{TABLE}/v2-0085"),
        "R",
        "http://hl7.org/fhir/observation-status",
    );
    let (status, body) = server.get(&format!("/r4/{query}")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(parameter(&body, "result"), Some(&json!(false)), "{body}");
    assert_eq!(matches(&body), [], "{body}");
}

#[tokio::test]
async fn a_table_says_which_codes_it_holds() {
    let server = shipped();
    for (code, held) in [("F", true), ("ZZ", false)] {
        for query in [
            format!("CodeSystem/$validate-code?url={TABLE}/v2-0085&code={code}"),
            format!(
                "ValueSet/$validate-code?url=http://terminology.hl7.org/ValueSet/v2-0085\
                 &system={TABLE}/v2-0085&code={code}"
            ),
        ] {
            let (status, body) = server.get(&format!("/r4/{query}")).await;
            assert_eq!(status, StatusCode::OK, "{query}: {body}");
            assert_eq!(
                parameter(&body, "result"),
                Some(&json!(held)),
                "{query}: {body}"
            );
        }
    }
}

#[tokio::test]
async fn a_code_system_is_found_once_by_its_short_name_and_by_its_oid() {
    let server = shipped();
    for (name, address) in [
        ("LN", "http://loinc.org"),
        ("2.16.840.1.113883.6.1", "http://loinc.org"),
        ("UCUM", "http://unitsofmeasure.org"),
        ("2.16.840.1.113883.6.8", "http://unitsofmeasure.org"),
        ("SCT", "http://snomed.info/sct"),
        ("2.16.840.1.113883.6.96", "http://snomed.info/sct"),
        ("I10", "http://hl7.org/fhir/sid/icd-10"),
        ("SNOMED-CT", "http://snomed.info/sct"),
        ("LOINC", "http://loinc.org"),
        ("ICD10", "http://hl7.org/fhir/sid/icd-10"),
    ] {
        let (status, body) = server
            .get(&format!(
                "/r4/NamingSystem?kind=codesystem&value:exact={name}"
            ))
            .await;
        assert_eq!(status, StatusCode::OK, "{name}: {body}");
        assert_eq!(body["total"], 1, "{name}: {body}");
        let ids = body
            .pointer("/entry/0/resource/uniqueId")
            .and_then(Value::as_array)
            .expect("unique ids");
        assert!(
            ids.iter()
                .any(|id| id["type"] == "uri" && id["preferred"] == true && id["value"] == address),
            "{name}: {body}"
        );
        // R4 codesystem-publication-status: a `retired` entry "should no longer be used", so a
        // client that asks for a name passes it over.
        assert_eq!(
            body.pointer("/entry/0/resource/status"),
            Some(&json!("active")),
            "{name}: {body}"
        );
    }
}

/// The code system of openEHR's instruction states.
const STATES: &str = "https://specifications.openehr.org/fhir/codesystem-instruction_states";
/// The base of the canonicals of `FerroTERM`'s maps from openEHR's states.
const STATE_MAPS: &str =
    "https://ferroterm.eu/fhir/openehr/ConceptMap/openehr-instruction-states-to";

/// Each state with its name, its FHIR request status and its FHIR status of a
/// medication request; an expired order has neither.
const STATE_PAIRS: [(&str, &str, Option<[&str; 2]>); 10] = [
    ("524", "initial", Some(["active", "active"])),
    ("526", "planned", Some(["active", "active"])),
    ("527", "postponed", Some(["on-hold", "on-hold"])),
    ("528", "cancelled", Some(["revoked", "cancelled"])),
    ("529", "scheduled", Some(["active", "active"])),
    ("245", "active", Some(["active", "active"])),
    ("530", "suspended", Some(["on-hold", "on-hold"])),
    ("531", "aborted", Some(["revoked", "stopped"])),
    ("532", "completed", Some(["completed", "completed"])),
    ("533", "expired", None),
];

#[tokio::test]
async fn each_openehr_state_has_its_request_status_and_an_expired_one_none() {
    let server = shipped();
    let targets = [
        ("request-status", "http://hl7.org/fhir/request-status"),
        (
            "medicationrequest-status",
            "http://hl7.org/fhir/CodeSystem/medicationrequest-status",
        ),
    ];
    for (code, _, statuses) in STATE_PAIRS {
        for (place, (map, target)) in targets.into_iter().enumerate() {
            let query = translate(&format!("{STATE_MAPS}-{map}"), STATES, code, target);
            let (status, body) = server.get(&format!("/r4/{query}")).await;
            assert_eq!(status, StatusCode::OK, "{code} {map}: {body}");
            let expected: Vec<(String, String)> = statuses
                .iter()
                .filter_map(|pair| pair.get(place))
                .map(|status| (target.to_owned(), (*status).to_owned()))
                .collect();
            assert_eq!(
                parameter(&body, "result"),
                Some(&json!(statuses.is_some())),
                "{code} {map}: {body}"
            );
            assert_eq!(matches(&body), expected, "{code} {map}: {body}");
        }
    }
}

#[tokio::test]
async fn the_ten_openehr_states_are_validated_and_looked_up() {
    let server = shipped();
    for (code, name, _) in STATE_PAIRS {
        let (status, body) = server
            .get(&format!(
                "/r4/CodeSystem/$validate-code?url={STATES}&code={code}"
            ))
            .await;
        assert_eq!(status, StatusCode::OK, "{code}: {body}");
        assert_eq!(parameter(&body, "result"), Some(&json!(true)), "{body}");
        let (status, body) = server
            .get(&format!(
                "/r4/CodeSystem/$lookup?system={STATES}&code={code}"
            ))
            .await;
        assert_eq!(status, StatusCode::OK, "{code}: {body}");
        assert_eq!(parameter(&body, "display"), Some(&json!(name)), "{body}");
    }
    let (status, body) = server
        .get(&format!(
            "/r4/CodeSystem/$validate-code?url={STATES}&code=525"
        ))
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(parameter(&body, "result"), Some(&json!(false)), "{body}");
}

#[tokio::test]
async fn a_system_says_which_code_lies_under_another() {
    let server = shipped();
    for (system, wide, narrow, outcome) in [
        ("condition-clinical", "inactive", "remission", "subsumes"),
        ("condition-clinical", "inactive", "resolved", "subsumes"),
        ("condition-clinical", "active", "resolved", "not-subsumed"),
        ("v3-ParticipationType", "IRCP", "PRCP", "subsumes"),
        ("v3-ParticipationType", "IRCP", "AUT", "not-subsumed"),
        ("v3-ActCode", "IMP", "NONAC", "subsumes"),
        ("v3-ActCode", "IMP", "AMB", "not-subsumed"),
    ] {
        let (status, body) = server
            .get(&format!(
                "/r4/CodeSystem/$subsumes?system={TABLE}/{system}&codeA={wide}&codeB={narrow}"
            ))
            .await;
        assert_eq!(status, StatusCode::OK, "{system} {narrow}: {body}");
        assert_eq!(
            parameter(&body, "outcome"),
            Some(&json!(outcome)),
            "{system} {wide} {narrow}: {body}"
        );
    }
}

#[tokio::test]
async fn the_systems_the_omop_guide_maps_from_are_served() {
    let server = shipped();
    for (system, code) in [
        ("admit-source", "emd"),
        ("discharge-disposition", "home"),
        ("immunization-origin", "recall"),
    ] {
        let (status, body) = server
            .get(&format!(
                "/r4/CodeSystem/$validate-code?url={TABLE}/{system}&code={code}"
            ))
            .await;
        assert_eq!(status, StatusCode::OK, "{system}: {body}");
        assert_eq!(parameter(&body, "result"), Some(&json!(true)), "{body}");
    }
}

/// Writes a code system of `name` as the resource of the directory `dir`,
/// with a package manifest when `package` says so.
fn write(dir: &Path, name: &str, package: bool) {
    std::fs::create_dir_all(dir).expect("creates");
    let system = json!({"resourceType": "CodeSystem", "id": name,
        "url": format!("http://example.org/fhir/CodeSystem/{name}"), "version": "1",
        "status": "active", "content": "complete", "concept": [{"code": "a"}]});
    std::fs::write(
        dir.join(format!("CodeSystem-{name}.json")),
        system.to_string(),
    )
    .expect("writes");
    if package {
        let manifest = json!({"name": name, "version": "1.0.0", "fhirVersions": ["4.0.1"]});
        std::fs::write(dir.join("package.json"), manifest.to_string()).expect("writes");
    }
}

/// Whether `server` serves the code system [`write`] wrote as `name`.
async fn serves(server: &Server, name: &str) -> bool {
    server.get(&format!("/r4/CodeSystem/{name}")).await.0 == StatusCode::OK
}

#[tokio::test]
async fn a_directory_of_packages_loads_each_child_that_has_a_manifest() {
    let dir = tempfile::tempdir().expect("tempdir");
    write(dir.path(), "own", false);
    write(&dir.path().join("first"), "first", true);
    write(&dir.path().join("second"), "second", true);
    write(&dir.path().join("loose"), "loose", false);
    let server = over(dir.path().to_path_buf());
    assert!(serves(&server, "own").await, "its own files are read");
    assert!(serves(&server, "first").await);
    assert!(serves(&server, "second").await);
    assert!(
        !serves(&server, "loose").await,
        "a child without a manifest is no package"
    );
}

#[tokio::test]
async fn a_package_is_read_alone_and_not_the_packages_inside_it() {
    let dir = tempfile::tempdir().expect("tempdir");
    write(dir.path(), "outer", true);
    write(&dir.path().join("inner"), "inner", true);
    let server = over(dir.path().to_path_buf());
    assert!(serves(&server, "outer").await);
    assert!(!serves(&server, "inner").await);
}
