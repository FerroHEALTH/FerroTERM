// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The audit trail of the server and of the sync service, as each admin
//! listener answers `GET /audit` (the last 1000 events, newest first) and
//! `GET /audit/{id}`.
//!
//! Every element is optional here, and a closed set a service may grow keeps
//! a value this console predates as `Other`. No specification governs this
//! document: it is FerroTERM's own. The messages a service sends to an
//! Audit Record Repository are IHE ITI-20 Record Audit Events; this is the
//! listener's own reading of them.

use serde::{Deserialize, Serialize};

use crate::fhir::FhirClient;
use crate::fhir::error::FhirError;
use crate::fhir::exchange::{ADMIN, AUDIT, Method, SYNC};

/// The service whose trail a read names.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Service {
    /// The terminology server, `ferroterm`.
    #[default]
    #[serde(rename = "ferroterm")]
    Server,
    /// The sync service, `ferroterm-sync`.
    #[serde(rename = "ferroterm-sync")]
    Sync,
}

impl Service {
    /// The console's path segment for the service's admin listener.
    const fn listener(self) -> &'static str {
        match self {
            Self::Server => ADMIN,
            Self::Sync => SYNC,
        }
    }
}

/// What happened.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Kind {
    /// A write through the FHIR API.
    Write,
    /// A reload of the served set.
    Reload,
    /// A sync run.
    SyncRun,
    /// A change of the sync service's runtime settings.
    Settings,
    /// A kind this console predates.
    #[default]
    #[serde(other)]
    Other,
}

/// What an event did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Action {
    /// A create.
    Create,
    /// An update.
    Update,
    /// A delete.
    Delete,
    /// An operation, a reload or a run.
    Execute,
    /// An action this console predates.
    #[default]
    #[serde(other)]
    Other,
}

/// How an event ended.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Outcome {
    /// It did what it was asked.
    Success,
    /// It was refused, a `4xx` answer.
    Refused,
    /// It failed.
    Failed,
    /// An outcome this console predates.
    #[default]
    #[serde(other)]
    Other,
}

/// Where an event was asked for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Source {
    /// The FHIR API.
    Fhir,
    /// The admin listener.
    Admin,
    /// A signal, `SIGHUP`.
    Signal,
    /// The sync service's schedule.
    Schedule,
    /// A command of the binary.
    Command,
    /// A source this console predates.
    #[default]
    #[serde(other)]
    Other,
}

/// Who asked: the subject and the client of a verified credential.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(
    default,
    rename_all(deserialize = "snake_case", serialize = "camelCase")
)]
pub(crate) struct Actor {
    /// The token's subject.
    pub(crate) subject: Option<String>,
    /// The token's `client_id`.
    pub(crate) client_id: Option<String>,
}

/// What an event concerned.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(
    default,
    rename_all(deserialize = "snake_case", serialize = "camelCase")
)]
pub(crate) struct Target {
    /// The resource type of a write.
    pub(crate) resource_type: Option<String>,
    /// The resource id of a write.
    pub(crate) id: Option<String>,
    /// The run of a sync event.
    pub(crate) run: Option<String>,
}

/// Where the audit message of an event is.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub(crate) enum Delivery {
    /// No repository is configured: the event is kept by the service alone.
    NotConfigured,
    /// The spool holds it, not yet delivered.
    Queued,
    /// The repository took it.
    Sent {
        /// When the forwarder delivered it.
        at: String,
    },
    /// The repository refused it for good.
    Quarantined,
    /// The spool did not take it.
    Unsent,
    /// A state this console predates.
    #[default]
    #[serde(other)]
    Other,
}

/// One recorded event, as the listener answers it and as the trail and an
/// event's page draw it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(
    default,
    rename_all(deserialize = "snake_case", serialize = "camelCase")
)]
pub(crate) struct Event {
    /// The event id.
    pub(crate) id: String,
    /// When it was recorded.
    pub(crate) recorded: String,
    /// The service that recorded it.
    pub(crate) service: Service,
    /// What happened.
    pub(crate) kind: Kind,
    /// What it did.
    pub(crate) action: Action,
    /// How it ended.
    pub(crate) outcome: Outcome,
    /// The HTTP status it was answered with.
    pub(crate) status: Option<u16>,
    /// Why it ended as it did.
    pub(crate) description: Option<String>,
    /// Who asked.
    pub(crate) actor: Actor,
    /// Where it was asked for.
    pub(crate) source: Source,
    /// What it concerned.
    pub(crate) target: Target,
    /// The request id.
    pub(crate) request_id: Option<String>,
    /// Where its audit message is.
    pub(crate) delivery: Delivery,
}

/// The answer of `GET /audit`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
struct Trail {
    /// The kept events, newest first.
    events: Vec<Event>,
}

impl FhirClient {
    /// The events `service` keeps, newest first.
    ///
    /// # Errors
    ///
    /// Returns the [`FhirError`] of a listener that could not be reached,
    /// refused, or answered something that is no audit trail.
    pub(crate) async fn audit(&self, service: Service) -> Result<Vec<Event>, FhirError> {
        let url = self.admin_url(service.listener(), &[AUDIT]);
        let trail: Trail = self.admin_json(Method::Get, &url).await?.0;
        Ok(trail.events)
    }

    /// The event `id` that `service` keeps, with the document as it came.
    ///
    /// # Errors
    ///
    /// Returns the [`FhirError`] of a listener that could not be reached,
    /// refused (`404` for an event it no longer keeps), or answered
    /// something that is no audit event.
    pub(crate) async fn audit_event(
        &self,
        service: Service,
        id: &str,
    ) -> Result<(Event, String), FhirError> {
        let url = self.admin_url(service.listener(), &[AUDIT, id]);
        self.admin_json(Method::Get, &url).await
    }
}
