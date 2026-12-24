// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The OMOP build over the testkit's export-shaped fixture.

use concept_graph::relations::Relations;
use concept_store::record::PropertyValueRef;
use concept_store::store::{Store, Vocabulary};
use ferroterm_build::omop::systems::{Systems, SystemsError};
use ferroterm_build::omop::{self, NAME_USE, SYNONYM_USE, SYSTEM};
use ferroterm_testkit::omop::{
    BRANDED, DELETED, INGREDIENT, MEASUREMENT, RESTRICTED, SOURCE, SYSTEMS, VERSION, write_export,
};

fn built(vocabularies: &[String]) -> (tempfile::TempDir, omop::Report) {
    let export = tempfile::tempdir().expect("tempdir");
    write_export(export.path()).expect("writes");
    let out = tempfile::tempdir().expect("tempdir");
    let systems = Systems::parse(SYSTEMS).expect("states systems");
    let report =
        omop::build(export.path(), None, vocabularies, &systems, out.path()).expect("builds");
    (out, report)
}

#[test]
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn the_export_builds_codes_names_synonyms_properties_and_relations() {
    let (out, report) = built(&[]);
    assert_eq!(
        report.version, VERSION,
        "the release the None vocabulary names"
    );
    assert_eq!(report.concepts, 8);
    let manifest: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(out.path().join("manifest.json")).expect("manifest"),
    )
    .expect("json");
    assert_eq!(manifest["system"], SYSTEM);
    assert_eq!(manifest["version"], VERSION);
    assert_eq!(
        manifest["hierarchical"],
        serde_json::json!(["Is a", "Subsumes"])
    );
    assert_eq!(manifest["languages"], serde_json::json!(["en"]));
    let store = Store::open(&report.store).expect("opens");
    let measurement = store
        .ordinal(MEASUREMENT)
        .expect("read")
        .expect("measurement");
    let designations = store.designations(measurement).expect("read");
    assert_eq!(
        designations[0].term, "Example serum level",
        "the name first"
    );
    assert_eq!(designations[0].language, "en");
    let use_of = |ordinal| {
        store
            .vocabulary(Vocabulary::DesignationUses, ordinal)
            .expect("read")
    };
    assert_eq!(
        use_of(designations[0].use_ordinal).as_deref(),
        Some(NAME_USE)
    );
    let synonyms: Vec<(&str, &str)> = designations[1..]
        .iter()
        .map(|d| (d.term.as_str(), d.language.as_str()))
        .collect();
    assert_eq!(
        synonyms,
        vec![("Example level in serum", "en"), ("Exemplum", "")],
        "the repeated name is left out, and an unplaced language is none"
    );
    assert_eq!(
        use_of(designations[1].use_ordinal).as_deref(),
        Some(SYNONYM_USE)
    );
    let key = |name: &str| {
        store
            .vocabulary_ordinal(Vocabulary::PropertyKeys, name)
            .expect("read")
            .expect("key")
    };
    let properties = store.properties(measurement).expect("read");
    let of = |name: &str| {
        properties
            .iter()
            .find(|(k, _)| *k == key(name))
            .map(|(_, v)| v.clone())
    };
    assert_eq!(
        of("domain-id"),
        Some(vec![PropertyValueRef::Code("Measurement")])
    );
    assert_eq!(
        of("domain-concept-id"),
        Some(vec![PropertyValueRef::Code("9000400")])
    );
    assert_eq!(
        of("concept-class-id"),
        Some(vec![PropertyValueRef::Code("Lab Test")])
    );
    assert_eq!(
        of("vocabulary-id"),
        Some(vec![PropertyValueRef::String("LOINC")])
    );
    assert_eq!(
        of("vocabulary-concept-id"),
        Some(vec![PropertyValueRef::Code("9000301")])
    );
    assert_eq!(
        of("standard-concept"),
        Some(vec![PropertyValueRef::Code("S")])
    );
    assert_eq!(
        of("concept-code"),
        Some(vec![PropertyValueRef::String("X0001-1")])
    );
    assert_eq!(
        of("valid-start-date"),
        Some(vec![PropertyValueRef::DateTime("2000-01-01")])
    );
    assert_eq!(of("invalid-reason"), None);
    let bytes = std::fs::read(out.path().join(omop::RELATIONS_FILE)).expect("relations");
    let relations = Relations::read_from(&mut bytes.as_slice()).expect("parses");
    assert_eq!(report.relationships, 4, "the deleted row is skipped");
    assert_eq!(relations.edges(), 4);
}

