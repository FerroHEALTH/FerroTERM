// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! `GET /audit` and `GET /audit/event`: the audit trails of the server and
//! of the sync service, and one event.
//!
//! Each service's admin listener answers its own trail (`GET /audit`, the
//! last 1000 events, newest first) with the reader's token
//! (`crate::fhir::sync`). The two reads stand alone: a trail that cannot be
//! read is drawn as that service's failure while the other's events draw.
//! The event's service and id ride in the query string, never in the path.
//! No specification governs these pages: our own design.

use axum::extract::{Extension, Query};
use ferrohealth_session::record::Held;
use laravel::container::Inject;
use laravel::http::Download;
use laravel::inertia::{self, Page, props};
use serde::{Deserialize, Serialize};

use crate::fhir::sync::audit::{Event, Service};
use crate::http::handlers::client;
use crate::http::handlers::sync_runs::json_download;
use crate::state::ConsoleState;
use crate::view::audit::{AuditFilters, merged};
use crate::view::listing::{Ask, Window};
use crate::view::{Failure, Part};

/// A trail that could not be read, by its service.
#[derive(Debug, Serialize)]
struct Unread {
    /// The service.
    service: Service,
    /// Why.
    failure: Failure,
}

/// `GET /audit`: both trails, newest first, searched, filtered and paged by
/// the console.
pub(crate) async fn index(
    state: Inject<ConsoleState>,
    Extension(held): Extension<Held>,
    Query(ask): Query<Ask>,
    Query(filters): Query<AuditFilters>,
) -> Page {
    let fhir = client(&state, &held);
    let (server, sync) = tokio::join!(fhir.audit(Service::Server), fhir.audit(Service::Sync));
    let mut trails = Vec::new();
    let mut unread = Vec::new();
    for (service, read) in [(Service::Server, server), (Service::Sync, sync)] {
        match read {
            Ok(events) => trails.push(events),
            Err(error) => unread.push(Unread {
                service,
                failure: Failure::of(&error),
            }),
        }
    }
    let events: Vec<Event> = merged(trails)
        .into_iter()
        .filter(|event| event.kept(&ask, &filters))
        .collect();
    inertia::render(
        "Audit/Index",
        props! {
            events => Window::of(events, &ask, Event::order),
            unread => unread,
            outcome => &filters.outcome,
            service => &filters.service,
            kind => &filters.kind,
        },
    )
}

/// `?service=&id=`: the event a page names.
#[derive(Debug, Deserialize)]
pub(crate) struct Named {
    /// The service that recorded it.
    service: Service,
    /// Its id.
    id: String,
}

/// `GET /audit/event?service=&id=`: one event, with the document as the
/// service answered it.
pub(crate) async fn show(
    state: Inject<ConsoleState>,
    Extension(held): Extension<Held>,
    Query(named): Query<Named>,
) -> Page {
    let read = client(&state, &held)
        .audit_event(named.service, &named.id)
        .await;
    let (event, json) = match read {
        Ok((event, json)) => (Part::Ready { value: event }, Some(json)),
        Err(error) => (Part::of(Err(error)), None),
    };
    inertia::render(
        "Audit/Event",
        props! {
            event => event,
            json => json,
            id => &named.id,
        },
    )
}

/// `GET /audit/event/record?service=&id=`: one event as the service answered
/// it, as a download.
///
/// # Errors
///
/// A read the service refused goes back with the problem named as `record`.
pub(crate) async fn record(
    state: Inject<ConsoleState>,
    Extension(held): Extension<Held>,
    Query(Named { service, id }): Query<Named>,
) -> laravel::Result<Download> {
    let read = client(&state, &held).audit_event(service, &id).await;
    json_download(&id, read.map(|(_event, json)| json))
}
