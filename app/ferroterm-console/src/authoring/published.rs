// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! Every editor over resources HL7 publishes: one saved untouched is written
//! as it was, member for member.
//!
//! The resources are whole ones of the FHIR core packages, under
//! `tests/fixtures/published/`, by the FHIR version that publishes them.
//! `FERROTERM_PUBLISHED_DIR` names another directory of the same shape, such
//! as the unpacked packages, and then a resource an editor refuses is counted
//! and named where the fixtures allow none.

#![expect(
    clippy::disallowed_types,
    reason = "a published resource and what a save sends are compared as JSON"
)]

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::authoring::code_system;
use crate::authoring::concept_map::MapDraft;
use crate::fhir::compose::stored::StoredValueSet;
use crate::fhir::version::FhirVersion;
use crate::http::handlers::code_system_editor::{CodeSystemInput, EditorDraft, apply, placed};
use crate::view::composer::ComposerForm;
use crate::view::map_editor::MapForm;

/// What a save of `stored` sends once `change` has edited the form, the form
/// having crossed the wire to the page and back, or why the editor does not
/// take the resource.
fn saved(
    version: FhirVersion,
    stored: &Value,
    change: impl FnOnce(&mut Value),
) -> Result<Value, String> {
    let text = stored.to_string();
    let unread = |error| format!("not read: {error}");
    let body = match stored["resourceType"].as_str() {
        Some("CodeSystem") => {
            let opened = || version.decode::<code_system::Draft>(&text);
            if let Some(unfit) = opened().map_err(unread)?.unfit() {
                return Err(format!("refused: {unfit:?}"));
            }
            let mut page = serde_json::to_value(EditorDraft::of(&opened().map_err(unread)?))
                .expect("the form is a prop of the page");
            change(&mut page);
            let form: CodeSystemInput =
                serde_json::from_value(page).expect("the page posts the form back");
            placed(&form).map_err(|refused| format!("refused: {refused:?}"))?;
            let draft = apply(form, &opened().map_err(unread)?, "2026-12-23");
            draft.body(version)
        }
        Some("ValueSet") => {
            let opened = || {
                version
                    .decode::<StoredValueSet>(&text)
                    .map(|read| read.draft(stored))
            };
            let mut page = serde_json::to_value(ComposerForm::of(&opened().map_err(unread)?))
                .expect("the form is a prop of the page");
            change(&mut page);
            let form: ComposerForm =
                serde_json::from_value(page).expect("the page posts the form back");
            let draft = form.over(opened().map_err(unread)?);
            if !draft.savable() {
                return Err(String::from("refused: not savable"));
            }
            draft.body(version)
        }
        Some("ConceptMap") => {
            let opened = || version.decode::<MapDraft>(&text);
            let mut page = serde_json::to_value(MapForm::of(&opened().map_err(unread)?))
                .expect("the form is a prop of the page");
            change(&mut page);
            let form: MapForm = serde_json::from_value(page).expect("the page posts the form back");
            let draft = form.over(opened().map_err(unread)?);
            let problems = draft.problems(version);
            if !problems.is_empty() {
                return Err(format!("refused: {:?}", problems.first()));
            }
            draft.body(version)
        }
        _ => return Err(String::from("no editor")),
    };
    let body = body.expect("the draft writes");
    Ok(serde_json::from_str(&body).expect("a save sends JSON"))
}

/// The first place `written` differs from `stored`, as a path with both
/// values.
fn difference(path: &str, stored: &Value, written: &Value) -> Option<String> {
    match (stored, written) {
        (Value::Object(before), Value::Object(after)) => {
            before.keys().chain(after.keys()).find_map(|key| {
                let missing = Value::Null;
                difference(
                    &format!("{path}.{key}"),
                    before.get(key).unwrap_or(&missing),
                    after.get(key).unwrap_or(&missing),
                )
            })
        }
        (Value::Array(before), Value::Array(after)) if before.len() == after.len() => before
            .iter()
            .zip(after)
            .enumerate()
            .find_map(|(at, (before, after))| difference(&format!("{path}[{at}]"), before, after)),
        _ if stored == written => None,
        _ => Some(format!("{path}: {stored:.200} became {written:.200}")),
    }
}

