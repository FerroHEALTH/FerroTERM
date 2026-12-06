// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! `$expand` answered from the expansion a value set carries, when its compose
//! cannot be expanded.
//!
//! A stored expansion is "a record of the set of codes in the value set at a
//! point in time under a given set of conditions", and its parameters "may be
//! used by users of expanded value sets to check whether the expansion is
//! suitable for a particular purpose"
//! (<https://hl7.org/fhir/R5/valueset-definitions.html#ValueSet.expansion>).
//! The terminology ecosystem adds that "Servers SHALL only return an existing
//! expansion if it is the correct expansion for the definition of the value
//! set" (<https://hl7.org/fhir/uv/tx-ecosystem/requirements.html>). So the
//! stored expansion answers a request only when it was made with what the
//! request asks for, or the request only narrows it; otherwise the request is
//! refused, never answered from a different expansion. The rules that decide
//! each parameter are the ecosystem suite's `stored-expansion` cases (test
//! cases 1.12.0): no specification states them beyond the text above.

use std::collections::BTreeSet;
use std::sync::Arc;

use designation_index::tokenize::prefixes;

use super::{ExpandInput, canonical, parameters};
use crate::compose::ComposeError;
use crate::compose::{Expansion, Options};
use crate::language;
use crate::operations::{OperationError, StoredRefusal};
use crate::provider::compose::{Compose, ConceptRef, Echoes, Include, SystemRef};
use crate::text_match::{matches_all, same_language};
use crate::valueset::expansion::{
    Contains, ExpansionOutcome, ExpansionParameter, ExpansionProperty, ParameterValue,
};
use crate::valueset::model::ValueSetModel;
use crate::valueset::store::Resolver;
use crate::valueset::stored_expansion::{StoredEntry, StoredExpansion};
use crate::versioned::Versioned;

/// The language of a stored expansion that records none and whose value set
/// states none.
// NOTE: no specification fixes it; the ecosystem's `stored-expansion-expand-lang-en` and
// `-refuse-lang` cases read such an expansion as English.
const DEFAULT_LANGUAGE: &str = "en";

/// `$expand` of `model` from its stored expansion `stored`.
///
/// # Errors
///
/// Returns [`OperationError::StoredExpansion`] when the stored expansion is
/// only part of an expansion, or was made under conditions the request does
/// not accept.
pub(super) fn answer(
    model: &Arc<ValueSetModel>,
    stored: &StoredExpansion,
    input: &ExpandInput,
    options: &Options,
) -> Result<ExpansionOutcome, OperationError> {
    check(model, stored, input)?;
    let mut entries = stored.contains.clone();
    entries = prune(&entries, &|entry| entry.code.is_some());
    if options.active_only {
        entries = prune(&entries, &|entry| !entry.inactive);
    }
    if options.exclude_not_for_ui {
        entries = prune(&entries, &|entry| !entry.abstract_concept);
    }
    if let Some(text) = options.text.as_deref() {
        let words = prefixes(text);
        entries = prune(&entries, &|entry| {
            let mut terms: Vec<&str> = entry.display.iter().map(String::as_str).collect();
            terms.extend(entry.designations.iter().map(|d| d.value.as_str()));
            matches_all(&words, &terms)
        });
    }
    let total = count(&entries);
    // NOTE: "Paging only applies to flat expansions"
    // (<https://hl7.org/fhir/R5/valueset-definitions.html#ValueSet.expansion.offset>).
    let paged = input.offset.is_some() || input.count.is_some();
    if options.exclude_nested || paged {
        let mut flat = Vec::new();
        flatten(entries, &mut flat);
        entries = flat;
    }
    if paged {
        entries = entries
            .into_iter()
            .skip(options.offset)
            .take(options.count.unwrap_or(usize::MAX))
            .collect();
    }
    let asked: &[String] = if input.property.is_empty() {
        &model.compose.property
    } else {
        &input.property
    };
    let contains: Vec<Contains> = entries
        .iter()
        .map(|entry| contains_of(entry, stored, input, asked))
        .collect();
    let mut properties = Vec::new();
    declared(stored, &contains, &mut properties);
    let offset = wire_offset(options.offset)?;
    Ok(ExpansionOutcome {
        model: Arc::clone(model),
        parameters: echoed(stored, input, total, options),
        contains,
        properties,
        total: u64::try_from(total).unwrap_or(u64::MAX),
        offset: input.offset.is_some().then_some(offset),
        unclosed: false,
        unclosed_reasons: Vec::new(),
        include_definition: input.include_definition.unwrap_or(false),
        identifier: format!("urn:uuid:{}", uuid::Uuid::new_v4()),
        timestamp: crate::clock::now().to_string(),
    })
}

