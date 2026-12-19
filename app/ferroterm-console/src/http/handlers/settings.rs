// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! `GET /settings` and `PUT /settings`: how the deployment syncs and signs
//! people in.
//!
//! The Synchronisation tab reads the sync service's `GET /settings` and
//! changes a value the deployment leaves open with a JSON Merge Patch
//! (RFC 7396); a value the configuration sets stays fixed, and the service
//! refuses a change to it. The Sign-in tab shows the console's own
//! configuration with where each value came from, and no secret. No
//! specification governs this page: our own design.

use axum::extract::{Extension, Query};
use ferrohealth_session::record::Held;
use laravel::container::Inject;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::{Deserialize, Serialize};

use crate::app::STATUS;
use crate::auth::Operator;
use crate::fhir::sync::settings::Activation;
use crate::http::handlers::client;
use crate::http::handlers::sync_runs::{sync_refusal, syncer};
use crate::state::ConsoleState;
use crate::view::Part;
use crate::view::settings::SignIn;

/// The tab a page shows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Tab {
    /// The sync service's runtime settings.
    #[default]
    Sync,
    /// The console's sign-in.
    SignIn,
}

/// `?tab=`: the tab a page shows.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(crate) struct Shown {
    /// The tab, the Synchronisation tab when none is named.
    tab: Tab,
}

/// `GET /settings?tab=`: the tab's settings.
pub(crate) async fn show(
    state: Inject<ConsoleState>,
    Extension(held): Extension<Held>,
    Query(shown): Query<Shown>,
) -> Page {
    let sync = match shown.tab {
        Tab::Sync => Some(Part::of(client(&state, &held).sync_settings().await)),
        Tab::SignIn => None,
    };
    inertia::render(
        "Settings",
        props! {
            tab => shown.tab,
            sync => sync,
            signIn => SignIn::of(state.settings()),
        },
    )
}

/// The values the Synchronisation tab changed. A value left out keeps its
/// value, and a field named in `cleared` loses the operator's value so the
/// default stands again; an empty text arrives as none, so it cannot say so.
#[laravel::input]
#[serde(rename_all = "camelCase")]
#[validate(anyone)]
pub(crate) struct SettingsInput {
    /// Whether a new release is served at once.
    activation: Option<Activation>,
    /// The interval between runs, such as `6h`.
    every: Option<String>,
    /// The local time of a daily run, such as `02:00`.
    at: Option<String>,
    /// The IANA time zone the schedule reads its time in.
    timezone: Option<String>,
    /// The releases kept per code system.
    retention: Option<u32>,
    /// The URL run summaries are posted to.
    webhook: Option<String>,
    /// The fields the operator emptied, a comma list of `every`, `at`,
    /// `timezone` and `webhook`.
    cleared: Option<String>,
}

/// One text member of a merge patch (RFC 7396 section 2).
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(untagged)]
enum Member {
    /// The value to set.
    Set(String),
    /// `null`: the operator's value is removed and the default stands again.
    Removed,
}

/// A JSON Merge Patch of the sync settings: a member that is `None` is left
/// out.
#[derive(Debug, Default, Serialize)]
struct Change {
    /// The activation.
    #[serde(skip_serializing_if = "Option::is_none")]
    activation: Option<Activation>,
    /// The schedule's members.
    #[serde(skip_serializing_if = "Option::is_none")]
    schedule: Option<ScheduleChange>,
    /// The time zone.
    #[serde(skip_serializing_if = "Option::is_none")]
    timezone: Option<Member>,
    /// The retention.
    #[serde(skip_serializing_if = "Option::is_none")]
    retention: Option<u32>,
    /// The webhook's member.
    #[serde(skip_serializing_if = "Option::is_none")]
    webhook: Option<WebhookChange>,
}

/// The schedule's members of a [`Change`].
#[derive(Debug, Default, Serialize)]
struct ScheduleChange {
    /// The interval.
    #[serde(skip_serializing_if = "Option::is_none")]
    every: Option<Member>,
    /// The daily time.
    #[serde(skip_serializing_if = "Option::is_none")]
    at: Option<Member>,
}

/// The webhook's member of a [`Change`].
#[derive(Debug, Serialize)]
struct WebhookChange {
    /// The URL, or `null` to remove the webhook.
    url: Member,
}