/// Every resource of `folder`, by its file name.
fn resources(folder: &Path) -> Vec<(String, Value)> {
    let mut read: Vec<(String, Value)> = std::fs::read_dir(folder)
        .expect("the published resources are here")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "json")
        })
        .map(|path| {
            let text = std::fs::read_to_string(&path).expect("a file");
            let name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            (name, serde_json::from_str(&text).expect("JSON"))
        })
        .collect();
    read.sort_by(|a, b| a.0.cmp(&b.0));
    read
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "the test names a directory of its own, which no configuration of the console holds"
)]
fn a_published_resource_nobody_changed_is_written_as_it_was() {
    let given = std::env::var_os("FERROTERM_PUBLISHED_DIR").map(PathBuf::from);
    let folder = given
        .clone()
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/published"));
    let mut changed = Vec::new();
    let mut refused = Vec::new();
    let mut whole = 0_usize;
    for version in FhirVersion::ALL {
        for (name, stored) in resources(&folder.join(version.segment())) {
            let name = format!("{}/{name}", version.segment());
            match saved(version, &stored, |_page| {}) {
                Ok(written) => match difference("", &stored, &written) {
                    None => whole += 1,
                    Some(place) => changed.push(format!("{name}{place}")),
                },
                Err(why) => refused.push(format!("{name}: {why}")),
            }
        }
    }
    println!("{whole} written as they were, {} refused", refused.len());
    println!("{}", refused.join("\n"));
    assert!(whole > 0, "there are resources to compare");
    assert!(
        changed.is_empty(),
        "{} changed:\n{}",
        changed.len(),
        changed.join("\n")
    );
    assert!(
        given.is_some() || refused.is_empty(),
        "{}",
        refused.join("\n")
    );
}

/// The fixtures of `version`.
fn fixtures(version: FhirVersion) -> Vec<(String, Value)> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/published");
    resources(&folder.join(version.segment()))
}

#[test]
fn a_changed_title_changes_the_title_alone() {
    for version in FhirVersion::ALL {
        for (name, stored) in fixtures(version) {
            let mut expected = stored.clone();
            expected["title"] = json!("Another title");
            let written = saved(version, &stored, |page| {
                page["title"] = json!("Another title");
            });
            assert_eq!(Ok(expected), written, "{version} {name}");
        }
    }
}

#[test]
fn a_changed_concept_changes_that_concept_alone() {
    for version in FhirVersion::ALL {
        for (name, stored) in fixtures(version) {
            if stored["resourceType"] != json!("CodeSystem") {
                continue;
            }
            let mut expected = stored.clone();
            expected["concept"][0]["display"] = json!("Another name");
            let written = saved(version, &stored, |page| {
                page["concepts"][0]["display"] = json!("Another name");
            });
            assert_eq!(Ok(expected), written, "{version} {name}");
        }
    }
}

#[test]
fn a_moved_concept_changes_its_place_alone() {
    for version in FhirVersion::ALL {
        let (_, stored) = fixtures(version)
            .into_iter()
            .find(|(name, _)| name == "CodeSystem-item-type.json")
            .expect("the item types");
        let mut expected = stored.clone();
        let concepts = expected["concept"].as_array_mut().expect("concepts");
        let moved = concepts.remove(0);
        let code = concepts[0]["code"].clone();
        match concepts[0].get_mut("concept").and_then(Value::as_array_mut) {
            Some(below) => below.insert(0, moved),
            None => concepts[0]["concept"] = json!([moved]),
        }
        let written = saved(version, &stored, |page| {
            page["concepts"][0]["parent"] = code;
        });
        assert_eq!(Ok(expected), written, "{version}");
    }
}

/// An element no release defines is no part of the resource
/// (<https://hl7.org/fhir/R4B/validation.html>), so an editor refuses the
/// whole resource and never leaves the element out.
#[test]
fn an_element_no_release_defines_is_refused_and_never_dropped() {
    for version in FhirVersion::ALL {
        for (name, mut stored) in fixtures(version) {
            stored["notAnElement"] = json!("kept or refused");
            let kept = saved(version, &stored, |_page| {});
            assert!(
                kept.is_err() || kept == Ok(stored),
                "{version} {name} lost the element"
            );
        }
    }
}
