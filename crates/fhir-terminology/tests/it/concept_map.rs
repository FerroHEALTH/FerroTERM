// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! `ConceptMap/$translate` over the stored and inline maps
//! (<https://hl7.org/fhir/R4B/conceptmap-operation-translate.html>).

use ferroterm_testkit::fhir::{
    ANIMALS, CM_ANIMALS_COLOURS, CM_FALLBACK, COLOURS, SKETCH, VS_ALL, VS_COLOURS, VS_ENUMERATED,
};
use fhir_terminology::conceptmap::convert;
use fhir_terminology::operations::translate::{Match, TranslateInput, Translation, translate};
use fhir_terminology::operations::{CodeableConceptRef, CodingRef, OperationError};
use fhir_terminology::provider::concept_map::Relationship;
use fhir_types::codec::Json;
use fhir_types::r4b::concept_map::{
    ConceptMap, ConceptMapGroup, ConceptMapGroupElement, ConceptMapGroupElementTarget,
};

use crate::value_set::World;

fn equivalence(m: &Match) -> &'static str {
    m.relationship.equivalence()
}

fn target_code(m: &Match) -> Option<&str> {
    m.concept.as_ref().and_then(|c| c.code.as_deref())
}

/// A codeable concept of `coding`, with no text.
fn codeable(coding: Vec<CodingRef>) -> CodeableConceptRef {
    CodeableConceptRef { coding, text: None }
}

fn coding_ref(system: &str, code: &str) -> CodingRef {
    CodingRef {
        system: Some(system.to_owned()),
        code: Some(code.to_owned()),
        ..CodingRef::default()
    }
}

fn run(world: &World, input: &TranslateInput) -> Translation {
    translate(&world.sources(), input).expect("translates")
}

#[test]
fn relationship_vocabularies_meet_in_one_enum() {
    assert_eq!(
        Relationship::from_relationship("source-is-broader-than-target"),
        Some(Relationship::Narrower)
    );
    assert_eq!(
        Relationship::from_equivalence("wider").map(Relationship::relationship),
        Some("source-is-narrower-than-target")
    );
    assert_eq!(Relationship::Narrower.inverse(), Relationship::Wider);
    assert!(!Relationship::Unmatched.translates());
    assert!(Relationship::RelatedTo.translates());
    assert_eq!(Relationship::from_equivalence("kinda"), None);
}

#[test]
fn the_store_loads_both_maps_with_the_r5_shapes_reduced() {
    let world = World::load();
    assert_eq!(world.concept_maps().len(), 2);
    let map = world
        .concept_maps()
        .resolve(CM_ANIMALS_COLOURS, None)
        .expect("map");
    assert_eq!(map.source_scope.as_deref(), Some(VS_ALL));
    assert_eq!(map.target_scope.as_deref(), Some(VS_COLOURS));
    let group = &map.groups[0];
    assert_eq!(group.source.as_deref(), Some(ANIMALS));
    let dog = group
        .elements
        .iter()
        .find(|e| e.code.as_deref() == Some("dog"))
        .expect("dog");
    assert_eq!(dog.targets[0].relationship, Relationship::Narrower);
    assert_eq!(dog.targets[0].comment.as_deref(), Some("roughly"));
    let fish = group
        .elements
        .iter()
        .find(|e| e.code.as_deref() == Some("fish"))
        .expect("fish");
    assert!(fish.no_map);
    assert_eq!(fish.comment.as_deref(), Some("fish have no colour"));
    assert_eq!(
        group.unmapped.as_ref().and_then(|u| u.relationship),
        Some(Relationship::RelatedTo)
    );
}

