// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! Reading one concept map's groups for one code: the group that maps the
//! code's system in the requested direction, the elements and targets that
//! name the code, and the `unmapped` rule when none does
//! (<https://hl7.org/fhir/R5/conceptmap-operation-translate.html>).

use super::conditions::{self, Reading};
use super::{Match, MatchOrigin, Product, Subject, in_source_scope};
use crate::compose::ValueSetResolver;
use crate::operations::{CodingRef, OperationError, sources::Sources};
use crate::provider::concept_map::{
    ConceptMapModel, DependsOn, Element, Group, Relationship, Target, Unmapped, UnmappedMode,
};
use crate::valueset::store::Resolver;
use crate::versioned::Versioned;

/// How deep `unmapped.mode = other-map` may chain (our own guard).
const OTHER_MAP_DEPTH: usize = 8;

/// The matches for `subject` in `map`; the maps an `other-map` rule chains
/// to and the mappings held back are recorded in `reading`.
pub(super) fn matches_in(
    sources: &Sources<'_>,
    map: &ConceptMapModel,
    subject: &Subject,
    target_system: Option<&str>,
    reverse: bool,
    depth: usize,
    reading: &mut Reading<'_>,
) -> Result<Vec<Match>, OperationError> {
    let mut out = Vec::new();
    for group in &map.groups {
        let (from, from_version, to, to_version) = group_direction(group, reverse);
        if !group_applies(
            (from, from_version),
            (to, to_version),
            subject,
            target_system,
        ) {
            continue;
        }
        let mut found = group_matches(
            sources, map, group, subject, reverse, to, to_version, reading, &mut out,
        )?;
        // NOTE: the map's own codes are not normalised, so the normal form is looked for
        // only after the code as given (`requirements.md` at 9c2bbce, $translate).
        if !found
            && !reverse
            && let Some(normal) = &subject.normal
        {
            let normalized = Subject {
                code: normal.clone(),
                normal: None,
                ..subject.clone()
            };
            found = group_matches(
                sources,
                map,
                group,
                &normalized,
                reverse,
                to,
                to_version,
                reading,
                &mut out,
            )?;
        }
        if !found
            && !reverse
            && let Some(unmapped) = &group.unmapped
        {
            out.extend(unmapped_matches(
                sources,
                map,
                group,
                unmapped,
                subject,
                target_system,
                depth,
                reading,
            )?);
        }
    }
    Ok(out)
}

/// The `(from, from_version, to, to_version)` of `group`, read in the
/// requested direction.
fn group_direction(
    group: &Group,
    reverse: bool,
) -> (Option<&str>, Option<&str>, Option<&str>, Option<&str>) {
    if reverse {
        (
            group.target.as_deref(),
            group.target_version.as_deref(),
            group.source.as_deref(),
            group.source_version.as_deref(),
        )
    } else {
        (
            group.source.as_deref(),
            group.source_version.as_deref(),
            group.target.as_deref(),
            group.target_version.as_deref(),
        )
    }
}

/// Whether a group reading `from` at `from_version` to `to` translates
/// `subject` into `target_system`.
fn group_applies(
    (from, from_version): (Option<&str>, Option<&str>),
    (to, to_version): (Option<&str>, Option<&str>),
    subject: &Subject,
    target_system: Option<&str>,
) -> bool {
    if from != Some(subject.system.as_str()) {
        return false;
    }
    if let (Some(wanted), Some(named)) = (subject.version.as_deref(), from_version)
        && !names(wanted, named)
    {
        return false;
    }
    // NOTE: a target system may carry `|version`, as a canonical does
    // (<https://hl7.org/fhir/R5/references.html#canonical>); the group states both.
    if let Some(wanted) = target_system {
        let (system, version) = wanted
            .split_once('|')
            .map_or((wanted, None), |(s, v)| (s, Some(v)));
        if to != Some(system)
            || version.is_some_and(|v| to_version.is_some_and(|held| !names(v, held)))
        {
            return false;
        }
    }
    true
}

