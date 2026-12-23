// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The facts about the console itself that every page shares.

use serde::Serialize;

use crate::fhir::error::FhirError;
use crate::fhir::outcome::{IssueLine, Outcome};
use crate::fhir::terminology::SystemCard;

pub(crate) mod audit;
pub(crate) mod code_system;
pub(crate) mod composer;
pub(crate) mod concept;
pub(crate) mod concept_map;
pub(crate) mod history;
pub(crate) mod listing;
pub(crate) mod map_editor;
pub(crate) mod operation;
pub(crate) mod overview;
pub(crate) mod server;
pub(crate) mod settings;
pub(crate) mod sync;
pub(crate) mod usage;
pub(crate) mod value_set;

/// The product the shell names: FerroTERM and the version of this build.
#[derive(Debug, Clone, Copy, Serialize)]
pub(crate) struct Product {
    /// The product's name.
    pub(crate) name: &'static str,
    /// The version this binary was built from.
    pub(crate) version: &'static str,
}

/// This console's product facts.
#[must_use]
pub(crate) const fn product() -> Product {
    Product {
        name: "FerroTERM",
        version: env!("CARGO_PKG_VERSION"),
    }
}

/// One read of a page: what the server answered, or why it did not.
///
/// A page draws each part on its own, so a failed read is that part's
/// failure while the rest of the page draws.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase", tag = "state")]
pub(crate) enum Part<T> {
    /// The server answered.
    Ready {
        /// What it answered, as the page draws it.
        value: T,
    },
    /// The read failed.
    Failed {
        /// Why.
        failure: Failure,
    },
}

impl<T> Part<T> {
    /// The part a read came back as.
    pub(crate) fn of(read: Result<T, FhirError>) -> Self {
        match read {
            Ok(value) => Self::Ready { value },
            Err(error) => Self::Failed {
                failure: Failure::of(&error),
            },
        }
    }
}

/// Why a read of the terminology server failed, as the page shows it: the
/// request, the status and the server's own `OperationOutcome` issues.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Failure {
    /// What went wrong.
    pub(crate) kind: FailureKind,
    /// The request's address, which a reader may open themselves.
    pub(crate) url: String,
    /// The status the server answered, when it answered.
    pub(crate) status: Option<u16>,
    /// The server's `OperationOutcome` issues, in its order.
    pub(crate) issues: Vec<IssueLine>,
    /// The kind of problem the refusal named, when it was an RFC 9457
    /// problem document.
    pub(crate) problem: Option<String>,
}

/// The kinds of failure a page words differently.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum FailureKind {
    /// The server could not be reached.
    Unreachable,
    /// The server refused the request.
    Refused,
    /// The request could not be written.
    Unwritten,
    /// The answer did not parse.
    Undecoded,
}

impl Failure {
    /// The failure `error` describes.
    pub(crate) fn of(error: &FhirError) -> Self {
        let kind = match error {
            FhirError::Transport { .. } => FailureKind::Unreachable,
            FhirError::Refused { .. } | FhirError::Status { .. } => FailureKind::Refused,
            FhirError::Unwritten { .. } => FailureKind::Unwritten,
            FhirError::Decode { .. } => FailureKind::Undecoded,
        };
        Self {
            kind,
            url: error.url().to_owned(),
            status: error.status().map(|status| status.as_u16()),
            issues: error.outcome().map_or_default(Outcome::lines),
            problem: error.problem(),
        }
    }
}

/// One code system the server serves, as the overview lists it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CodeSystemRow {
    /// The system canonical.
    pub(crate) url: String,
    /// The declared content mode.
    pub(crate) content: Option<String>,
    /// The served versions, the default one marked.
    pub(crate) versions: Vec<VersionCell>,
}

/// One served version of a code system.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct VersionCell {
    /// The version identifier.
    pub(crate) code: Option<String>,
    /// Whether an unversioned request resolves to it.
    pub(crate) is_default: bool,
}

impl CodeSystemRow {
    /// The row of one `TerminologyCapabilities.codeSystem`.
    pub(crate) fn of(card: &SystemCard) -> Self {
        Self {
            url: card.url.clone(),
            content: card.content.clone(),
            versions: card
                .versions
                .iter()
                .map(|version| VersionCell {
                    code: version.code.clone(),
                    is_default: version.is_default,
                })
                .collect(),
        }
    }
}
