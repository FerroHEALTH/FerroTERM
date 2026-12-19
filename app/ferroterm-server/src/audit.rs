// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! What the server records on its audit trail (`ferroterm-audit`): every
//! write through the FHIR API and every reload, whoever asked.
//!
//! No specification governs which requests are events: our own design. A
//! write is a request the SMART guard classifies as one ([`needed`]), whether
//! or not `[auth]` is on; a reload is `POST /reload` or `SIGHUP`.

use ferrohealth_smart::resource::Access;
use ferrohealth_telemetry::request_log::RequestId;
use ferroterm_audit::{Action, Actor, Happened, Kind, Outcome, Source, Target};
use http::{Extensions, Method, StatusCode};

use crate::reload::{ReloadError, Reloaded};
use crate::smart::guard::needed;
use crate::usage_report::FhirVersion;

/// Who `access` names: the subject and the client of a verified credential,
/// or no one.
#[must_use]
pub fn actor(access: Option<&Access>) -> Actor {
    match access {
        Some(Access::Caller(caller)) => Actor {
            subject: Some(caller.subject().to_owned()),
            client_id: caller.client_id().map(str::to_owned),
        },
        Some(Access::Open) | None => Actor::default(),
    }
}

/// The request id the stack gave the request whose `extensions` these are.
fn request_id(extensions: &Extensions) -> Option<String> {
    extensions.get::<RequestId>().map(|id| id.id().to_owned())
}

/// The event of a reload asked for from `source`, by the request whose
/// `extensions` these are when it came over the admin listener.
#[must_use]
pub fn reload(
    outcome: &Result<Reloaded, ReloadError>,
    source: Source,
    extensions: Option<&Extensions>,
) -> Happened {
    let (outcome, status, description) = match outcome {
        Ok(Reloaded { systems, refused }) => (
            Outcome::Success,
            StatusCode::OK,
            format!(
                "the served set was reloaded: {} code system versions served, {} package resources refused",
                systems.len(),
                refused.len()
            ),
        ),
        Err(_) => (
            Outcome::Failed,
            StatusCode::INTERNAL_SERVER_ERROR,
            "the new set does not load; the previous one still answers".to_owned(),
        ),
    };
    Happened {
        kind: Kind::Reload,
        action: Action::Execute,
        outcome,
        status: Some(status.as_u16()),
        description: Some(description),
        actor: actor(extensions.and_then(|extensions| extensions.get::<Access>())),
        source,
        target: Target::default(),
        request_id: extensions.and_then(request_id),
    }
}

/// Who the guard admitted to a write, which it puts on the response for
/// [`crate::request_fields::record`] to take off.
#[derive(Debug, Clone)]
pub struct Admitted(Actor);

impl Admitted {
    /// Who `request` was admitted as, when it is a write under a FHIR base;
    /// its path is the one under the version prefix.
    #[must_use]
    pub fn of(request: &http::Request<axum::body::Body>) -> Option<Self> {
        needed(request.method(), request.uri().path())?;
        Some(Self(actor(request.extensions().get::<Access>())))
    }
}

/// A write under way: its event, waiting for the answer.
#[derive(Debug)]
pub struct Writing(Happened);

impl Writing {
    /// The write `request` is, or `None` when it writes nothing; its path is
    /// the whole one, under a version prefix.
    ///
    /// Boxed, so the future of a read holds a pointer and not the event.
    #[must_use]
    pub fn of(request: &http::Request<axum::body::Body>) -> Option<Box<Self>> {
        let path = request.uri().path();
        let version = FhirVersion::of_path(path)?;
        let under = path.strip_prefix('/')?.strip_prefix(version.segment())?;
        write(request.method(), under, request.extensions()).map(|event| Box::new(Self(event)))
    }

    /// The event of the write, answered with `status`, by whom the guard
    /// admitted when it put an [`Admitted`] on `response`.
    #[must_use]
    pub fn answered(self, response: &mut http::Response<axum::body::Body>) -> Happened {
        let status = response.status();
        let mut happened = self.0;
        if let Some(Admitted(actor)) = response.extensions_mut().remove::<Admitted>() {
            happened.actor = actor;
        }
        happened.outcome = Outcome::of_status(status);
        happened.status = Some(status.as_u16());
        happened
    }
}

/// The event of the write `method` to `path` under a FHIR base, before its
/// answer, or `None` when the request writes nothing.
fn write(method: &Method, path: &str, extensions: &Extensions) -> Option<Happened> {
    let need = needed(method, path)?;
    let action = match need.interaction {
        "create" => Action::Create,
        "update" => Action::Update,
        "delete" => Action::Delete,
        _ => Action::Execute,
    };
    let id = path
        .trim_matches('/')
        .split('/')
        .nth(1)
        .filter(|_| matches!(action, Action::Update | Action::Delete))
        .map(str::to_owned);
    Some(Happened {
        kind: Kind::Write,
        action,
        outcome: Outcome::Success,
        status: None,
        description: None,
        actor: Actor::default(),
        source: Source::Fhir,
        target: Target {
            resource_type: Some(need.resource.to_owned()),
            id,
            run: None,
        },
        request_id: request_id(extensions),
    })
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use ferroterm_audit::{Action, Kind, Outcome};
    use http::{Method, Request, StatusCode};

    use super::Writing;

    fn writing(method: Method, path: &str) -> Option<Box<Writing>> {
        let request = Request::builder()
            .method(method)
            .uri(format!("/r4b{path}"))
            .body(Body::empty())
            .expect("request");
        Writing::of(&request)
    }

    fn answered(writing: Writing, status: StatusCode) -> ferroterm_audit::Happened {
        let mut response = http::Response::new(Body::empty());
        *response.status_mut() = status;
        writing.answered(&mut response)
    }

    #[test]
    fn a_write_names_its_resource_and_its_answer() {
        let updated = answered(
            *writing(Method::PUT, "/ValueSet/bp").expect("an update is a write"),
            StatusCode::PRECONDITION_FAILED,
        );
        assert_eq!(updated.kind, Kind::Write);
        assert_eq!(updated.action, Action::Update);
        assert_eq!(updated.outcome, Outcome::Refused);
        assert_eq!(updated.status, Some(412));
        assert_eq!(updated.target.resource_type.as_deref(), Some("ValueSet"));
        assert_eq!(updated.target.id.as_deref(), Some("bp"));
        assert_eq!(updated.actor.subject, None, "no credential, no subject");

        let created = answered(
            *writing(Method::POST, "/CodeSystem").expect("a create is a write"),
            StatusCode::CREATED,
        );
        assert_eq!(created.action, Action::Create);
        assert_eq!(created.outcome, Outcome::Success);
        assert_eq!(created.target.id, None);
    }

    #[test]
    fn a_read_and_a_read_operation_are_no_event() {
        assert!(writing(Method::GET, "/ValueSet/bp").is_none());
        assert!(writing(Method::POST, "/CodeSystem/$lookup").is_none());
    }
}
