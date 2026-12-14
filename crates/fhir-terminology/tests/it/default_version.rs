// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The version a version-less canonical resolves to: "the latest version
//! approved for production use", ordered by the resource's
//! `versionAlgorithm[x]` (<https://hl7.org/fhir/R5/references.html#versions>,
//! §2.1.3.0.7).

use fhir_terminology::fhir_codesystem::load::FhirVersion;
use fhir_terminology::version_algorithm::VersionAlgorithm;

use crate::value_set::World;

const SYSTEM: &str = "http://example.org/fhir/CodeSystem/versions";
const SET: &str = "http://example.org/fhir/ValueSet/versions";
const MAP: &str = "http://example.org/fhir/ConceptMap/versions";

/// An R5 `CodeSystem` at `version`, with `status` and, when given, a coded
/// `versionAlgorithm`.
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn code_system(version: &str, status: &str, algorithm: Option<&str>) -> serde_json::Value {
    let mut resource = serde_json::json!({
      "resourceType": "CodeSystem", "url": SYSTEM, "version": version,
      "name": "Versions", "status": status, "content": "complete",
      "concept": [{"code": "a", "display": "A"}]
    });
    if let Some(code) = algorithm {
        resource.as_object_mut().expect("an object").insert(
            String::from("versionAlgorithmCoding"),
            serde_json::json!({"system": "http://hl7.org/fhir/version-algorithm", "code": code}),
        );
    }
    resource
}

#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn value_set(version: &str, status: &str, algorithm: Option<&str>) -> serde_json::Value {
    let mut resource = serde_json::json!({
      "resourceType": "ValueSet", "url": SET, "version": version,
      "name": "Versions", "status": status,
      "compose": {"include": [{"system": SYSTEM}]}
    });
    if let Some(code) = algorithm {
        resource.as_object_mut().expect("an object").insert(
            String::from("versionAlgorithmCoding"),
            serde_json::json!({"system": "http://hl7.org/fhir/version-algorithm", "code": code}),
        );
    }
    resource
}

#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn concept_map(version: &str, status: &str) -> serde_json::Value {
    serde_json::json!({
      "resourceType": "ConceptMap", "url": MAP, "version": version,
      "name": "Versions", "status": status,
      "group": [{"source": SYSTEM, "target": SYSTEM,
                 "element": [{"code": "a", "target": [{"code": "a", "relationship": "equivalent"}]}]}]
    })
}

fn default_system_version(world: &World) -> String {
    world
        .registry()
        .resolve(SYSTEM, None)
        .expect("resolves")
        .provider
        .identity()
        .version
        .clone()
}

// With no algorithm declared a server "MAY ... use their own default logic":
// ours reads dot-separated numbers numerically.
#[test]
fn with_no_algorithm_declared_2_10_is_later_than_2_9() {
    let world = World::of(&[
        ("CodeSystem-a.json", code_system("2.9", "active", None)),
        ("CodeSystem-b.json", code_system("2.10", "active", None)),
        ("ValueSet-a.json", value_set("2.9", "active", None)),
        ("ValueSet-b.json", value_set("2.10", "active", None)),
    ]);
    assert_eq!(default_system_version(&world), "2.10");
    assert_eq!(world.registry().default_version(SYSTEM), Some("2.10"));
    let set = world
        .sources()
        .value_sets
        .resolve(SET, None)
        .expect("resolves");
    assert_eq!(set.version.as_deref(), Some("2.10"));
}

#[test]
fn the_declared_algorithm_orders_the_versions() {
    let world = World::of(&[
        (
            "CodeSystem-a.json",
            code_system("06012024", "active", Some("us-date")),
        ),
        (
            "CodeSystem-b.json",
            code_system("12012023", "active", Some("us-date")),
        ),
        (
            "ValueSet-a.json",
            value_set("Beta", "active", Some("alpha")),
        ),
        (
            "ValueSet-b.json",
            value_set("alpha", "active", Some("alpha")),
        ),
    ]);
    assert_eq!(default_system_version(&world), "06012024");
    let set = world
        .sources()
        .value_sets
        .resolve(SET, None)
        .expect("resolves");
    assert_eq!(set.version.as_deref(), Some("Beta"));
}

// "The correct version to use is the latest version approved for production use".
#[test]
fn an_active_version_is_chosen_over_a_later_draft() {
    let world = World::of(&[
        (
            "CodeSystem-a.json",
            code_system("1.0.0", "active", Some("semver")),
        ),
        (
            "CodeSystem-b.json",
            code_system("2.0.0", "draft", Some("semver")),
        ),
        ("ValueSet-a.json", value_set("1.0.0", "active", None)),
        ("ValueSet-b.json", value_set("2.0.0", "draft", None)),
        ("ConceptMap-a.json", concept_map("1.0.0", "active")),
        ("ConceptMap-b.json", concept_map("2.0.0", "retired")),
    ]);
    assert_eq!(default_system_version(&world), "1.0.0");
    let set = world
        .sources()
        .value_sets
        .resolve(SET, None)
        .expect("resolves");
    assert_eq!(set.version.as_deref(), Some("1.0.0"));
    let map = world.concept_maps().resolve(MAP, None).expect("resolves");
    assert_eq!(map.version.as_deref(), Some("1.0.0"));
}

// R4 and R4B carry `versionAlgorithm[x]` as the cross-version extension
// (<https://hl7.org/fhir/R5/versions.html#extensions>).
#[test]
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn r4_reads_the_algorithm_from_the_cross_version_extension() {
    let dir = tempfile::tempdir().expect("tempdir");
    let extension = |resource: &str| {
        serde_json::json!([{
            "url": format!("http://hl7.org/fhir/5.0/StructureDefinition/extension-{resource}.versionAlgorithm[x]"),
            "valueCoding": {"system": "http://hl7.org/fhir/version-algorithm", "code": "date"}
        }])
    };
    let mut system = code_system("2024-01-01", "active", None);
    system["extension"] = extension("CodeSystem");
    let mut set = value_set("2024-01-01", "active", None);
    set["extension"] = extension("ValueSet");
    let mut map = serde_json::json!({
      "resourceType": "ConceptMap", "url": MAP, "version": "2024-01-01",
      "name": "Versions", "status": "active",
      "group": [{"source": SYSTEM, "target": SYSTEM,
                 "element": [{"code": "a", "target": [{"code": "a", "equivalence": "equivalent"}]}]}]
    });
    map["extension"] = extension("ConceptMap");
    for (name, value) in [
        ("CodeSystem-a.json", system),
        ("ValueSet-a.json", set),
        ("ConceptMap-a.json", map),
    ] {
        std::fs::write(
            dir.path().join(name),
            serde_json::to_string(&value).expect("serialises"),
        )
        .expect("writes");
    }
    let systems = fhir_terminology::fhir_codesystem::load::load_dir(dir.path(), FhirVersion::R4)
        .expect("loads");
    assert_eq!(systems[0].version_algorithm, Some(VersionAlgorithm::Date));
    let sets =
        fhir_terminology::valueset::load::load_dir(dir.path(), FhirVersion::R4).expect("loads");
    assert_eq!(sets[0].version_algorithm, Some(VersionAlgorithm::Date));
    let maps =
        fhir_terminology::conceptmap::load::load_dir(dir.path(), FhirVersion::R4).expect("loads");
    assert_eq!(maps[0].version_algorithm, Some(VersionAlgorithm::Date));
}
