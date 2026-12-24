// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! Why a concept map gives no translation: one `error` issue per reason,
//! each naming the map as `{url}|{version}` and the code (tx-ecosystem IG,
//! `requirements.md` at c624672, `$translate`, Choosing the `ConceptMap`).

use super::scope::Scope;
use super::{Consulted, Fate, ImplicitUse, Subject, TranslateInput, Translation};
use crate::operations::message_id::MessageId;
use crate::operations::{Issue, OperationError, sources::Sources};
use crate::provider::concept_map::ConceptMapModel;
use crate::versioned::Versioned;

/// One reason, as an `error` issue of `code` and `tx-issue-type` `kind`.
fn issue(code: &'static str, kind: &'static str, id: &'static str, text: String) -> Issue {
    Issue {
        severity: "error",
        code,
        kind,
        message: Some(MessageId::Declared(id)),
        text,
        expression: None,
    }
}

/// The map `name` (`url` or `url|version`) is not known to the server.
pub(super) fn unknown(name: &str, subject: Option<&Subject>) -> Issue {
    let text = match subject {
        Some(subject) => format!(
            "The ConceptMap {name} is not known to the server, so {}#{} cannot be translated with it",
            subject.system, subject.code
        ),
        None => format!("The ConceptMap {name} is not known to the server"),
    };
    issue(
        "not-found",
        "not-found",
        "TRANSLATE_CONCEPTMAP_UNKNOWN",
        text,
    )
}

/// The code is outside the map's source scope `scope`.
pub(super) fn out_of_scope(map: &ConceptMapModel, scope: &str, subject: &Subject) -> Issue {
    issue(
        "business-rule",
        "not-in-vs",
        "TRANSLATE_CONCEPTMAP_SOURCE_SCOPE",
        format!(
            "The ConceptMap {} has a source scope, the value set {scope}, that does not hold {}#{}",
            map.canonical(),
            subject.system,
            subject.code
        ),
    )
}

/// The scope `scope` the request names leaves out `codes`, every code the
/// map gives for the subject.
pub(super) fn left_out(
    map: &ConceptMapModel,
    scope: &str,
    subject: &Subject,
    codes: &[String],
) -> Issue {
    issue(
        "business-rule",
        "not-in-vs",
        "TRANSLATE_CONCEPTMAP_TARGET_SCOPE",
        format!(
            "The ConceptMap {} translates {}#{} only to {}, which the value set {scope} does not hold",
            map.canonical(),
            subject.system,
            subject.code,
            codes.join(", ")
        ),
    )
}

/// The map has no group from the code's system to `target`, the requested
/// target system, or to any system when the request names none.
pub(super) fn no_group(map: &ConceptMapModel, subject: &Subject, target: Option<&str>) -> Issue {
    let to = target.map_or_else(String::new, |target| format!(" to {target}"));
    issue(
        "business-rule",
        "code-rule",
        "TRANSLATE_CONCEPTMAP_NO_GROUP",
        format!(
            "The ConceptMap {} has no group from {}{to}, so {}#{} cannot be translated with it",
            map.canonical(),
            subject.system,
            subject.system,
            subject.code
        ),
    )
}

/// The groups of the map that apply have no mapping for the code.
pub(super) fn no_mapping(map: &ConceptMapModel, subject: &Subject) -> Issue {
    issue(
        "business-rule",
        "code-rule",
        "TRANSLATE_CONCEPTMAP_NO_MAPPING",
        format!(
            "The ConceptMap {} has no mapping for {}#{}",
            map.canonical(),
            subject.system,
            subject.code
        ),
    )
}

/// Whether `name`, a map the server does not know, is the one the request
/// names, as `url` or `url|version`.
pub(super) fn names_the_request(input: &TranslateInput, name: &str) -> bool {
    input.url.as_deref().is_some_and(|url| {
        name == url
            || input
                .concept_map_version
                .as_deref()
                .is_some_and(|version| name == format!("{url}|{version}"))
    })
}

/// The answer when the map the request names is not known: `result` false
/// and a `not-found` issue.
// NOTE: tx-ecosystem IG requirements.md at c624672, `$translate`: "A map the server does not
// know is therefore *not* a 4xx"; the reason is a `not-found` issue (`translate-map-unknown`).
pub(super) fn unknown_map(name: &str, subject: Option<&Subject>) -> Translation {
    let issue = unknown(name, subject);
    Translation {
        result: false,
        message: Some(issue.text.clone()),
        matches: Vec::new(),
        used_concept_maps: Vec::new(),
        used_systems: Vec::new(),
        errors: Vec::new(),
        issues: vec![issue],
    }
}

/// Why the stored maps gave no translation, one issue per subject and map.
///
/// For a map the request names, every reason the ecosystem lists: the source
/// scope leaves the code out, no group reads from the code's system to the
/// target, the requested scope leaves every target out, or the groups that
/// apply have no mapping. A request that names no map gets the first reason
/// and the last for each map that has a group to the target, the last only
/// when no requested scope left a match out. The source-scope reasons come
/// first, as `translate-cc-no-coding` orders them.
// NOTE: tx-ecosystem IG requirements.md at c624672, `$translate`: with no map named a
// server MAY report the same issues per candidate map (`translate-ciel2b` expects one).
pub(super) fn reasons_for(
    input: &TranslateInput,
    subjects: &[Subject],
    consulted: &Consulted,
    dropped: Option<&(&Scope, Vec<String>)>,
) -> Vec<Issue> {
    let target = input.target_system.as_deref();
    let reverse = input.reverse.unwrap_or(false);
    let named = input.url.is_some();
    let mut scoped = Vec::new();
    let mut issues = Vec::new();
    for read in &consulted.stored {
        let Some(subject) = subjects.get(read.subject) else {
            continue;
        };
        let grouped = groups_to(&read.map, subject, target, reverse);
        let issue = match (&read.fate, dropped) {
            (Fate::OutsideSourceScope(scope), _) if named || grouped => {
                scoped.push(out_of_scope(&read.map, scope, subject));
                None
            }
            (Fate::OutsideRequestScope, _) if named => Some(no_group(&read.map, subject, target)),
            (Fate::Translated | Fate::Untranslated, _) if named && !grouped => {
                Some(no_group(&read.map, subject, target))
            }
            (Fate::Translated | Fate::Untranslated, Some((scope, codes))) if named => {
                Some(left_out(&read.map, scope.url(), subject, codes))
            }
            (Fate::Untranslated, None) if named || grouped => Some(no_mapping(&read.map, subject)),
            _ => None,
        };
        issues.extend(issue);
    }
    scoped.extend(issues);
    scoped
}

