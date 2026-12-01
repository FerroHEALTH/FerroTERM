// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! What a code system defines of the extensions on an input `Coding`: the
//! verdict on one of its own codings, and the codings an extension is defined
//! for (<https://hl7.org/fhir/R4B/extensibility.html>).

/// What a code system makes of an extension on a `Coding` of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// The system defines no rule for the extension on this code.
    Undefined,
    /// The system defines the extension and the value holds.
    Valid,
    /// The system defines the extension and the value breaks it: the
    /// `Coding` is not valid.
    Invalid {
        /// The message id the system declares for the broken rule.
        message: &'static str,
        /// `issue.details.text`.
        text: String,
    },
}

/// The codings an extension is defined for, as the systems that define it
/// state them: the extension on a `Coding` of any other system is an error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scope {
    /// The extension's short name, for the message.
    pub name: &'static str,
    /// The codings it is defined for, as a message names them.
    pub codings: &'static str,
    /// The message id for the extension on a `Coding` of another system.
    pub message: &'static str,
}
