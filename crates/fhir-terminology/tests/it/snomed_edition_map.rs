// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The edition map `[edition]?fhir_cm=edition/[module]`: an extension's
//! concepts translated into the edition it depends on, as the tx-ecosystem IG
//! requires ("Servers SHALL correctly convert edition-specific concepts to the
//! International Edition", requirements, SNOMED CT).

use std::sync::Arc;

use fhir_terminology::conceptmap::store::ConceptMapStore;
use fhir_terminology::operations::sources::Sources;
use fhir_terminology::operations::translate::{TranslateInput, Translation, translate};
use fhir_terminology::provider::CodeSystemProvider;
use fhir_terminology::provider::concept_map::Relationship;
use fhir_terminology::registry::Registry;
use fhir_terminology::snomed::{SYSTEM, SnomedProvider};
use fhir_terminology::valueset::store::ValueSetStore;

use ferroterm_testkit::snomed;
use ferroterm_testkit::snomed::{
    ANIMAL, BIRD, CAT, COVERING, DEPENDED_DATE, DOG, FISH, FUR, LEGS, MODULE_CONCEPT, item, sctid,
};

fn code(ordinal: u32) -> String {
    sctid(item(ordinal))
}

/// The depended-on edition, as a translation names its target.
fn target() -> String {
    format!("{SYSTEM}|http://snomed.info/sct/{}", code(MODULE_CONCEPT))
}

/// The translation of `concept` into the depended-on edition, and the
/// version of the edition that translates it.
fn translation(concept: u32) -> (Translation, String) {
    translation_from(concept, |_| None)
}

/// As [`translation`], with the source version `version` gives for the
/// edition's own version.
fn translation_from(
    concept: u32,
    version: impl Fn(&str) -> Option<String>,
) -> (Translation, String) {
    let dir = tempfile::tempdir().expect("tempdir");
    snomed::write_with_extension(dir.path()).expect("writes the fixture");
    let provider = SnomedProvider::open(dir.path(), "en").expect("opens");
    let edition_version = provider.identity().version.clone();
    let mut registry = Registry::default();
    registry.register(Arc::new(provider)).expect("registers");
    let value_sets = ValueSetStore::default();
    let concept_maps = ConceptMapStore::default();
    let sources = Sources {
        registry: &registry,
        value_sets: &value_sets,
        concept_maps: &concept_maps,
    };
    let input = TranslateInput {
        system: Some(SYSTEM.to_owned()),
        code: Some(code(concept)),
        version: version(&edition_version),
        target_system: Some(target()),
        ..TranslateInput::default()
    };
    (
        translate(&sources, &input).expect("translates"),
        edition_version,
    )
}

/// The targets of `concept` in the depended-on edition, with their versions.
fn translated(concept: u32) -> Vec<(String, Relationship, Option<String>)> {
    translation(concept)
        .0
        .matches
        .into_iter()
        .filter_map(|found| {
            let concept = found.concept?;
            Some((concept.code?, found.relationship, concept.version))
        })
        .collect()
}

#[test]
fn a_concept_of_the_depended_edition_translates_to_itself_in_its_version() {
    let version = format!(
        "http://snomed.info/sct/{}/version/{DEPENDED_DATE}",
        code(MODULE_CONCEPT)
    );
    assert_eq!(
        translated(CAT),
        [(code(CAT), Relationship::Equivalent, Some(version))]
    );
}

#[test]
fn a_defined_extension_concept_translates_to_an_expression_over_the_depended_edition() {
    let found = translated(DOG);
    let [(expression, relationship, _)] = found.as_slice() else {
        panic!("one translation, not {found:?}");
    };
    assert_eq!(*relationship, Relationship::Equivalent);
    // The animal is the dog's proximal primitive supertype, and the dog's own
    // role groups refine it.
    assert_eq!(
        *expression,
        format!(
            "{}:{{{}={}}},{{{}=#4}}",
            code(ANIMAL),
            code(COVERING),
            code(FUR),
            code(LEGS)
        )
    );
}

#[test]
fn a_primitive_concept_under_a_top_level_concept_has_no_translation() {
    assert_eq!(translated(BIRD), []);
}

#[test]
fn an_inactive_concept_translates_through_its_historical_associations() {
    let found = translated(FISH);
    assert!(
        found
            .iter()
            .any(|(target, relationship, _)| *target == code(CAT)
                && *relationship == Relationship::Equivalent),
        "{found:?}"
    );
}

/// An implicit map is named by its bare URL, reported in `used-conceptmap`,
/// with the code system version that defines it in `used-system`, as the
/// tx-ecosystem IG's `$translate` cases expect ("where they disagree, the
/// tests are right"); its target in the edition's own content carries no
/// `note`.
#[test]
fn a_translation_through_the_edition_map_reports_the_map_and_its_system() {
    let (translation, version) = translation(CAT);
    let found = translation.matches.first().expect("a match");
    let url = format!("{version}?fhir_cm=edition/{}", code(MODULE_CONCEPT));
    assert_eq!(found.origin.origin_map, url);
    assert_eq!(found.source.as_deref(), Some(url.as_str()));
    assert_eq!(found.origin.note, None);
    assert_eq!(translation.errors, Vec::<String>::new());
    assert_eq!(translation.used_concept_maps, [url]);
    assert_eq!(translation.used_systems, [format!("{SYSTEM}|{version}")]);
}

/// A primitive concept whose nearest supertypes are top-level has no
/// translation, and the message says so; the edition's map was still
/// consulted.
#[test]
fn no_translation_under_a_top_level_concept_says_why() {
    let (translation, version) = translation(BIRD);
    assert!(!translation.result);
    assert_eq!(translation.matches, []);
    let message = translation.message.expect("a message");
    assert!(message.contains("top-level"), "{message}");
    assert!(message.contains(&code(BIRD)), "{message}");
    assert_eq!(translation.used_concept_maps, Vec::<String>::new());
    assert_eq!(translation.used_systems, [format!("{SYSTEM}|{version}")]);
}

/// A source named by its edition URI with no date names the edition's
/// versions (<https://hl7.org/fhir/R4B/snomedct.html>, "Versions"), so the
/// edition map still applies to it.
#[test]
fn a_source_named_by_its_edition_uri_translates() {
    let edition = |version: &str| {
        version
            .split_once("/version/")
            .map(|(edition, _)| edition.to_owned())
    };
    let (translation, _) = translation_from(CAT, edition);
    assert!(translation.result, "{translation:?}");
    assert_eq!(
        translation
            .matches
            .first()
            .and_then(|found| found.concept.as_ref())
            .and_then(|concept| concept.code.clone()),
        Some(code(CAT))
    );
}