/// Whether the version `asked` names `held`: the same, or the edition of a
/// SNOMED CT version URI, which "may default to the most recent version of the
/// named SNOMED CT distribution" (<https://hl7.org/fhir/R4B/snomedct.html>, "Versions").
fn names(asked: &str, held: &str) -> bool {
    held == asked
        || held
            .strip_prefix(asked)
            .is_some_and(|rest| rest.starts_with("/version/"))
}

/// Appends the matches `group` states for `subject` to `out`; whether any
/// element of the group matched at all.
///
/// # Errors
///
/// Returns [`OperationError`] when a value set the group names cannot be
/// evaluated.
#[expect(
    clippy::too_many_arguments,
    reason = "the group is read with exactly these facts"
)]
fn group_matches(
    sources: &Sources<'_>,
    map: &ConceptMapModel,
    group: &Group,
    subject: &Subject,
    reverse: bool,
    to: Option<&str>,
    to_version: Option<&str>,
    reading: &mut Reading<'_>,
    out: &mut Vec<Match>,
) -> Result<bool, OperationError> {
    let origin = |element: Option<&Element>| MatchOrigin {
        origin_map: map.canonical(),
        source_concept: Some(subject.coding()),
        source_comment: element.and_then(|e| e.comment.clone()),
        target_comment: None,
        no_map: element.is_some_and(|e| e.no_map),
        note: None,
        normalized_concept: None,
    };
    let mut found = false;
    for (element, hits) in element_targets(sources, group, subject, reverse, to)? {
        found = true;
        if hits.is_empty() {
            out.push(Match {
                relationship: Relationship::Unmatched,
                concept: None,
                products: Vec::new(),
                depends_on: Vec::new(),
                source: Some(map.canonical()),
                origin: origin(Some(element)),
            });
        }
        for hit in hits {
            if let Some(held_back) = conditions::held_back(
                sources,
                reading.dependencies,
                map,
                subject,
                hit.code.as_deref(),
                hit.depends_on,
            )? {
                reading.held_back.push(held_back);
                continue;
            }
            out.push(Match {
                relationship: hit.relationship,
                concept: Some(CodingRef {
                    system: to.map(str::to_owned),
                    version: to_version.map(str::to_owned),
                    code: hit.code,
                    display: hit.display,
                }),
                products: hit.product.iter().map(product_of).collect(),
                depends_on: hit.depends_on.iter().map(product_of).collect(),
                source: Some(map.canonical()),
                origin: MatchOrigin {
                    target_comment: hit.comment.map(str::to_owned),
                    ..origin(Some(element))
                },
            });
        }
    }
    Ok(found)
}

/// One concept a matched element maps `subject` to, read in the requested
/// direction.
struct Hit<'a> {
    code: Option<String>,
    display: Option<String>,
    relationship: Relationship,
    product: &'a [DependsOn],
    depends_on: &'a [DependsOn],
    comment: Option<&'a str>,
}

impl<'a> Hit<'a> {
    /// The hit for `target` of an element, at `code` and `display`.
    fn new(
        target: &'a Target,
        relationship: Relationship,
        code: Option<String>,
        display: Option<String>,
    ) -> Self {
        Self {
            code,
            display,
            relationship,
            product: &target.product,
            depends_on: &target.depends_on,
            comment: target.comment.as_deref(),
        }
    }
}

/// The elements of `group` for `subject`, each with what it maps to, read in
/// the requested direction.
///
/// An element or target that names a value set stands for every code in it:
/// R5 `ConceptMap.group.element.target.valueSet`: "The effect of using this
/// data element is the same as having multiple ConceptMap.group.element.target
/// elements with one for each concept in the ... value set", and
/// `group.element.valueSet` is "The set of concepts from the
/// ConceptMap.group.source code system which are all being mapped"
/// (<https://hl7.org/fhir/R5/conceptmap-definitions.html>).
///
/// # Errors
///
/// Returns [`OperationError`] when a value set cannot be evaluated.
fn element_targets<'a>(
    sources: &Sources<'_>,
    group: &'a Group,
    subject: &Subject,
    reverse: bool,
    to: Option<&str>,
) -> Result<Vec<(&'a Element, Vec<Hit<'a>>)>, OperationError> {
    let mut out = Vec::new();
    for element in &group.elements {
        let hits = if reverse {
            reverse_hits(sources, element, subject, to)?
        } else {
            forward_hits(sources, element, subject, to)?
        };
        if let Some(hits) = hits {
            out.push((element, hits));
        }
    }
    Ok(out)
}

