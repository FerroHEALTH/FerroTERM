// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The maps a LOINC release publishes, served as implicit concept maps over
//! the testkit's synthetic release.

use ferroterm_testkit::loinc::{
    ANSWER_SCT, CHEMISTRY_PART, GLUCOSE, GLUCOSE_PART, MAPPED_MDC, MAPPED_SCT, MAPPED_SCT_WIDER,
    NO, VERSION, code, write_artifact,
};
use fhir_terminology::loinc::LoincProvider;
use fhir_terminology::loinc::maps::{MDC_MAP, SCT_MAP};
use fhir_terminology::provider::CodeSystemProvider;
use fhir_terminology::provider::concept_map::{MapSelection, Relationship};
use fhir_terminology::provider::error::ProviderError;

fn provider() -> (tempfile::TempDir, LoincProvider) {
    let dir = tempfile::tempdir().expect("tempdir");
    write_artifact(dir.path()).expect("builds");
    let provider = LoincProvider::open(dir.path(), "en").expect("opens");
    (dir, provider)
}

/// The `(source, target, relationship)` triples of one group.
fn rows(
    provider: &LoincProvider,
    url: &str,
    group: usize,
    selection: MapSelection<'_>,
) -> Vec<(String, String, Relationship)> {
    let map = provider
        .implicit_concept_map(url, selection)
        .expect("the release's map")
        .expect("reads");
    map.groups
        .get(group)
        .expect("the group")
        .elements
        .iter()
        .flat_map(|e| {
            e.targets.iter().map(|t| {
                (
                    e.code.clone().expect("a code"),
                    t.code.clone().expect("a code"),
                    t.relationship,
                )
            })
        })
        .collect()
}

#[test]
fn the_part_map_carries_the_snomed_rows_and_inverts_them() {
    let (_dir, provider) = provider();
    let forward = rows(&provider, SCT_MAP, 0, MapSelection::Whole);
    assert_eq!(
        forward,
        [
            (code(NO), ANSWER_SCT.to_owned(), Relationship::Equivalent),
            (
                code(CHEMISTRY_PART),
                MAPPED_SCT_WIDER.to_owned(),
                Relationship::Narrower
            ),
            (
                code(GLUCOSE_PART),
                MAPPED_SCT.to_owned(),
                Relationship::Equivalent
            ),
        ],
        "only the SNOMED CT rows, the target's view kept, the answer's code among them"
    );
    let back = rows(
        &provider,
        SCT_MAP,
        1,
        MapSelection::Source(MAPPED_SCT_WIDER),
    );
    assert_eq!(
        back,
        [(
            MAPPED_SCT_WIDER.to_owned(),
            code(CHEMISTRY_PART),
            Relationship::Wider
        )],
        "read from SNOMED CT, a narrower target makes the Part wider"
    );
    let map = provider
        .implicit_concept_map(SCT_MAP, MapSelection::Whole)
        .expect("held")
        .expect("reads");
    assert_eq!(map.version.as_deref(), Some(VERSION));
    assert_eq!(map.groups[0].source.as_deref(), Some("http://loinc.org"));
    assert_eq!(
        map.groups[1].source.as_deref(),
        Some("http://snomed.info/sct")
    );
}

// NOTE: test cases 1.12.0 (`loinc-translate-answer-sct`, `-sct-answer`): an answer's SNOMED CT
// code in `AnswerList.csv` is the same answer, equivalent, in `/cm/sct` either way.
#[test]
fn the_part_map_carries_an_answers_snomed_code_both_ways() {
    let (_dir, provider) = provider();
    assert_eq!(
        rows(&provider, SCT_MAP, 1, MapSelection::Source(ANSWER_SCT)),
        [(ANSWER_SCT.to_owned(), code(NO), Relationship::Equivalent)]
    );
}

#[test]
fn the_device_map_carries_the_ieee_rows() {
    let (_dir, provider) = provider();
    assert_eq!(
        rows(&provider, MDC_MAP, 0, MapSelection::Target(MAPPED_MDC)),
        [(code(GLUCOSE), MAPPED_MDC.to_owned(), Relationship::Narrower)]
    );
}

#[test]
fn a_translation_finds_the_maps_by_their_systems() {
    let (_dir, provider) = provider();
    let found = |source: &str, target: &str| {
        provider
            .implicit_concept_maps(source, target)
            .expect("reads")
    };
    assert_eq!(
        found("http://loinc.org", "http://snomed.info/sct"),
        [SCT_MAP]
    );
    assert_eq!(
        found("http://snomed.info/sct", "http://loinc.org"),
        [SCT_MAP]
    );
    assert_eq!(
        found(
            "http://snomed.info/sct",
            &format!("http://loinc.org|{VERSION}")
        ),
        [SCT_MAP]
    );
    assert_eq!(
        found("http://snomed.info/sct", "http://loinc.org|1.0"),
        Vec::<String>::new()
    );
    assert_eq!(
        found("http://loinc.org", "urn:iso:std:iso:11073:10101"),
        [MDC_MAP]
    );
    assert_eq!(
        found("http://loinc.org", "https://www.ebi.ac.uk/chebi"),
        Vec::<String>::new()
    );
    assert!(
        provider
            .implicit_concept_map("http://loinc.org/cm/other", MapSelection::Whole)
            .is_none()
    );
}

#[test]
fn an_artifact_without_the_maps_holds_none() {
    let dir = tempfile::tempdir().expect("tempdir");
    write_artifact(dir.path()).expect("builds");
    std::fs::remove_file(dir.path().join("maps.json")).expect("removes");
    let provider = LoincProvider::open(dir.path(), "en").expect("opens");
    assert!(matches!(
        provider.implicit_concept_map(SCT_MAP, MapSelection::Whole),
        Some(Err(ProviderError::UnknownImplicitConceptMap { .. }))
    ));
    assert_eq!(
        provider
            .implicit_concept_maps("http://loinc.org", "http://snomed.info/sct")
            .expect("reads"),
        Vec::<String>::new()
    );
}
