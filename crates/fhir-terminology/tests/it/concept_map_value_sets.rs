// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! `ConceptMap/$translate` over an R5 map whose elements, targets and
//! `unmapped` rule name value sets in place of codes
//! (<https://hl7.org/fhir/R5/conceptmap-definitions.html#ConceptMap.group.element.valueSet>).

use ferroterm_testkit::fhir::{ANIMALS, COLOURS, VS_ALL, VS_COLOURS, VS_ENUMERATED, VS_PETS};
use fhir_terminology::conceptmap::{convert, render};
use fhir_terminology::operations::translate::{TranslateInput, Translation, translate};
use fhir_terminology::provider::concept_map::{ConceptMapModel, Relationship};
use fhir_types::codec::Json;

use crate::value_set::World;

/// `cat` maps to every colour; every pet (`pet` and `kitten`) maps to `Green`; `plant` maps to a value set with no colour in it;
/// anything else maps to the colours of `VS_ENUMERATED` (`RED`).
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn model() -> ConceptMapModel {
    let document = serde_json::json!({
        "resourceType": "ConceptMap",
        "url": "http://example.org/fhir/ConceptMap/value-sets",
        "version": "1.0",
        "status": "active",
        "group": [{
            "source": ANIMALS,
            "target": COLOURS,
            "element": [
                {"code": "cat", "target": [{"valueSet": VS_COLOURS, "relationship": "equivalent"}]},
                {"valueSet": VS_PETS, "target": [{"code": "Green", "relationship": "related-to"}]},
                {"code": "plant", "target": [{"valueSet": VS_ALL, "relationship": "equivalent"}]}
            ],
            "unmapped": {"mode": "fixed", "valueSet": VS_ENUMERATED, "relationship": "related-to"}
        }]
    });
    let parsed: fhir_types::codec::Value =
        serde_json::from_str(&document.to_string()).expect("the document parses");
    let resource = fhir_types::r5::concept_map::ConceptMap::from_json(
        parsed.as_object().expect("object"),
        &mut fhir_types::codec::Path::root("ConceptMap"),
    )
    .expect("an R5 ConceptMap");
    convert::r5::convert(&resource).expect("converts")
}

fn run(world: &World, code: &str, system: &str, reverse: bool) -> Translation {
    let request = TranslateInput {
        inline_concept_map: Some(Ok(model())),
        code: Some(code.to_owned()),
        system: Some(system.to_owned()),
        reverse: reverse.then_some(true),
        ..TranslateInput::default()
    };
    translate(&world.sources(), &request).expect("translates")
}

/// The target codes of `translation`, sorted.
fn targets(translation: &Translation) -> Vec<String> {
    let mut codes: Vec<String> = translation
        .matches
        .iter()
        .filter_map(|m| m.concept.as_ref().and_then(|c| c.code.clone()))
        .collect();
    codes.sort();
    codes
}

#[test]
fn the_r5_value_sets_survive_conversion_and_render() {
    let model = model();
    let group = &model.groups[0];
    assert_eq!(
        group.elements[0].targets[0].value_set.as_deref(),
        Some(VS_COLOURS)
    );
    assert_eq!(group.elements[1].value_set.as_deref(), Some(VS_PETS));
    assert_eq!(
        group.unmapped.as_ref().and_then(|u| u.value_set.as_deref()),
        Some(VS_ENUMERATED)
    );
    let rendered = render::r5::concept_map(&model);
    assert_eq!(convert::r5::convert(&rendered).expect("converts"), model);
}

/// R5 `group.element.target.valueSet`: "the same as having multiple
/// ConceptMap.group.element.target elements with one for each concept".
#[test]
fn a_target_value_set_maps_to_every_code_in_it() {
    let world = World::load();
    let translation = run(&world, "cat", ANIMALS, false);
    assert!(translation.result);
    assert_eq!(targets(&translation), ["Green", "RED", "blue"]);
    assert!(translation.matches.iter().all(|m| {
        m.concept.as_ref().and_then(|c| c.system.as_deref()) == Some(COLOURS)
            && m.relationship == Relationship::Equivalent
    }));
}

/// R5 `group.element.valueSet`: "The set of concepts from the
/// ConceptMap.group.source code system which are all being mapped".
#[test]
fn an_element_value_set_maps_every_code_in_it() {
    let world = World::load();
    let translation = run(&world, "kitten", ANIMALS, false);
    assert_eq!(targets(&translation), ["Green"]);
    assert_eq!(translation.matches[0].relationship, Relationship::RelatedTo);
}

/// R5 `group.unmapped.valueSet`: "all unmapped codes are mapped to each of the
/// fixed codes", and a target value set with no code in the target system
/// leaves the source unmapped.
#[test]
fn the_unmapped_value_set_answers_for_every_unmapped_code() {
    let world = World::load();
    let translation = run(&world, "dog", ANIMALS, false);
    assert_eq!(targets(&translation), ["RED"], "{translation:?}");
    assert_eq!(translation.matches[0].relationship, Relationship::RelatedTo);
    let translation = run(&world, "plant", ANIMALS, false);
    assert_eq!(
        targets(&translation),
        ["RED"],
        "an empty target expansion falls to the unmapped rule"
    );
}

#[test]
fn in_reverse_a_value_set_names_every_code_in_it() {
    let world = World::load();
    let translation = run(&world, "Green", COLOURS, true);
    assert_eq!(
        targets(&translation),
        ["cat", "kitten", "pet"],
        "the target value set gives cat, the element value set kitten and pet"
    );
}
