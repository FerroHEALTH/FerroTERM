// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The `ConceptMap` the concept map editor opens and the one a save writes,
//! through the `fhir-types` model of the release that serves it.
//!
//! R4 and R4B scope a map with `source[x]` and `target[x]`, state a group's
//! system as a `uri` with its version beside it, state a target's relation in
//! `equivalence`, and define no `noMap` (<https://hl7.org/fhir/R4B/conceptmap.html>).
//! R5 renamed the scopes to `sourceScope[x]` and `targetScope[x]`, made a
//! group's system a `canonical`, replaced `equivalence` with `relationship`,
//! and added `element.noMap` (<https://hl7.org/fhir/R5/conceptmap.html>); the
//! R6 ballot carries the same four. Each difference is a parameter of the
//! macro below, so each release's map is read and written in its own elements.

use super::{MapDraft, MapElement, MapGroup, MapTarget, split_canonical};
use crate::authoring::code_system::Keys;
use crate::fhir::release::{Reads, Rewrites, document, kept};
use crate::fhir::searchset::Found;

/// The text of an optional primitive, empty where it states none.
fn text<T>(value: Option<&T>, of: fn(&T) -> &Option<String>) -> String {
    value
        .and_then(|value| of(value).clone())
        .unwrap_or_default()
}

/// `text`, or nothing when the reader left it empty.
///
/// An element the reader emptied is removed rather than sent as an empty
/// string, which is not a value any of these elements admits.
fn stated<T: From<String>>(text: &str) -> Option<T> {
    (!text.is_empty()).then(|| T::from(text.to_owned()))
}

/// The row at `at` of `stored`, as the server sent it, or an empty one for a
/// row the reader added.
fn held<T: Clone + Default>(stored: &[T], at: Option<usize>) -> T {
    at.and_then(|at| stored.get(at))
        .cloned()
        .unwrap_or_default()
}

/// A system and the version beside it or inside its canonical.
///
/// A version stated beside the system wins over one inside the canonical:
/// only one of the two is ever present on a given version, and the element
/// is the version's own spelling.
fn apart((system, beside): &(String, String)) -> (String, String) {
    let (system, inside) = split_canonical(system);
    let version = if beside.is_empty() {
        inside
    } else {
        beside.clone()
    };
    (system, version)
}

/// Whether a group still names the system and version `held` was drawn as.
fn same_system(held: &(String, String), system: &str, version: &str) -> bool {
    let (held_system, held_version) = apart(held);
    held_system.trim() == system.trim() && held_version.trim() == version.trim()
}

/// The stored group at `at` as the editor opens it, from its source and its
/// target system, each with the version beside it.
fn opened_group(
    at: usize,
    (source, target): &((String, String), (String, String)),
    elements: Vec<MapElement>,
    keys: &mut Keys,
) -> MapGroup {
    let (source, source_version) = apart(source);
    let (target, target_version) = apart(target);
    MapGroup {
        stored: Some(at),
        key: keys.next(),
        source,
        source_version,
        target,
        target_version,
        elements,
    }
}