#[test]
fn a_deleted_concept_is_inactive_and_a_non_standard_one_says_so() {
    let (_out, report) = built(&[]);
    let store = Store::open(&report.store).expect("opens");
    let deleted = store.ordinal(DELETED).expect("read").expect("deleted");
    assert!(
        !store
            .concept(deleted)
            .expect("read")
            .expect("concept")
            .active
    );
    let source = store.ordinal(SOURCE).expect("read").expect("source");
    assert!(
        store
            .concept(source)
            .expect("read")
            .expect("concept")
            .active
    );
    let key = |name: &str| {
        store
            .vocabulary_ordinal(Vocabulary::PropertyKeys, name)
            .expect("read")
            .expect("key")
    };
    let standard = store
        .properties(source)
        .expect("read")
        .into_iter()
        .find(|(k, _)| *k == key("standard-concept"))
        .map(|(_, v)| v);
    assert_eq!(standard, Some(vec![PropertyValueRef::Code("NS")]));
    let reason = store
        .properties(deleted)
        .expect("read")
        .into_iter()
        .find(|(k, _)| *k == key("invalid-reason"))
        .map(|(_, v)| v);
    assert_eq!(reason, Some(vec![PropertyValueRef::String("D")]));
}

#[test]
fn a_vocabulary_list_keeps_only_those_concepts() {
    let (_out, report) = built(&[String::from("EXAMPLE"), String::from("LOINC")]);
    let store = Store::open(&report.store).expect("opens");
    assert!(store.ordinal(RESTRICTED).expect("read").is_none());
    assert!(store.ordinal(BRANDED).expect("read").is_some());
    assert!(store.ordinal(INGREDIENT).expect("read").is_some());
    assert_eq!(report.concepts, 7);
}

#[test]
fn an_export_naming_no_release_needs_a_version() {
    let export = tempfile::tempdir().expect("tempdir");
    write_export(export.path()).expect("writes");
    std::fs::write(
        export.path().join("VOCABULARY.csv"),
        "vocabulary_id\tvocabulary_name\tvocabulary_reference\tvocabulary_version\tvocabulary_concept_id\nLOINC\tx\t\t1\t1\n",
    )
    .expect("writes");
    let out = tempfile::tempdir().expect("tempdir");
    assert!(matches!(
        omop::build(export.path(), None, &[], &Systems::default(), out.path()),
        Err(omop::Error::NoVersion)
    ));
    let report = omop::build(
        export.path(),
        Some("20990101"),
        &[],
        &Systems::default(),
        out.path(),
    )
    .expect("builds");
    assert_eq!(report.version, "20990101");
}

#[test]
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn the_manifest_keeps_the_system_the_site_states_for_each_vocabulary() {
    let (out, _report) = built(&[]);
    let manifest: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(out.path().join("manifest.json")).expect("manifest"),
    )
    .expect("json");
    assert_eq!(
        manifest["vocabularySystems"],
        serde_json::json!({"LOINC": "http://loinc.org"})
    );
    assert_eq!(
        manifest["vocabulariesWithoutSystem"],
        serde_json::json!(["EXAMPLE"])
    );
}

#[test]
fn a_vocabulary_the_site_states_no_system_for_is_named() {
    let (_out, report) = built(&[]);
    assert_eq!(
        report.unstated,
        ["RESTRICTED"],
        "EXAMPLE is stated to have none"
    );
    let (_out, report) = built(&[String::from("EXAMPLE"), String::from("LOINC")]);
    assert_eq!(
        report.unstated,
        Vec::<String>::new(),
        "a vocabulary left out is not asked for"
    );

    let export = tempfile::tempdir().expect("tempdir");
    write_export(export.path()).expect("writes");
    let out = tempfile::tempdir().expect("tempdir");
    let report = omop::build(export.path(), None, &[], &Systems::default(), out.path())
        .expect("a load without the file ends well");
    assert_eq!(report.unstated, ["EXAMPLE", "LOINC", "RESTRICTED"]);
}

#[test]
fn a_file_of_systems_that_states_nothing_usable_is_refused_with_its_line() {
    let refused = |rows: &str| {
        Systems::parse(&format!("vocabulary_id,system\n{rows}"))
            .expect_err("refused")
            .to_string()
    };
    for (rows, line) in [
        ("LOINC\n", "line 2"),
        ("\n,http://loinc.org\n", "line 3"),
        ("LOINC,loinc.org\n", "line 2"),
        ("LOINC,http://loinc.org\nLOINC,\n", "line 3"),
    ] {
        let message = refused(rows);
        assert!(message.contains(line), "{rows:?}: {message}");
    }
    assert!(matches!(
        Systems::parse("LOINC,http://loinc.org\n"),
        Err(SystemsError::Header)
    ));
}

#[test]
fn a_vocabulary_the_export_does_not_have_is_refused_by_name() {
    let export = tempfile::tempdir().expect("tempdir");
    write_export(export.path()).expect("writes");
    let out = tempfile::tempdir().expect("tempdir");
    let systems = Systems::parse("vocabulary_id,system\nLOINK,http://loinc.org\n").expect("reads");
    let error = omop::build(export.path(), None, &[], &systems, out.path()).expect_err("refused");
    assert!(error.to_string().contains("LOINK"), "{error}");
}
