// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The conditions a mapping holds under: "This mapping is only applicable if
//! the specified element can be resolved, and it has the specified value"
//! (<https://hl7.org/fhir/R4/conceptmap-definitions.html#ConceptMap.group.element.target.dependsOn>).
//!
//! A request resolves an element by its `dependency` input. A mapping whose
//! conditions the request does not all meet is held back: it is no match, so
//! no reader takes its code for a translation, and the answer names the map,
//! the code and the condition. No specification says how an answer reports
//! such a mapping: our own design.

use super::{CodingRef, Dependency, Subject};
use crate::compose::ValueSetResolver;
use crate::operations::message_id::MessageId;
use crate::operations::{Issue, OperationError, sources::Sources};
use crate::provider::concept_map::{ConceptMapModel, DependsOn};
use crate::valueset::store::Resolver;
use crate::versioned::Versioned;

/// What reading the maps for one request carries along.
#[derive(Debug)]
pub(super) struct Reading<'a> {
    /// The `dependency` inputs of the request.
    pub(super) dependencies: &'a [Dependency],
    /// The canonicals of the maps an `other-map` rule chained to.
    pub(super) used_maps: Vec<String>,
    /// The mappings held back.
    pub(super) held_back: Vec<HeldBack>,
}

impl<'a> Reading<'a> {
    /// The reading of a request that gives `dependencies`.
    pub(super) const fn new(dependencies: &'a [Dependency]) -> Self {
        Self {
            dependencies,
            used_maps: Vec::new(),
            held_back: Vec::new(),
        }
    }
}

/// A mapping whose conditions the request does not all meet.
#[derive(Debug)]
pub(super) struct HeldBack {
    /// What the answer says of it.
    text: String,
    /// Whether the request leaves an element of it out, so that a fuller
    /// request may meet it.
    unstated: bool,
}

/// How a request stands to one condition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Standing {
    /// The request gives the value the map asks for.
    Met,
    /// The request gives another value.
    Other,
    /// The request does not give the element.
    Unstated,
}

/// The mapping of `subject` to `target` when the request does not meet every
/// one of `conditions`, or `None` when the mapping holds.
///
/// # Errors
///
/// Returns [`OperationError`] when a value set a condition names cannot be
/// evaluated.
pub(super) fn held_back(
    sources: &Sources<'_>,
    dependencies: &[Dependency],
    map: &ConceptMapModel,
    subject: &Subject,
    target: Option<&str>,
    conditions: &[DependsOn],
) -> Result<Option<HeldBack>, OperationError> {
    let mut unmet = Vec::new();
    let mut unstated = false;
    for condition in conditions {
        let element = condition.element();
        match standing(sources, dependencies, condition)? {
            Standing::Met => {}
            Standing::Other => unmet.push(format!("states another value for '{element}'")),
            Standing::Unstated => {
                unstated = true;
                unmet.push(format!("does not state '{element}'"));
            }
        }
    }
    if unmet.is_empty() {
        return Ok(None);
    }
    let asked: Vec<String> = conditions.iter().map(describe).collect();
    Ok(Some(HeldBack {
        text: format!(
            "The ConceptMap {} relates {}#{} to '{}' only when {}; the request {}",
            map.canonical(),
            subject.system,
            subject.code,
            target.unwrap_or_default(),
            asked.join(" and "),
            unmet.join(" and ")
        ),
        unstated,
    }))
}

/// `condition` in words.
fn describe(condition: &DependsOn) -> String {
    let element = condition.element();
    match (&condition.value_set, &condition.system) {
        (Some(value_set), _) => format!("'{element}' is in the value set {value_set}"),
        (None, Some(system)) => format!("'{element}' is {system}#{}", condition.value),
        (None, None) => format!("'{element}' is '{}'", condition.value),
    }
}

/// How `dependencies` stand to `condition`.
///
/// The element is compared as the map names it, and the value as it is
/// written. A condition that states a code system asks for a code of it; one
/// that states none is met by the value alone. An element given more than
/// once meets the condition when one of its values does.
fn standing(
    sources: &Sources<'_>,
    dependencies: &[Dependency],
    condition: &DependsOn,
) -> Result<Standing, OperationError> {
    let mut standing = Standing::Unstated;
    let given = dependencies
        .iter()
        .filter(|given| given.element == condition.element())
        .flat_map(|given| &given.values);
    for value in given {
        if meets(sources, value, condition)? {
            return Ok(Standing::Met);
        }
        standing = Standing::Other;
    }
    Ok(standing)
}

/// Whether `value` is what `condition` asks for.
fn meets(
    sources: &Sources<'_>,
    value: &CodingRef,
    condition: &DependsOn,
) -> Result<bool, OperationError> {
    let Some(code) = value.code.as_deref() else {
        return Ok(false);
    };
    if let Some(value_set) = &condition.value_set {
        // NOTE: R5 `dependsOn.valueSet`: "This mapping applies if the data element value is
        // a code from this value set", and a code without its system names no member.
        let Some(system) = value.system.as_deref() else {
            return Ok(false);
        };
        return Ok(Resolver::new(sources.registry, sources.value_sets)
            .contains(value_set, system, code)?
            .is_some());
    }
    Ok(code == condition.value && (condition.system.is_none() || condition.system == value.system))
}

/// The mappings held back that the answer names: every one when nothing
/// translates, and otherwise those a fuller request may meet.
fn named(held_back: &[HeldBack], translated: bool) -> impl Iterator<Item = &HeldBack> {
    held_back
        .iter()
        .filter(move |held| !translated || held.unstated)
}

/// The `message` that names the mappings held back, `None` for none.
pub(super) fn message(held_back: &[HeldBack], translated: bool) -> Option<String> {
    let texts: Vec<&str> = named(held_back, translated)
        .map(|held| held.text.as_str())
        .collect();
    (!texts.is_empty()).then(|| texts.join(". "))
}

/// One issue per mapping held back: the reason nothing translates, or a
/// warning beside a translation.
pub(super) fn issues(held_back: &[HeldBack], translated: bool) -> impl Iterator<Item = Issue> {
    named(held_back, translated).map(move |held| Issue {
        severity: if translated { "warning" } else { "error" },
        code: "business-rule",
        kind: "code-rule",
        message: Some(MessageId::Declared("TRANSLATE_CONCEPTMAP_DEPENDS_ON")),
        text: held.text.clone(),
        expression: None,
    })
}
