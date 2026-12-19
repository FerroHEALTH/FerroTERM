// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The sync service's runtime settings, as `GET /settings` answers them and
//! `PATCH /settings` changes them with a JSON Merge Patch (RFC 7396).
//!
//! No specification governs this document: it is FerroTERM's own, and the
//! book's sync chapter describes it.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::fhir::FhirClient;
use crate::fhir::error::FhirError;
use crate::fhir::exchange::{Exchange, Method, SETTINGS, SYNC};
use crate::fhir::sync::{JSON, admin_route, decoded};

/// The media type of a JSON Merge Patch (RFC 7396 section 4).
const MERGE_PATCH: &str = "application/merge-patch+json";

/// Whether a run that brings a release serves it at once.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize, laravel::prelude::Enum,
)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Activation {
    /// A release is served as soon as a run brings it.
    #[default]
    Auto,
    /// A release waits for an operator to activate it.
    Manual,
}

/// Where the value of a setting comes from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Origin {
    /// No one set it: the default stands.
    #[default]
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

/// When runs start.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub(crate) struct Schedule {
    /// The interval between runs, such as `6h`.
    pub(crate) every: Option<String>,
    /// The local time of a daily run, such as `02:00`.
    pub(crate) at: Option<String>,
}

/// The webhook, answered by its scheme, host and port alone.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub(crate) struct Webhook {
    /// The origin of the URL, or none when no webhook is set.
    pub(crate) url: Option<String>,
}

/// What one source takes: the systems, none meaning every one, and the
/// categories.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub(crate) struct Subscription {
    /// The code systems the source takes; empty takes every one.
    pub(crate) systems: Vec<String>,
    /// The release categories the source takes.
    pub(crate) categories: Vec<String>,
}

/// The settings in force and where each one comes from.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub(crate) struct SyncSettings {
    /// Whether a new release is served at once.
    pub(crate) activation: Activation,
    /// When runs start.
    pub(crate) schedule: Schedule,
    /// The IANA time zone the schedule reads its time in.
    pub(crate) timezone: String,
    /// The releases kept per code system.
    pub(crate) retention: u32,
    /// Where run summaries are posted.
    pub(crate) webhook: Webhook,
    /// What each source takes, by source name.
    pub(crate) subscriptions: BTreeMap<String, Subscription>,
    /// Where each setting comes from, by its dotted key.
    pub(crate) sources: BTreeMap<String, Origin>,
}

impl FhirClient {
    /// The sync service's runtime settings.
    ///
    /// # Errors
    ///
    /// The service's refusal, or a transport or decoding failure.
    pub(crate) async fn sync_settings(&self) -> Result<SyncSettings, FhirError> {
        let url = admin_route(SYNC, &[SETTINGS]).render(self.root.as_str());
        Ok(self.admin_json(Method::Get, &url).await?.0)
    }

    /// Changes the sync service's runtime settings by the merge patch
    /// `patch`, and answers the settings the change leaves in force.
    ///
    /// # Errors
    ///
    /// The service's refusal (`setting-fixed`, `settings-invalid`), or a
    /// transport or decoding failure.
    pub(crate) async fn change_sync_settings(
        &self,
        patch: String,
    ) -> Result<SyncSettings, FhirError> {
        let url = admin_route(SYNC, &[SETTINGS]).render(self.root.as_str());
        let exchange =
            Exchange::new(Method::Patch, self.admin_path(&url), JSON).with_body(MERGE_PATCH, patch);
        Ok(decoded(&url, self.admin(exchange, &url).await?)?.0)
    }
}