#[test]
fn translate_by_url_code_coding_and_codeable_concept() {
    let world = World::load();
    let by_code = TranslateInput {
        url: Some(CM_ANIMALS_COLOURS.to_owned()),
        code: Some(String::from("cat")),
        system: Some(ANIMALS.to_owned()),
        ..TranslateInput::default()
    };
    let translation = run(&world, &by_code);
    assert!(translation.result);
    let m = &translation.matches[0];
    assert_eq!(equivalence(m), "equivalent");
    assert_eq!(target_code(m), Some("RED"));
    assert_eq!(
        m.concept.as_ref().and_then(|c| c.system.as_deref()),
        Some(COLOURS)
    );
    assert_eq!(
        m.source.as_deref(),
        Some(format!("{CM_ANIMALS_COLOURS}|1.0").as_str())
    );
    assert_eq!(
        translation.matches[0].origin.origin_map,
        format!("{CM_ANIMALS_COLOURS}|1.0")
    );
    assert_eq!(
        translation.matches[0]
            .origin
            .source_concept
            .as_ref()
            .and_then(|c| c.code.as_deref()),
        Some("cat")
    );
    let by_coding = TranslateInput {
        url: Some(CM_ANIMALS_COLOURS.to_owned()),
        coding: Some(coding_ref(ANIMALS, "dog")),
        ..TranslateInput::default()
    };
    let translation = run(&world, &by_coding);
    assert_eq!(equivalence(&translation.matches[0]), "narrower");
    assert_eq!(
        translation.matches[0].origin.source_comment, None,
        "the comment on the target is not the element's"
    );
    let by_concept = TranslateInput {
        url: Some(CM_ANIMALS_COLOURS.to_owned()),
        codeable_concept: Some(codeable(vec![
            coding_ref(ANIMALS, "cat"),
            coding_ref(ANIMALS, "dog"),
        ])),
        ..TranslateInput::default()
    };
    let translation = run(&world, &by_concept);
    assert_eq!(translation.matches.len(), 2);
}

/// `sourceConcept` is "the Coding that was translated" (tx-ecosystem IG,
/// requirements, `$translate`, The result), so it keeps the version the
/// request named, from an element match and an `unmapped` rule alike.
#[test]
fn the_source_concept_keeps_the_version_the_request_named() {
    let world = World::load();
    let source_version = |translation: &Translation| -> Vec<Option<String>> {
        translation
            .matches
            .iter()
            .map(|m| {
                m.origin
                    .source_concept
                    .as_ref()
                    .and_then(|c| c.version.clone())
            })
            .collect()
    };
    let by_coding = TranslateInput {
        url: Some(CM_ANIMALS_COLOURS.to_owned()),
        coding: Some(CodingRef {
            version: Some(String::from("2.0")),
            ..coding_ref(ANIMALS, "cat")
        }),
        ..TranslateInput::default()
    };
    assert_eq!(
        source_version(&run(&world, &by_coding)),
        vec![Some(String::from("2.0"))]
    );
    let unmapped = TranslateInput {
        url: Some(CM_ANIMALS_COLOURS.to_owned()),
        code: Some(String::from("kitten")),
        system: Some(ANIMALS.to_owned()),
        version: Some(String::from("2.0")),
        ..TranslateInput::default()
    };
    let translation = run(&world, &unmapped);
    assert!(!translation.matches.is_empty(), "the unmapped rule answers");
    assert!(
        source_version(&translation)
            .iter()
            .all(|v| v.as_deref() == Some("2.0"))
    );
    let unversioned = TranslateInput {
        url: Some(CM_ANIMALS_COLOURS.to_owned()),
        coding: Some(coding_ref(ANIMALS, "cat")),
        ..TranslateInput::default()
    };
    assert_eq!(source_version(&run(&world, &unversioned)), vec![None]);
}

/// A stored `ConceptMap` keeps `url|version` in `originMap` and reports no
/// `used-system` and no `used-conceptmap` for itself: the ecosystem's cases
/// expect both only for an implicit map.
#[test]
fn a_stored_map_reports_no_used_system() {
    let world = World::load();
    let named = TranslateInput {
        url: Some(CM_ANIMALS_COLOURS.to_owned()),
        coding: Some(coding_ref(ANIMALS, "cat")),
        ..TranslateInput::default()
    };
    let translation = run(&world, &named);
    assert!(translation.result);
    assert_eq!(translation.used_systems, Vec::<String>::new());
    assert_eq!(translation.used_concept_maps, Vec::<String>::new());
    assert!(
        translation
            .matches
            .iter()
            .all(|m| m.origin.origin_map.contains('|'))
    );
}

