// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! Reading an export by the OMOP CDM v5.4 column names
//! (<https://ohdsi.github.io/CommonDataModel/cdm54.html>).

use ferroterm_testkit::omop;
use omop_vocabulary::{Export, Fault, VocabularyError};

fn export() -> (tempfile::TempDir, Export) {
    let dir = tempfile::tempdir().expect("tempdir");
    omop::write_export(dir.path()).expect("writes");
    let export = Export::open(dir.path()).expect("opens");
    (dir, export)
}

#[test]
fn concepts_read_by_column_name_with_dates_in_iso_form() {
    let (_dir, export) = export();
    let concepts: Vec<_> = export
        .concepts()
        .expect("opens")
        .collect::<Result<_, _>>()
        .expect("reads");
    assert_eq!(concepts.len(), 8);
    let measurement = concepts
        .iter()
        .find(|c| c.id.to_string() == omop::MEASUREMENT)
        .expect("measurement");
    assert_eq!(measurement.name, "Example serum level");
    assert_eq!(measurement.domain, "Measurement");
    assert_eq!(measurement.vocabulary, "LOINC");
    assert_eq!(measurement.standard.as_deref(), Some("S"));
    assert_eq!(measurement.valid_start, "2000-01-01");
    assert_eq!(measurement.valid_end, "2099-12-31");
    assert_eq!(measurement.invalid_reason, None);
    let deleted = concepts
        .iter()
        .find(|c| c.id.to_string() == omop::DELETED)
        .expect("deleted");
    assert_eq!(deleted.invalid_reason.as_deref(), Some("D"));
    assert_eq!(deleted.standard, None);
}

#[test]
fn the_other_tables_read() {
    let (_dir, export) = export();
    let synonyms: Vec<_> = export
        .synonyms()
        .expect("opens")
        .expect("present")
        .collect::<Result<_, _>>()
        .expect("reads");
    assert_eq!(synonyms.len(), 3);
    let relationships: Vec<_> = export
        .concept_relationships()
        .expect("opens")
        .expect("present")
        .collect::<Result<_, _>>()
        .expect("reads");
    assert_eq!(relationships.len(), 5);
    assert_eq!(relationships[0].relationship, "Is a");
    let types: Vec<_> = export
        .relationships()
        .expect("opens")
        .expect("present")
        .collect::<Result<_, _>>()
        .expect("reads");
    assert!(types.iter().any(|t| t.id == "Is a" && t.hierarchical));
    assert!(
        types
            .iter()
            .any(|t| t.id == "Maps to" && !t.defines_ancestry)
    );
    assert_eq!(
        export.domains().expect("opens").expect("present").count(),
        4
    );
    assert_eq!(
        export
            .concept_classes()
            .expect("opens")
            .expect("present")
            .count(),
        5
    );
}

#[test]
fn the_release_is_named_by_the_none_vocabulary() {
    let (_dir, export) = export();
    assert_eq!(
        export.release().expect("reads").as_deref(),
        Some(omop::VERSION)
    );
}

#[test]
fn an_export_without_concepts_or_a_column_is_refused_by_name() {
    let empty = tempfile::tempdir().expect("tempdir");
    assert!(matches!(
        Export::open(empty.path()),
        Err(VocabularyError::NoTable {
            table: "CONCEPT.csv",
            ..
        })
    ));
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(
        dir.path().join("CONCEPT.csv"),
        "concept_id\tconcept_name\n1\tx\n",
    )
    .expect("writes");
    let export = Export::open(dir.path()).expect("opens");
    assert!(matches!(
        export.concepts(),
        Err(VocabularyError::Column {
            column: "domain_id",
            ..
        })
    ));
}

#[test]
fn a_malformed_field_names_its_line() {
    let dir = tempfile::tempdir().expect("tempdir");
    let header = "concept_id\tconcept_name\tdomain_id\tvocabulary_id\tconcept_class_id\tstandard_concept\tconcept_code\tvalid_start_date\tvalid_end_date\tinvalid_reason\n";
    std::fs::write(
        dir.path().join("CONCEPT.csv"),
        format!("{header}1\tx\tD\tV\tC\tS\tc\t20000101\t2099-12-31\t\nx2\tx\tD\tV\tC\tS\tc\t20000101\t20991231\t\n3\tx\tD\tV\tC\tS\tc\t2000-1-1\t20991231\t\n"),
    )
    .expect("writes");
    let rows: Vec<_> = Export::open(dir.path())
        .expect("opens")
        .concepts()
        .expect("opens")
        .collect();
    assert_eq!(
        rows[0].as_ref().expect("both date forms").valid_end,
        "2099-12-31"
    );
    assert!(matches!(
        &rows[1],
        Err(VocabularyError::Row {
            line: 3,
            fault: Fault::Identifier { .. },
            ..
        })
    ));
    assert!(matches!(
        &rows[2],
        Err(VocabularyError::Row {
            line: 4,
            fault: Fault::Date { .. },
            ..
        })
    ));
}