/// Refuses a request the stored expansion cannot answer.
fn check(
    model: &ValueSetModel,
    stored: &StoredExpansion,
    input: &ExpandInput,
) -> Result<(), OperationError> {
    let name = value_set_name(model);
    check_partial(stored, &name)?;
    let parameter = |parameter: &str| parameter_refusal(&name, parameter);
    let missing = |what: &str| OperationError::StoredExpansion {
        reason: StoredRefusal::Missing,
        message: format!(
            "The stored expansion of the value set '{name}' does not have {what}, which the request asks for"
        ),
    };
    // A narrowing parameter the expansion was made with removed codes the
    // request wants back; one it was made without, the request applies itself.
    for (flag, asked) in [
        ("activeOnly", input.active_only),
        ("excludeNotForUI", input.exclude_not_for_ui),
        ("excludePostCoordinated", input.exclude_post_coordinated),
    ] {
        if stored.flag(flag) && asked != Some(true) {
            return Err(parameter(flag));
        }
    }
    if let Some(made) = stored.values("filter").next()
        && input.filter.as_deref().map(str::trim) != Some(made.trim())
    {
        return Err(parameter("filter"));
    }
    if input.include_designations == Some(true) && !stored.flag("includeDesignations") {
        return Err(parameter("includeDesignations"));
    }
    if let Some(requested) = input.display_language.as_deref() {
        let made = stored
            .values("displayLanguage")
            .next()
            .or(model.language.as_deref())
            .unwrap_or(DEFAULT_LANGUAGE);
        if let Some(first) = language::ranges(requested).first()
            && first.tag != "*"
            && !same_language(&first.tag, made)
        {
            return Err(parameter("displayLanguage"));
        }
    }
    for designation in &input.designation {
        if !stored.values("designation").any(|made| made == designation) {
            return Err(missing(designation));
        }
    }
    for property in &input.property {
        let declared = stored
            .properties
            .iter()
            .any(|p| p.code == *property || p.uri.as_deref() == Some(property.as_str()));
        if property == "*" || !declared {
            return Err(missing(property));
        }
    }
    for wanted in input.use_supplement.iter().chain(&model.supplements) {
        let (url, version) = split(wanted);
        let used = stored.values("used-supplement").any(|used| {
            let (used_url, used_version) = split(used);
            used_url == url && version.is_none_or(|v| used_version == Some(v))
        });
        if !used {
            return Err(missing(url));
        }
    }
    check_versions(
        model,
        stored,
        Rules {
            force: &input.force_system_version,
            check: &input.check_system_version,
            default: &input.system_version,
        },
        &name,
    )
}

/// The code system version rules of a request.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Rules<'a> {
    /// `force-system-version`.
    pub(crate) force: &'a [String],
    /// `check-system-version`.
    pub(crate) check: &'a [String],
    /// `system-version`, or `default-to-version` on `$validate-code`.
    pub(crate) default: &'a [String],
}

/// Refuses a membership question the stored expansion of `model` cannot
/// answer: only what decides membership has to match, which is whether it is
/// the whole expansion, the narrowing parameters it was made with, and the
/// code system versions (the ecosystem's `stored-expansion-validate-*` cases).
///
/// # Errors
///
/// Returns [`OperationError::StoredExpansion`] for a partial expansion, a
/// narrowing parameter the request does not share, or a version it does not
/// accept.
pub(crate) fn check_membership(
    model: &ValueSetModel,
    stored: &StoredExpansion,
    active_only: Option<bool>,
    rules: Rules<'_>,
) -> Result<(), OperationError> {
    let name = value_set_name(model);
    check_partial(stored, &name)?;
    if stored.flag("activeOnly") && active_only != Some(true) {
        return Err(parameter_refusal(&name, "activeOnly"));
    }
    for flag in ["excludeNotForUI", "excludePostCoordinated"] {
        if stored.flag(flag) {
            return Err(parameter_refusal(&name, flag));
        }
    }
    if stored.values("filter").next().is_some() {
        return Err(parameter_refusal(&name, "filter"));
    }
    check_versions(model, stored, rules, &name)
}