/// The fields `cleared` may name.
const CLEARABLE: [&str; 4] = ["every", "at", "timezone", "webhook"];

impl TryFrom<SettingsInput> for Change {
    type Error = String;

    /// The merge patch of `input`, or the name in `cleared` that no field has.
    fn try_from(input: SettingsInput) -> Result<Self, String> {
        let cleared: Vec<&str> = input
            .cleared
            .as_deref()
            .map_or_else(Vec::new, |names| names.split(',').map(str::trim).collect());
        if let Some(unknown) = cleared.iter().find(|name| !CLEARABLE.contains(name)) {
            return Err((*unknown).to_owned());
        }
        let member = |text: Option<String>, name: &str| {
            if cleared.contains(&name) {
                Some(Member::Removed)
            } else {
                text.map(|text| text.trim().to_owned())
                    .filter(|text| !text.is_empty())
                    .map(Member::Set)
            }
        };
        let schedule = ScheduleChange {
            every: member(input.every, "every"),
            at: member(input.at, "at"),
        };
        let scheduled = schedule.every.is_some() || schedule.at.is_some();
        Ok(Self {
            activation: input.activation,
            schedule: scheduled.then_some(schedule),
            timezone: member(input.timezone, "timezone"),
            retention: input.retention,
            webhook: member(input.webhook, "webhook").map(|url| WebhookChange { url }),
        })
    }
}

/// `PUT /settings`: changes the values the operator edited and goes back to
/// the Synchronisation tab.
///
/// # Errors
///
/// A `403` for an operator whose token carries no sync scope; a change the
/// service refuses, a value the deployment fixes among them, goes back with
/// the problem named as `settings`.
pub(crate) async fn update(
    state: Inject<ConsoleState>,
    Extension(held): Extension<Held>,
    Authenticated(operator): Authenticated<Operator>,
    Valid(input): Valid<SettingsInput>,
) -> laravel::Result<Redirect> {
    let fhir = syncer(&state, &held, &operator)?;
    let change = match Change::try_from(input) {
        Ok(change) => change,
        Err(unknown) => invalid!(cleared => unknown),
    };
    let patch = serde_json::to_string(&change)?;
    match fhir.change_sync_settings(patch).await {
        Ok(_) => Ok(Redirect::to("/settings").with(STATUS, "settingsSaved")),
        Err(error) => {
            let said = sync_refusal(&error);
            invalid!(settings => said);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Change, SettingsInput};
    use crate::fhir::sync::settings::Activation;

    fn input() -> SettingsInput {
        SettingsInput {
            activation: None,
            every: None,
            at: None,
            timezone: None,
            retention: None,
            webhook: None,
            cleared: None,
        }
    }

    fn patch(input: SettingsInput) -> String {
        serde_json::to_string(&Change::try_from(input).expect("the names are known"))
            .expect("a change encodes")
    }

    #[test]
    fn a_value_left_out_is_left_out_of_the_patch() {
        assert_eq!("{}", patch(input()));
    }

    #[test]
    fn a_changed_value_is_a_member_of_the_patch() {
        let changed = SettingsInput {
            activation: Some(Activation::Manual),
            at: Some("02:00".to_owned()),
            retention: Some(3),
            ..input()
        };
        assert_eq!(
            r#"{"activation":"manual","schedule":{"at":"02:00"},"retention":3}"#,
            patch(changed)
        );
    }

    #[test]
    fn a_blank_text_is_left_out() {
        let blank = SettingsInput {
            at: Some(" ".to_owned()),
            ..input()
        };
        assert_eq!("{}", patch(blank));
    }

    #[test]
    fn a_cleared_name_no_field_has_is_refused() {
        let unknown = SettingsInput {
            cleared: Some("activation".to_owned()),
            ..input()
        };
        assert_eq!(
            Some("activation".to_owned()),
            Change::try_from(unknown).err()
        );
    }

    #[test]
    fn an_emptied_value_is_null_so_the_default_stands() {
        let emptied = SettingsInput {
            every: Some("6h".to_owned()),
            cleared: Some("every, timezone,webhook".to_owned()),
            ..input()
        };
        assert_eq!(
            r#"{"schedule":{"every":null},"timezone":null,"webhook":{"url":null}}"#,
            patch(emptied)
        );
    }
}
