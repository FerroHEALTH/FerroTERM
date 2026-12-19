// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! `GET /usage` and `GET /usage/client`: who calls the server, by token
//! client, and one client's calls by operation.
//!
//! Both read the server's admin listener's `GET /usage` with the reader's
//! token (`crate::fhir::sync`), over the window the reader picked. The
//! client rides in the query string, never in the path. No specification
//! governs these pages: our own design.

use axum::extract::{Extension, Query};
use ferrohealth_session::record::Held;
use laravel::container::Inject;
use laravel::inertia::{self, Page, props};

use crate::http::handlers::client;
use crate::state::ConsoleState;
use crate::view::Part;
use crate::view::listing::Ask;
use crate::view::usage::{ClientKey, ClientView, Hours, UsageView, WINDOWS};

/// `GET /usage?hours=&q=&page=&size=`: the requests per client over the
/// window, the clients searched and paged by the console.
pub(crate) async fn index(
    state: Inject<ConsoleState>,
    Extension(held): Extension<Held>,
    Query(hours): Query<Hours>,
    Query(ask): Query<Ask>,
) -> Page {
    let hours = hours.window();
    let usage = client(&state, &held).usage(hours).await;
    inertia::render(
        "Usage/Index",
        props! {
            usage => Part::of(usage.map(|usage| UsageView::of(&usage, &ask))),
            hours => hours,
            windows => WINDOWS,
        },
    )
}

/// `GET /usage/client?id=&kind=&hours=`: one client's requests by operation,
/// or `null` when the window holds none of its requests.
pub(crate) async fn show(
    state: Inject<ConsoleState>,
    Extension(held): Extension<Held>,
    Query(key): Query<ClientKey>,
    Query(hours): Query<Hours>,
) -> Page {
    let hours = hours.window();
    let usage = client(&state, &held).usage(hours).await;
    inertia::render(
        "Usage/Client",
        props! {
            client => Part::of(usage.map(|usage| ClientView::of(&usage, &key))),
            named => &key,
            hours => hours,
            windows => WINDOWS,
        },
    )
}
