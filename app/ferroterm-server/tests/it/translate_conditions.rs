// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! `ConceptMap/$translate` over a mapping that holds under a condition: "This
//! mapping is only applicable if the specified element can be resolved, and it
//! has the specified value"
//! (<https://hl7.org/fhir/R4/conceptmap-definitions.html#ConceptMap.group.element.target.dependsOn>).
//!
//! The map relates one code to two colours, one for each unit, as a
//! laboratory's map relates one test to two codes. Every code is invented.

#![expect(
    clippy::disallowed_types,
    reason = "the tests' fixtures and wire assertions are JSON"
)]

use http::StatusCode;
use serde_json::{Value, json};

use crate::fixture::Server;
use ferroterm_testkit::fhir::{ANIMALS, COLOURS, VS_PETS};

const MAP: &str = "http://example.org/fhir/ConceptMap/conditional";
const UNITS: &str = "http://unitsofmeasure.org";
/// The data element the map's rules depend on.
const UNIT: &str = "http://example.org/fhir/attribute/unit";

/// The FHIR bases, with what each calls the parts of the operation.
const VERSIONS: [Version; 4] = [
    Version::family("r4", false),
    Version::family("r4b", false),
    Version::family("r5", true),
    Version::family("r6", true),
];

/// What one FHIR version calls the parts this file writes and reads.
#[derive(Debug, Clone, Copy)]
struct Version {
    base: &'static str,
    /// Whether it is of the R5 family.
    r5: bool,
}

impl Version {
    const fn family(base: &'static str, r5: bool) -> Self {
        Self { base, r5 }
    }

    /// A `dependsOn` rule: the unit is `code`.
    fn rule(self, code: &str) -> Value {
        if self.r5 {
            json!([{"attribute": "unit", "valueCoding": {"system": UNITS, "code": code}}])
        } else {
            json!([{"property": UNIT, "system": UNITS, "value": code}])
        }
    }

    /// A target of the map, `equivalent`, under `rule`.
    fn target(self, code: &str, rule: Option<Value>) -> Value {
        let relation = if self.r5 {
            "relationship"
        } else {
            "equivalence"
        };
        let target = json!({"code": code, (relation): "equivalent"});
        match rule {
            Some(rule) => with(target, "dependsOn", rule),
            None => target,
        }
    }

    /// The map that relates `cat` to `targets`, any other code to `blue`.
    fn map(self, targets: &[Value]) -> Value {
        let mut unmapped = json!({"mode": "fixed", "code": "blue"});
        let mut map = json!({"resourceType": "ConceptMap", "url": MAP, "version": "1",
            "status": "draft"});
        if self.r5 {
            unmapped = with(unmapped, "relationship", json!("related-to"));
            map = with(
                map,
                "additionalAttribute",
                json!([{"code": "unit", "uri": UNIT, "type": "Coding"}]),
            );
        }
        with(
            map,
            "group",
            json!([{"source": ANIMALS, "target": COLOURS,
            "element": [{"code": "cat", "target": targets}], "unmapped": unmapped}]),
        )
    }

    /// The two colours of a cat: `RED` in mg, `Green` in mmol.
    fn by_unit(self) -> Value {
        self.map(&[
            self.target("RED", Some(self.rule("mg"))),
            self.target("Green", Some(self.rule("mmol"))),
        ])
    }

    /// The `dependency` input that gives the unit `code` of `system`.
    fn unit(self, system: &str, code: &str) -> Value {
        let coding = json!({"system": system, "code": code});
        if self.r5 {
            self.dependency(&json!({"name": "value", "valueCoding": coding}))
        } else {
            self.dependency(
                &json!({"name": "concept", "valueCodeableConcept": {"coding": [coding]}}),
            )
        }
    }

    /// The `dependency` input for the unit, with the part `value`.
    fn dependency(self, value: &Value) -> Value {
        let element = if self.r5 { "attribute" } else { "element" };
        json!({"name": "dependency", "part": [{"name": element, "valueUri": UNIT}, value]})
    }

