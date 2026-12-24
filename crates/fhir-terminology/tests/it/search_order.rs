// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The order a text search answers in: the exact name, then the shortest
//! names, a display before any other designation, over every system searched.
//!
//! FHIR leaves both the reading of `filter`
//! (<https://hl7.org/fhir/R4B/valueset-operation-expand.html>) and the order of
//! an expansion (<https://hl7.org/fhir/R4B/valueset.html>) to the server, so
//! the order is our own design.

#![expect(
    clippy::disallowed_types,
    reason = "the tests' fixtures are JSON resources"
)]

use std::sync::Arc;

use fhir_terminology::classification::ClassificationProvider;
use fhir_terminology::compose::{Expander, Options};
use fhir_terminology::fhir_codesystem::load::{FhirVersion, load_file};
use fhir_terminology::fhir_codesystem::provider::FhirCodeSystem;
use fhir_terminology::provider::CodeSystemProvider;
use fhir_terminology::provider::compose::{Compose, Include, SystemRef};
use fhir_terminology::registry::Registry;
use proptest::prelude::*;
use serde_json::{Value, json};

const FIRST: &str = "https://example.org/fhir/CodeSystem/first";
const SECOND: &str = "https://example.org/fhir/CodeSystem/second";

fn add(registry: &mut Registry, url: &str, concepts: &[Value]) {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("CodeSystem.json");
    let resource = json!({
        "resourceType": "CodeSystem", "url": url, "version": "1", "status": "active",
        "language": "en", "content": "complete", "concept": concepts,
    });
    std::fs::write(&path, resource.to_string()).expect("writes");
    let model = load_file(&path, FhirVersion::R5).expect("loads");
    registry
        .register(Arc::new(FhirCodeSystem::new(model).expect("builds")))
        .expect("registers");
}

fn named(code: &str, display: &str) -> Value {
    json!({"code": code, "display": display})
}

/// Two systems whose code order buries the name searched for.
fn registry() -> Registry {
    let mut registry = Registry::default();
    let other = json!({
        "code": "a1", "display": "Weak pump of the left side",
        "designation": [{"language": "en", "value": "Wheeze, old"}],
    });
    let first = [
        other,
        named("a2", "Wheeze in the night, mild"),
        named("a3", "Mild wheeze"),
        named("a4", "Broken arm"),
    ];
    add(&mut registry, FIRST, &first);
    let second = [named("b1", "Calm wheeze"), named("b2", "Wheeze")];
    add(&mut registry, SECOND, &second);
    registry
}

fn whole(url: &str) -> Include {
    Include {
        system: Some(SystemRef {
            url: url.to_owned(),
            version: None,
        }),
        ..Include::default()
    }
}

fn both() -> Compose {
    Compose {
        include: vec![whole(FIRST), whole(SECOND)],
        ..Compose::default()
    }
}

fn text(text: &str) -> Options {
    Options {
        text: Some(text.to_owned()),
        ..Options::default()
    }
}

fn search(registry: &Registry, compose: &Compose, options: &Options) -> Vec<String> {
    let expansion = Expander::new(registry)
        .expand(compose, options)
        .expect("expands");
    expansion.items.into_iter().map(|item| item.code).collect()
}

#[test]
fn the_exact_name_comes_first_across_the_systems_searched() {
    // The exact name, the displays by length with the first system before the
    // second, and last the concept only another designation names.
    assert_eq!(
        search(&registry(), &both(), &text("wheeze")),
        ["b2", "a3", "b1", "a2", "a1"]
    );
}

#[test]
fn without_a_text_the_order_stays_the_order_of_the_compose() {
    assert_eq!(
        search(&registry(), &both(), &Options::default()),
        ["a1", "a2", "a3", "a4", "b1", "b2"]
    );
}

/// A stored edition ranks from its built index as a resource does from its
/// terms.
#[test]
fn a_stored_classification_answers_the_shorter_title_first() {
    let dir = tempfile::tempdir().expect("tempdir");
    ferroterm_testkit::classification::write_icd10cm_artifact(dir.path()).expect("builds");
    let provider = ClassificationProvider::open(dir.path()).expect("opens");
    let url = provider.identity().url.clone();
    let mut registry = Registry::default();
    registry.register(Arc::new(provider)).expect("registers");
    let compose = Compose {
        include: vec![whole(&url)],
        ..Compose::default()
    };
    let expansion = Expander::new(&registry)
        .expand(&compose, &text("fracture skull"))
        .expect("expands");
    let displays: Vec<&str> = expansion
        .items
        .iter()
        .filter_map(|item| item.display.as_deref())
        .collect();
    let place = |name: &str| {
        displays
            .iter()
            .position(|display| *display == name)
            .unwrap_or_else(|| panic!("{name} is an answer: {displays:?}"))
    };
    // The category's code comes first, and its title is longer.
    assert!(place("Fracture of vault of skull") < place("Fracture of skull and facial bones"));
}

fn name() -> impl Strategy<Value = String> {
    prop::collection::vec("(alp|alpine|bet|beta|cor)", 1..4).prop_map(|words| words.join(" "))
}

proptest! {
    /// Whatever the page size, the pages of one search are its whole answer:
    /// no concept twice, none missing.
    #[test]
    fn the_pages_of_a_search_partition_its_answer(
        first in prop::collection::vec(name(), 1..12),
        second in prop::collection::vec(name(), 1..12),
        page in 1_usize..5,
    ) {
        let mut registry = Registry::default();
        for (url, letter, names) in [(FIRST, 'a', &first), (SECOND, 'b', &second)] {
            let concepts: Vec<Value> = names
                .iter()
                .enumerate()
                .map(|(at, name)| named(&format!("{letter}{at}"), name))
                .collect();
            add(&mut registry, url, &concepts);
        }
        let all = search(&registry, &both(), &text("alp"));
        let mut paged = Vec::new();
        loop {
            let options = Options { offset: paged.len(), count: Some(page), ..text("alp") };
            let codes = search(&registry, &both(), &options);
            if codes.is_empty() {
                break;
            }
            paged.extend(codes);
        }
        prop_assert_eq!(paged, all);
    }
}
