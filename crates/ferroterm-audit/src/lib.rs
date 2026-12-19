// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The audit trail of the FerroTERM server and the sync service.
//!
//! Every write, reload and sync run is recorded as one [`Event`]. When
//! `[audit] repository` names an Audit Record Repository, the event is
//! written as the DICOM PS3.15 Annex A.5 audit message of IHE ITI-20 Record
//! Audit Event (ITI TF-2 §3.20), framed as RFC 5424 syslog and sent over RFC
//! 5425 TLS from the store-and-forward spool of `ihe-atna` ([`atna`]). The
//! last [`KEPT`] events stay in memory with their delivery state, for the
//! admin listener's `GET /audit` and `GET /audit/{id}` ([`admin`]).
//!
//! No specification governs the window or what FerroTERM counts as an event:
//! our own design. An event names a resource type and id, a run id or the
//! served set, never a code, a value or a request body.

pub mod admin;
pub mod atna;
pub mod config;

use std::collections::VecDeque;
use std::sync::Arc;

use jiff::Timestamp;
use serde::Serialize;

use crate::atna::{Delivered, Sending};

/// The most events the trail keeps in memory.
pub const KEPT: usize = 1_000;

/// What happened.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// A FHIR `create`, `update` or `delete`, or `$closure`.
    Write,
    /// The served set was read again.
    Reload,
    /// A run of the sync service.
    SyncRun,
    /// A change to the sync service's runtime settings.
    Settings,
}

/// What the event did to its object, as DICOM PS3.15 A.5.1
/// `EventActionCode` names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    /// `C`.
    Create,
    /// `U`.
    Update,
    /// `D`.
    Delete,
    /// `E`.
    Execute,
}

impl Action {
    /// The `EventActionCode`.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Create => "C",
            Self::Update => "U",
            Self::Delete => "D",
            Self::Execute => "E",
        }
    }
}

/// How the event ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    /// It did what was asked.
    Success,
    /// The caller was refused: a `4xx`.
    Refused,
    /// The service failed: a `5xx`, or a run that failed.
    Failed,
}

impl Outcome {
    /// The outcome of an answer with `status`.
    #[must_use]
    pub fn of_status(status: http::StatusCode) -> Self {
        if status.is_server_error() {
            Self::Failed
        } else if status.is_client_error() {
            Self::Refused
        } else {
            Self::Success
        }
    }

    /// The `EventOutcomeIndicator` of DICOM PS3.15 A.5.1: `0` success, `4`
    /// minor failure, `8` serious failure.
    #[must_use]
    pub const fn indicator(self) -> &'static str {
        match self {
            Self::Success => "0",
            Self::Refused => "4",
            Self::Failed => "8",
        }
    }
}

/// Where the event was asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    /// The FHIR API.
    Fhir,
    /// An admin listener.
    Admin,
    /// A signal to the process, such as `SIGHUP`.
    Signal,
    /// The sync service's schedule.
    Schedule,
    /// A command run by hand, such as `run-once`.
    Command,
}

/// Who asked for the event.
#[derive(Clone, Default, PartialEq, Eq, Serialize)]
pub struct Actor {
    /// The `sub` of the credential the gate verified, when there was one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
    /// The `client_id` of that credential.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client_id: Option<String>,
}

impl Actor {
    /// Who `access` names: the subject and the client of a verified
    /// credential, or no one.
    #[must_use]
    pub fn of(access: Option<&ferrohealth_smart::resource::Access>) -> Self {
        match access {
            Some(ferrohealth_smart::resource::Access::Caller(caller)) => Self {
                subject: Some(caller.subject().to_owned()),
                client_id: caller.client_id().map(str::to_owned),
            },
            Some(ferrohealth_smart::resource::Access::Open) | None => Self::default(),
        }
    }
}

impl std::fmt::Debug for Actor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Actor")
            .field("subject", &self.subject.as_ref().map(|_| "***"))
            .field("client_id", &self.client_id)
            .finish()
    }
}

/// What the event concerned.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Target {
    /// The resource type of a write.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resource_type: Option<String>,
    /// The resource id of a write, when the request named one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// The id of a sync run.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub run: Option<String>,
}

