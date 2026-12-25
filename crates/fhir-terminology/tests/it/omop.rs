// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The OMOP provider over the testkit's export-shaped artifact, held to what
//! the terminology ecosystem IG's `omop` mode asks (`requirements.md` §OMOP).

use std::sync::Arc;

use ferroterm_testkit::omop::{
    BRANDED, DELETED, INGREDIENT, MEASUREMENT, RESTRICTED, SOURCE, VERSION, write_artifact,
};
use fhir_terminology::omop::{OmopProvider, SOURCE_CODE, SYSTEM, UNSTATED};
use fhir_terminology::operations::{Invocation, lookup};
use fhir_terminology::provider::declaration::ContentMode;
use fhir_terminology::provider::filter::{Filter, FilterOperator};
use fhir_terminology::provider::{CodeSystemProvider, Concept, PropertyValue};
use fhir_terminology::registry::Registry;

fn provider() -> (tempfile::TempDir, OmopProvider) {
    let dir = tempfile::tempdir().expect("tempdir");
    write_artifact(dir.path()).expect("builds");
    let provider = OmopProvider::open(dir.path()).expect("opens");
    (dir, provider)
}

fn located(provider: &OmopProvider, code: &str) -> Concept {
    provider
        .locate(code)
        .expect("reads")
        .expect("a concept with the code")
        .concept
}

fn codes(provider: &OmopProvider, set: impl IntoIterator<Item = u32>) -> Vec<String> {
    let mut out: Vec<String> = set
        .into_iter()
        .filter_map(|i| provider.code(Concept::new(i)).expect("reads"))
        .collect();
    out.sort();
    out
}

#[test]
fn codes_are_concept_ids_as_written_and_the_display_is_the_name() {
    let (_dir, provider) = provider();
    assert_eq!(provider.identity().url, SYSTEM);
    assert_eq!(provider.identity().version, VERSION);
    assert_eq!(provider.declaration().content, ContentMode::NotPresent);
    let measurement = located(&provider, MEASUREMENT);
    assert_eq!(
        provider
            .display(measurement, None)
            .expect("reads")
            .as_deref(),
        Some("Example serum level")
    );
    for spelling in ["09000001", "9000001.0", "9000001C", " 9000001"] {
        assert!(
            provider.locate(spelling).expect("reads").is_none(),
            "`{spelling}` is not `9000001`"
        );
    }
}

#[test]
fn the_name_is_preferred_for_english_and_a_synonym_carries_the_synonym_use() {
    let (_dir, provider) = provider();
    let designations = provider
        .designations(located(&provider, MEASUREMENT), None)
        .expect("reads");
    let name = &designations[0];
    assert_eq!(name.value, "Example serum level");
    assert_eq!(name.language.as_deref(), Some("en"));
    let use_ = name.use_.as_ref().expect("a use");
    assert_eq!(
        (use_.system.as_str(), use_.code.as_str()),
        (
            "http://terminology.hl7.org/CodeSystem/hl7TermMaintInfra",
            "preferredForLanguage"
        )
    );
    let synonym = designations
        .iter()
        .find(|d| d.value == "Example level in serum")
        .expect("synonym");
    assert_eq!(
        synonym.use_.as_ref().map(|u| u.code.as_str()),
        Some("900000000000013009")
    );
    let unplaced = designations
        .iter()
        .find(|d| d.value == "Exemplum")
        .expect("unplaced");
    assert_eq!(
        unplaced.language, None,
        "no language rather than an empty one"
    );
}

#[test]
fn properties_carry_the_columns_the_source_code_and_the_relationships() {
    let (_dir, provider) = provider();
    let properties = provider
        .properties(located(&provider, MEASUREMENT))
        .expect("reads");
    let value = |code: &str| {
        properties
            .iter()
            .find(|p| p.code == code)
            .and_then(|p| p.value.clone())
    };
    assert_eq!(
        value("domain-id"),
        Some(PropertyValue::Code(String::from("Measurement")))
    );
    assert_eq!(value("inactive"), Some(PropertyValue::Boolean(false)));
    assert_eq!(
        value("standard-concept"),
        Some(PropertyValue::Code(String::from("S")))
    );
    assert_eq!(
        value("vocabulary-id"),
        Some(PropertyValue::String(String::from("LOINC")))
    );
    assert_eq!(
        value(SOURCE_CODE),
        Some(PropertyValue::Coding {
            system: String::from("http://loinc.org"),
            code: String::from("X0001-1"),
            display: None,
        })
    );
    assert_eq!(value("concept-code"), None, "served as the source code");
    assert_eq!(
        value("Mapped from"),
        Some(PropertyValue::Coding {
            system: SYSTEM.to_owned(),
            code: SOURCE.to_owned(),
            display: Some(String::from("Example level, local code")),
        })
    );
    let order: Vec<String> = properties.iter().map(|p| p.code.to_lowercase()).collect();
    let mut sorted = order.clone();
    sorted.sort();
    assert_eq!(order, sorted, "in the order of their codes");
    let local = provider
        .properties(located(&provider, SOURCE))
        .expect("reads");
    assert!(
        local.iter().all(|p| p.code != SOURCE_CODE),
        "a vocabulary stated to have no system has no source code"
    );
}

