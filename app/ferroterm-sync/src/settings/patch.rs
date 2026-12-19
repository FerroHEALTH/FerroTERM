// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! A JSON Merge Patch of the settings, and the operator values it leaves.

use std::collections::{BTreeMap, BTreeSet};

use ferrohealth_config::units::Duration;
use ferrohealth_secret::secret_url::SecretUrl;
use serde::{Deserialize, Deserializer};
use terminology_syndication::model::CategoryTerm;

use super::{Origins, Overrides, SettingsError, subscription_key};
use crate::config::Activation;
use crate::state::StateError;

impl Overrides {
    /// Drops every value the deployment now fixes and every subscription of
    /// a source the service no longer reads, naming each in the log.
    pub fn prune(&mut self, origins: &Origins, sources: &[&str]) {
        let mut dropped = Vec::new();
        give_way(&mut self.activation, "activation", origins, &mut dropped);
        give_way(&mut self.every, "schedule.every", origins, &mut dropped);
        give_way(&mut self.at, "schedule.at", origins, &mut dropped);
        give_way(&mut self.timezone, "timezone", origins, &mut dropped);
        give_way(&mut self.retention, "retention", origins, &mut dropped);
        give_way(&mut self.webhook_url, "webhook.url", origins, &mut dropped);
        self.subscriptions.retain(|name, subscription| {
            if !sources.contains(&name.as_str()) {
                dropped.push(format!("subscriptions.{name}"));
                return false;
            }
            let systems = subscription_key(name, "systems");
            give_way(&mut subscription.systems, &systems, origins, &mut dropped);
            let categories = subscription_key(name, "categories");
            give_way(
                &mut subscription.categories,
                &categories,
                origins,
                &mut dropped,
            );
            !subscription.is_empty()
        });
        for key in dropped {
            tracing::warn!(
                key,
                "a runtime setting gives way to the deployment's configuration"
            );
        }
    }

    /// The overrides with `patch` applied, refusing a key the deployment
    /// fixes, a source the service does not read and a category no feed
    /// names.
    ///
    /// # Errors
    ///
    /// Returns [`ChangeError::Fixed`], [`ChangeError::UnknownSource`] or
    /// [`ChangeError::UnknownCategory`].
    pub fn patched(
        &self,
        patch: SettingsPatch,
        origins: &Origins,
        sources: &[&str],
    ) -> Result<Self, ChangeError> {
        let mut next = self.clone();
        leaf(
            "activation",
            patch.activation,
            &mut next.activation,
            origins,
        )?;
        match patch.schedule {
            Patch::Keep => {}
            Patch::Remove => {
                leaf("schedule.every", Patch::Remove, &mut next.every, origins)?;
                leaf("schedule.at", Patch::Remove, &mut next.at, origins)?;
            }
            Patch::Set(schedule) => {
                leaf("schedule.every", schedule.every, &mut next.every, origins)?;
                leaf("schedule.at", schedule.at, &mut next.at, origins)?;
            }
        }
        leaf("timezone", patch.timezone, &mut next.timezone, origins)?;
        leaf("retention", patch.retention, &mut next.retention, origins)?;
        let url = match patch.webhook {
            Patch::Keep => Patch::Keep,
            Patch::Remove => Patch::Remove,
            Patch::Set(webhook) => match webhook.url {
                Patch::Keep => Patch::Keep,
                Patch::Remove => Patch::Remove,
                Patch::Set(url) => Patch::Set(url.expose().to_owned()),
            },
        };
        leaf("webhook.url", url, &mut next.webhook_url, origins)?;
        match patch.subscriptions {
            Patch::Keep => {}
            Patch::Remove => {
                for name in sources {
                    next.subscribe(name, Patch::Remove, origins)?;
                }
            }
            Patch::Set(subscriptions) => {
                for (name, subscription) in subscriptions {
                    if !sources.contains(&name.as_str()) {
                        return Err(ChangeError::UnknownSource { name });
                    }
                    next.subscribe(&name, subscription, origins)?;
                }
            }
        }
        Ok(next)
    }

