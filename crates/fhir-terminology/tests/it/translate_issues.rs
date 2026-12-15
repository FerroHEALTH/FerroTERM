// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! `ConceptMap/$translate` says why a map the request names gives no
//! translation, one `error` issue per reason (tx-ecosystem IG,
//! `requirements.md` at c624672, `$translate`, Choosing the `ConceptMap`).

use ferroterm_testkit::fhir::{ANIMALS, CM_ANIMALS_COLOURS, VS_ALL, VS_ENUMERATED};
use fhir_terminology::operations::Issue;
use fhir_terminology::operations::translate::{TranslateInput, Translation, translate};

use crate::value_set::World;

fn named(code: &str) -> TranslateInput {
    TranslateInput {
        url: Some(CM_ANIMALS_COLOURS.to_owned()),
        code: Some(code.to_owned()),
        system: Some(ANIMALS.to_owned()),
        ..TranslateInput::default()
    }
}

fn run(world: &World, input: &TranslateInput) -> Translation {
    translate(&world.sources(), input).expect("translates")
}

/// The one issue of `translation`, which answers `result = false`.
fn only_issue(translation: &Translation) -> &Issue {
    assert!(!translation.result, "nothing translates");
    let [issue] = translation.issues.as_slice() else {
        panic!("one issue: {:?}", translation.issues);
    };
    assert_eq!(issue.severity, "error", "every reason is an error");
    issue
}

#[test]
fn a_named_map_the_server_does_not_know_is_a_not_found_issue_and_no_error() {
    let world = World::load();
    let unknown = TranslateInput {
        url: Some(String::from("http://example.org/fhir/ConceptMap/nowhere")),
        ..named("cat")
    };
    let translation = run(&world, &unknown);
    let issue = only_issue(&translation);
    assert_eq!((issue.code, issue.kind), ("not-found", "not-found"));
    assert_eq!(issue.message_id(), Some("TRANSLATE_CONCEPTMAP_UNKNOWN"));
    assert!(
        issue
            .text
            .contains("http://example.org/fhir/ConceptMap/nowhere"),
        "{}",
        issue.text
    );
    assert_eq!(
        translation.matches.len(),
        0,
        "an unknown map gives no match"
    );
}

#[test]
fn a_code_outside_the_source_scope_names_the_scope_the_map_and_the_code() {
    let world = World::load();
    let translation = run(&world, &named("dodo"));
    let issue = only_issue(&translation);
    assert_eq!((issue.code, issue.kind), ("business-rule", "not-in-vs"));
    assert_eq!(
        issue.message_id(),
        Some("TRANSLATE_CONCEPTMAP_SOURCE_SCOPE")
    );
    for fact in [&format!("{CM_ANIMALS_COLOURS}|1.0"), VS_ALL, "dodo"] {
        assert!(issue.text.contains(fact), "{fact}: {}", issue.text);
    }
}

#[test]
fn a_code_the_map_does_not_map_is_a_code_rule_issue() {
    let world = World::load();
    let translation = run(&world, &named("fish"));
    let issue = only_issue(&translation);
    assert_eq!((issue.code, issue.kind), ("business-rule", "code-rule"));
    assert_eq!(issue.message_id(), Some("TRANSLATE_CONCEPTMAP_NO_MAPPING"));
    assert!(issue.text.contains("fish"), "{}", issue.text);
    assert!(
        translation.matches[0].origin.no_map,
        "the noMap match stays"
    );
}

#[test]
fn a_map_without_a_group_to_the_target_is_a_code_rule_issue() {
    let world = World::load();
    let nowhere = "http://example.org/fhir/CodeSystem/nowhere";
    let translation = run(
        &world,
        &TranslateInput {
            target_system: Some(nowhere.to_owned()),
            ..named("cat")
        },
    );
    let issue = only_issue(&translation);
    assert_eq!((issue.code, issue.kind), ("business-rule", "code-rule"));
    assert_eq!(issue.message_id(), Some("TRANSLATE_CONCEPTMAP_NO_GROUP"));
    for fact in [CM_ANIMALS_COLOURS, ANIMALS, nowhere] {
        assert!(issue.text.contains(fact), "{fact}: {}", issue.text);
    }
}

