// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The runtime settings of a running service: reading them and changing
//! them ([`crate::settings`]).

use std::sync::PoisonError;

use super::Service;
use crate::settings::answer::Answer;
use crate::settings::patch::{ChangeError, SettingsPatch};
use crate::settings::{Configured, Live};
use crate::source::ConfiguredSource;

impl Service {
    /// The settings in force, as a run that starts now reads them.
    pub(super) fn live(&self) -> Live {
        self.live
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// The settings in force and the source of each.
    #[must_use]
    pub fn settings(&self) -> Answer {
        let overrides = self
            .overrides
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        crate::settings::answer::of(&self.live(), &self.origins, &overrides, &self.names())
    }

    /// Applies `patch` to the settings an operator changed, keeps the result
    /// in the settings file and puts it in force for the runs that start from
    /// now on; a schedule that changed is planned again at once.
    ///
    /// # Errors
    ///
    /// Returns [`ChangeError::Fixed`] for a key the deployment sets,
    /// [`ChangeError::UnknownSource`] and [`ChangeError::UnknownCategory`]
    /// for a subscription the service cannot take, [`ChangeError::Invalid`]
    /// when the settings it leaves do not read, and
    /// [`ChangeError::Unwritable`] when the settings file could not be
    /// written. Nothing changes on an error.
    pub fn change(&self, patch: SettingsPatch) -> Result<Answer, ChangeError> {
        let names = self.names();
        let mut overrides = self
            .overrides
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let next = overrides.patched(patch, &self.origins, &names)?;
        let live = crate::settings::resolve(
            &self.config,
            &self.origins,
            &next,
            &configured(&self.sources),
        )
        .map_err(ChangeError::Invalid)?;
        crate::state::write_json(&next, &self.config.settings_file())
            .map_err(ChangeError::Unwritable)?;
        for (source, subscription) in self.sources.iter().zip(&live.subscriptions) {
            source.subscribe(subscription.clone());
        }
        let answer = crate::settings::answer::of(&live, &self.origins, &next, &names);
        *self.live.write().unwrap_or_else(PoisonError::into_inner) = live;
        *overrides = next;
        drop(overrides);
        self.changed.notify_waiters();
        tracing::info!("the runtime settings changed");
        Ok(answer)
    }

    /// The names of the sources, in their order.
    fn names(&self) -> Vec<&str> {
        self.sources
            .iter()
            .map(|source| source.source().name())
            .collect()
    }
}

/// The name and the configured subscription of each of `sources`.
pub(super) fn configured(sources: &[ConfiguredSource]) -> Vec<Configured<'_>> {
    sources
        .iter()
        .map(|source| Configured {
            name: source.source().name(),
            subscription: source.configured(),
        })
        .collect()
}