    /// Applies `patch` to the subscription of the source `name`.
    fn subscribe(
        &mut self,
        name: &str,
        patch: Patch<SubscriptionPatch>,
        origins: &Origins,
    ) -> Result<(), ChangeError> {
        let (systems, categories) = match patch {
            Patch::Keep => return Ok(()),
            Patch::Remove => (Patch::Remove, Patch::Remove),
            Patch::Set(subscription) => (subscription.systems, subscription.categories),
        };
        if let Patch::Set(terms) = &categories
            && let Some(term) = terms
                .iter()
                .find(|term| !CategoryTerm::NAMED.contains(&CategoryTerm::parse(term)))
        {
            return Err(ChangeError::UnknownCategory { term: term.clone() });
        }
        let entry = self.subscriptions.entry(name.to_owned()).or_default();
        leaf(
            &subscription_key(name, "systems"),
            systems,
            &mut entry.systems,
            origins,
        )?;
        leaf(
            &subscription_key(name, "categories"),
            categories,
            &mut entry.categories,
            origins,
        )?;
        if entry.is_empty() {
            self.subscriptions.remove(name);
        }
        Ok(())
    }
}

/// Drops the operator's value `slot` of `key` when the deployment fixes it,
/// noting the key in `dropped`.
fn give_way<T>(slot: &mut Option<T>, key: &str, origins: &Origins, dropped: &mut Vec<String>) {
    if slot.is_some() && origins.fixed(key) {
        *slot = None;
        dropped.push(key.to_owned());
    }
}

/// Applies `patch` to the operator's value `slot` of `key`.
fn leaf<T>(
    key: &str,
    patch: Patch<T>,
    slot: &mut Option<T>,
    origins: &Origins,
) -> Result<(), ChangeError> {
    match patch {
        Patch::Keep => return Ok(()),
        _ if origins.fixed(key) => {
            return Err(ChangeError::Fixed {
                key: key.to_owned(),
            });
        }
        Patch::Remove => *slot = None,
        Patch::Set(value) => *slot = Some(value),
    }
    Ok(())
}

/// One member of a JSON Merge Patch (RFC 7396 §2): absent leaves the value,
/// `null` removes it, anything else sets it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Patch<T> {
    /// The member is absent.
    #[default]
    Keep,
    /// The member is `null`.
    Remove,
    /// The member's value.
    Set(T),
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Patch<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(Option::<T>::deserialize(deserializer)?.map_or(Self::Remove, Self::Set))
    }
}

/// The body of `PATCH /settings`.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SettingsPatch {
    /// `activation`.
    pub activation: Patch<Activation>,
    /// `schedule`.
    pub schedule: Patch<SchedulePatch>,
    /// `timezone`.
    pub timezone: Patch<String>,
    /// `retention`.
    pub retention: Patch<usize>,
    /// `webhook`.
    pub webhook: Patch<WebhookPatch>,
    /// `subscriptions`, by source name.
    pub subscriptions: Patch<BTreeMap<String, Patch<SubscriptionPatch>>>,
}

/// The `schedule` member of a settings patch.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SchedulePatch {
    /// `schedule.every`.
    pub every: Patch<Duration>,
    /// `schedule.at`.
    pub at: Patch<String>,
}

/// The `webhook` member of a settings patch.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WebhookPatch {
    /// `webhook.url`, which may carry a credential.
    pub url: Patch<SecretUrl>,
}

/// One source's member of the `subscriptions` of a settings patch.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SubscriptionPatch {
    /// The canonical identifiers; an empty list takes every system.
    pub systems: Patch<BTreeSet<String>>,
    /// The category terms.
    pub categories: Patch<BTreeSet<String>>,
}

/// A change the service refuses.
#[derive(Debug, thiserror::Error)]
pub enum ChangeError {
    /// The deployment's configuration sets the key.
    #[error("`{key}` is set by the deployment's configuration")]
    Fixed {
        /// The key.
        key: String,
    },
    /// The service reads no source of that name.
    #[error("the service reads no source named `{name}`")]
    UnknownSource {
        /// The name the patch gave.
        name: String,
    },
    /// No feed names that category term.
    #[error("`{term}` is not a category term a feed names")]
    UnknownCategory {
        /// The term the patch gave.
        term: String,
    },
    /// The settings the change leaves do not read.
    #[error("the settings do not read")]
    Invalid(#[source] SettingsError),
    /// The overrides could not be written, so nothing changed.
    #[error("the settings could not be written")]
    Unwritable(#[source] StateError),
}