#[test]
fn a_vocabulary_nobody_stated_a_system_for_keeps_its_code_and_is_named() {
    let (_dir, provider) = provider();
    assert_eq!(provider.unstated(), ["RESTRICTED"]);
    let properties = provider
        .properties(located(&provider, RESTRICTED))
        .expect("reads");
    let value = |code: &str| {
        properties
            .iter()
            .find(|p| p.code == code)
            .and_then(|p| p.value.clone())
    };
    assert_eq!(
        value(UNSTATED),
        Some(PropertyValue::String(String::from("RESTRICTED")))
    );
    assert_eq!(
        value("concept-code"),
        Some(PropertyValue::String(String::from("R-1"))),
        "the code is not lost"
    );
    assert_eq!(value(SOURCE_CODE), None, "no system is guessed");
    for code in [UNSTATED, "concept-code"] {
        assert!(
            provider
                .declaration()
                .properties
                .iter()
                .any(|p| p.code == code),
            "{code} is declared"
        );
    }
}

#[test]
fn a_deleted_concept_is_inactive_with_its_invalid_reason() {
    let (_dir, provider) = provider();
    let deleted = located(&provider, DELETED);
    assert!(!provider.status(deleted).expect("reads").active);
    let properties = provider.properties(deleted).expect("reads");
    let value = |code: &str| {
        properties
            .iter()
            .find(|p| p.code == code)
            .and_then(|p| p.value.clone())
    };
    assert_eq!(value("inactive"), Some(PropertyValue::Boolean(true)));
    assert_eq!(
        value("invalid-reason"),
        Some(PropertyValue::String(String::from("D")))
    );
}

#[test]
fn the_domain_filter_and_the_domain_value_sets_select_one_domain() {
    let (_dir, provider) = provider();
    let drugs = provider
        .filter(&Filter {
            property: String::from("domain"),
            op: FilterOperator::Equal,
            value: String::from("Drug"),
        })
        .expect("filters");
    assert_eq!(
        codes(&provider, drugs),
        vec![INGREDIENT.to_owned(), BRANDED.to_owned()]
    );
    let compose = provider
        .implicit_value_set("https://fhir-terminology.ohdsi.org/ValueSet/Drug")
        .expect("an implicit value set")
        .expect("well formed");
    assert_eq!(compose.include[0].filters[0].value, "Drug");
    assert!(
        provider
            .implicit_value_set("https://fhir-terminology.ohdsi.org/ValueSet/")
            .expect("ours")
            .is_err()
    );
    assert!(provider.implicit_value_set("http://loinc.org/vs").is_none());
    assert_eq!(
        provider
            .implicit_metadata("https://fhir-terminology.ohdsi.org/ValueSet/Drug")
            .version
            .as_deref(),
        Some(VERSION),
        "a domain value set is versioned by the release"
    );
}

#[test]
fn lookup_answers_the_name_the_version_and_the_properties() {
    let (_dir, provider) = provider();
    let mut registry = Registry::default();
    registry.register(Arc::new(provider)).expect("registers");
    let outcome = lookup::lookup(
        &registry,
        &Invocation::Type,
        &lookup::LookupInput {
            system: Some(SYSTEM.to_owned()),
            code: Some(MEASUREMENT.to_owned()),
            ..lookup::LookupInput::default()
        },
    )
    .expect("looks up");
    assert_eq!(outcome.name, "OMOP");
    assert_eq!(outcome.version.as_deref(), Some(VERSION));
    assert_eq!(outcome.display, "Example serum level");
    assert!(
        outcome
            .properties
            .iter()
            .any(|p| p.code == "domain-concept-id")
    );
}

/// `$translate` to LOINC without a named map finds the OMOP map of the LOINC
/// vocabulary: a concept of that vocabulary translates to its own code (the
/// ecosystem's `translate-loinc-implicit` and `-bad` cases, #1759).
#[test]
fn translate_to_loinc_follows_the_concept_code_of_the_loinc_vocabulary() {
    use fhir_terminology::conceptmap::store::ConceptMapStore;
    use fhir_terminology::operations::sources::Sources;
    use fhir_terminology::operations::translate::{TranslateInput, translate};
    use fhir_terminology::provider::concept_map::Relationship;
    use fhir_terminology::valueset::store::ValueSetStore;

    let (_dir, provider) = provider();
    let mut registry = Registry::default();
    registry.register(Arc::new(provider)).expect("registers");
    let value_sets = ValueSetStore::default();
    let concept_maps = ConceptMapStore::default();
    let sources = Sources {
        registry: &registry,
        value_sets: &value_sets,
        concept_maps: &concept_maps,
    };
    let request = |code: &str| TranslateInput {
        system: Some(SYSTEM.to_owned()),
        code: Some(code.to_owned()),
        target_system: Some(String::from("http://loinc.org")),
        ..TranslateInput::default()
    };
    let found = translate(&sources, &request(MEASUREMENT)).expect("translates");
    assert!(found.result);
    assert_eq!(found.matches.len(), 1);
    let first = &found.matches[0];
    assert_eq!(first.relationship, Relationship::Equivalent);
    let concept = first.concept.as_ref().expect("a target");
    assert_eq!(concept.system.as_deref(), Some("http://loinc.org"));
    assert_eq!(concept.code.as_deref(), Some("X0001-1"));
    assert_eq!(concept.display.as_deref(), Some("Example serum level"));
    assert_eq!(
        first.origin.origin_map,
        "https://fhir-terminology.ohdsi.org/ConceptMap/9000301"
    );
    let other = translate(&sources, &request(INGREDIENT)).expect("translates");
    assert!(!other.result);
    assert_eq!(other.message.as_deref(), Some("No translations found"));
    assert_eq!(other.used_systems, vec![format!("{SYSTEM}|{VERSION}")]);
    for target in ["http://loinc.org", "http://example.org/other"] {
        let unstated = translate(
            &sources,
            &TranslateInput {
                target_system: Some(target.to_owned()),
                ..request(RESTRICTED)
            },
        )
        .expect("translates");
        assert!(!unstated.result);
        let message = unstated.message.unwrap_or_default();
        assert!(message.contains("'RESTRICTED'"), "{target}: {message}");
    }
}