/// Refuses a stored expansion that is only part of an expansion.
fn check_partial(stored: &StoredExpansion, name: &str) -> Result<(), OperationError> {
    if stored.is_partial() {
        return Err(OperationError::StoredExpansion {
            reason: StoredRefusal::Partial,
            message: format!(
                "The value set '{name}' carries only part of an expansion, so it cannot be expanded from it"
            ),
        });
    }
    Ok(())
}

/// The refusal for a parameter the stored expansion was made with another
/// value of.
fn parameter_refusal(name: &str, parameter: &str) -> OperationError {
    OperationError::StoredExpansion {
        reason: StoredRefusal::Parameter,
        message: format!(
            "The stored expansion of the value set '{name}' was made with a different value of the parameter {parameter}"
        ),
    }
}

/// Refuses a code system version the request names that the stored expansion
/// was not made from.
///
/// `force-system-version` and `check-system-version` hold whatever the value
/// set says; `system-version` "specifies a version to use for a system, if
/// the value set does not specify which one to use"
/// (<https://hl7.org/fhir/R5/valueset-operation-expand.html>), so a version
/// the compose pins wins over it. A version for a system the expansion holds
/// no codes of does not apply to it.
fn check_versions(
    model: &ValueSetModel,
    stored: &StoredExpansion,
    rules: Rules<'_>,
    name: &str,
) -> Result<(), OperationError> {
    let pinned = |url: &str| {
        model.compose.include.iter().any(|include| {
            include
                .system
                .as_ref()
                .is_some_and(|s| s.url == url && s.version.is_some())
        })
    };
    let rules = rules
        .force
        .iter()
        .chain(rules.check)
        .map(|c| (c, false))
        .chain(rules.default.iter().map(|c| (c, true)));
    for (rule, default) in rules {
        let (url, Some(version)) = split(rule) else {
            continue;
        };
        if (default && pinned(url)) || !draws_on(&stored.contains, url) {
            continue;
        }
        let mut recorded: Vec<&str> = stored
            .values("used-codesystem")
            .map(split)
            .filter(|(used, _)| *used == url)
            .filter_map(|(_, version)| version)
            .collect();
        versions_of(&stored.contains, url, &mut recorded);
        if !recorded.iter().any(|made| version_matches(made, version)) {
            let made = if recorded.is_empty() {
                String::from("no recorded version")
            } else {
                format!("version {}", recorded.join(", "))
            };
            return Err(OperationError::StoredExpansion {
                reason: StoredRefusal::Version,
                message: format!(
                    "The stored expansion of the value set '{name}' was made from {made} of {url}, not version {version}"
                ),
            });
        }
    }
    Ok(())
}

/// Whether a version the expansion was made from is the version asked for.
///
/// A SNOMED CT version is `http://snomed.info/sct/[module]/version/[date]`,
/// and the edition URI without `/version/` names every version of the edition
/// (<https://hl7.org/fhir/R5/snomedct.html#version>).
fn version_matches(made: &str, asked: &str) -> bool {
    made == asked
        || made
            .strip_prefix(asked)
            .is_some_and(|rest| rest.starts_with("/version/"))
}

/// A canonical's URL and version.
fn split(canonical: &str) -> (&str, Option<&str>) {
    match canonical.split_once('|') {
        Some((url, version)) => (url, Some(version)),
        None => (canonical, None),
    }
}

/// `url|version` of the value set, for the messages.
fn value_set_name(model: &ValueSetModel) -> String {
    canonical(&model.url, model.version.as_deref().unwrap_or_default())
}

/// Whether any entry at any depth is a code of `url`.
fn draws_on(entries: &[StoredEntry], url: &str) -> bool {
    entries
        .iter()
        .any(|e| e.system.as_deref() == Some(url) || draws_on(&e.contains, url))
}

