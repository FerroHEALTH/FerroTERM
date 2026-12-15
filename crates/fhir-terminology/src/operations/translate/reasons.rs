// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! Why a concept map gives no translation: one `error` issue per reason,
//! each naming the map as `{url}|{version}` and the code (tx-ecosystem IG,
//! `requirements.md` at c624672, `$translate`, Choosing the `ConceptMap`).

use super::Subject;
use crate::operations::Issue;
use crate::operations::message_id::MessageId;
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
