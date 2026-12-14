// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The answer for a code its system has and the value set does not hold, and
//! the scope a code a referenced value set admitted is judged in.

use std::sync::Arc;

use super::super::{Issue, OperationError};
use super::refusal::{caused_by_undecided, outside_value_set};
use super::{Context, DisplayCheck, Policy, Subject, Target, Validation, message_of};
use crate::language;
use crate::provider::CodeSystemProvider;

/// The failed validation of a code its system has and the value set does
/// not hold, or of whose membership `undecided` includes could not say.
///
/// # Errors
///
/// Returns [`OperationError`] when the provider fails.
pub(super) fn not_contained(
    context: &Context<'_>,
    subject: &Subject<'_>,
    target: Target,
    located: &crate::provider::Located,
    display: Option<&str>,
    undecided: &[String],
) -> Result<Validation, OperationError> {
    let provider = &target.provider;
    let system = provider.identity().url.clone();
    let version = provider.identity().version.clone();
    let mut validation = outside_value_set(
        context,
        &system,
        version,
        located,
        display,
        subject,
        &provider.status(located.concept)?,
    );
    validation.issues.extend(outside_display(
        provider,
        context.policy,
        &system,
        located,
        subject,
    )?);
    let mut validation = caused_by_undecided(
        validation,
        context.sources.registry,
        &system,
        subject.expression,
        undecided,
    );
    validation.issues.splice(0..0, target.issues);
    validation.message = message_of(&validation.issues);
    validation.unknown_systems.extend(target.unknown_systems);
    Ok(validation)
}

/// The display a code is judged by, `display` unless a referenced value set
/// admitted it: then `target` judges it by its system with the supplements
/// that value set asked for.
// NOTE: tx-ecosystem IG CHANGELOG at c624672: the supplement an imported value set asks for applies to
// the code reached only through that import (`supplement-scope-validate-parent-child-supp`).
pub(super) fn in_scope(
    context: &Context<'_>,
    item: &crate::compose::Item,
    located: &crate::provider::Located,
    subject: &Subject<'_>,
    target: &mut Target,
    display: Option<String>,
) -> Result<Option<String>, OperationError> {
    if item.supplements.is_empty() {
        return Ok(display);
    }
    let registry = context
        .sources
        .registry
        .with_supplements(&item.supplements)?;
    let provider = registry
        .resolve(&item.system, Some(&item.version))?
        .provider;
    let display = provider.spelled_display(
        located.concept,
        subject.code,
        language::for_provider(provider.as_ref(), context.policy.language).as_deref(),
    )?;
    target.provider = provider;
    Ok(display)
}

/// The display issue of a coding the value set does not hold, when its display
/// is wrong and the request asks for displays to be checked.
///
/// # Errors
///
/// Returns [`ProviderError`](crate::provider::error::ProviderError) when the provider fails.
fn outside_display(
    provider: &Arc<dyn CodeSystemProvider>,
    policy: &Policy<'_>,
    system: &str,
    located: &crate::provider::Located,
    subject: &Subject<'_>,
) -> Result<Option<Issue>, crate::provider::error::ProviderError> {
    // NOTE: requirements.md at 9c2bbce, `$validate-code (ValueSet)`: every error and
    // warning is itemised, and only `valueset-membership-only` leaves the display unchecked.
    let Some(given) = subject.display else {
        return Ok(None);
    };
    if policy.display == DisplayCheck::Skipped {
        return Ok(None);
    }
    super::super::display::judge(
        provider,
        located.concept,
        super::super::display::Asserted {
            system,
            code: &located.code,
            sent: subject.code,
            given,
            requested: policy.language,
            lenient: policy.display == DisplayCheck::Lenient,
        },
        super::super::at(subject.expression, "display"),
    )
}
