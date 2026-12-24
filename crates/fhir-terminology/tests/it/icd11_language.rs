// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! ICD-11 `$lookup` by `displayLanguage` and its designations, as the HL7
//! terminology ecosystem IG's ICD-11 page defines them (`icd-11.md` at
//! `9c2bbce`, Display Terms): a language WHO publishes selects its title and
//! the release's own name, one it does not publish gets the English display
//! and a warning, and every text WHO publishes beside the title is a
//! designation whose use is a code of `http://id.who.int/icd/schema`.

use std::sync::Arc;

use ferroterm_testkit::icd11::write_artifacts;
use fhir_terminology::icd11::Icd11Provider;
use fhir_terminology::operations::Invocation;
use fhir_terminology::operations::lookup::{LookupInput, LookupOutcome, lookup};
use fhir_terminology::provider::CodeSystemProvider;
use fhir_terminology::registry::Registry;

const MMS: &str = "http://id.who.int/icd/release/11/mms";
const SCHEMA: &str = "http://id.who.int/icd/schema";

/// Looks `1A00` up in the fixture's MMS with `display_language` and the
/// `properties` asked.
fn looked_up(display_language: Option<&str>, properties: &[&str]) -> LookupOutcome {
    let dir = tempfile::tempdir().expect("tempdir");
    write_artifacts(dir.path()).expect("builds");
    let mut registry = Registry::default();
    registry
        .register(Arc::new(
            Icd11Provider::open(&dir.path().join("mms")).expect("opens mms"),
        ))
        .expect("registers");
    lookup(
        &registry,
        &Invocation::Type,
        &LookupInput {
            system: Some(MMS.to_owned()),
            code: Some(String::from("1A00")),
            display_language: display_language.map(str::to_owned),
            properties: properties.iter().map(|p| (*p).to_owned()).collect(),
            ..LookupInput::default()
        },
    )
    .expect("looks up")
}

// NOTE: icd-11.md at 9c2bbce, Display Terms; lookup-mms-fr and lookup-mms-es expect the title and
// the release's name in the language asked.
#[test]
fn a_language_who_publishes_selects_the_title_and_the_release_name_with_no_warning() {
    let french = looked_up(Some("fr"), &["classificationCode"]);
    assert_eq!("Choléra", french.display);
    assert_eq!(
        "CIM-11 pour les statistiques de mortalité et de morbidité",
        french.name
    );
    assert!(french.warnings.is_empty(), "{:?}", french.warnings);

    let english = looked_up(None, &["classificationCode"]);
    assert_eq!("Cholera", english.display);
    assert_eq!(
        "ICD-11 for Mortality and Morbidity Statistics",
        english.name
    );
    assert!(english.warnings.is_empty(), "{:?}", english.warnings);
}

// NOTE: icd-11.md at 9c2bbce, Display Terms: "A request for a language WHO does not publish gets the
// English display, and `$lookup` returns a `warning` saying so" (lookup-mms-zxx).
#[test]
fn a_language_who_does_not_publish_gets_the_english_display_and_a_warning() {
    let outcome = looked_up(Some("zxx"), &["classificationCode"]);
    assert_eq!("Cholera", outcome.display);
    assert_eq!(
        "ICD-11 for Mortality and Morbidity Statistics",
        outcome.name
    );
    assert_eq!(1, outcome.warnings.len(), "{:?}", outcome.warnings);
    assert!(
        outcome.warnings[0].contains("zxx"),
        "{:?}",
        outcome.warnings
    );
    let wildcard = looked_up(Some("*"), &["classificationCode"]);
    assert!(wildcard.warnings.is_empty(), "`*` asks for no language");
}

// NOTE: icd-11.md at 9c2bbce, Display Terms: coding notes and definitions are designations, their
// use coded in http://id.who.int/icd/schema; lookup-mms-text expects longDefinition and
// diagnosticCriteria, each with the language of its text.
#[test]
fn definitions_coding_notes_and_criteria_are_designations_with_their_language() {
    let outcome = looked_up(None, &["designation"]);
    let found: Vec<(Option<&str>, String, &str)> = outcome
        .designations
        .iter()
        .map(|d| {
            let use_ = d.use_.as_ref().expect("a use");
            assert!(
                use_.code == "preferredForLanguage" || use_.system == SCHEMA,
                "{use_:?}"
            );
            (d.language.as_deref(), use_.code.clone(), d.value.as_str())
        })
        .collect();
    for wanted in [
        (
            Some("en"),
            "longDefinition",
            "A synthetic long definition of a waterborne enteritis.",
        ),
        (
            Some("fr"),
            "longDefinition",
            "Une définition longue synthétique d'une entérite hydrique.",
        ),
        (
            Some("en"),
            "codingNote",
            "Synthetic coding note: code the agent too.",
        ),
        (
            Some("en"),
            "diagnosticCriteria",
            "!markdown\n## Synthetic criteria\n\n- quillotropic stools",
        ),
        (Some("fr"), "indexTerm", "Choléra"),
    ] {
        assert!(
            found.contains(&(wanted.0, String::from(wanted.1), wanted.2)),
            "{wanted:?} in {found:?}"
        );
    }
}

// NOTE: icd-11.md at 9c2bbce, Filter Properties: the text filter matches titles, index terms,
// inclusions and fully specified names, never a definition, coding note or criterion.
#[test]
fn the_text_filter_never_matches_a_definition_a_note_or_a_criterion() {
    let dir = tempfile::tempdir().expect("tempdir");
    write_artifacts(dir.path()).expect("builds");
    let mms = Icd11Provider::open(&dir.path().join("mms")).expect("opens mms");
    let matched = |text: &str| mms.text_match(text, None).expect("searches").concepts.len();
    assert!(matched("asiatic") > 0, "an index term is matched");
    assert_eq!(0, matched("quillotropic"), "a criterion is not");
    assert_eq!(0, matched("waterborne"), "a long definition is not");
}

// NOTE: no specification orders designations: our own design. The suite's runner sorts them by
// language and value and keeps a server's order for equal values (`icd-11/lookup-mms-text`).
#[test]
fn a_text_under_several_kinds_lists_the_title_and_index_term_first() {
    let outcome = looked_up(None, &["designation"]);
    let uses = |value: &str| -> Vec<String> {
        outcome
            .designations
            .iter()
            .filter(|d| d.language.as_deref() == Some("en") && d.value == value)
            .filter_map(|d| d.use_.as_ref().map(|u| u.code.clone()))
            .collect()
    };
    assert_eq!(uses("cholera syndrome"), ["indexTerm", "inclusion"]);
    assert_eq!(uses("Cholera"), ["preferredForLanguage", "indexTerm"]);
}
