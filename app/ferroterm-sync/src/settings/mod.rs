// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The settings an operator changes while the service runs.
//!
//! Seven keys of the configuration tree are runtime data as well:
//! `activation`, `schedule.every`, `schedule.at`, `timezone`, `retention`,
//! `webhook.url` and the subscription of each source, its `systems` and
//! `categories`. A deployment that writes one in its file, a variable or a
//! `--set` fixes it: `GET /settings` names that source and a change to it is
//! refused. A key the deployment leaves at its default takes the value an
//! operator gives through `PATCH /settings`, a JSON Merge Patch (RFC 7396),
//! and keeps it across a restart in `settings.json` beside the state file.
//! A `null` removes the operator's value, so the key falls back to its default.
//!
//! No FHIR specification governs this: our own design.

pub mod answer;
pub mod patch;

use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

use ferrohealth_config::provenance::{Provenance, Source};
use ferrohealth_config::units::Duration;
use ferrohealth_secret::secret_url::SecretUrl;
use ferrohealth_smart::config::endpoint::EndpointSection;
use serde::{Deserialize, Serialize};
use terminology_syndication::model::CategoryTerm;
use terminology_syndication::select::{Subscription, Systems};

use crate::config::{Activation, Config, ConfigError, ScheduleConfig};
use crate::schedule::{Plan, ScheduleError};
use crate::webhook::Webhook;

/// The keys of the settings outside the subscriptions, as the configuration
/// tree and `GET /settings` name them.
const KEYS: [&str; 6] = [
    "activation",
    "schedule.every",
    "schedule.at",
    "timezone",
    "retention",
    "webhook.url",
];

/// Where the value of a setting comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    /// No one set it: the tree's default stands.
    Default,
    /// The configuration file.
    File,
    /// An environment variable.
    Environment,
    /// A `--set key=value` argument.
    Set,
    /// An operator, through `PATCH /settings`.
    Runtime,
}

impl Origin {
    /// Whether the deployment fixes the value, so no operator may change it.
    #[must_use]
    pub const fn fixed(self) -> bool {
        matches!(self, Self::File | Self::Environment | Self::Set)
    }
}

impl From<Source> for Origin {
    fn from(source: Source) -> Self {
        match source {
            Source::Default => Self::Default,
            Source::File => Self::File,
            Source::Environment => Self::Environment,
            Source::Set => Self::Set,
        }
    }
}

/// Which source of the deployment fixed each key, and which it left free.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Origins {
    deployment: BTreeMap<String, Origin>,
}

impl Origins {
    /// The origins `provenance` records for the runtime keys, the
    /// subscription keys of the source at position `i` of `sources` read from
    /// `source[i].config`.
    #[must_use]
    pub fn new(provenance: &Provenance, sources: &[&str]) -> Self {
        let mut deployment = BTreeMap::new();
        for key in KEYS {
            deployment.insert(key.to_owned(), Origin::from(provenance.source(key)));
        }
        for (index, name) in sources.iter().enumerate() {
            for leaf in ["systems", "categories"] {
                let source = provenance.source(&format!("source[{index}].config.{leaf}"));
                deployment.insert(subscription_key(name, leaf), Origin::from(source));
            }
        }
        Self { deployment }
    }

    /// Whether the deployment fixes `key`.
    #[must_use]
    pub fn fixed(&self, key: &str) -> bool {
        self.deployment
            .get(key)
            .is_some_and(|origin| origin.fixed())
    }

    /// Where the value of `key` comes from, given the operator's `overridden`.
    fn of(&self, key: &str, overridden: bool) -> Origin {
        match self.deployment.get(key).copied().unwrap_or(Origin::Default) {
            Origin::Default if overridden => Origin::Runtime,
            origin => origin,
        }
    }
}

/// The key `GET /settings` names a subscription leaf of the source `name` by.
fn subscription_key(name: &str, leaf: &str) -> String {
    format!("subscriptions.{name}.{leaf}")
}