/// Whether `map` has a group read from the system of `subject`, to `target`
/// when the request names one.
fn groups_to(
    map: &ConceptMapModel,
    subject: &Subject,
    target: Option<&str>,
    reverse: bool,
) -> bool {
    map.groups.iter().any(|group| {
        let (from, to) = if reverse {
            (group.target.as_deref(), group.source.as_deref())
        } else {
            (group.source.as_deref(), group.target.as_deref())
        };
        from == Some(subject.system.as_str()) && target.is_none_or(|target| to == Some(target))
    })
}

/// The message when every map that could translate `subject` leaves it out
/// of its source scope (spec-silent wording, our own).
fn out_of_scope_message(subject: &Subject, maps: &[String]) -> String {
    format!(
        "The code '{}' of '{}' is not in the source scope of the ConceptMaps {}",
        subject.code,
        subject.system,
        maps.iter()
            .map(|m| format!("'{m}'"))
            .collect::<Vec<_>>()
            .join(", ")
    )
}

/// The message when a map applied and gave no translation; a reverse read
/// names both systems, as the ecosystem's `translate-reverse-r4-a` asks.
fn no_translation_message(
    subject: Option<&Subject>,
    target_system: Option<&str>,
    reverse: bool,
) -> String {
    match (reverse, subject, target_system) {
        (true, Some(subject), Some(target)) => format!(
            "No translations found for '{}' from '{}' in reverse to '{target}'",
            subject.code, subject.system
        ),
        _ => String::from("No translations found"),
    }
}

/// The ecosystem's message when no concept map fits the request.
fn no_map_message(subject: Option<&Subject>, target_system: Option<&str>, reverse: bool) -> String {
    let subject_system = subject.map(|s| s.system.as_str());
    let (from, to) = if reverse {
        (target_system, subject_system)
    } else {
        (subject_system, target_system)
    };
    match (from, to) {
        (Some(from), Some(to)) => {
            format!("No ConceptMap is available to translate from '{from}' to '{to}'")
        }
        (Some(from), None) => format!("No ConceptMap is available to translate from '{from}'"),
        (None, Some(to)) => format!("No ConceptMap is available to translate to '{to}'"),
        (None, None) => String::from("No ConceptMap is available"),
    }
}

/// Why the request has no match, in one sentence.
///
/// `scope` is the last scope the request names, and `dropped` the first that
/// left matches out, with their codes.
///
/// # Errors
///
/// Returns [`OperationError`] when a provider cannot be read.
pub(super) fn message(
    sources: &Sources<'_>,
    input: &TranslateInput,
    subjects: &[Subject],
    consulted: &Consulted,
    scope: Option<&Scope>,
    dropped: Option<&(&Scope, Vec<String>)>,
) -> Result<String, OperationError> {
    let target_system = input.target_system.as_deref();
    let reverse = input.reverse.unwrap_or(false);
    let subject = subjects.first();
    Ok(
        if let Some(subject) = subject
            && !consulted.out_of_scope.is_empty()
        {
            out_of_scope_message(subject, &consulted.out_of_scope)
        } else if let (Some(subject), Some((scope, codes))) = (subject, dropped) {
            scope.left_out_message(subject, codes, reverse)
        } else if let (Some(subject), Some(scope)) = (subject, scope)
            && !consulted.mapped
        {
            scope.no_map_message(sources, subject, reverse)
        } else if let Some(reason) = untranslated(&consulted.implicit, subject)? {
            reason
        } else if consulted.mapped {
            no_translation_message(subject, target_system, reverse)
        } else if let (Some(subject), false) = (subject, reverse)
            && let Some(reason) = unmapped(sources, subject)?
        {
            reason
        } else {
            no_map_message(subject, target_system, reverse)
        },
    )
}

/// What the code system of `subject` says about why no map holds it.
///
/// # Errors
///
/// Returns [`OperationError`] when a provider cannot be read.
fn unmapped(sources: &Sources<'_>, subject: &Subject) -> Result<Option<String>, OperationError> {
    for provider in sources.registry.versions(&subject.system) {
        if let Some(reason) = provider.unmapped(&subject.code)? {
            return Ok(Some(reason));
        }
    }
    Ok(None)
}

/// What the code system behind a consulted implicit map says about why the
/// first subject has no translation.
///
/// # Errors
///
/// Returns [`OperationError`] when a provider cannot be read.
fn untranslated(
    implicit: &[ImplicitUse],
    subject: Option<&Subject>,
) -> Result<Option<String>, OperationError> {
    let Some(subject) = subject else {
        return Ok(None);
    };
    for used in implicit {
        if let Some(reason) = used.provider.untranslated(&used.url, &subject.code)? {
            return Ok(Some(reason));
        }
    }
    Ok(None)
}
