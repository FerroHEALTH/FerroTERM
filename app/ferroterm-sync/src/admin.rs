// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The service's own admin listener.
//!
//! `POST /run` and `POST /activate` are the manual triggers, `GET /runs` and
//! `GET /runs/{id}` are the run records with `GET /runs/{id}/log` the build
//! log of one, `GET /releases` lists what the server reads, `POST /releases`
//! imports an archive, `POST /runs/{id}/cancel` ends its build,
//! `POST /releases/{name}/stop` takes a release out of the served set, and
//! `GET /metrics` is the Prometheus exposition ([`routes`]). [`app`] wraps
//! them in the stack of `ferrohealth-server`, which adds `GET /health`,
//! `GET /health/liveness` and `GET /health/readiness`, the request log, the
//! request timeout (`admin_timeout`), the body limit (`download_limit`) and
//! the panic catch. [`crate::auth`] puts every route but the health
//! routes behind a credential carrying the product scope.
//!
//! A `POST /run` answers when the run has finished, which is how an operator
//! reads the outcome of the run they asked for. A run that builds an edition
//! keeps the request open for as long as the build takes.
//!
//! No FHIR specification governs these routes: our own design.

use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::http::header;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use ferrohealth_config::units::ByteSize;
use ferrohealth_server::section::ServerSection;
use ferrohealth_server::stack::{self, StackPolicy};
use ferrohealth_telemetry::request_log::RequestLog;

use ferroterm_problem::Kind as _;

use crate::import::ImportRequest;
use crate::problem::Kind;
use crate::record::RecordError;
use crate::releases::ReleasesError;
use crate::run::Service;
use crate::run::import::ImportError;
use crate::run::serving::StopError;

/// The admin application over `service`: [`routes`] under the stack, with no
/// credential required.
#[must_use = "the router is the application the listener serves"]
pub fn router(service: Arc<Service>) -> Router {
    let held = Arc::clone(&service);
    app(&held, routes(service))
}

/// `routes`, which [`crate::auth`] may have guarded, under the stack of
/// `ferrohealth-server` with the health routes of `service`.
#[must_use = "the router is the application the listener serves"]
pub fn app(service: &Service, routes: Router) -> Router {
    let section = ServerSection {
        listen: service.config().listen,
        request_timeout: service.config().admin_timeout,
        // The stack refuses past its own limit with an untyped 413, so its
        // limit sits above download_limit and an import meets the typed refusal first.
        body_limit: ByteSize::from_bytes(
            service
                .config()
                .download_limit
                .bytes()
                .saturating_add(ByteSize::from_mib(1).bytes()),
        ),
        ..ServerSection::default()
    };
    let policy = StackPolicy {
        panic_body: ferrohealth_server::problem::panic_body(),
        refusal_body: ferrohealth_server::problem::refusal_body(),
        request_log: RequestLog::new(&service.config().telemetry.logged_query_parameters)
            .with_metrics(&service.telemetry().meter(crate::metrics::SCOPE)),
        meter: Some(service.telemetry().meter(crate::metrics::SCOPE)),
    };
    stack::app(routes, service.health().clone(), &section, policy)
}

/// The admin routes over `service`, without the health routes and the stack.
#[must_use = "the router is the application the listener serves"]
pub fn routes(service: Arc<Service>) -> Router {
    let trail = Arc::clone(service.trail());
    Router::new()
        .route("/run", post(run))
        .route("/activate", post(activate))
        .route("/runs", get(runs))
        .route("/runs/{id}", get(one_run))
        .route("/runs/{id}/cancel", post(cancel))
        .route("/runs/{id}/log", get(log))
        .route("/releases", get(releases).post(import))
        .route("/releases/{name}/stop", post(stop))
        .route(
            "/metrics",
            ferrohealth_telemetry::telemetry::prometheus_route(Arc::clone(service.telemetry())),
        )
        .with_state(service)
        .merge(ferroterm_audit::admin::router(trail))
        // Anything else on the admin listener.
        .fallback(|| async {
            ferroterm_problem::blank(
                StatusCode::NOT_FOUND,
                "the admin listener answers POST /run, POST /activate, GET /runs, GET /runs/{id}, POST /runs/{id}/cancel, GET /runs/{id}/log, GET and POST /releases, POST /releases/{name}/stop, GET /audit, GET /audit/{id}, GET /metrics and the health routes",
            )
        })
}

