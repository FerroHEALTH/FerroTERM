// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The console's log: the family's console output in place of the
//! framework's, whose lines all name the path of the request.
//!
//! `LOG_FORMAT` and `LOG_LEVEL` (or `RUST_LOG`) keep their meaning, and the
//! lines go to standard output. No line names a path or a query, because
//! either can name a record: [`request_line`] names the route's template.
//! [`error_line`] writes the failure of a request with the id of that request.
//! No specification governs this: our own design.

use std::time::Instant;

use ferrohealth_telemetry::section::{Filter, FilterError, Format, TelemetrySection};
use ferrohealth_telemetry::telemetry::{Console, InitError, Service, Telemetry};
use laravel::config::logging::{LogFormat, Logging};
use laravel::context::{self, Context};
use laravel::http::{Next, Request, Response, middleware};

/// The request's id in the framework's context, for the log alone.
const REQUEST_ID: &str = "request_id";

/// Why the console has no log.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum LogError {
    /// `LOG_LEVEL` or `RUST_LOG` is no filter.
    #[error("LOG_LEVEL or RUST_LOG is not a log filter")]
    Filter(#[source] FilterError),
    /// The log could not be installed.
    #[error("the log could not be installed")]
    Install(#[source] InitError),
}

/// Installs the log `logging` asks for, with the family's panic hook.
///
/// Call it before the application runs, since the framework keeps a log that
/// is already installed, and hold what it returns until the process ends.
///
/// # Errors
///
/// Returns the [`LogError`] of a filter that does not parse or of a log
/// that is already installed.
pub fn start(logging: &Logging) -> Result<Telemetry, LogError> {
    let section = section(logging)?;
    let service = Service::new(env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION"));
    let telemetry = Telemetry::new(&section, service).map_err(LogError::Install)?;
    telemetry
        .install(&section, &Console::detect())
        .map_err(LogError::Install)?;
    ferrohealth_telemetry::panic::install_hook();
    Ok(telemetry)
}

/// The family's section for `logging`.
///
/// # Errors
///
/// Returns [`LogError::Filter`] for a level that is no filter.
pub fn section(logging: &Logging) -> Result<TelemetrySection, LogError> {
    // NOTE: laravel-rust 0.5 `foundation/kernel.rs`, `request_span` and `RequestLine`: the target
    // `laravel::request` names the path, and an HTTP library names it at `debug`.
    // `laravel::errors` is the failure [`error_line`] writes.
    let filter = format!(
        "hyper=warn,h2=warn,tower=warn,{},laravel::request=off,laravel::errors=off",
        logging.level.as_str()
    );
    Ok(TelemetrySection {
        format: match logging.format {
            LogFormat::Json => Format::Json,
            LogFormat::Text => Format::Pretty,
        },
        filter: Filter::new(filter).map_err(LogError::Filter)?,
        ..TelemetrySection::default()
    })
}

/// Writes one line for each request the routes answer: the method, the
/// route's template, the status, the time it took and the request's id.
#[middleware]
pub async fn request_line(request: Request, next: Next) -> Response {
    let started = Instant::now();
    let method = request.method().clone();
    let id = request.id().unwrap_or_default().to_owned();
    let route = request.current_route().map(|route| route.uri().to_owned());
    let response = next.run(request).await;
    tracing::info!(
        target: "ferroterm_console::request",
        request_id = id,
        method = %method,
        route,
        status = response.status().as_u16(),
        duration_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
        "request"
    );
    response
}

/// Keeps the request's id for [`error_line`]. It runs before every other middleware, so that a
/// failure in one of them has its id too.
#[middleware]
pub async fn keep_request_id(request: Request, next: Next) -> Response {
    if let Some(id) = request.id() {
        context::add_hidden(REQUEST_ID, id);
    }
    next.run(request).await
}

/// Writes one line for a failure the framework reports: the request's id, the error's type, where
/// it was raised and its causes.
pub fn error_line(error: &laravel::Error) {
    // NOTE: a failure outside a request, such as one at start, has no id.
    let id: Option<String> =
        Context::current().and_then(|_context| context::get_hidden(REQUEST_ID));
    let causes: Vec<String> = error.chain().skip(1).map(ToString::to_string).collect();
    tracing::error!(
        target: "ferroterm_console::error",
        request_id = id,
        r#type = error.type_name(),
        location = error.location().map(tracing::field::display),
        causes = (!causes.is_empty()).then(|| causes.join(": ")),
        "{error}"
    );
}
