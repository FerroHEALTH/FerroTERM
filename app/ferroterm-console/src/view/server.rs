// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! What the server page draws of each FHIR root's `CapabilityStatement`.

use serde::Serialize;

use crate::fhir::capability::Capabilities;
use crate::fhir::version::FhirVersion;

/// What one root's `CapabilityStatement` says.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RootFacts {
    /// `CapabilityStatement.fhirVersion`.
    pub(crate) fhir_version: Option<String>,
    /// The software and version the statement names.
    pub(crate) software: Option<String>,
    /// How many operations the root declares.
    pub(crate) operations: usize,
}

impl RootFacts {
    /// The facts of `statement`.
    pub(crate) fn of(statement: &Capabilities) -> Self {
        Self {
            fhir_version: statement.fhir_version.clone(),
            software: statement.software_line(),
            operations: statement.declarations().len(),
        }
    }
}

/// One FHIR root, with the address of its `CapabilityStatement`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RootRow {
    /// The version the root serves.
    pub(crate) version: FhirVersion,
    /// The root's path, `/r4`.
    pub(crate) path: String,
    /// The address of its `CapabilityStatement`.
    pub(crate) metadata: String,
}

impl RootRow {
    /// The row of the root of `version`, whose statement is at `metadata`.
    pub(crate) fn new(version: FhirVersion, metadata: String) -> Self {
        Self {
            version,
            path: format!("/{}", version.segment()),
            metadata,
        }
    }
}