    /// Asks for `cat` through `map` with the inputs `given`.
    async fn ask(self, server: &Server, map: &Value, given: &[Value]) -> (StatusCode, Value) {
        let (system, code) = if self.r5 {
            ("sourceSystem", "sourceCode")
        } else {
            ("system", "code")
        };
        let mut parameters = vec![
            json!({"name": "url", "valueUri": MAP}),
            json!({"name": system, "valueUri": ANIMALS}),
            json!({"name": code, "valueCode": "cat"}),
            json!({"name": "tx-resource", "resource": map}),
        ];
        parameters.extend_from_slice(given);
        server
            .post(
                &format!("/{}/ConceptMap/$translate", self.base),
                &json!({"resourceType": "Parameters", "parameter": parameters}),
            )
            .await
    }
}

/// The object `value` with the member `name` set to `member`.
fn with(mut value: Value, name: &str, member: Value) -> Value {
    value
        .as_object_mut()
        .expect("an object")
        .insert(name.to_owned(), member);
    value
}

/// The parameters of `body` named `name`.
fn named<'a>(body: &'a Value, name: &str) -> Vec<&'a Value> {
    body["parameter"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|held| held["name"] == name)
        .collect()
}

/// `result`, and the code of every match, of an answer with status 200.
fn answer(version: Version, (status, body): &(StatusCode, Value)) -> (bool, Vec<String>) {
    assert_eq!(*status, StatusCode::OK, "{}: {body}", version.base);
    let result = named(body, "result")
        .first()
        .and_then(|held| held["valueBoolean"].as_bool())
        .expect("a result");
    let codes = named(body, "match")
        .iter()
        .filter_map(|found| found["part"].as_array())
        .filter_map(|parts| parts.iter().find(|part| part["name"] == "concept"))
        .filter_map(|part| part.pointer("/valueCoding/code")?.as_str())
        .map(str::to_owned)
        .collect();
    (result, codes)
}

/// The `message` of an answer, empty for none.
fn message(body: &Value) -> &str {
    named(body, "message")
        .first()
        .and_then(|held| held["valueString"].as_str())
        .unwrap_or_default()
}

/// The severity and the message id of every issue of an answer.
fn issues(body: &Value) -> Vec<(&str, &str)> {
    named(body, "issues")
        .iter()
        .filter_map(|held| held.pointer("/resource/issue")?.as_array())
        .flatten()
        .map(|issue| {
            (
                issue["severity"].as_str().unwrap_or_default(),
                issue
                    .pointer("/extension/0/valueString")
                    .and_then(Value::as_str)
                    .unwrap_or_default(),
            )
        })
        .collect()
}

const HELD_BACK: &str = "TRANSLATE_CONCEPTMAP_DEPENDS_ON";

#[tokio::test]
async fn a_condition_the_request_meets_lets_its_mapping_hold_and_no_other() {
    let server = Server::start_with_resources();
    for version in VERSIONS {
        let map = version.by_unit();
        for (unit, colour) in [("mg", "RED"), ("mmol", "Green")] {
            let answered = version
                .ask(&server, &map, &[version.unit(UNITS, unit)])
                .await;
            assert_eq!(
                answer(version, &answered),
                (true, vec![colour.to_owned()]),
                "{} {unit}: {}",
                version.base,
                answered.1
            );
            assert_eq!(message(&answered.1), "", "{}", version.base);
        }
    }
}

#[tokio::test]
async fn a_condition_the_request_does_not_meet_gives_no_code_and_is_named() {
    let server = Server::start_with_resources();
    for version in VERSIONS {
        let given = [version.unit(UNITS, "L")];
        let answered = version.ask(&server, &version.by_unit(), &given).await;
        assert_eq!(answer(version, &answered), (false, Vec::new()));
        let body = &answered.1;
        for fact in [
            MAP,
            UNIT,
            "mg",
            "mmol",
            "RED",
            "Green",
            "states another value",
        ] {
            assert!(message(body).contains(fact), "{fact}: {body}");
        }
        assert_eq!(
            issues(body),
            [("error", HELD_BACK), ("error", HELD_BACK)],
            "{body}"
        );
    }
}

#[tokio::test]
async fn a_condition_the_request_does_not_state_gives_no_code_and_is_named() {
    let server = Server::start_with_resources();
    for version in VERSIONS {
        let map = version.map(&[version.target("RED", Some(version.rule("mg")))]);
        let answered = version.ask(&server, &map, &[]).await;
        assert_eq!(
            answer(version, &answered),
            (false, Vec::new()),
            "one row for one unit is no answer for every unit, and the unmapped rule is none either"
        );
        let body = &answered.1;
        for fact in [MAP, UNIT, "mg", "RED", "does not state"] {
            assert!(message(body).contains(fact), "{fact}: {body}");
        }
        assert_eq!(issues(body), [("error", HELD_BACK)], "{body}");
    }
}