#[test]
fn no_map_and_unmapped_rules_still_answer() {
    let world = World::load();
    let fish = TranslateInput {
        url: Some(CM_ANIMALS_COLOURS.to_owned()),
        code: Some(String::from("fish")),
        system: Some(ANIMALS.to_owned()),
        ..TranslateInput::default()
    };
    let translation = run(&world, &fish);
    // NOTE: R4B `$translate`: `result` "can only be true if at least one returned
    // match has an equivalence which is not unmatched or disjoint", so a `noMap`
    // match answers false with no message (the ecosystem's `translate-4`).
    assert!(!translation.result);
    assert_eq!(equivalence(&translation.matches[0]), "unmatched");
    assert!(translation.matches[0].origin.no_map);
    assert_eq!(
        translation.matches[0].origin.source_comment.as_deref(),
        Some("fish have no colour")
    );
    assert!(translation.message.is_none());
    let kitten = TranslateInput {
        url: Some(CM_ANIMALS_COLOURS.to_owned()),
        code: Some(String::from("kitten")),
        system: Some(ANIMALS.to_owned()),
        ..TranslateInput::default()
    };
    let translation = run(&world, &kitten);
    assert!(translation.result, "fixed unmapped");
    assert_eq!(equivalence(&translation.matches[0]), "relatedto");
    assert_eq!(target_code(&translation.matches[0]), Some("blue"));
    let via_other = TranslateInput {
        url: Some(CM_FALLBACK.to_owned()),
        code: Some(String::from("cat")),
        system: Some(ANIMALS.to_owned()),
        ..TranslateInput::default()
    };
    let translation = run(&world, &via_other);
    assert_eq!(
        target_code(&translation.matches[0]),
        Some("RED"),
        "other-map defers"
    );
    assert_eq!(
        translation.matches[0].origin.origin_map,
        format!("{CM_FALLBACK}|1.0"),
        "a chained match is the referring map's"
    );
    assert_eq!(
        translation.used_concept_maps,
        [format!("{CM_ANIMALS_COLOURS}|1.0")],
        "the chained map is reported as used"
    );
}

#[test]
fn maps_are_chosen_by_scope_and_target_system_and_read_in_reverse() {
    let world = World::load();
    let chosen = TranslateInput {
        code: Some(String::from("cat")),
        system: Some(ANIMALS.to_owned()),
        source: Some(VS_ALL.to_owned()),
        target_system: Some(COLOURS.to_owned()),
        ..TranslateInput::default()
    };
    let translation = run(&world, &chosen);
    assert!(translation.result);
    assert_eq!(
        translation.matches.len(),
        1,
        "the fallback map chains to the same target, reported once"
    );
    let wrong_target = TranslateInput {
        url: Some(CM_ANIMALS_COLOURS.to_owned()),
        code: Some(String::from("cat")),
        system: Some(ANIMALS.to_owned()),
        target_system: Some(String::from("http://example.org/fhir/CodeSystem/nowhere")),
        ..TranslateInput::default()
    };
    let translation = run(&world, &wrong_target);
    assert!(!translation.result);
    assert_eq!(translation.matches, Vec::<Match>::new());
    let reverse = TranslateInput {
        url: Some(CM_ANIMALS_COLOURS.to_owned()),
        code: Some(String::from("Green")),
        system: Some(COLOURS.to_owned()),
        reverse: Some(true),
        ..TranslateInput::default()
    };
    let translation = run(&world, &reverse);
    assert_eq!(target_code(&translation.matches[0]), Some("dog"));
    assert_eq!(
        equivalence(&translation.matches[0]),
        "wider",
        "the relationship is inverted"
    );
}