impl Target {
    /// The object id the audit message names: `Type/id`, `Type`, or
    /// `run/<id>`.
    fn object_id(&self) -> Option<String> {
        match (&self.resource_type, &self.id, &self.run) {
            (Some(kind), Some(id), _) => Some(format!("{kind}/{id}")),
            (Some(kind), None, _) => Some(kind.clone()),
            (None, _, Some(run)) => Some(format!("run/{run}")),
            (None, _, None) => None,
        }
    }
}

/// One event, as the service that saw it describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Happened {
    /// What happened.
    pub kind: Kind,
    /// What it did.
    pub action: Action,
    /// How it ended.
    pub outcome: Outcome,
    /// The HTTP status it was answered with, when one answered.
    pub status: Option<u16>,
    /// Why it ended as it did, in one sentence naming no value.
    pub description: Option<String>,
    /// Who asked.
    pub actor: Actor,
    /// Where it was asked for.
    pub source: Source,
    /// What it concerned.
    pub target: Target,
    /// The request id the service gave the request, when there was one.
    pub request_id: Option<String>,
}

/// Where the audit message of an event is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Delivery {
    /// No repository is configured: the event is kept here alone.
    NotConfigured,
    /// The spool holds it and the forwarder has not delivered it yet.
    Queued,
    /// The repository took it.
    Sent {
        /// When the forwarder delivered it.
        at: String,
    },
    /// The repository refused it, and the spool keeps it in quarantine.
    Quarantined,
    /// The spool did not take it, being full or unwritable.
    Unsent,
}

/// One recorded event, as `GET /audit` answers it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Event {
    /// The event id, a version 7 UUID.
    pub id: String,
    /// When it was recorded.
    pub recorded: String,
    /// The service that recorded it: `ferroterm` or `ferroterm-sync`.
    pub service: &'static str,
    /// What happened.
    pub kind: Kind,
    /// What it did.
    pub action: Action,
    /// How it ended.
    pub outcome: Outcome,
    /// The HTTP status it was answered with.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<u16>,
    /// Why it ended as it did.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Who asked.
    pub actor: Actor,
    /// Where it was asked for.
    pub source: Source,
    /// What it concerned.
    pub target: Target,
    /// The request id.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub request_id: Option<String>,
    /// Where its audit message is.
    pub delivery: Delivery,
}

/// One kept event and the place of its message in the spool.
#[derive(Debug, Clone)]
struct Kept {
    /// The event, its delivery as of the record.
    event: Event,
    /// The order the spool took its message in, when it took it.
    ordinal: Option<u64>,
}

/// The audit trail of one service.
#[derive(Debug)]
pub struct Trail {
    /// The service that records.
    service: &'static str,
    /// The sender, when a repository is configured.
    sending: Option<Sending>,
    /// The kept events, oldest first, and the messages spooled so far.
    kept: tokio::sync::Mutex<(VecDeque<Kept>, u64)>,
}

impl Trail {
    /// A trail of `service` that keeps its events in memory alone.
    #[must_use]
    pub fn in_memory(service: &'static str) -> Arc<Self> {
        Arc::new(Self {
            service,
            sending: None,
            kept: tokio::sync::Mutex::default(),
        })
    }

    /// A trail of `service` that sends every event through `sending`.
    #[must_use]
    pub fn sending(service: &'static str, sending: Sending) -> Arc<Self> {
        Arc::new(Self {
            service,
            sending: Some(sending),
            kept: tokio::sync::Mutex::default(),
        })
    }

    /// The trail `section` configures for `service`: sending to its
    /// repository when it names one, in memory alone when not.
    ///
    /// # Errors
    ///
    /// Returns [`atna::StartError`] when the sender cannot start.
    pub fn start(
        section: &config::AuditSection,
        service: &'static str,
    ) -> Result<Arc<Self>, atna::StartError> {
        Ok(match Sending::start(section, service)? {
            Some(sending) => Self::sending(service, sending),
            None => Self::in_memory(service),
        })
    }