/// Adds the versions the entries of `url` state, at any depth.
fn versions_of<'a>(entries: &'a [StoredEntry], url: &str, out: &mut Vec<&'a str>) {
    for entry in entries {
        if entry.system.as_deref() == Some(url)
            && let Some(version) = entry.version.as_deref()
            && !out.contains(&version)
        {
            out.push(version);
        }
        versions_of(&entry.contains, url, out);
    }
}

/// The entries `keep` admits; an entry it drops leaves its children in its
/// place.
fn prune(entries: &[StoredEntry], keep: &dyn Fn(&StoredEntry) -> bool) -> Vec<StoredEntry> {
    let mut out = Vec::new();
    for entry in entries {
        let children = prune(&entry.contains, keep);
        if keep(entry) {
            out.push(StoredEntry {
                contains: children,
                ..entry.clone()
            });
        } else {
            out.extend(children);
        }
    }
    out
}

/// The entries at every depth, in document order, each without children.
fn flatten(entries: Vec<StoredEntry>, out: &mut Vec<StoredEntry>) {
    for mut entry in entries {
        let children = std::mem::take(&mut entry.contains);
        out.push(entry);
        flatten(children, out);
    }
}

fn count(entries: &[StoredEntry]) -> usize {
    entries.iter().map(|e| 1 + count(&e.contains)).sum()
}

/// One stored entry as an expansion entry, with the designations and
/// properties the request asks for.
fn contains_of(
    entry: &StoredEntry,
    stored: &StoredExpansion,
    input: &ExpandInput,
    asked: &[String],
) -> Contains {
    let designations = if input.include_designations == Some(true) || !input.designation.is_empty()
    {
        entry
            .designations
            .iter()
            .filter(|d| {
                input.designation.is_empty()
                    || input.designation.iter().any(|wanted| {
                        d.language
                            .as_deref()
                            .is_some_and(|l| same_language(l, wanted))
                            || d.use_
                                .as_ref()
                                .is_some_and(|u| *wanted == format!("{}|{}", u.system, u.code))
                    })
            })
            .cloned()
            .collect()
    } else {
        Vec::new()
    };
    let uri_of = |code: &str| {
        stored
            .properties
            .iter()
            .find(|p| p.code == code)
            .and_then(|p| p.uri.as_deref())
    };
    let properties = entry
        .properties
        .iter()
        .filter(|p| {
            asked
                .iter()
                .any(|a| *a == p.code || uri_of(&p.code).is_some_and(|uri| uri == a.as_str()))
        })
        .cloned()
        .collect();
    Contains {
        system: entry.system.clone().unwrap_or_default(),
        version: entry.version.clone().unwrap_or_default(),
        stated_version: entry.version.is_some(),
        code: entry.code.clone().unwrap_or_default(),
        display: entry.display.clone(),
        abstract_concept: entry.abstract_concept,
        inactive: entry.inactive,
        designations,
        properties,
        echoes: Echoes::default(),
        contains: entry
            .contains
            .iter()
            .map(|child| contains_of(child, stored, input, asked))
            .collect(),
    }
}

/// The properties the entries carry, each once, with the URI the stored
/// expansion declares for it.
fn declared(stored: &StoredExpansion, entries: &[Contains], out: &mut Vec<ExpansionProperty>) {
    for entry in entries {
        for property in &entry.properties {
            if out.iter().any(|p| p.code == property.code) {
                continue;
            }
            out.push(ExpansionProperty {
                code: property.code.clone(),
                uri: stored
                    .properties
                    .iter()
                    .find(|p| p.code == property.code)
                    .and_then(|p| p.uri.clone()),
            });
        }
        declared(stored, &entry.contains, out);
    }
}