/// The subscription an operator gave one source.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct SubscriptionOverride {
    /// The canonical identifiers the source takes; empty takes every system.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub systems: Option<BTreeSet<String>>,
    /// The category terms the source takes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub categories: Option<BTreeSet<String>>,
}

impl SubscriptionOverride {
    /// Whether the operator gave neither leaf.
    fn is_empty(&self) -> bool {
        self.systems.is_none() && self.categories.is_none()
    }
}

/// The values an operator gave, as `settings.json` keeps them.
#[derive(Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Overrides {
    /// `activation`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub activation: Option<Activation>,
    /// `schedule.every`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub every: Option<Duration>,
    /// `schedule.at`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
    /// `timezone`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timezone: Option<String>,
    /// `retention`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retention: Option<usize>,
    /// `webhook.url`, verbatim: it may carry a credential.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub webhook_url: Option<String>,
    /// The subscriptions, by source name.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub subscriptions: BTreeMap<String, SubscriptionOverride>,
}

impl fmt::Debug for Overrides {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Overrides")
            .field("activation", &self.activation)
            .field("every", &self.every)
            .field("at", &self.at)
            .field("timezone", &self.timezone)
            .field("retention", &self.retention)
            .field("webhook_url", &self.webhook_url.as_ref().map(|_| "***"))
            .field("subscriptions", &self.subscriptions)
            .finish()
    }
}

