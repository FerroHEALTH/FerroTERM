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

/// The event of the write `method` to `path` under a FHIR base, answered
/// with `status`, or `None` when the request writes nothing.
///
/// `path` is the one under the version prefix; `actor` is who the guard
/// admitted.
#[must_use]
pub fn write(
    method: &Method,
    path: &str,
    status: StatusCode,
    actor: Actor,
    extensions: &Extensions,
) -> Option<Happened> {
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
        outcome: Outcome::of_status(status),
        status: Some(status.as_u16()),
        description: None,
        actor,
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
    use ferroterm_audit::{Action, Actor, Kind, Outcome};
    use http::{Extensions, Method, StatusCode};

    use super::write;

    #[test]
    fn a_write_names_its_resource_and_a_read_is_no_event() {
        let none = Extensions::new();
        let updated = write(
            &Method::PUT,
            "/ValueSet/bp",
            StatusCode::PRECONDITION_FAILED,
            Actor::default(),
            &none,
        )
        .expect("an update is a write");
        assert_eq!(updated.kind, Kind::Write);
        assert_eq!(updated.action, Action::Update);
        assert_eq!(updated.outcome, Outcome::Refused);
        assert_eq!(updated.target.resource_type.as_deref(), Some("ValueSet"));
        assert_eq!(updated.target.id.as_deref(), Some("bp"));
        let created = write(
            &Method::POST,
            "/CodeSystem",
            StatusCode::CREATED,
            Actor::default(),
            &none,
        )
        .expect("a create is a write");
        assert_eq!(created.action, Action::Create);
        assert_eq!(created.target.id, None);
        assert!(
            write(
                &Method::GET,
                "/ValueSet/bp",
                StatusCode::OK,
                Actor::default(),
                &none
            )
            .is_none()
        );
        assert!(
            write(
                &Method::POST,
                "/CodeSystem/$lookup",
                StatusCode::OK,
                Actor::default(),
                &none
            )
            .is_none()
        );
    }
}
