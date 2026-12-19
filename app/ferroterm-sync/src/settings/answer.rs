// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The settings in force as `GET /settings` answers them.

use std::collections::{BTreeMap, BTreeSet};

use ferrohealth_secret::secret_url::SecretUrl;
use serde::Serialize;
use terminology_syndication::select::Systems;

use super::{Live, Origin, Origins, Overrides, subscription_key};
use crate::config::{Activation, ScheduleConfig};

/// The settings in force and the source of each, as `GET /settings` answers
/// them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Answer {
    /// How a staged release reaches the served set.
    pub activation: Activation,
    /// When a run starts by itself.
    pub schedule: ScheduleConfig,
    /// The zone a daily schedule is read in.
    pub timezone: String,
    /// How many releases per code system the index root keeps.
    pub retention: usize,
    /// Where one summary per run is posted.
    pub webhook: WebhookAnswer,
    /// The subscription of each source, by name.
    pub subscriptions: BTreeMap<String, SubscriptionAnswer>,
    /// Where each value comes from, by its dotted key.
    pub sources: BTreeMap<String, Origin>,
}

/// The webhook as `GET /settings` answers it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WebhookAnswer {
    /// The scheme, host and port of the URL alone: its path, query and
    /// credentials may carry a secret.
    pub url: Option<String>,
}

/// One source's subscription as `GET /settings` answers it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SubscriptionAnswer {
    /// The canonical identifiers the source takes; empty takes every system.
    pub systems: BTreeSet<String>,
    /// The category terms the source takes.
    pub categories: BTreeSet<String>,
}

/// The answer of `GET /settings` for `live`, whose sources `names` lists.
#[must_use]
pub fn of(live: &Live, origins: &Origins, overrides: &Overrides, names: &[&str]) -> Answer {
    let mut sources = BTreeMap::new();
    let mut note = |key: &str, overridden: bool| {
        sources.insert(key.to_owned(), origins.of(key, overridden));
    };
    note("activation", overrides.activation.is_some());
    note("schedule.every", overrides.every.is_some());
    note("schedule.at", overrides.at.is_some());
    note("timezone", overrides.timezone.is_some());
    note("retention", overrides.retention.is_some());
    note("webhook.url", overrides.webhook_url.is_some());
    let mut subscriptions = BTreeMap::new();
    for (name, subscription) in names.iter().zip(&live.subscriptions) {
        let given = overrides.subscriptions.get(*name);
        note(
            &subscription_key(name, "systems"),
            given.is_some_and(|given| given.systems.is_some()),
        );
        note(
            &subscription_key(name, "categories"),
            given.is_some_and(|given| given.categories.is_some()),
        );
        subscriptions.insert(
            (*name).to_owned(),
            SubscriptionAnswer {
                systems: match &subscription.systems {
                    Systems::Any => BTreeSet::new(),
                    Systems::Listed(listed) => listed.clone(),
                },
                categories: subscription
                    .categories
                    .iter()
                    .map(|term| term.as_str().to_owned())
                    .collect(),
            },
        );
    }
    Answer {
        activation: live.activation,
        schedule: live.schedule.clone(),
        timezone: live.timezone.clone(),
        retention: live.retention,
        webhook: WebhookAnswer {
            url: live.webhook_url.as_ref().and_then(origin_of),
        },
        subscriptions,
        sources,
    }
}

/// The scheme, host and port of `url`, when it parses.
fn origin_of(url: &SecretUrl) -> Option<String> {
    let parsed = url::Url::parse(url.expose()).ok()?;
    let host = parsed.host_str()?;
    let port = parsed.port().map_or_default(|port| format!(":{port}"));
    Some(format!("{}://{host}{port}", parsed.scheme()))
}