#[test]
fn an_inline_map_translates_and_malformed_requests_are_refused() {
    let world = World::load();
    let inline = ConceptMap {
        url: Some("http://example.org/inline-map".into()),
        status: "draft".into(),
        group: vec![ConceptMapGroup {
            source: Some(ANIMALS.into()),
            target: Some(COLOURS.into()),
            element: vec![ConceptMapGroupElement {
                code: Some("plant".into()),
                target: vec![ConceptMapGroupElementTarget {
                    code: Some("Green".into()),
                    equivalence: "wider".into(),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    };
    let request = TranslateInput {
        inline_concept_map: Some(convert::r4b::convert(&inline)),
        code: Some(String::from("plant")),
        system: Some(ANIMALS.to_owned()),
        ..TranslateInput::default()
    };
    let translation = run(&world, &request);
    assert_eq!(target_code(&translation.matches[0]), Some("Green"));
    let both = TranslateInput {
        inline_concept_map: Some(convert::r4b::convert(&inline)),
        url: Some(CM_ANIMALS_COLOURS.to_owned()),
        code: Some(String::from("plant")),
        system: Some(ANIMALS.to_owned()),
        ..TranslateInput::default()
    };
    assert!(matches!(
        translate(&world.sources(), &both),
        Err(OperationError::Invalid(_))
    ));
    let no_system = TranslateInput {
        url: Some(CM_ANIMALS_COLOURS.to_owned()),
        code: Some(String::from("cat")),
        ..TranslateInput::default()
    };
    assert!(matches!(
        translate(&world.sources(), &no_system),
        Err(OperationError::Invalid(_))
    ));
    let two = TranslateInput {
        url: Some(CM_ANIMALS_COLOURS.to_owned()),
        code: Some(String::from("cat")),
        system: Some(ANIMALS.to_owned()),
        coding: Some(CodingRef::default()),
        ..TranslateInput::default()
    };
    assert!(matches!(
        translate(&world.sources(), &two),
        Err(OperationError::Invalid(_))
    ));
    let unknown = TranslateInput {
        url: Some(String::from("http://example.org/fhir/ConceptMap/nowhere")),
        code: Some(String::from("cat")),
        system: Some(ANIMALS.to_owned()),
        ..TranslateInput::default()
    };
    // NOTE: tx-ecosystem IG requirements.md at c624672, `$translate`: "A map the server does not
    // know is therefore *not* a 4xx"; `result` is false with a `not-found` issue.
    let translation = run(&world, &unknown);
    assert!(!translation.result);
    assert_eq!(translation.issues[0].kind, "not-found");
    let other_system = TranslateInput {
        url: Some(CM_ANIMALS_COLOURS.to_owned()),
        code: Some(String::from("x")),
        system: Some(String::from("http://example.org/fhir/CodeSystem/nowhere")),
        ..TranslateInput::default()
    };
    let translation = run(&world, &other_system);
    assert!(!translation.result);
    assert!(translation.matches.is_empty(), "no group covers the system");
}

// The ecosystem IG 1.11.0, `$translate`, The result: every returned target is
// checked against its code system
// (<https://hl7.org/fhir/uv/tx-ecosystem/requirements.html>).
#[test]
fn every_target_code_is_checked_against_its_code_system() {
    let world = World::load();
    let nowhere = "http://example.org/fhir/CodeSystem/nowhere";
    let group = |target: &str, code: &str, to: &str| ConceptMapGroup {
        source: Some(ANIMALS.into()),
        target: Some(target.into()),
        element: vec![ConceptMapGroupElement {
            code: Some(code.into()),
            target: vec![ConceptMapGroupElementTarget {
                code: Some(to.into()),
                equivalence: "equivalent".into(),
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    };
    let inline = ConceptMap {
        url: Some("http://example.org/checked-map".into()),
        status: "draft".into(),
        group: vec![
            group(COLOURS, "cat", "RED"),
            group(COLOURS, "dog", "MAUVE"),
            group(nowhere, "fish", "x"),
            group(SKETCH, "plant", "zzz"),
        ],
        ..Default::default()
    };
    let translated = |code: &str| {
        run(
            &world,
            &TranslateInput {
                inline_concept_map: Some(convert::r4b::convert(&inline)),
                code: Some(code.to_owned()),
                system: Some(ANIMALS.to_owned()),
                ..TranslateInput::default()
            },
        )
    };
    let valid = translated("cat");
    assert!(valid.errors.is_empty(), "{:?}", valid.errors);
    assert_eq!(valid.matches[0].origin.note, None);
    let invalid = translated("dog");
    assert_eq!(
        target_code(&invalid.matches[0]),
        Some("MAUVE"),
        "the match stays"
    );
    assert!(invalid.result);
    assert_eq!(
        invalid.errors,
        [format!(
            "The code 'MAUVE' is not valid in the code system '{COLOURS}'"
        )]
    );
    assert_eq!(invalid.matches[0].origin.note, None);
    let unknown = translated("fish");
    assert!(unknown.errors.is_empty(), "{:?}", unknown.errors);
    assert_eq!(
        unknown.matches[0].origin.note.as_deref(),
        Some(
            format!(
                "The code system '{nowhere}' is not known, so the code 'x' has not been validated"
            )
            .as_str()
        )
    );
    let example = translated("plant");
    assert!(example.errors.is_empty(), "{:?}", example.errors);
    assert_eq!(example.matches[0].origin.note, None);
}

#[test]
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn an_r6_element_comment_reads_from_the_field_and_from_the_extension() {
    // R6 declares `ConceptMap.group.element.comment`; R5 and earlier carry the
    // same fact in an extension, so a document written either way has to read
    // the same (<https://hl7.org/fhir/6.0.0-snapshot1/conceptmap-definitions.html>).
    let native = serde_json::json!({
        "resourceType": "ConceptMap",
        "url": "http://example.org/fhir/ConceptMap/native-comment",
        "status": "active",
        "group": [{
            "source": "http://example.org/fhir/CodeSystem/animals",
            "element": [{
                "code": "dog",
                "comment": "stated the R6 way",
                "target": [{"code": "brown", "relationship": "equivalent"}]
            }]
        }]
    });
    let extended = serde_json::json!({
        "resourceType": "ConceptMap",
        "url": "http://example.org/fhir/ConceptMap/extended-comment",
        "status": "active",
        "group": [{
            "source": "http://example.org/fhir/CodeSystem/animals",
            "element": [{
                "code": "dog",
                "extension": [{
                    "url": "http://hl7.org/fhir/6.0/StructureDefinition/extension-ConceptMap.group.element.comment",
                    "valueString": "stated the R5 way"
                }],
                "target": [{"code": "brown", "relationship": "equivalent"}]
            }]
        }]
    });
    for (document, expected) in [
        (native, "stated the R6 way"),
        (extended, "stated the R5 way"),
    ] {
        let parsed: fhir_types::codec::Value =
            serde_json::from_str(&document.to_string()).expect("the document parses");
        let resource = fhir_types::r6::concept_map::ConceptMap::from_json(
            parsed.as_object().expect("object"),
            &mut fhir_types::codec::Path::root("ConceptMap"),
        )
        .expect("an R6 ConceptMap");
        let model = convert::r6::convert(&resource).expect("converts");
        assert_eq!(
            model.groups[0].elements[0].comment.as_deref(),
            Some(expected),
            "the comment reads whichever way the document stated it"
        );
    }
}

/// R5 `ConceptMap.sourceScope[x]` limits the map to source codes that are
/// members of the value set, so a code outside it gets no match, the
/// `unmapped` rule included, whether the map is chosen, named or chained
/// (<https://hl7.org/fhir/R5/conceptmap-definitions.html#ConceptMap.sourceScope_x_>).
#[test]
fn a_map_applies_only_to_codes_in_its_source_scope() {
    let world = World::load();
    let inside = TranslateInput {
        url: Some(CM_ANIMALS_COLOURS.to_owned()),
        code: Some(String::from("kitten")),
        system: Some(ANIMALS.to_owned()),
        ..TranslateInput::default()
    };
    assert_eq!(
        target_code(&run(&world, &inside).matches[0]),
        Some("blue"),
        "a code inside the scope reaches the unmapped rule"
    );
    let named = TranslateInput {
        url: Some(CM_ANIMALS_COLOURS.to_owned()),
        code: Some(String::from("dodo")),
        system: Some(ANIMALS.to_owned()),
        ..TranslateInput::default()
    };
    let translation = run(&world, &named);
    assert!(!translation.result);
    assert!(
        translation.matches.is_empty(),
        "the unmapped rule does not fire"
    );
    let message = translation.message.expect("a message");
    assert!(message.contains("'dodo'"), "{message}");
    assert!(message.contains(CM_ANIMALS_COLOURS), "{message}");
    let chosen = TranslateInput {
        code: Some(String::from("dodo")),
        system: Some(ANIMALS.to_owned()),
        target_system: Some(COLOURS.to_owned()),
        ..TranslateInput::default()
    };
    let translation = run(&world, &chosen);
    assert!(!translation.result);
    assert!(
        translation.matches.is_empty(),
        "the fallback map has no scope and chains to a map that leaves dodo out"
    );
    let chained = TranslateInput {
        url: Some(CM_FALLBACK.to_owned()),
        code: Some(String::from("dodo")),
        system: Some(ANIMALS.to_owned()),
        ..TranslateInput::default()
    };
    assert_eq!(run(&world, &chained).matches, Vec::<Match>::new());
}

#[test]
fn a_source_scope_that_cannot_be_resolved_is_an_error_naming_it() {
    let world = World::load();
    let scope = "http://example.org/fhir/ValueSet/nowhere";
    let inline = ConceptMap {
        url: Some("http://example.org/inline-map".into()),
        status: "draft".into(),
        source: Some(fhir_types::r4b::concept_map::ConceptMapSource::Uri(
            scope.into(),
        )),
        group: vec![ConceptMapGroup {
            source: Some(ANIMALS.into()),
            target: Some(COLOURS.into()),
            element: vec![ConceptMapGroupElement {
                code: Some("plant".into()),
                target: vec![ConceptMapGroupElementTarget {
                    code: Some("Green".into()),
                    equivalence: "wider".into(),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    };
    let request = TranslateInput {
        inline_concept_map: Some(convert::r4b::convert(&inline)),
        code: Some(String::from("plant")),
        system: Some(ANIMALS.to_owned()),
        ..TranslateInput::default()
    };
    let error = translate(&world.sources(), &request).expect_err("an unknown scope");
    assert!(error.to_string().contains(scope), "{error}");
    assert_eq!(error.status(), http::StatusCode::NOT_FOUND);
}

/// R5 `$translate` `targetScope` "Limits the scope of the $translate operation
/// to target codes ... that are members of this value set": the maps into its
/// code systems apply whatever scope they name, and a target outside it is
/// no translation.
#[test]
fn a_target_scope_limits_the_targets_and_not_the_maps() {
    let world = World::load();
    let scoped = |system: &str, code: &str| TranslateInput {
        code: Some(code.to_owned()),
        system: Some(system.to_owned()),
        target: Some(VS_ENUMERATED.to_owned()),
        ..TranslateInput::default()
    };
    let translation = run(&world, &scoped(ANIMALS, "cat"));
    assert!(translation.result);
    assert_eq!(translation.matches.len(), 1, "{:?}", translation.matches);
    assert_eq!(target_code(&translation.matches[0]), Some("RED"));
    let translation = run(&world, &scoped(ANIMALS, "dog"));
    assert!(!translation.result);
    assert_eq!(translation.matches, Vec::<Match>::new());
    let message = translation.message.expect("a message");
    assert!(message.contains("'Green'"), "{message}");
    assert!(message.contains(VS_ENUMERATED), "{message}");
    let translation = run(&world, &scoped(COLOURS, "RED"));
    assert!(!translation.result);
    let message = translation.message.expect("a message");
    assert!(
        message.contains(&format!("'{COLOURS}|1'")),
        "the resolved version of the source is named: {message}"
    );
    assert!(message.contains(VS_ENUMERATED), "{message}");
}

#[test]
fn a_target_scope_in_reverse_holds_the_code_under_translation() {
    let world = World::load();
    let reverse = |scope: &str| TranslateInput {
        url: Some(CM_ANIMALS_COLOURS.to_owned()),
        code: Some(String::from("RED")),
        system: Some(COLOURS.to_owned()),
        reverse: Some(true),
        target: Some(scope.to_owned()),
        ..TranslateInput::default()
    };
    let translation = run(&world, &reverse(VS_ENUMERATED));
    assert_eq!(target_code(&translation.matches[0]), Some("cat"));
    let translation = run(&world, &reverse(VS_ALL));
    assert_eq!(translation.matches, Vec::<Match>::new());
    assert!(!translation.result);
}

#[test]
fn a_target_scope_that_cannot_be_resolved_is_an_error_naming_it() {
    let world = World::load();
    let scope = "http://example.org/fhir/ValueSet/nowhere";
    let request = TranslateInput {
        code: Some(String::from("cat")),
        system: Some(ANIMALS.to_owned()),
        target: Some(scope.to_owned()),
        ..TranslateInput::default()
    };
    let error = translate(&world.sources(), &request).expect_err("an unknown scope");
    assert!(error.to_string().contains(scope), "{error}");
}