/// `POST /run`: one run now, answered when it has finished.
async fn run(State(service): State<Arc<Service>>) -> Response {
    let record = service.run(crate::record::Trigger::Manual).await;
    (StatusCode::OK, axum::Json(record.summary())).into_response()
}

/// `POST /activate`: put what is staged in front of the server.
async fn activate(State(service): State<Arc<Service>>) -> Response {
    let record = service.activate().await;
    (StatusCode::OK, axum::Json(record.summary())).into_response()
}

/// `GET /runs`: the runs this service performed, newest first.
async fn runs(State(service): State<Arc<Service>>) -> Response {
    match service.records().summaries() {
        Ok(summaries) => (StatusCode::OK, axum::Json(summaries)).into_response(),
        Err(error) => failed(&error),
    }
}

/// `GET /runs/{id}`: one whole run record.
async fn one_run(State(service): State<Arc<Service>>, Path(id): Path<String>) -> Response {
    match service.records().read(&id) {
        Ok(record) => (StatusCode::OK, axum::Json(record)).into_response(),
        Err(error) => record_refused(&error),
    }
}

/// `POST /runs/{id}/cancel`: end the build of an import, answered with its
/// record once it has ended.
async fn cancel(State(service): State<Arc<Service>>, Path(id): Path<String>) -> Response {
    match service.cancel(&id).await {
        Ok(Some(record)) => (StatusCode::OK, axum::Json(record)).into_response(),
        Ok(None) => match service.records().read(&id) {
            Ok(_) => ferroterm_problem::respond(
                Kind::RunNotRunning
                    .problem("the run has ended; only an import that is building can be cancelled"),
                None,
            ),
            Err(error) => record_refused(&error),
        },
        Err(error) => record_refused(&error),
    }
}

/// `GET /runs/{id}/log`: the build log of a run, as a download.
async fn log(State(service): State<Arc<Service>>, Path(id): Path<String>) -> Response {
    if let Err(error) = service.records().read(&id) {
        return record_refused(&error);
    }
    let path = match service.records().log_path(&id) {
        Ok(path) => path,
        Err(error) => return record_refused(&error),
    };
    match tokio::fs::read(&path).await {
        Ok(bytes) => (
            StatusCode::OK,
            [
                (
                    header::CONTENT_TYPE,
                    String::from("text/plain; charset=utf-8"),
                ),
                (
                    header::CONTENT_DISPOSITION,
                    format!("attachment; filename=\"{id}.log\""),
                ),
            ],
            bytes,
        )
            .into_response(),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => ferroterm_problem::respond(
            Kind::BuildLogNotFound.problem("the run built nothing, so it wrote no build log"),
            None,
        ),
        Err(error) => failed(&error),
    }
}

/// `GET /releases`: what the server reads and what waits in staging.
async fn releases(State(service): State<Arc<Service>>) -> Response {
    match service.releases().await {
        Ok(releases) => (StatusCode::OK, axum::Json(releases)).into_response(),
        Err(error) => unreadable_releases(&error),
    }
}