/// The request's parameters that shaped this answer, then the code systems and
/// supplements the stored expansion records it was made from.
///
/// The version rules only decided whether the stored expansion answers, so
/// they are not echoed as parameters that controlled it.
fn echoed(
    stored: &StoredExpansion,
    input: &ExpandInput,
    total: usize,
    options: &Options,
) -> Vec<ExpansionParameter> {
    let request = ExpandInput {
        system_version: Vec::new(),
        check_system_version: Vec::new(),
        force_system_version: Vec::new(),
        exclude_system: Vec::new(),
        default_valueset_version: Vec::new(),
        check_valueset_version: Vec::new(),
        force_valueset_version: Vec::new(),
        ..input.clone()
    };
    let expansion = Expansion {
        total: u64::try_from(total).unwrap_or(u64::MAX),
        offset: options.offset,
        items: Vec::new(),
        versions: Vec::new(),
        fragments: Vec::new(),
        nested: false,
        unclosed: false,
        unclosed_reasons: Vec::new(),
    };
    let mut out = parameters(&request, &expansion, &[], &[], &BTreeSet::new());
    for parameter in &stored.parameters {
        if parameter.name.starts_with("used-")
            && !out.iter().any(|p| {
                p.name == parameter.name
                    && matches!(&p.value, ParameterValue::Uri(v) if *v == parameter.value)
            })
        {
            out.push(ExpansionParameter {
                name: parameter.name.clone(),
                value: ParameterValue::Uri(parameter.value.clone()),
            });
        }
    }
    out
}

/// The stored expansion as an enumerating compose: one include per code system
/// version its entries name, at the version it records, so a membership
/// question is answered by the code systems themselves.
pub(crate) fn compose_of(stored: &StoredExpansion) -> Compose {
    let mut includes: Vec<Include> = Vec::new();
    enumerate(stored, &stored.contains, &mut includes);
    Compose {
        include: includes,
        ..Compose::default()
    }
}

fn enumerate(stored: &StoredExpansion, entries: &[StoredEntry], out: &mut Vec<Include>) {
    for entry in entries {
        if let (Some(system), Some(code)) = (&entry.system, &entry.code) {
            let version = entry.version.clone().or_else(|| {
                stored
                    .values("used-codesystem")
                    .map(split)
                    .find(|(url, _)| url == system)
                    .and_then(|(_, version)| version.map(str::to_owned))
            });
            let concept = ConceptRef {
                code: code.clone(),
                ..ConceptRef::default()
            };
            let same = |include: &&mut Include| {
                include
                    .system
                    .as_ref()
                    .is_some_and(|s| s.url == *system && s.version == version)
            };
            match out.iter_mut().find(same) {
                Some(include) => include.concepts.push(concept),
                None => out.push(Include {
                    system: Some(SystemRef {
                        url: system.clone(),
                        version,
                    }),
                    concepts: vec![concept],
                    ..Include::default()
                }),
            }
        }
        enumerate(stored, &entry.contains, out);
    }
}

/// The expansion a value set carries, when nothing else defines it.
// NOTE: a value set with no compose is defined only by the expansion it carries
// (<https://hl7.org/fhir/R5/valueset-definitions.html#ValueSet.expansion>).
pub(super) fn defined_by_expansion(model: &ValueSetModel) -> Option<&StoredExpansion> {
    if model.compose.include.is_empty() {
        model.expansion.as_ref()
    } else {
        None
    }
}

/// Where an expansion comes from: the compose, or the value set's stored
/// expansion when the compose cannot be expanded.
pub(super) enum Answer<'a> {
    /// The compose, expanded.
    Compose(Expansion),
    /// The stored expansion.
    Stored(&'a StoredExpansion),
}

/// The compose expanded, or the stored expansion when the compose names a code
/// system the server does not hold.
// NOTE: a compose over a code system the server does not hold cannot be expanded, so
// the expansion the value set carries is the answer it has (the ecosystem's
// `stored-expansion-compose-unavailable` case).
pub(super) fn compose_or_stored<'a>(
    resolver: &Resolver<'_>,
    model: &'a ValueSetModel,
    compose: &Compose,
    options: &Options,
    inline: Option<&Compose>,
) -> Result<Answer<'a>, OperationError> {
    match (
        resolver.expand_compose(&model.canonical(), compose, options),
        &model.expansion,
    ) {
        (Ok(expansion), _) => Ok(Answer::Compose(expansion)),
        (Err(ComposeError::Resolve(_)), Some(stored)) => Ok(Answer::Stored(stored)),
        (Err(error), _) => Err(OperationError::of_compose(error, inline)),
    }
}

/// An expansion's offset as the resource states it.
pub(super) fn wire_offset(offset: usize) -> Result<u64, OperationError> {
    // The message says what is wrong; the conversion error adds nothing to it.
    let Ok(offset) = u64::try_from(offset) else {
        return Err(OperationError::Invalid(String::from(
            "`offset` is too large",
        )));
    };
    Ok(offset)
}
