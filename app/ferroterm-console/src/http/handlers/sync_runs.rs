// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! `GET /sync-runs`, `GET /sync-run?id=` and the writes on them: the runs
//! the sync service performed, one run's record with its steps, its log and
//! its download, and a run now, an activation and the cancel of an import.
//!
//! Every read and write goes to the sync service's admin listener with the
//! reader's token (`crate::fhir::sync`). A write the service refuses goes
//! back to its page with the problem the service named. The run's id rides
//! in the query string, never in the path. No specification governs these
//! pages: our own design.

use axum::extract::{Extension, Query};
use ferrohealth_session::record::Held;
use laravel::container::Inject;
use laravel::http::{Download, Request};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Deserialize;

use crate::app::STATUS;
use crate::auth::Operator;
use crate::fhir::FhirClient;
use crate::fhir::error::FhirError;
use crate::fhir::sync::record::{RunOutcome, Trigger};
use crate::http::handlers::concepts::choices;
use crate::http::handlers::{client, refusal};
use crate::preferences::Preferences;
use crate::state::ConsoleState;
use crate::view::Part;
use crate::view::concept::SystemChoice;
use crate::view::listing::{Ask, Window};
use crate::view::sync::{RunPage, RunRow};

/// How a page names a write the sync service refused: the kind of problem it
/// named, else the status it answered, or `unreachable` when it did not.
pub(crate) fn sync_refusal(error: &FhirError) -> String {
    error.problem().unwrap_or_else(|| refusal(error))
}

/// The client of an `operator` whose token may start runs and activate
/// what is staged.
///
/// # Errors
///
/// A `403` for an operator whose token carries no sync scope.
pub(crate) fn syncer(
    state: &ConsoleState,
    held: &Held,
    operator: &Operator,
) -> laravel::Result<FhirClient> {
    if operator.abilities().sync {
        Ok(client(state, held))
    } else {
        Err(laravel::abort(403))
    }
}

/// The page of the run `id`.
pub(crate) fn run_page(id: &str) -> String {
    format!(
        "/sync-run?{}",
        url::form_urlencoded::Serializer::new(String::new())
            .append_pair("id", id)
            .finish()
    )
}

/// The filters of the runs list: `?outcome=&trigger=`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub(crate) struct RunFilters {
    /// The outcomes a row may have; none keeps every row.
    #[serde(deserialize_with = "crate::view::listing::comma_list")]
    outcome: Vec<RunOutcome>,
    /// The triggers a row may have; none keeps every row.
    #[serde(deserialize_with = "crate::view::listing::comma_list")]
    trigger: Vec<Trigger>,
}

/// `GET /sync-runs`: the runs, newest first, with how many items wait in
/// staging.
pub(crate) async fn index(
    state: Inject<ConsoleState>,
    Extension(held): Extension<Held>,
    Query(ask): Query<Ask>,
    Query(filters): Query<RunFilters>,
) -> Page {
    let fhir = client(&state, &held);
    let (runs, releases) = tokio::join!(fhir.runs(), fhir.releases());
    let last = runs
        .as_ref()
        .ok()
        .and_then(|runs| runs.first())
        .map(RunRow::of);
    let rows = runs.map(|runs| {
        let rows = runs
            .iter()
            .map(RunRow::of)
            .filter(|row| row.kept(&ask, &filters.outcome, &filters.trigger))
            .collect();
        Window::of(rows, &ask, RunRow::order)
    });
    let staged = releases.map(|releases| releases.staged.len());
    inertia::render(
        "SyncRuns/Index",
        props! {
            runs => Part::of(rows),
            last => last,
            staged => Part::of(staged),
            outcome => &filters.outcome,
            trigger => &filters.trigger,
        },
    )
}

/// `?id=`: the run a page or a write names.
#[derive(Debug, Deserialize)]
pub(crate) struct Named {
    /// The run's identifier.
    id: String,
}

/// `GET /sync-run?id=`: one run, with how many items wait in staging.
pub(crate) async fn show(
    state: Inject<ConsoleState>,
    Extension(held): Extension<Held>,
    Query(named): Query<Named>,
    request: Request,
) -> Page {
    let fhir = client(&state, &held);
    let version = Preferences::of(&request).fhir_version;
    let (record, releases, systems) = tokio::join!(
        fhir.run_record(&named.id),
        fhir.releases(),
        choices(&fhir, version)
    );
    // NOTE: the code system names only label the findings; a root that cannot list
    // its systems leaves each one named by its canonical.
    let systems: Vec<SystemChoice> = systems.map_or_else(|_unnamed| Vec::new(), |(_, named)| named);
    let run = record.map(|record| RunPage::of(&record, &systems));
    let staged = releases.map(|releases| releases.staged.len());
    inertia::render(
        "SyncRuns/Show",
        props! {
            id => &named.id,
            run => Part::of(run),
            staged => Part::of(staged),
        },
    )
}