/// Settings the service cannot run under.
#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    /// The schedule does not read.
    #[error("the schedule does not read")]
    Schedule(#[source] ScheduleError),
    /// The webhook URL is outside the transport rule or no URL.
    #[error("the webhook URL is refused")]
    WebhookUrl(#[source] Box<ConfigError>),
    /// The webhook cannot be built from its table.
    #[error("the webhook cannot be built")]
    Webhook(#[source] Box<ferrohealth_smart::client::outbound::OutboundError>),
    /// Two sources carry one name, so a subscription would be ambiguous.
    #[error("two sources are named `{name}`")]
    DuplicateSource {
        /// The name.
        name: String,
    },
}

/// The settings in force, which a run reads when it starts.
#[derive(Debug, Clone)]
pub struct Live {
    /// How a staged release reaches the served set.
    pub activation: Activation,
    /// When a run starts by itself.
    pub schedule: ScheduleConfig,
    /// The zone a daily schedule is read in.
    pub timezone: String,
    /// The schedule read.
    pub plan: Plan,
    /// How many releases per code system the index root keeps.
    pub retention: usize,
    /// Where one summary per run is posted.
    pub webhook: Option<Webhook>,
    /// The webhook's URL, verbatim.
    pub webhook_url: Option<SecretUrl>,
    /// The subscription of each source, in the order of the sources.
    pub subscriptions: Vec<Subscription>,
}

/// One source as the settings see it: its name and the subscription its
/// configuration gives it.
#[derive(Debug, Clone, Copy)]
pub struct Configured<'a> {
    /// The source's name.
    pub name: &'a str,
    /// The subscription its configuration gives it.
    pub subscription: &'a Subscription,
}

/// The settings `config` and `overrides` give, the deployment's value for
/// every key it fixes.
///
/// # Errors
///
/// Returns [`SettingsError::Schedule`] when the schedule does not read,
/// [`SettingsError::WebhookUrl`] and [`SettingsError::Webhook`] when the
/// webhook is refused, and [`SettingsError::DuplicateSource`] when two
/// sources share a name.
pub fn resolve(
    config: &Config,
    origins: &Origins,
    overrides: &Overrides,
    sources: &[Configured<'_>],
) -> Result<Live, SettingsError> {
    let mut names = BTreeSet::new();
    for source in sources {
        if !names.insert(source.name) {
            return Err(SettingsError::DuplicateSource {
                name: source.name.to_owned(),
            });
        }
    }
    let pick = |key: &str, overridden: bool| overridden && !origins.fixed(key);
    let activation = match overrides.activation {
        Some(activation) if pick("activation", true) => activation,
        _ => config.activation,
    };
    let schedule = ScheduleConfig {
        every: match overrides.every {
            Some(every) if pick("schedule.every", true) => Some(every),
            _ => config.schedule.every,
        },
        at: match &overrides.at {
            Some(at) if pick("schedule.at", true) => Some(at.clone()),
            _ => config.schedule.at.clone(),
        },
    };
    let timezone = match &overrides.timezone {
        Some(zone) if pick("timezone", true) => zone.clone(),
        _ => config.timezone.clone(),
    };
    let retention = match overrides.retention {
        Some(retention) if pick("retention", true) => retention,
        _ => config.retention,
    };
    let section = match &overrides.webhook_url {
        Some(url) if pick("webhook.url", true) => {
            crate::config::secure_endpoint("webhook.url", url)
                .map_err(|error| SettingsError::WebhookUrl(Box::new(error)))?;
            Some(EndpointSection {
                url: SecretUrl::new(url.clone()),
                ..config.webhook.clone().unwrap_or_default()
            })
        }
        _ => config.webhook.clone(),
    };
    let webhook = section
        .as_ref()
        .map(Webhook::new)
        .transpose()
        .map_err(|error| SettingsError::Webhook(Box::new(error)))?;
    let plan = Plan::parse(&schedule, &timezone).map_err(SettingsError::Schedule)?;
    let subscriptions = sources
        .iter()
        .map(|source| subscription(source, overrides.subscriptions.get(source.name), origins))
        .collect();
    Ok(Live {
        activation,
        schedule,
        timezone,
        plan,
        retention,
        webhook,
        webhook_url: section.map(|section| section.url),
        subscriptions,
    })
}

/// The subscription of `source` under the operator's `given`.
fn subscription(
    source: &Configured<'_>,
    given: Option<&SubscriptionOverride>,
    origins: &Origins,
) -> Subscription {
    let mut out = source.subscription.clone();
    let Some(given) = given else {
        return out;
    };
    if let Some(systems) = &given.systems
        && !origins.fixed(&subscription_key(source.name, "systems"))
    {
        out.systems = if systems.is_empty() {
            Systems::Any
        } else {
            Systems::Listed(systems.clone())
        };
    }
    if let Some(categories) = &given.categories
        && !origins.fixed(&subscription_key(source.name, "categories"))
    {
        out.categories = categories
            .iter()
            .map(|term| CategoryTerm::parse(term))
            .collect();
    }
    out
}

#[cfg(test)]
#[expect(clippy::panic_in_result_fn, reason = "test assertions")]
mod tests {
    use std::collections::BTreeMap;

    use super::answer::Answer;
    use super::patch::{ChangeError, SettingsPatch};
    use super::{Configured, Origin, Origins, Overrides};
    use crate::config::{Activation, Config, ConfigError};
    use terminology_syndication::select::Subscription;

    /// The configuration `file` writes and the origins it gives.
    fn deployment(file: &str) -> Result<(Config, Origins), ConfigError> {
        let (config, provenance) = crate::config::loader()?
            .load_sources::<Config>(Some(file), None, &BTreeMap::new())?
            .into_parts();
        let origins = Origins::new(&provenance, &["nts"]);
        Ok((config, origins))
    }

    fn patch(json: &str) -> SettingsPatch {
        serde_json::from_str(json).expect("a settings patch")
    }

    fn answer(config: &Config, origins: &Origins, overrides: &Overrides) -> Answer {
        let subscription = Subscription::default();
        let sources = [Configured {
            name: "nts",
            subscription: &subscription,
        }];
        let live = super::resolve(config, origins, overrides, &sources).expect("the settings");
        super::answer::of(&live, origins, overrides, &["nts"])
    }

    #[test]
    fn a_key_the_file_sets_is_answered_from_the_file_and_refused_a_change()
    -> Result<(), ConfigError> {
        let (config, origins) = deployment("retention = 4\n")?;
        let read = answer(&config, &origins, &Overrides::default());
        assert_eq!(read.retention, 4);
        assert_eq!(read.sources.get("retention"), Some(&Origin::File));
        assert_eq!(read.sources.get("activation"), Some(&Origin::Default));
        let refused =
            Overrides::default().patched(patch(r#"{"retention": 3}"#), &origins, &["nts"]);
        assert!(
            matches!(&refused, Err(ChangeError::Fixed { key }) if key == "retention"),
            "{refused:?}"
        );
        Ok(())
    }

    #[test]
    fn a_free_key_takes_the_operator_value_and_null_restores_the_default()
    -> Result<(), Box<dyn core::error::Error>> {
        let (config, origins) = deployment("")?;
        let set = Overrides::default().patched(
            patch(r#"{"activation": "manual", "schedule": {"at": "02:00"}}"#),
            &origins,
            &["nts"],
        )?;
        let read = answer(&config, &origins, &set);
        assert_eq!(read.activation, Activation::Manual);
        assert_eq!(read.schedule.at.as_deref(), Some("02:00"));
        assert_eq!(read.sources.get("activation"), Some(&Origin::Runtime));
        let cleared = set.patched(patch(r#"{"activation": null}"#), &origins, &["nts"])?;
        let read = answer(&config, &origins, &cleared);
        assert_eq!(read.activation, Activation::Auto);
        assert_eq!(read.sources.get("activation"), Some(&Origin::Default));
        assert_eq!(read.schedule.at.as_deref(), Some("02:00"), "the rest stays");
        Ok(())
    }

    #[test]
    fn the_webhook_is_answered_by_its_origin_alone() -> Result<(), Box<dyn core::error::Error>> {
        let (config, origins) = deployment("")?;
        let set = Overrides::default().patched(
            patch(
                r#"{"webhook": {"url": "https://user:pw@hooks.example.org:8443/s3cret?token=t"}}"#,
            ),
            &origins,
            &["nts"],
        )?;
        let read = answer(&config, &origins, &set);
        assert_eq!(
            read.webhook.url.as_deref(),
            Some("https://hooks.example.org:8443")
        );
        let rendered = format!("{set:?} {}", serde_json::to_string(&read)?);
        for piece in ["pw", "s3cret", "token"] {
            assert!(!rendered.contains(piece), "{piece} leaks: {rendered}");
        }
        Ok(())
    }

    #[test]
    fn a_subscription_names_a_known_source_and_known_terms() -> Result<(), ConfigError> {
        let (_, origins) = deployment("")?;
        let unknown_source = Overrides::default().patched(
            patch(r#"{"subscriptions": {"mlds": {"systems": []}}}"#),
            &origins,
            &["nts"],
        );
        assert!(matches!(
            unknown_source,
            Err(ChangeError::UnknownSource { .. })
        ));
        let unknown_term = Overrides::default().patched(
            patch(r#"{"subscriptions": {"nts": {"categories": ["SCT_RF2_SOMETHING"]}}}"#),
            &origins,
            &["nts"],
        );
        assert!(matches!(
            unknown_term,
            Err(ChangeError::UnknownCategory { .. })
        ));
        Ok(())
    }

    #[test]
    fn a_patch_member_the_settings_do_not_hold_is_refused() {
        assert!(serde_json::from_str::<SettingsPatch>(r#"{"listen": "0.0.0.0:1"}"#).is_err());
        assert!(serde_json::from_str::<SettingsPatch>(r#"{"sources": {}}"#).is_err());
    }

    #[test]
    fn an_override_the_file_now_fixes_gives_way() -> Result<(), ConfigError> {
        let (config, origins) = deployment("activation = \"manual\"\n")?;
        let mut overrides = Overrides {
            activation: Some(Activation::Auto),
            retention: Some(5),
            ..Overrides::default()
        };
        overrides.prune(&origins, &["nts"]);
        assert_eq!(overrides.activation, None, "the file wins");
        assert_eq!(overrides.retention, Some(5), "a free key keeps its value");
        let read = answer(&config, &origins, &overrides);
        assert_eq!(read.activation, Activation::Manual);
        Ok(())
    }
}
