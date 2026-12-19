// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! `GET /audit` and `GET /audit/{id}`, which a service's admin listener
//! mounts behind its admin scope.
//!
//! No specification governs the read: our own design.

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::response::{IntoResponse, Response};
use http::StatusCode;
use serde::Serialize;

use crate::{Event, Trail};

/// The answer of `GET /audit`.
#[derive(Debug, Serialize)]
struct Listed {
    /// The kept events, newest first.
    events: Vec<Event>,
}

/// `GET /audit`: the kept events, newest first, each with its delivery.
pub async fn list(State(trail): State<Arc<Trail>>) -> Response {
    let events = trail.events().await;
    (StatusCode::OK, axum::Json(Listed { events })).into_response()
}

/// `GET /audit/{id}`: one kept event, or a `404` problem.
pub async fn one(State(trail): State<Arc<Trail>>, Path(id): Path<String>) -> Response {
    match trail.event(&id).await {
        Some(event) => (StatusCode::OK, axum::Json(event)).into_response(),
        None => ferroterm_problem::blank(
            StatusCode::NOT_FOUND,
            "the trail keeps no event with this id; it keeps the last 1000",
        ),
    }
}

/// `GET /audit` and `GET /audit/{id}` over `trail`, for a service to merge
/// into its admin routes.
#[must_use = "the router is the part of the admin application that reads the trail"]
pub fn router(trail: Arc<Trail>) -> axum::Router {
    axum::Router::new()
        .route("/audit", axum::routing::get(list))
        .route("/audit/{id}", axum::routing::get(one))
        .with_state(trail)
}