/// What `element` maps `subject` from, read target to source: a hit for each
/// target that names `subject`, or `None` when no target does.
///
/// # Errors
///
/// Returns [`OperationError`] when a value set cannot be evaluated.
fn reverse_hits<'a>(
    sources: &Sources<'_>,
    element: &'a Element,
    subject: &Subject,
    to: Option<&str>,
) -> Result<Option<Vec<Hit<'a>>>, OperationError> {
    let mut hits = Vec::new();
    for target in &element.targets {
        if !names_subject(
            sources,
            target.code.as_deref(),
            target.value_set.as_deref(),
            subject,
        )? {
            continue;
        }
        let relationship = target.relationship.inverse();
        match &element.value_set {
            Some(value_set) if element.code.is_none() => {
                for (code, display) in members(sources, value_set, to)? {
                    hits.push(Hit::new(target, relationship, Some(code), display));
                }
            }
            _ => hits.push(Hit::new(
                target,
                relationship,
                element.code.clone(),
                element.display.clone(),
            )),
        }
    }
    Ok((!hits.is_empty()).then_some(hits))
}

/// What `element` maps `subject` to, read source to target: a hit for each
/// target, or `None` when the element does not name `subject` or every
/// target names an empty value set.
///
/// # Errors
///
/// Returns [`OperationError`] when a value set cannot be evaluated.
fn forward_hits<'a>(
    sources: &Sources<'_>,
    element: &'a Element,
    subject: &Subject,
    to: Option<&str>,
) -> Result<Option<Vec<Hit<'a>>>, OperationError> {
    if !names_subject(
        sources,
        element.code.as_deref(),
        element.value_set.as_deref(),
        subject,
    )? {
        return Ok(None);
    }
    let mut hits = Vec::new();
    for target in &element.targets {
        match &target.value_set {
            Some(value_set) if target.code.is_none() => {
                for (code, display) in members(sources, value_set, to)? {
                    hits.push(Hit::new(target, target.relationship, Some(code), display));
                }
            }
            _ => hits.push(Hit::new(
                target,
                target.relationship,
                target.code.clone(),
                target.display.clone(),
            )),
        }
    }
    // NOTE: R5 `group.element.target.valueSet`: "If the the value set expansion is
    // empty then the source concept(s) are unmapped and the behavior of
    // ConceptMap.group.unmapped (if present) applies" (conceptmap-definitions.html).
    if hits.is_empty() && !element.targets.is_empty() {
        return Ok(None);
    }
    Ok(Some(hits))
}

/// Whether a rule that states `code`, or else `value_set`, names `subject`.
///
/// # Errors
///
/// Returns [`OperationError`] when the value set cannot be evaluated.
fn names_subject(
    sources: &Sources<'_>,
    code: Option<&str>,
    value_set: Option<&str>,
    subject: &Subject,
) -> Result<bool, OperationError> {
    match (code, value_set) {
        (Some(code), _) => Ok(code == subject.code),
        (None, Some(value_set)) => Ok(Resolver::new(sources.registry, sources.value_sets)
            .contains(value_set, &subject.system, &subject.code)?
            .is_some()),
        (None, None) => Ok(false),
    }
}

/// The codes and displays of `value_set` in the code system `system`, which
/// the rule that names it maps from or to.
///
/// # Errors
///
/// Returns [`OperationError`] when the value set cannot be expanded.
fn members(
    sources: &Sources<'_>,
    value_set: &str,
    system: Option<&str>,
) -> Result<Vec<(String, Option<String>)>, OperationError> {
    Ok(Resolver::new(sources.registry, sources.value_sets)
        .expand(value_set)?
        .items
        .into_iter()
        .filter(|item| system.is_none_or(|system| item.system == system))
        .map(|item| (item.code, item.display))
        .collect())
}