/// Reads and writes the `ConceptMap` of the `fhir-types` module `$module`,
/// with the parts that differ by release as the macros below name them.
macro_rules! concept_map {
    ($module:ident, $scope:ident, $group:ident, $relationship:ident, $no_map:ident) => {
        mod $module {
            use fhir_types::$module::concept_map::{
                ConceptMap, ConceptMapGroup, ConceptMapGroupElement, ConceptMapGroupElementTarget,
            };
            use fhir_types::$module::primitives;

            use super::{
                Found, Keys, MapDraft, MapElement, MapTarget, Reads, Rewrites, document, held,
                kept, opened_group, same_system, stated, text,
            };

            /// The text of a `Code`.
            fn code_text(code: Option<&primitives::Code>) -> String {
                text(code, |code| &code.value)
            }

            /// The text of a `String`.
            fn string_text(string: Option<&primitives::String>) -> String {
                text(string, |string| &string.value)
            }

            /// One stored target, as the editor opens it.
            fn opened_target(
                at: (usize, usize),
                target: &ConceptMapGroupElementTarget,
                keys: &mut Keys,
            ) -> MapTarget {
                MapTarget {
                    stored: Some(at),
                    key: keys.next(),
                    code: code_text(target.code.as_ref()),
                    display: string_text(target.display.as_ref()),
                    relationship: code_text(Some(&target.$relationship)),
                    comment: string_text(target.comment.as_ref()),
                }
            }

            /// One stored element, as the editor opens it.
            fn opened_element(
                at: usize,
                element: &ConceptMapGroupElement,
                keys: &mut Keys,
            ) -> MapElement {
                MapElement {
                    stored: Some(at),
                    key: keys.next(),
                    code: code_text(element.code.as_ref()),
                    display: string_text(element.display.as_ref()),
                    no_map: $no_map!(read, element),
                    targets: element
                        .target
                        .iter()
                        .enumerate()
                        .map(|(place, target)| opened_target((at, place), target, keys))
                        .collect(),
                }
            }

            impl Reads<MapDraft> for ConceptMap {
                fn read(&self) -> MapDraft {
                    let mut keys = Keys::default();
                    let groups = self
                        .group
                        .iter()
                        .enumerate()
                        .map(|(at, group)| {
                            let elements = group
                                .element
                                .iter()
                                .enumerate()
                                .map(|(place, element)| opened_element(place, element, &mut keys))
                                .collect();
                            let (source, target) = $group!(read, group);
                            opened_group(at, &(source, target), elements, &mut keys)
                        })
                        .collect();
                    let (source_scope, target_scope) = $scope!(read, $module, self);
                    MapDraft {
                        id: self.id.clone().unwrap_or_default(),
                        version_id: text(
                            self.meta.as_ref().and_then(|meta| meta.version_id.as_ref()),
                            |id| &id.value,
                        ),
                        url: text(self.url.as_ref(), |url| &url.value),
                        version: string_text(self.version.as_ref()),
                        title: string_text(self.title.as_ref()),
                        name: string_text(self.name.as_ref()),
                        status: code_text(Some(&self.status)),
                        source_scope,
                        target_scope,
                        groups,
                        keys,
                        base: document(self),
                    }
                }
            }

            crate::fhir::searchset::carries!($module, ConceptMap, MapDraft);

            /// One target, written over the stored one it was opened from.
            fn written_target(
                stored: &[ConceptMapGroupElement],
                target: &MapTarget,
            ) -> ConceptMapGroupElementTarget {
                let mut written = target
                    .stored
                    .and_then(|(element, place)| stored.get(element)?.target.get(place))
                    .cloned()
                    .unwrap_or_default();
                written.code = kept(written.code, |code| &code.value, &target.code);
                written.display = kept(written.display, |text| &text.value, &target.display);
                written.$relationship = kept(
                    Some(written.$relationship),
                    |code| &code.value,
                    &target.relationship,
                )
                .unwrap_or_default();
                written.comment = kept(written.comment, |text| &text.value, &target.comment);
                written
            }

            /// One element, written over the stored one it was opened from.
            fn written_element(
                stored: &[ConceptMapGroupElement],
                element: &MapElement,
            ) -> ConceptMapGroupElement {
                let mut written = held(stored, element.stored);
                written.code = kept(written.code, |code| &code.value, &element.code);
                written.display = kept(written.display, |text| &text.value, &element.display);
                let unmapped = $no_map!(write, &mut written, element.no_map);
                // `noMap` says the code maps to nothing, so a target beside it
                // would say both things at once; `problems` refuses the draft
                // before a save reaches here, and this keeps the map honest.
                written.target = if unmapped {
                    Vec::new()
                } else {
                    element
                        .targets
                        .iter()
                        .filter(|target| target.stated())
                        .map(|target| written_target(stored, target))
                        .collect()
                };
                written
            }

            impl Rewrites<MapDraft> for ConceptMap {
                fn rewritten(mut self, draft: &MapDraft) -> Self {
                    self.id = (!draft.id.is_empty()).then(|| draft.id.clone());
                    self.url = kept(self.url, |url| &url.value, &draft.url);
                    self.version = kept(self.version, |text| &text.value, &draft.version);
                    self.title = kept(self.title, |text| &text.value, &draft.title);
                    self.name = kept(self.name, |text| &text.value, &draft.name);
                    self.status = kept(Some(self.status), |code| &code.value, &draft.status)
                        .unwrap_or_default();
                    $scope!(write, $module, self, draft);
                    let stored = std::mem::take(&mut self.group);
                    self.group = draft
                        .groups
                        .iter()
                        .filter(|group| {
                            !group.source.trim().is_empty() && !group.target.trim().is_empty()
                        })
                        .map(|group| {
                            let mut written: ConceptMapGroup = held(&stored, group.stored);
                            let (source, target) = $group!(read, &written);
                            if !same_system(&source, &group.source, &group.source_version) {
                                $group!(write_source, &mut written, group);
                            }
                            if !same_system(&target, &group.target, &group.target_version) {
                                $group!(write_target, &mut written, group);
                            }
                            let elements = std::mem::take(&mut written.element);
                            written.element = group
                                .elements
                                .iter()
                                .filter(|element| {
                                    !element.code.trim().is_empty() || element.stored.is_some()
                                })
                                .map(|element| written_element(&elements, element))
                                .collect();
                            written
                        })
                        .collect();
                    self
                }
            }
        }
    };
}