#[tokio::test]
async fn a_mapping_without_a_condition_answers_beside_one_that_is_held_back() {
    let server = Server::start_with_resources();
    for version in VERSIONS {
        let map = version.map(&[
            version.target("RED", None),
            version.target("Green", Some(version.rule("mmol"))),
        ]);
        let answered = version.ask(&server, &map, &[]).await;
        assert_eq!(
            answer(version, &answered),
            (true, vec![String::from("RED")])
        );
        assert!(
            message(&answered.1).contains("does not state"),
            "{}",
            answered.1
        );
        assert_eq!(issues(&answered.1), [("warning", HELD_BACK)]);
        let given = [version.unit(UNITS, "mg")];
        let answered = version.ask(&server, &map, &given).await;
        assert_eq!(
            answer(version, &answered),
            (true, vec![String::from("RED")])
        );
        assert_eq!(
            message(&answered.1),
            "",
            "a condition the request states otherwise is settled"
        );
    }
}

#[tokio::test]
async fn a_code_of_another_system_does_not_meet_a_condition_that_names_one() {
    let server = Server::start_with_resources();
    for version in VERSIONS {
        let given = [version.unit("http://example.org/fhir/CodeSystem/units", "mg")];
        let answered = version.ask(&server, &version.by_unit(), &given).await;
        assert_eq!(answer(version, &answered), (false, Vec::new()));
    }
}

#[tokio::test]
async fn every_condition_of_a_mapping_has_to_be_met() {
    let server = Server::start_with_resources();
    for version in VERSIONS {
        let mut rules = version.rule("mg");
        let second = if version.r5 {
            json!({"attribute": "specimen", "valueString": "serum"})
        } else {
            json!({"property": "specimen", "value": "serum"})
        };
        rules.as_array_mut().expect("rules").push(second);
        let map = version.map(&[version.target("RED", Some(rules))]);
        let answered = version
            .ask(&server, &map, &[version.unit(UNITS, "mg")])
            .await;
        assert_eq!(answer(version, &answered), (false, Vec::new()));
        assert!(
            message(&answered.1).contains("does not state 'specimen'"),
            "{}",
            answered.1
        );
    }
}

#[tokio::test]
async fn a_dependency_without_its_value_is_refused() {
    let server = Server::start_with_resources();
    for version in VERSIONS {
        let element = if version.r5 { "attribute" } else { "element" };
        let given = [json!({"name": "dependency", "part": [
            {"name": element, "valueUri": UNIT}]})];
        let (status, body) = version.ask(&server, &version.by_unit(), &given).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{}: {body}", version.base);
        assert_eq!(body["issue"][0]["code"], "invalid", "{body}");
    }
}

#[tokio::test]
async fn r5_answers_what_a_match_depended_on_and_reads_a_value_set_condition() {
    let server = Server::start_with_resources();
    for version in VERSIONS.into_iter().filter(|version| version.r5) {
        let given = [version.unit(UNITS, "mg")];
        let (_, body) = version.ask(&server, &version.by_unit(), &given).await;
        let found = named(&body, "match");
        let parts = found
            .first()
            .and_then(|held| held["part"].as_array())
            .expect("a match");
        let met = parts
            .iter()
            .find(|part| part["name"] == "dependsOn")
            .expect("dependsOn");
        assert_eq!(met["part"][0]["valueUri"], UNIT, "{body}");
        assert_eq!(met["part"][1]["valueCoding"]["code"], "mg", "{body}");

        // NOTE: R5 `dependsOn.valueSet`: "This mapping applies if the data element value is
        // a code from this value set" (conceptmap-definitions.html).
        let map = version.map(&[version.target(
            "RED",
            Some(json!([{"attribute": "unit", "valueSet": VS_PETS}])),
        )]);
        for (code, held) in [("kitten", true), ("plant", false)] {
            let given = [version.unit(ANIMALS, code)];
            let answered = version.ask(&server, &map, &given).await;
            assert_eq!(answer(version, &answered).0, held, "{code}: {}", answered.1);
        }
    }
}