#[test]
fn targets_the_requested_scope_leaves_out_are_a_not_in_vs_issue() {
    let world = World::load();
    let translation = run(
        &world,
        &TranslateInput {
            target: Some(VS_ENUMERATED.to_owned()),
            ..named("dog")
        },
    );
    let issue = only_issue(&translation);
    assert_eq!((issue.code, issue.kind), ("business-rule", "not-in-vs"));
    assert_eq!(
        issue.message_id(),
        Some("TRANSLATE_CONCEPTMAP_TARGET_SCOPE")
    );
    for fact in ["Green", VS_ENUMERATED] {
        assert!(issue.text.contains(fact), "{fact}: {}", issue.text);
    }
}

#[test]
fn a_translation_carries_no_issue() {
    let world = World::load();
    let translation = run(&world, &named("cat"));
    assert!(translation.result);
    assert!(translation.issues.is_empty(), "{:?}", translation.issues);
}

// NOTE: tx-ecosystem IG requirements.md at c624672, `$translate`: with no map named a server
// MAY report the issues per candidate map; the ICD-11 case `translate-ciel2b` expects them.
#[test]
fn a_request_naming_no_map_gets_the_no_mapping_issue_of_each_map_that_applied() {
    let world = World::load();
    let translation = run(
        &world,
        &TranslateInput {
            url: None,
            target_system: Some(ferroterm_testkit::fhir::COLOURS.to_owned()),
            ..named("fish")
        },
    );
    assert!(!translation.result);
    assert_ne!(
        translation.issues.len(),
        0,
        "a map applied and gave nothing"
    );
    for issue in &translation.issues {
        assert_eq!(issue.message_id(), Some("TRANSLATE_CONCEPTMAP_NO_MAPPING"));
        assert!(
            issue
                .text
                .ends_with(&format!("has no mapping for {ANIMALS}#fish")),
            "{}",
            issue.text
        );
    }
}

// NOTE: tx-ecosystem `translate-cc-no-coding` at c624672: a CodeableConcept whose codings both
// fail names the source scope's code first, then the code the map does not map.
#[test]
fn a_concept_naming_no_map_reports_the_source_scope_before_the_missing_mapping() {
    let world = World::load();
    let coding = |code: &str| fhir_terminology::operations::CodingRef {
        system: Some(ANIMALS.to_owned()),
        code: Some(code.to_owned()),
        ..fhir_terminology::operations::CodingRef::default()
    };
    let translation = run(
        &world,
        &TranslateInput {
            codeable_concept: Some(fhir_terminology::operations::CodeableConceptRef {
                coding: vec![coding("fish"), coding("dodo")],
                text: None,
            }),
            target_system: Some(ferroterm_testkit::fhir::COLOURS.to_owned()),
            ..TranslateInput::default()
        },
    );
    assert!(!translation.result);
    let ids: Vec<_> = translation
        .issues
        .iter()
        .map(|issue| (issue.message_id(), issue.text.contains("dodo")))
        .collect();
    assert_eq!(
        ids.first(),
        Some(&(Some("TRANSLATE_CONCEPTMAP_SOURCE_SCOPE"), true)),
        "{:?}",
        translation.issues
    );
    assert!(
        ids.contains(&(Some("TRANSLATE_CONCEPTMAP_NO_MAPPING"), false)),
        "{:?}",
        translation.issues
    );
    assert!(
        ids.iter()
            .skip(1)
            .all(|(id, _)| *id == Some("TRANSLATE_CONCEPTMAP_NO_MAPPING")),
        "{:?}",
        translation.issues
    );
}
