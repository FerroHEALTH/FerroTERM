// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The audit message of an [`Event`] and its way to the Audit Record
//! Repository: IHE ITI-20 Record Audit Event (ITI TF-2 §3.20) over the spool
//! and the forwarder of `ihe-atna`.
//!
//! A write is the `rest` event of the `RESTful` ATNA mapping (ITI TF-2
//! §3.20.4.2.2.1) with its FHIR interaction as the event type; a reload is
//! DICOM `110100` Application Activity and a sync run `110107` Import (DICOM
//! PS3.16 CID 400). The trail wraps the spool in [`Tracked`], so it learns
//! the order each message was delivered or quarantined in.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use ferrohealth_server::revocation::Clearing;
use ferrohealth_server::tls_client::TlsClient;
use ihe_atna::atna::codes::{
    DCM, EVENT_APPLICATION_ACTIVITY, EVENT_IMPORT, EVENT_SECURITY_ALERT, RFC_3881,
    ROLE_APPLICATION, SOURCE_APPLICATION_SERVER,
};
use ihe_atna::atna::forwarder::{Forwarder, Outbox, OutboxError};
use ihe_atna::atna::message::{
    ActiveParticipant, AuditMessage, AuditSource, CodedValue, EventIdentification,
    ParticipantObject, SourceType,
};
use ihe_atna::atna::repository::{Repository, RepositoryError, Timeouts};
use ihe_atna::atna::spool::{Bounds, Depth, Spool, SpoolError, Stored};
use ihe_atna::atna::syslog::{HeaderError, Sender, TLS_PORT};
use jiff::Timestamp;
use secrecy::SecretString;

use crate::config::AuditSection;
use crate::{Action, Event, KEPT, Kind};

/// The bounds of the spool: what an outage of a day of writes and runs
/// leaves, with room to spare.
const BOUNDS: Bounds = Bounds {
    max_messages: 10_000,
    max_bytes: 64 * 1024 * 1024,
    write_timeout: Duration::from_secs(5),
};

/// The timeouts of one connection to the repository.
const TIMEOUTS: Timeouts = Timeouts {
    connect: Duration::from_secs(5),
    send: Duration::from_secs(10),
};

/// The longest wait between two attempts to reach the repository.
const RETRY_MAX: Duration = Duration::from_secs(60);

/// The code system of the `RESTful` ATNA event type.
const AUDIT_EVENT_TYPE: &str = "http://terminology.hl7.org/CodeSystem/audit-event-type";

/// The code system of a FHIR interaction.
const RESTFUL_INTERACTION: &str = "http://hl7.org/fhir/restful-interaction";

