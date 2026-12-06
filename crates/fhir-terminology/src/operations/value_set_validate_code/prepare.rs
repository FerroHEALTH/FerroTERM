// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The value set a validation runs against, at its negotiated version.

use std::sync::Arc;

use super::{OperationError, ValueSetValidateInput};
use crate::compose::negotiation::Negotiation;
use crate::operations::sources::Sources;
use crate::valueset::model::ValueSetModel;

/// The value set at its negotiated version with its systems pinned, and the
/// negotiation itself, for the subjects and the imports.
pub(super) fn prepare(
    sources: &Sources<'_>,
    input: &ValueSetValidateInput,
) -> Result<(Arc<ValueSetModel>, Negotiation), OperationError> {
    let negotiation = Negotiation::new(
        &input.default_system_version,
        &input.check_system_version,
        &input.force_system_version,
        &input.default_valueset_version,
        &input.check_valueset_version,
        &input.force_valueset_version,
    );
    let model = sources.value_set(
        &negotiation,
        input.inline_value_set.clone(),
        input.url.as_deref(),
        input.value_set_version.as_deref(),
    )?;
    // NOTE: a value set with no compose is defined by the expansion it carries
    // (<https://hl7.org/fhir/R5/valueset-definitions.html#ValueSet.expansion>), so
    // its codes are the compose a membership question is answered from.
    let model = match (&model.expansion, model.compose.include.is_empty()) {
        (Some(stored), true) => {
            super::super::expand::stored::check_membership(
                &model,
                stored,
                input.active_only,
                super::super::expand::stored::Rules {
                    force: &input.force_system_version,
                    check: &input.check_system_version,
                    default: &input.default_system_version,
                },
            )?;
            Arc::new(ValueSetModel {
                compose: super::super::expand::stored::compose_of(stored),
                ..(*model).clone()
            })
        }
        _ => model,
    };
    let negotiation = negotiation.with_include_versions(&model.compose);
    let model = Arc::new(ValueSetModel {
        compose: negotiation.pin_lenient(&model.compose),
        ..(*model).clone()
    });
    Ok((model, negotiation))
}