/// `POST /releases`: import the archive in the body, answered `202` with the
/// record once its digest is checked and its build has started.
async fn import(
    State(service): State<Arc<Service>>,
    query: Result<Query<ImportRequest>, QueryRejection>,
    body: Body,
) -> Response {
    let invalid = || {
        ferroterm_problem::respond(
            Kind::ImportInvalid.problem(
                "an import takes lane (rf2 or fhir), when (stage or serve), sha256 (64 hexadecimal digits) and file (a name with no path) in its query",
            ),
            None,
        )
    };
    let Ok(Query(request)) = query else {
        return invalid();
    };
    if request.check().is_err() {
        return invalid();
    }
    match service.import(&request, body).await {
        Ok(record) => {
            let location = format!("/runs/{}", record.id);
            (
                StatusCode::ACCEPTED,
                [(header::LOCATION, location)],
                axum::Json(record),
            )
                .into_response()
        }
        Err(error) => {
            tracing::info!(error = crate::reason(&error), "an import was refused");
            let (kind, detail) = match error {
                ImportError::Busy(_) => (Kind::RunInProgress, BUSY),
                ImportError::TooLarge { .. } => (
                    Kind::ImportTooLarge,
                    "the archive passes the download_limit of the sync service",
                ),
                ImportError::Interrupted(_) => (
                    Kind::ImportInterrupted,
                    "the request body ended before the archive arrived whole",
                ),
                ImportError::DigestMismatch(_) => (
                    Kind::DigestMismatch,
                    "the archive does not carry the sha256 the request gave; nothing was built",
                ),
                ImportError::NotAResource(_) => (
                    Kind::NotAResource,
                    "the FHIR lane takes one CodeSystem, ValueSet or ConceptMap in JSON with a url and a version",
                ),
                ImportError::Write(_) => (
                    Kind::UploadUnwritable,
                    "the archive could not be written; the service log names the cause",
                ),
            };
            ferroterm_problem::respond(kind.problem(detail), None)
        }
    }
}

/// `POST /releases/{name}/stop`: take a release out of the served set.
async fn stop(State(service): State<Arc<Service>>, Path(name): Path<String>) -> Response {
    match service.stop_serving(&name).await {
        Ok(record) => (StatusCode::OK, axum::Json(record.summary())).into_response(),
        Err(StopError::Busy(_)) => {
            ferroterm_problem::respond(Kind::RunInProgress.problem(BUSY), None)
        }
        Err(StopError::NotServed { .. }) => ferroterm_problem::respond(
            Kind::ReleaseNotFound.problem(
                "no release of that name is under the index root; GET /releases lists them",
            ),
            None,
        ),
        Err(StopError::LastServed { .. }) => ferroterm_problem::respond(
            Kind::LastServedRelease.problem(
                "the release is the last of its code system the server reads; serve another first",
            ),
            None,
        ),
        Err(StopError::Releases(error)) => unreadable_releases(&error),
    }
}

/// The detail of a request refused while another run holds the service.
const BUSY: &str = "another run or import is in progress; GET /runs shows it";

/// The answer to a run record that could not be read by its id.
fn record_refused(error: &RecordError) -> Response {
    match error {
        RecordError::BadId { id } => {
            tracing::debug!(id, "a run id that is no run id");
            not_a_run()
        }
        RecordError::Io { path, source } if source.kind() == std::io::ErrorKind::NotFound => {
            tracing::debug!(path = %path.display(), "no such run record");
            not_a_run()
        }
        other => failed(other),
    }
}

/// The answer to an index root that does not list.
fn unreadable_releases(error: &ReleasesError) -> Response {
    tracing::error!(
        error = crate::reason(error),
        "the index root could not be listed"
    );
    ferroterm_problem::respond(
        Kind::ReleasesUnreadable
            .problem("the index root could not be listed; the service log names the cause"),
        None,
    )
}

/// The answer to a run id the service holds no record of.
fn not_a_run() -> Response {
    ferroterm_problem::respond(
        Kind::RunNotFound.problem("no run of this service has that id; GET /runs lists them"),
        None,
    )
}

/// The answer to a request the service could not serve; the log names the
/// cause, and the problem quotes none of it.
fn failed(error: &dyn core::error::Error) -> Response {
    let reason = crate::reason(error);
    tracing::error!(error = reason, "an admin request could not be served");
    ferroterm_problem::respond(
        Kind::RecordsUnreadable
            .problem("the run records could not be read; the service log names the cause"),
        None,
    )
}