/// The matches an `unmapped` rule yields for a code no element names.
#[expect(
    clippy::too_many_arguments,
    reason = "the rule is described by exactly these facts"
)]
fn unmapped_matches(
    sources: &Sources<'_>,
    map: &ConceptMapModel,
    group: &Group,
    unmapped: &Unmapped,
    subject: &Subject,
    target_system: Option<&str>,
    depth: usize,
    reading: &mut Reading<'_>,
) -> Result<Vec<Match>, OperationError> {
    let origin = MatchOrigin {
        origin_map: map.canonical(),
        source_concept: Some(subject.coding()),
        source_comment: None,
        target_comment: None,
        no_map: false,
        note: None,
        normalized_concept: None,
    };
    let fixed = |code: Option<&str>, display: Option<&str>, relationship: Relationship| Match {
        relationship,
        concept: Some(CodingRef {
            system: group.target.clone(),
            version: group.target_version.clone(),
            code: code.map(str::to_owned),
            display: display.map(str::to_owned),
        }),
        products: Vec::new(),
        depends_on: Vec::new(),
        source: Some(map.canonical()),
        origin: origin.clone(),
    };
    Ok(match unmapped.mode {
        // NOTE: R4B's `provided` says "use the code as provided", so the target is
        // the same code, `equal` unless the map says otherwise
        // (<https://hl7.org/fhir/R4B/valueset-conceptmap-unmapped-mode.html>).
        UnmappedMode::Provided => vec![fixed(
            Some(&subject.code),
            None,
            unmapped.relationship.unwrap_or(Relationship::Equal),
        )],
        // NOTE: R5 `group.unmapped.valueSet`: "all unmapped codes are mapped to each
        // of the fixed codes" (conceptmap-definitions.html#ConceptMap.group.unmapped.valueSet).
        UnmappedMode::Fixed => match (&unmapped.value_set, unmapped.code.is_none()) {
            (Some(value_set), true) => members(sources, value_set, group.target.as_deref())?
                .into_iter()
                .map(|(code, display)| {
                    fixed(
                        Some(&code),
                        display.as_deref(),
                        unmapped.relationship.unwrap_or(Relationship::RelatedTo),
                    )
                })
                .collect(),
            _ => vec![fixed(
                unmapped.code.as_deref(),
                unmapped.display.as_deref(),
                unmapped.relationship.unwrap_or(Relationship::RelatedTo),
            )],
        },
        UnmappedMode::OtherMap => {
            let Some(other) = &unmapped.other_map else {
                return Ok(Vec::new());
            };
            if depth >= OTHER_MAP_DEPTH {
                return Err(OperationError::Invalid(format!(
                    "`unmapped.mode = other-map` chains deeper than {OTHER_MAP_DEPTH} maps at `{other}`"
                )));
            }
            let other_map = sources
                .concept_maps
                .resolve(other, None)
                .ok_or_else(|| OperationError::UnknownConceptMap(other.clone()))?;
            if !in_source_scope(sources, &other_map, subject)? {
                return Ok(Vec::new());
            }
            let chained = matches_in(
                sources,
                &other_map,
                subject,
                target_system,
                false,
                depth + 1,
                reading,
            )?;
            // NOTE: a chained match is answered as this map's, and the map it came
            // from is reported in `used-conceptmap` (the ecosystem's `translate-5`).
            let canonical = other_map.canonical();
            if !reading.used_maps.contains(&canonical) {
                reading.used_maps.push(canonical);
            }
            chained
                .into_iter()
                .map(|mut m| {
                    m.origin.origin_map = map.canonical();
                    m.source = Some(map.canonical());
                    m
                })
                .collect()
        }
    })
}

fn product_of(d: &DependsOn) -> Product {
    Product {
        element: d.element().to_owned(),
        concept: CodingRef {
            system: d.system.clone(),
            version: None,
            code: Some(d.value.clone()),
            display: d.display.clone(),
        },
    }
}
