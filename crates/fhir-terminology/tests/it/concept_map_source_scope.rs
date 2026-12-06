// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! `ConceptMap/$translate` with a source scope. R5 `sourceScope` "Limits the
//! scope of the $translate operation to source codes
//! (ConceptMap.group.element.code) that are members of this value set"
//! (<https://hl7.org/fhir/R5/conceptmap-operation-translate.html>), and R4B
//! `source` is "the value set used when the concept (system/code pair) was
//! chosen" (<https://hl7.org/fhir/R4B/conceptmap-operation-translate.html>).

use ferroterm_testkit::fhir::{ANIMALS, COLOURS, VS_ALL, VS_COLOURS, VS_ENUMERATED, VS_PETS};
use fhir_terminology::operations::translate::{TranslateInput, Translation, translate};

use crate::value_set::World;

fn scoped(scope: &str, system: &str, code: &str, reverse: bool) -> TranslateInput {
    TranslateInput {
        code: Some(code.to_owned()),
        system: Some(system.to_owned()),
        source: Some(scope.to_owned()),
        reverse: reverse.then_some(true),
        ..TranslateInput::default()
    }
}

fn run(world: &World, input: &TranslateInput) -> Translation {
    translate(&world.sources(), input).expect("translates")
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
fn a_member_translates_through_every_map_whatever_scope_it_names() {
    let world = World::load();
    // `plant` is in the animals map's own scope, which sends it to its unmapped
    // `blue`, and the fallback map, which names no scope, maps it to `Green`.
    let translation = run(&world, &scoped(VS_ALL, ANIMALS, "plant", false));
    assert!(translation.result);
    assert_eq!(targets(&translation), ["Green", "blue"]);
    let translation = run(&world, &scoped(VS_PETS, ANIMALS, "kitten", false));
    assert!(translation.result);
    assert_eq!(targets(&translation), ["blue"]);
}

#[test]
fn a_code_outside_the_source_scope_has_no_translation() {
    let world = World::load();
    let translation = run(&world, &scoped(VS_PETS, ANIMALS, "cat", false));
    assert!(!translation.result);
    assert!(translation.matches.is_empty(), "{:?}", translation.matches);
    let message = translation.message.expect("a message");
    assert!(message.contains("'cat'"), "{message}");
    assert!(message.contains(VS_PETS), "{message}");
}

#[test]
fn no_map_reads_between_the_code_and_a_scope_on_other_systems() {
    let world = World::load();
    let translation = run(&world, &scoped(VS_COLOURS, ANIMALS, "cat", false));
    assert!(!translation.result);
    let message = translation.message.expect("a message");
    assert!(message.contains("'cat'"), "{message}");
    assert!(message.contains(VS_COLOURS), "{message}");
    // In reverse the scope holds the codes the matches report: no map reads
    // from the colours into a group whose source the scope draws on.
    let translation = run(&world, &scoped(VS_COLOURS, COLOURS, "Green", true));
    assert!(!translation.result);
    let message = translation.message.expect("a message");
    assert!(message.contains(&format!("'{COLOURS}|1'")), "{message}");
    assert!(message.contains(VS_COLOURS), "{message}");
}

/// In reverse the source codes are what each match reports, so each match is
/// held to the scope on its own.
#[test]
fn in_reverse_the_source_scope_holds_each_match() {
    let world = World::load();
    let translation = run(&world, &scoped(VS_ENUMERATED, COLOURS, "Green", true));
    assert_eq!(targets(&translation), ["dog"], "plant is not in the scope");
    let translation = run(&world, &scoped(VS_PETS, COLOURS, "Green", true));
    assert!(!translation.result);
    assert!(translation.matches.is_empty(), "{:?}", translation.matches);
    let message = translation.message.expect("a message");
    assert!(
        message.contains("'dog'") && message.contains("'plant'"),
        "{message}"
    );
}

#[test]
fn a_source_scope_that_cannot_be_resolved_is_an_error_naming_it() {
    let world = World::load();
    let scope = "http://example.org/fhir/ValueSet/nowhere";
    let error = translate(&world.sources(), &scoped(scope, ANIMALS, "cat", false))
        .expect_err("an unknown scope");
    assert!(error.to_string().contains(scope), "{error}");
}