    /// Records `happened` now, spooling its message for the repository when
    /// one is configured, and returns its id.
    pub async fn record(&self, happened: Happened) -> String {
        let at = Timestamp::now();
        let mut event = Event {
            id: uuid::Uuid::now_v7().to_string(),
            recorded: at.to_string(),
            service: self.service,
            kind: happened.kind,
            action: happened.action,
            outcome: happened.outcome,
            status: happened.status,
            description: happened.description,
            actor: happened.actor,
            source: happened.source,
            target: happened.target,
            request_id: happened.request_id,
            delivery: Delivery::NotConfigured,
        };
        let mut kept = self.kept.lock().await;
        let ordinal = match &self.sending {
            None => None,
            Some(sending) => match sending.spool(at, &event).await {
                Ok(()) => {
                    event.delivery = Delivery::Queued;
                    let ordinal = kept.1;
                    kept.1 = kept.1.saturating_add(1);
                    Some(ordinal)
                }
                Err(error) => {
                    tracing::error!(
                        target: "ferroterm_audit",
                        error = %error,
                        kind = ?event.kind,
                        "an audit event was not spooled"
                    );
                    event.delivery = Delivery::Unsent;
                    None
                }
            },
        };
        let id = event.id.clone();
        if kept.0.len() == KEPT {
            kept.0.pop_front();
        }
        kept.0.push_back(Kept { event, ordinal });
        id
    }

    /// The kept events, newest first, each with its delivery as of now.
    pub async fn events(&self) -> Vec<Event> {
        let kept = self.kept.lock().await;
        kept.0.iter().rev().map(|one| self.now(one)).collect()
    }

    /// The kept event `id`, with its delivery as of now.
    pub async fn event(&self, id: &str) -> Option<Event> {
        let kept = self.kept.lock().await;
        kept.0
            .iter()
            .find(|one| one.event.id == id)
            .map(|one| self.now(one))
    }

    /// `kept` with the delivery the forwarder has reached since.
    fn now(&self, kept: &Kept) -> Event {
        let mut event = kept.event.clone();
        if let (Some(sending), Some(ordinal)) = (&self.sending, kept.ordinal) {
            event.delivery = match sending.delivered(ordinal) {
                Delivered::Waiting => Delivery::Queued,
                Delivered::Sent(at) => Delivery::Sent { at: at.to_string() },
                Delivered::Quarantined => Delivery::Quarantined,
            };
        }
        event
    }

    /// Asks the forwarder, when there is one, to stop after the message it is
    /// writing; a message not yet written stays in the spool.
    pub fn stop(&self) {
        if let Some(sending) = &self.sending {
            sending.stop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Action, Actor, Delivery, Happened, KEPT, Kind, Outcome, Source, Target, Trail};

    fn write(id: &str) -> Happened {
        Happened {
            kind: Kind::Write,
            action: Action::Update,
            outcome: Outcome::Success,
            status: Some(200),
            description: None,
            actor: Actor {
                subject: Some("user-1".to_owned()),
                client_id: Some("console".to_owned()),
            },
            source: Source::Fhir,
            target: Target {
                resource_type: Some("ValueSet".to_owned()),
                id: Some(id.to_owned()),
                run: None,
            },
            request_id: None,
        }
    }

    #[tokio::test]
    async fn a_trail_in_memory_keeps_the_newest_events_first() {
        let trail = Trail::in_memory("ferroterm");
        let first = trail.record(write("a")).await;
        let second = trail.record(write("b")).await;
        let events = trail.events().await;
        assert_eq!(events.len(), 2);
        assert_eq!(
            events.first().map(|event| event.id.as_str()),
            Some(second.as_str())
        );
        let one = trail.event(&first).await.expect("kept");
        assert_eq!(one.delivery, Delivery::NotConfigured);
        assert_eq!(one.target.id.as_deref(), Some("a"));
        assert!(trail.event("no-such-event").await.is_none());
    }

    #[tokio::test]
    async fn the_trail_keeps_at_most_its_bound() {
        let trail = Trail::in_memory("ferroterm");
        let first = trail.record(write("first")).await;
        for _ in 0..KEPT {
            trail.record(write("more")).await;
        }
        assert_eq!(trail.events().await.len(), KEPT);
        assert!(trail.event(&first).await.is_none(), "the oldest is dropped");
    }

    #[test]
    fn a_debug_rendering_hides_the_subject() {
        let actor = Actor {
            subject: Some("user-who-is-hidden".to_owned()),
            client_id: None,
        };
        assert!(!format!("{actor:?}").contains("user-who-is-hidden"));
    }

    #[test]
    fn a_status_decides_the_outcome() {
        assert_eq!(
            Outcome::of_status(http::StatusCode::CREATED),
            Outcome::Success
        );
        assert_eq!(
            Outcome::of_status(http::StatusCode::PRECONDITION_FAILED),
            Outcome::Refused
        );
        assert_eq!(
            Outcome::of_status(http::StatusCode::BAD_GATEWAY),
            Outcome::Failed
        );
    }
}
