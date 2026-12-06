// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! How a code system stands as a resource, and how binding a concept's
//! display is.

/// The standing of a code system as a resource: its publication status and
/// the terminology ecosystem's notes on referencing it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Standing {
    /// `CodeSystem.status` (`draft`, `active`, `retired`, `unknown`).
    pub status: String,
    /// `CodeSystem.experimental`.
    pub experimental: bool,
    /// The `structuredefinition-standards-status` extension's code, when set.
    pub standards_status: Option<String>,
}

impl Default for Standing {
    fn default() -> Self {
        Self {
            status: String::from("active"),
            experimental: false,
            standards_status: None,
        }
    }
}

/// How binding a concept's display is when a client asserts another.
///
/// The terminology ecosystem sets the three readings for the codes of a
/// reserved code space (<https://hl7.org/fhir/uv/tx-ecosystem/requirements.html>,
/// `CodeSystem` supplements).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum DisplayStanding {
    /// The system defines the display: another one is an error.
    #[default]
    Defined,
    /// A supplement that is not global gives the display, "but not the only
    /// correct one": another one is a warning.
    Suggested,
    /// The default display of a reserved code space, "a placeholder: another
    /// display is not an error or a warning".
    Placeholder,
    /// A grammar generates the display (an ICF qualified code): an
    /// extension-codes supplement's display for the code replaces it, "but the
    /// display the grammar generates stays a valid display".
    Generated,
    /// The concept has no display of its own
    /// (<https://hl7.org/fhir/R5/codesystem-definitions.html#CodeSystem.concept.display>
    /// is `0..1`), so only its designations can stand in for one.
    Absent,
}