/// Why the trail could not start sending.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum StartError {
    /// `[audit] repository` is not a `tls://` or `tcp://` URL.
    #[error("audit.repository is not a tls:// or tcp:// URL with a host")]
    Address(#[source] Option<url::ParseError>),
    /// The repository address was refused.
    #[error("audit.repository is refused")]
    Repository(#[source] RepositoryError),
    /// `[audit.tls]` does not read.
    #[error("audit.tls does not read")]
    Tls(#[source] ferrohealth_server::tls_client::TlsClientError),
    /// The spool does not open.
    #[error("the audit spool does not open")]
    Spool(#[source] SpoolError),
    /// `[audit] source_id` is no syslog `HOSTNAME`.
    #[error("audit.source_id is no syslog HOSTNAME")]
    Source(#[source] HeaderError),
}

/// What became of the message of one ordinal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Delivered {
    /// It is still in the spool.
    Waiting,
    /// The repository took it at this time.
    Sent(Timestamp),
    /// The repository refused it.
    Quarantined,
}

/// The deliveries the forwarder made, in order.
#[derive(Debug, Default)]
struct Ledger {
    /// The messages delivered or quarantined since the spool opened.
    settled: u64,
    /// The messages a previous process left in the spool, settled first.
    left: u64,
    /// What became of the recent ordinals of this process.
    outcomes: BTreeMap<u64, Delivered>,
}

impl Ledger {
    /// Settles the oldest message with `delivered`.
    fn settle(&mut self, delivered: Delivered) {
        let index = self.settled;
        self.settled = self.settled.saturating_add(1);
        let Some(ordinal) = index.checked_sub(self.left) else {
            return;
        };
        self.outcomes.insert(ordinal, delivered);
        while self.outcomes.len() > KEPT {
            self.outcomes.pop_first();
        }
    }
}

/// The spool as the forwarder reads it, telling the ledger of every
/// delivery.
#[derive(Debug, Clone)]
pub struct Tracked {
    /// The spool.
    spool: Spool,
    /// The deliveries.
    ledger: Arc<Mutex<Ledger>>,
}

impl Tracked {
    /// Settles the oldest message with `delivered`.
    fn settle(&self, delivered: Delivered) {
        self.ledger
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .settle(delivered);
    }
}

#[async_trait::async_trait]
impl Outbox for Tracked {
    async fn oldest(&self) -> Result<Option<Stored>, OutboxError> {
        Outbox::oldest(&self.spool).await
    }

    async fn stored(&self) {
        Outbox::stored(&self.spool).await;
    }

    async fn remove(&self, sequence: u64) -> Result<(), OutboxError> {
        Outbox::remove(&self.spool, sequence).await?;
        self.settle(Delivered::Sent(Timestamp::now()));
        Ok(())
    }

    async fn quarantine(&self, sequence: u64) -> Result<(), OutboxError> {
        Outbox::quarantine(&self.spool, sequence).await?;
        self.settle(Delivered::Quarantined);
        Ok(())
    }

    fn depth(&self) -> Depth {
        Outbox::depth(&self.spool)
    }

    fn is_durable(&self) -> bool {
        Outbox::is_durable(&self.spool)
    }

    fn refusals(&self) -> u64 {
        Outbox::refusals(&self.spool)
    }
}

/// The sender of a trail: the spool, the forwarder that drains it and the
/// identity every message carries.
pub struct Sending {
    /// The spool the trail writes to.
    spool: Spool,
    /// The forwarder that drains it.
    forwarder: Arc<Forwarder<Tracked>>,
    /// The deliveries the forwarder made.
    ledger: Arc<Mutex<Ledger>>,
    /// The syslog header fields.
    syslog: Sender,
    /// The `AuditSourceIdentification` of every message.
    source: AuditSource,
    /// The task that keeps the repository cleared for revocation, when
    /// `[audit.tls]` names `trust_roots_file`; dropping it stops it.
    _clearing: Option<Clearing>,
}

impl std::fmt::Debug for Sending {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Sending")
            .field("source", &self.source.id)
            .finish_non_exhaustive()
    }
}

/// How long one revocation clearing of the repository may take.
const CLEAR_WITHIN: Duration = Duration::from_secs(10);

/// The TLS configuration of the repository at `url` from `section`, and the
/// task that keeps the repository cleared for revocation.
///
/// A chain to a root of `trust_roots_file` connects only once a revocation
/// check cleared it, as every outbound table of the family does; a chain to a
/// platform root goes to the platform's verifier.
fn verified(
    url: &url::Url,
    section: &ferrohealth_config::tls::TlsClientSection,
) -> Result<(rustls::ClientConfig, Option<Clearing>), StartError> {
    let client = TlsClient::read("audit.tls", section).map_err(StartError::Tls)?;
    let platform = client.platform_config().map_err(StartError::Tls)?;
    if let Some(roots) = platform.unchecked_roots() {
        tracing::warn!(target: "ferroterm_audit", roots, "audit.tls trusts roots with no revocation check");
    }
    let clearing = match platform.check() {
        Some(check) => {
            // NOTE: no specification governs this: our own design. The check
            // reads the chain the handshake presents, which a TLS syslog
            // listener presents as an HTTPS one does.
            let host = url.host_str().ok_or(StartError::Address(None))?;
            let port = url.port().unwrap_or(TLS_PORT);
            let endpoint = url::Url::parse(&format!("https://{host}:{port}/"))
                .map_err(|error| StartError::Address(Some(error)))?;
            Some(Clearing::spawn(check.clone(), vec![endpoint], CLEAR_WITHIN))
        }
        None => None,
    };
    Ok((platform.into_config(), clearing))
}

impl Sending {
    /// The sender `section` configures for `service`, its forwarder started
    /// on the current runtime, or `None` when `[audit] repository` is unset.
    ///
    /// A `tcp://` repository is reached without encryption, for development;
    /// every other deployment names a `tls://` one (ITI TF-2 §3.20.4.1.2.1.1).
    ///
    /// # Errors
    ///
    /// Returns [`StartError`] for a repository, TLS table, spool or source id
    /// that cannot be used.
    pub fn start(
        section: &AuditSection,
        service: &'static str,
    ) -> Result<Option<Self>, StartError> {
        let Some(address) = section.repository.as_deref() else {
            return Ok(None);
        };
        let url = url::Url::parse(address).map_err(|error| StartError::Address(Some(error)))?;
        let mut clearing = None;
        let repository = match url.scheme() {
            "tls" => {
                let (tls, cleared) = verified(&url, &section.tls)?;
                clearing = cleared;
                Repository::tls(&url, Arc::new(tls), TIMEOUTS)
            }
            "tcp" => {
                tracing::warn!(
                    target: "ferroterm_audit",
                    "audit.repository is tcp://: audit messages travel unencrypted, for development only"
                );
                Repository::unencrypted_for_development(&url, TIMEOUTS)
            }
            _ => return Err(StartError::Address(None)),
        }
        .map_err(StartError::Repository)?;
        let spool = match &section.spool_dir {
            Some(directory) => Spool::open(directory, BOUNDS).map_err(StartError::Spool)?,
            None => Spool::in_memory(BOUNDS),
        };
        let source_id = section.source_id.as_deref().unwrap_or(service);
        let syslog = Sender::new(source_id, service, &std::process::id().to_string())
            .map_err(StartError::Source)?;
        let left = u64::try_from(spool.queued()).unwrap_or(u64::MAX);
        let ledger = Arc::new(Mutex::new(Ledger {
            left,
            ..Ledger::default()
        }));
        let tracked = Tracked {
            spool: spool.clone(),
            ledger: Arc::clone(&ledger),
        };
        let forwarder = Forwarder::syslog_from(tracked, repository, RETRY_MAX);
        tokio::spawn(Arc::clone(&forwarder).run());
        Ok(Some(Self {
            spool,
            forwarder,
            _clearing: clearing,
            ledger,
            syslog,
            source: AuditSource {
                id: source_id.to_owned(),
                enterprise_site: section.enterprise_site.clone(),
                type_codes: vec![SourceType::of(SOURCE_APPLICATION_SERVER)],
            },
        }))
    }

    /// Spools the message of `event`, recorded at `at`.
    pub(crate) async fn spool(&self, at: Timestamp, event: &Event) -> Result<(), Unspooled> {
        let xml = message(event, at, &self.source)
            .to_xml()
            .map_err(Unspooled::Message)?;
        let frame = self.syslog.frame(at, &xml);
        self.spool.push(frame).await.map_err(Unspooled::Spool)
    }

    /// What became of the message of `ordinal`.
    pub(crate) fn delivered(&self, ordinal: u64) -> Delivered {
        let ledger = self.ledger.lock().unwrap_or_else(PoisonError::into_inner);
        ledger
            .outcomes
            .get(&ordinal)
            .copied()
            .unwrap_or(Delivered::Waiting)
    }

    /// Asks the forwarder to stop.
    pub(crate) fn stop(&self) {
        self.forwarder.stop();
    }
}

/// Why the message of an event was not spooled.
#[derive(Debug, thiserror::Error)]
pub(crate) enum Unspooled {
    /// The message did not write.
    #[error("the audit message did not write")]
    Message(#[source] ihe_atna::atna::message::MessageError),
    /// The spool did not take it.
    #[error("the audit spool did not take the message")]
    Spool(#[source] SpoolError),
}

/// The DICOM PS3.15 audit message of `event`, recorded at `at` by `source`.
fn message(event: &Event, at: Timestamp, source: &AuditSource) -> AuditMessage {
    let (event_id, type_codes) = match event.kind {
        Kind::Write => {
            let interaction = match event.action {
                Action::Create => "create",
                Action::Update => "update",
                Action::Delete => "delete",
                Action::Execute => "operation",
            };
            (
                CodedValue::new("rest", AUDIT_EVENT_TYPE, "RESTful Operation"),
                vec![CodedValue::new(
                    interaction,
                    RESTFUL_INTERACTION,
                    interaction,
                )],
            )
        }
        Kind::Reload => (CodedValue::of(EVENT_APPLICATION_ACTIVITY), Vec::new()),
        Kind::SyncRun => (CodedValue::of(EVENT_IMPORT), Vec::new()),
        // NOTE: DICOM PS3.16 CID 403 names 110131 "Software Configuration" a Security Alert type.
        Kind::Settings => (
            CodedValue::of(EVENT_SECURITY_ALERT),
            vec![CodedValue::new("110131", DCM, "Software Configuration")],
        ),
    };
    let requestor = event
        .actor
        .subject
        .clone()
        .or_else(|| event.actor.client_id.clone())
        .unwrap_or_else(|| event.service.to_owned());
    let mut participants = vec![ActiveParticipant {
        user_id: requestor,
        alternative_user_id: event.actor.client_id.clone(),
        user_name: None,
        user_is_requestor: true,
        role_id_codes: Vec::new(),
        access_point: None,
    }];
    if event.actor.subject.is_some() || event.actor.client_id.is_some() {
        participants.push(ActiveParticipant {
            user_id: source.id.clone(),
            alternative_user_id: None,
            user_name: None,
            user_is_requestor: false,
            role_id_codes: vec![CodedValue::of(ROLE_APPLICATION)],
            access_point: None,
        });
    }
    // NOTE: DICOM PS3.15 A.5.1: type 2 is a system object, role 4 a resource and
    // 20 a job; the id is a URI, RFC 3881 id type 12.
    let objects = event
        .target
        .object_id()
        .map(|id| ParticipantObject {
            id: SecretString::from(id),
            type_code: Some("2"),
            type_code_role: Some(if event.kind == Kind::SyncRun {
                "20"
            } else {
                "4"
            }),
            data_life_cycle: None,
            id_type_code: CodedValue::new("12", RFC_3881, "URI"),
            name: None,
            query: None,
            details: Vec::new(),
        })
        .into_iter()
        .collect();
    AuditMessage {
        event: EventIdentification {
            event_id,
            action: event.action.code(),
            date_time: at,
            outcome: event.outcome.indicator(),
            type_codes,
            outcome_description: event.description.clone(),
            purposes_of_use: Vec::new(),
        },
        participants,
        source: source.clone(),
        objects,
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use secrecy::ExposeSecret;
    use tokio::io::AsyncReadExt;

    use super::{AuditSection, Sending, message};
    use crate::{Action, Actor, Delivery, Happened, Kind, Outcome, Source, Target, Trail};

    fn reload() -> Happened {
        Happened {
            kind: Kind::Reload,
            action: Action::Execute,
            outcome: Outcome::Success,
            status: Some(200),
            description: None,
            actor: Actor::default(),
            source: Source::Signal,
            target: Target::default(),
            request_id: None,
        }
    }

    #[test]
    fn a_write_is_the_rest_event_with_its_interaction() {
        let event = crate::Event {
            id: "e".to_owned(),
            recorded: "2026-12-19T08:00:00Z".to_owned(),
            service: "ferroterm",
            kind: Kind::Write,
            action: Action::Delete,
            outcome: Outcome::Refused,
            status: Some(412),
            description: None,
            actor: Actor {
                subject: Some("user-1".to_owned()),
                client_id: Some("console".to_owned()),
            },
            source: Source::Fhir,
            target: Target {
                resource_type: Some("ValueSet".to_owned()),
                id: Some("bp".to_owned()),
                run: None,
            },
            request_id: None,
            delivery: Delivery::NotConfigured,
        };
        let source = ihe_atna::atna::message::AuditSource {
            id: "ferroterm".to_owned(),
            enterprise_site: None,
            type_codes: Vec::new(),
        };
        let xml = message(&event, jiff::Timestamp::UNIX_EPOCH, &source)
            .to_xml()
            .expect("writes");
        let text = String::from_utf8(xml.expose_secret().to_vec()).expect("utf-8");
        assert!(text.contains("csd-code=\"rest\""), "{text}");
        assert!(text.contains("csd-code=\"delete\""), "{text}");
        assert!(text.contains("EventActionCode=\"D\""), "{text}");
        assert!(text.contains("EventOutcomeIndicator=\"4\""), "{text}");
        assert!(text.contains("ValueSet/bp"), "{text}");
    }

    #[tokio::test]
    async fn an_event_is_delivered_to_the_repository_and_its_delivery_read_back() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("binds");
        let address = listener.local_addr().expect("an address");
        let section = AuditSection {
            repository: Some(format!("tcp://{address}")),
            ..AuditSection::default()
        };
        let sending = Sending::start(&section, "ferroterm")
            .expect("starts")
            .expect("a sender");
        let trail = Trail::sending("ferroterm", sending);
        let id = trail.record(reload()).await;
        let (mut socket, _) = listener.accept().await.expect("the forwarder connects");
        let mut received = Vec::new();
        let mut buffer = [0_u8; 4096];
        while !String::from_utf8_lossy(&received).contains("</AuditMessage>") {
            let read = socket.read(&mut buffer).await.expect("reads");
            assert!(read > 0, "the frame ends early");
            received.extend_from_slice(buffer.get(..read).expect("in bounds"));
        }
        let text = String::from_utf8_lossy(&received);
        assert!(text.contains("IHE+RFC-3881"), "{text}");
        assert!(text.contains("csd-code=\"110100\""), "{text}");
        let sent = tokio::time::timeout(Duration::from_secs(10), async {
            loop {
                let event = trail.event(&id).await.expect("kept");
                if matches!(event.delivery, Delivery::Sent { .. }) {
                    return event;
                }
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("the delivery is read back");
        assert!(matches!(sent.delivery, Delivery::Sent { .. }));
        trail.stop();
    }

    #[test]
    fn a_repository_of_another_scheme_is_refused() {
        let section = AuditSection {
            repository: Some("https://arr.example".to_owned()),
            ..AuditSection::default()
        };
        assert!(matches!(
            Sending::start(&section, "ferroterm"),
            Err(super::StartError::Address(None))
        ));
        assert!(matches!(
            Sending::start(&AuditSection::default(), "ferroterm"),
            Ok(None)
        ));
    }
}
