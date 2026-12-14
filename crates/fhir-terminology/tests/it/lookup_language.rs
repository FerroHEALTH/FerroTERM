// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! `CodeSystem/$lookup` of a code in a hierarchy, in the language asked for:
//! the display, the designations and the descriptions of its parent and
//! children, from the code system and from the supplements in use.
//!
//! R4 `CodeSystem-lookup` makes `property.description` the display of the
//! code the property names; the terminology ecosystem's test cases 1.12.0
//! (`language-lookup-en-multi-*`, `lookup-supplements-hierarchy-*`) read it
//! in the language asked for.

use fhir_terminology::operations::Invocation;
use fhir_terminology::operations::lookup::{LookupInput, LookupOutcome, lookup};
use fhir_terminology::provider::PropertyValue;

use crate::value_set::World;

const SYSTEM: &str = "http://example.org/fhir/CodeSystem/tiers";
const DUTCH: &str = "http://example.org/fhir/CodeSystem/tiers-nl";
const UNSTATED: &str = "http://example.org/fhir/CodeSystem/tiers-unstated";

/// A synthetic English hierarchy `top` > `middle` > `bottom`, with German
/// designations on `top` and `middle`, a Dutch supplement and a supplement
/// that states no language.
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn world() -> World {
    let german = |value: &str| serde_json::json!([{"language": "de", "value": value}]);
    let supplement = |url: &str, language: Option<&str>, concept: serde_json::Value| {
        let mut resource = serde_json::json!({
            "resourceType": "CodeSystem", "url": url, "version": "1.0.0",
            "status": "active", "content": "supplement",
            "supplements": format!("{SYSTEM}|1.0.0"), "concept": concept
        });
        if let (Some(language), Some(object)) = (language, resource.as_object_mut()) {
            object.insert("language".into(), language.into());
        }
        resource
    };
    World::of(&[
        (
            "CodeSystem-tiers.json",
            serde_json::json!({
                "resourceType": "CodeSystem", "url": SYSTEM, "version": "1.0.0",
                "name": "Tiers", "status": "active", "language": "en",
                "caseSensitive": true, "hierarchyMeaning": "is-a", "content": "complete",
                "concept": [{
                    "code": "top", "display": "Top",
                    "designation": [{"language": "de", "value": "Oben"}, {"value": "Summit"}],
                    "concept": [{
                        "code": "middle", "display": "Middle", "designation": german("Mitte"),
                        "concept": [{"code": "bottom", "display": "Bottom"}]
                    }]
                }]
            }),
        ),
        (
            "CodeSystem-tiers-nl.json",
            supplement(
                DUTCH,
                Some("en"),
                serde_json::json!([
                    {"code": "top", "designation": [{"language": "nl", "value": "Boven"}]},
                    {"code": "middle", "designation": [{"language": "nl", "value": "Midden"}]},
                    {"code": "bottom", "designation": [{"language": "nl", "value": "Onder"}]}
                ]),
            ),
        ),
        (
            "CodeSystem-tiers-unstated.json",
            supplement(
                UNSTATED,
                None,
                serde_json::json!([{
                    "code": "middle", "display": "Centre",
                    "designation": [{"language": "fr", "value": "Milieu"}]
                }]),
            ),
        ),
    ])
}

fn look(world: &World, code: &str, language: Option<&str>, supplements: &[&str]) -> LookupOutcome {
    let input = LookupInput {
        system: Some(SYSTEM.to_owned()),
        code: Some(code.to_owned()),
        display_language: language.map(str::to_owned),
        use_supplement: supplements.iter().map(|s| (*s).to_owned()).collect(),
        ..LookupInput::default()
    };
    lookup(world.registry(), &Invocation::Type, &input).expect("looks up")
}

/// The description of every `code` property (`parent` or `child`), by the
/// code it names.
fn described(outcome: &LookupOutcome, code: &str) -> Vec<(String, Option<String>)> {
    outcome
        .properties
        .iter()
        .filter(|property| property.code == code)
        .filter_map(|property| match &property.value {
            Some(PropertyValue::Code(value)) => Some((value.clone(), property.description.clone())),
            _ => None,
        })
        .collect()
}

fn pair(code: &str, description: &str) -> Vec<(String, Option<String>)> {
    vec![(code.to_owned(), Some(description.to_owned()))]
}

#[test]
fn a_parent_and_a_child_are_described_by_their_display_in_the_language_asked_for() {
    let world = world();
    let plain = look(&world, "middle", None, &[]);
    assert_eq!(plain.display, "Middle");
    assert_eq!(described(&plain, "parent"), pair("top", "Top"));
    assert_eq!(described(&plain, "child"), pair("bottom", "Bottom"));
    let german = look(&world, "middle", Some("de"), &[]);
    assert_eq!(german.display, "Mitte");
    assert_eq!(described(&german, "parent"), pair("top", "Oben"));
    assert_eq!(
        described(&german, "child"),
        pair("bottom", "Bottom"),
        "a code with nothing in German keeps its own display"
    );
}

#[test]
fn a_supplement_in_use_describes_the_parent_and_child_in_its_language() {
    let world = world();
    let dutch = look(&world, "middle", Some("nl"), &[DUTCH]);
    assert_eq!(dutch.display, "Midden");
    assert_eq!(described(&dutch, "parent"), pair("top", "Boven"));
    assert_eq!(described(&dutch, "child"), pair("bottom", "Onder"));
    let english = dutch
        .designations
        .iter()
        .find(|designation| designation.value == "Middle")
        .expect("the code system's own display is a designation");
    assert_eq!(english.language.as_deref(), Some("en"));
}

#[test]
fn a_display_with_nothing_in_the_language_asked_for_keeps_its_own_language() {
    let world = world();
    let french = look(&world, "bottom", Some("fr"), &[UNSTATED]);
    assert_eq!(french.display, "Bottom");
    assert_eq!(described(&french, "parent"), pair("middle", "Milieu"));
    let own: Vec<_> = french
        .designations
        .iter()
        .map(|designation| (designation.language.as_deref(), designation.value.as_str()))
        .collect();
    assert_eq!(own, [(Some("en"), "Bottom")], "the display is English");
}

// NOTE: R5 `Resource.language` is "the base language in which the resource is written"; test
// cases 1.12.0 (`simple-lookup-1`) answer a designation that states none in it.
#[test]
fn a_designation_that_states_no_language_is_in_the_code_systems_own() {
    let world = world();
    let outcome = look(&world, "top", None, &[]);
    let summit = outcome
        .designations
        .iter()
        .find(|designation| designation.value == "Summit")
        .expect("the designation is returned");
    assert_eq!(summit.language.as_deref(), Some("en"));
}