/// The scopes of an R4 or R4B map, `source[x]` and `target[x]`.
macro_rules! r4_scope {
    (read, $module:ident, $map:expr) => {{
        use fhir_types::$module::concept_map::{ConceptMapSource, ConceptMapTarget};
        (
            match &$map.source {
                Some(ConceptMapSource::Uri(uri)) => uri.value.clone().unwrap_or_default(),
                Some(ConceptMapSource::Canonical(canonical)) => {
                    canonical.value.clone().unwrap_or_default()
                }
                None => String::new(),
            },
            match &$map.target {
                Some(ConceptMapTarget::Uri(uri)) => uri.value.clone().unwrap_or_default(),
                Some(ConceptMapTarget::Canonical(canonical)) => {
                    canonical.value.clone().unwrap_or_default()
                }
                None => String::new(),
            },
        )
    }};
    (write, $module:ident, $map:expr, $draft:expr) => {{
        use fhir_types::$module::concept_map::{ConceptMapSource, ConceptMapTarget};
        let (source, target) = r4_scope!(read, $module, $map);
        if source.trim() != $draft.source_scope.trim() {
            $map.source = stated($draft.source_scope.trim()).map(ConceptMapSource::Canonical);
        }
        if target.trim() != $draft.target_scope.trim() {
            $map.target = stated($draft.target_scope.trim()).map(ConceptMapTarget::Canonical);
        }
    }};
}

/// The scopes of an R5 or R6 map, `sourceScope[x]` and `targetScope[x]`.
macro_rules! r5_scope {
    (read, $module:ident, $map:expr) => {{
        use fhir_types::$module::concept_map::{ConceptMapSourceScope, ConceptMapTargetScope};
        (
            match &$map.source_scope {
                Some(ConceptMapSourceScope::Uri(uri)) => uri.value.clone().unwrap_or_default(),
                Some(ConceptMapSourceScope::Canonical(canonical)) => {
                    canonical.value.clone().unwrap_or_default()
                }
                None => String::new(),
            },
            match &$map.target_scope {
                Some(ConceptMapTargetScope::Uri(uri)) => uri.value.clone().unwrap_or_default(),
                Some(ConceptMapTargetScope::Canonical(canonical)) => {
                    canonical.value.clone().unwrap_or_default()
                }
                None => String::new(),
            },
        )
    }};
    (write, $module:ident, $map:expr, $draft:expr) => {{
        use fhir_types::$module::concept_map::{ConceptMapSourceScope, ConceptMapTargetScope};
        let (source, target) = r5_scope!(read, $module, $map);
        if source.trim() != $draft.source_scope.trim() {
            $map.source_scope =
                stated($draft.source_scope.trim()).map(ConceptMapSourceScope::Canonical);
        }
        if target.trim() != $draft.target_scope.trim() {
            $map.target_scope =
                stated($draft.target_scope.trim()).map(ConceptMapTargetScope::Canonical);
        }
    }};
}

/// A group's systems on R4 and R4B: a `uri` with its version beside it.
macro_rules! r4_group {
    (read, $group:expr) => {
        (
            (
                text($group.source.as_ref(), |uri| &uri.value),
                string_text($group.source_version.as_ref()),
            ),
            (
                text($group.target.as_ref(), |uri| &uri.value),
                string_text($group.target_version.as_ref()),
            ),
        )
    };
    (write_source, $written:expr, $group:expr) => {{
        $written.source = Some($group.source.trim().into());
        $written.source_version = stated($group.source_version.trim());
    }};
    (write_target, $written:expr, $group:expr) => {{
        $written.target = Some($group.target.trim().into());
        $written.target_version = stated($group.target_version.trim());
    }};
}

/// A group's systems on R5 and R6: a `canonical` carrying its own version
/// after a `|`, so the two controls write one element.
// NOTE: no FHIR text says the dropped version moved into the canonical, so
// writing it after a `|` is our own design over the general canonical rule
// (<https://hl7.org/fhir/R5/references.html#canonical>).
macro_rules! r5_group {
    (read, $group:expr) => {
        (
            (
                text($group.source.as_ref(), |canonical| &canonical.value),
                String::new(),
            ),
            (
                text($group.target.as_ref(), |canonical| &canonical.value),
                String::new(),
            ),
        )
    };
    (write_source, $written:expr, $group:expr) => {{
        $written.source = Some(
            super::super::canonical($group.source.trim(), $group.source_version.trim()).into(),
        );
    }};
    (write_target, $written:expr, $group:expr) => {{
        $written.target = Some(
            super::super::canonical($group.target.trim(), $group.target_version.trim()).into(),
        );
    }};
}

/// `element.noMap`, which R4 and R4B do not define.
macro_rules! no_no_map {
    (read, $element:expr) => {
        false
    };
    (write, $element:expr, $wanted:expr) => {
        false
    };
}

/// `element.noMap`, which R5 and R6 define.
macro_rules! no_map {
    (read, $element:expr) => {
        $element
            .no_map
            .as_ref()
            .and_then(|flag| flag.value)
            .unwrap_or_default()
    };
    (write, $element:expr, $wanted:expr) => {{
        if no_map!(read, $element) != $wanted {
            $element.no_map = $wanted.then(|| primitives::Boolean {
                value: Some(true),
                ..primitives::Boolean::default()
            });
        }
        $wanted
    }};
}

concept_map!(r4, r4_scope, r4_group, equivalence, no_no_map);
concept_map!(r4b, r4_scope, r4_group, equivalence, no_no_map);
concept_map!(r5, r5_scope, r5_group, relationship, no_map);
concept_map!(r6, r5_scope, r5_group, relationship, no_map);
