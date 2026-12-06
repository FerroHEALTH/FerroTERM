// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! A value set that names codes its code systems lack, reported beside the
//! validation it still answers.

use super::message::message_of;
use super::{Issue, Validation};
use crate::compose::audit::invalid_codes;
use crate::operations::OperationError;
use crate::operations::message_id::MessageId;
use crate::operations::sources::Sources;
use crate::valueset::model::ValueSetModel;
use crate::versioned::Versioned;

/// The codes `model` names that its code systems lack.
///
/// # Errors
///
/// Returns the provider's failure to read a code.
pub(super) fn codes(
    sources: &Sources<'_>,
    model: &ValueSetModel,
) -> Result<Vec<String>, OperationError> {
    Ok(invalid_codes(sources.registry, &model.compose)?)
}

/// `validation` with the issue that its value set is invalid for validation,
/// when `invalid` names codes: an error beside a code the value set does not
/// hold, a warning beside one it does.
///
/// `result` says whether the code supplied is valid in the value set
/// (<https://hl7.org/fhir/R5/valueset-operation-validate-code.html>), so a
/// member stays valid and only learns that the value set is defective.
// NOTE: the ecosystem's `simple-validate-enum-invalid` and `-isa-invalid` cases answer a
// validation against such a value set and add this error to the usual ones (test cases 1.12.0).
pub(super) fn noted(
    mut validation: Validation,
    model: &ValueSetModel,
    invalid: &[String],
) -> Validation {
    if invalid.is_empty() {
        return validation;
    }
    validation.issues.push(Issue {
        severity: if validation.result { "warning" } else { "error" },
        code: "invalid",
        kind: "vs-invalid",
        message: Some(MessageId::Declared("VALUESET_INVALID_FOR_VALIDATION")),
        text: format!(
            "The value set '{}' is not valid for validation: it names the code(s) {}, which its code system does not have",
            model.canonical(),
            invalid.iter().map(|code| format!("'{code}'")).collect::<Vec<_>>().join(", ")
        ),
        expression: None,
    });
    validation.message = message_of(&validation.issues);
    validation
}