/// `POST /sync-runs`: runs the synchronisation now and opens the run once
/// it has finished.
///
/// # Errors
///
/// A `403` for a reader whose token carries no sync scope; a refused run
/// goes back with the problem named as `run`.
pub(crate) async fn store(
    state: Inject<ConsoleState>,
    Extension(held): Extension<Held>,
    Authenticated(operator): Authenticated<Operator>,
) -> laravel::Result<Redirect> {
    let fhir = syncer(&state, &held, &operator)?;
    match fhir.run_now().await {
        Ok(run) => Ok(Redirect::to(run_page(&run.id)).with(STATUS, "runFinished")),
        Err(error) => {
            let said = sync_refusal(&error);
            invalid!(run => said);
        }
    }
}

/// `POST /activation`: activates what is staged and opens the activation's
/// run.
///
/// # Errors
///
/// A `403` for a reader whose token carries no sync scope; a refused
/// activation goes back with the problem named as `activate`.
pub(crate) async fn activate(
    state: Inject<ConsoleState>,
    Extension(held): Extension<Held>,
    Authenticated(operator): Authenticated<Operator>,
) -> laravel::Result<Redirect> {
    let fhir = syncer(&state, &held, &operator)?;
    match fhir.activate().await {
        Ok(run) => Ok(Redirect::to(run_page(&run.id)).with(STATUS, "activated")),
        Err(error) => {
            let said = sync_refusal(&error);
            invalid!(activate => said);
        }
    }
}

/// `POST /sync-run/cancel`: what the cancel posts.
#[laravel::input]
#[validate(authenticated)]
pub(crate) struct CancelInput {
    /// The run's identifier.
    #[validate(required.message("id"))]
    id: String,
}

/// `POST /sync-run/cancel`: ends the build of an import.
///
/// # Errors
///
/// A `403` for a reader whose token carries no sync scope; a refused cancel
/// goes back with the problem named as `cancel`.
pub(crate) async fn cancel(
    state: Inject<ConsoleState>,
    Extension(held): Extension<Held>,
    Authenticated(operator): Authenticated<Operator>,
    request: Request,
) -> laravel::Result<Redirect> {
    let fhir = syncer(&state, &held, &operator)?;
    let input: CancelInput = request.validate().await?;
    match fhir.cancel_run(&input.id).await {
        Ok(run) => Ok(Redirect::to(run_page(&run.id)).with(STATUS, "importCancelled")),
        Err(error) => {
            let said = sync_refusal(&error);
            invalid!(cancel => said);
        }
    }
}

/// `GET /sync-run/log?id=`: the build log of a run, as a download.
///
/// # Errors
///
/// A log the service refuses goes back with the problem named as `log`.
pub(crate) async fn log(
    state: Inject<ConsoleState>,
    Extension(held): Extension<Held>,
    Query(named): Query<Named>,
) -> laravel::Result<Download> {
    match client(&state, &held).run_log(&named.id).await {
        Ok(text) => Ok(Download::new(format!("{}.log", named.id), text)),
        Err(error) => {
            let said = sync_refusal(&error);
            invalid!(log => said);
        }
    }
}

/// `GET /sync-run/record?id=`: a run's record as the service wrote it, as a
/// download.
///
/// # Errors
///
/// A record the service refuses goes back with the problem named as
/// `record`.
pub(crate) async fn record(
    state: Inject<ConsoleState>,
    Extension(held): Extension<Held>,
    Query(named): Query<Named>,
) -> laravel::Result<Download> {
    let read = client(&state, &held).run_record(&named.id).await;
    json_download(&named.id, read.map(|record| record.text))
}

/// The JSON document `read` answered, as the download `{id}.json`.
///
/// # Errors
///
/// A read the service refused goes back with the problem named as `record`.
pub(crate) fn json_download(
    id: &str,
    read: Result<String, FhirError>,
) -> laravel::Result<Download> {
    match read {
        Ok(text) => Ok(Download::new(format!("{id}.json"), text)),
        Err(error) => {
            let said = sync_refusal(&error);
            invalid!(record => said);
        }
    }
}
