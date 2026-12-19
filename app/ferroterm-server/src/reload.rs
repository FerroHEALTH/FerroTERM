// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! Reloading the served set: re-scan the configured directories, build a new
//! state, swap it in, and drop the old one when the last request on it ends.
//!
//! No FHIR specification governs a reload: our own design. The served set is
//! behind an [`Arc`], so a swap is a pointer exchange and a handler that took
//! the old state answers from it to the end. The triggers are `SIGHUP` and
//! `POST /reload` on the admin listener.

use ferrohealth_health::lifecycle::Lifecycle;
use ferrohealth_health::registry::{Check, HealthIndicator, Outcome as Checked, Registry};
use ferrohealth_server::health::Health;
use ferrohealth_telemetry::telemetry::Telemetry;
use ferrohealth_usage_report::envelope::Product;
use ferrohealth_usage_report::reporter::ProductSection;
use std::sync::{Arc, Mutex, PoisonError, RwLock};
use std::time::Instant;

use axum::Router;
use axum::extract::{FromRef, State};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use http::StatusCode;
use tokio::task::JoinHandle;

use crate::config::Config;
use crate::metrics::{Metrics, Outcome};
use crate::state::refused::{Refused, chain};
use crate::state::{AppState, LoadError};
use crate::usage_report;

/// The service name the audit trail records under.
pub const SERVICE: &str = "ferroterm";

/// The state every request resolves, and the configuration a reload reads
/// again.
///
/// Cloning is a pointer copy: every clone reads and swaps the one served set.
#[derive(Clone, Debug)]
pub struct Serving {
    inner: Arc<Inner>,
}

/// What the clones share.
#[derive(Debug)]
struct Inner {
    /// The set every new request takes, swapped whole by a reload; the
    /// [`Packages`] indicator reads it too.
    current: Arc<RwLock<Arc<AppState>>>,
    /// What a reload reads again.
    config: Config,
    /// Held for the length of one rebuild, so two triggers arriving together
    /// open the artifacts once and swap once.
    rebuilding: Mutex<()>,
    /// The resource server, when the deployment authenticates its callers.
    smart: Option<Arc<crate::smart::Smart>>,
    /// The usage report window the request log records into; it outlives
    /// every swap of the served set.
    usage: Arc<ferrohealth_usage_report::window::Window>,
    /// The requests per client and operation the admin listener answers;
    /// it outlives every swap of the served set.
    client_usage: Arc<crate::client_usage::ClientUsage>,
    /// The indicators and the phase the health routes read.
    health: Health,
    /// The process's OpenTelemetry provider: the request histogram, the
    /// server's own instruments and the Prometheus route read it.
    telemetry: Arc<Telemetry>,
    /// The server's own instruments; they outlive every swap of the served set.
    metrics: Metrics,
    /// The audit trail; it outlives every swap of the served set.
    trail: Arc<ferroterm_audit::Trail>,
}

/// One code system version the served set carries.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Served {
    /// The `CodeSystem` instance id.
    pub id: String,
    /// The system URI.
    pub system: String,
    /// The version served.
    pub version: String,
}

/// One resource a package carried and the load refused, as the reload
/// answer names it: identifiers and the rule broken, never the content.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Refusal {
    /// The resource type.
    #[serde(rename = "resourceType")]
    pub resource_type: &'static str,
    /// The `id` the resource states, when it states one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// The package directory it came from.
    pub package: String,
    /// The file that carries it.
    pub file: String,
    /// The rule it broke.
    pub rule: String,
}

impl From<&Refused> for Refusal {
    fn from(refused: &Refused) -> Self {
        Self {
            resource_type: refused.resource_type,
            id: refused.id.clone(),
            package: refused.package.display().to_string(),
            file: refused.file.display().to_string(),
            rule: refused.rule.clone(),
        }
    }
}

/// What a reload swapped in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reloaded {
    /// The code system versions the new set serves.
    pub systems: Vec<Served>,
    /// The package resources the new set refused and does not serve.
    pub refused: Vec<Refusal>,
}

/// The readiness indicator `packages`: degraded while the served set refused
/// a package resource, which stays unserved while the rest is served.
///
/// No FHIR specification governs readiness: our own design.
#[derive(Debug)]
struct Packages(Arc<RwLock<Arc<AppState>>>);

impl HealthIndicator for Packages {
    fn name(&self) -> &'static str {
        "packages"
    }

    fn check(&self) -> Check<'_> {
        let state = Arc::clone(&self.0.read().unwrap_or_else(PoisonError::into_inner));
        let outcome = match state.refused() {
            [] => Checked::up(),
            refused => Checked::degraded(format!(
                "{} package resources refused and not served: {}",
                refused.len(),
                refused
                    .iter()
                    .map(|refused| format!(
                        "{}/{}",
                        refused.resource_type,
                        refused.id.as_deref().unwrap_or("(no id)")
                    ))
                    .collect::<Vec<_>>()
                    .join(", ")
            )),
        };
        Box::pin(std::future::ready(outcome))
    }
}

/// A reload that did not happen; the old set still answers.
#[derive(Debug, thiserror::Error)]
pub enum ReloadError {
    /// A source of the new set does not load.
    #[error("the new set does not load")]
    Load(#[from] LoadError),
}

impl Serving {
    /// The set `state`, reloaded from `config` on request, authenticating no
    /// caller, measured on `telemetry`.
    #[must_use]
    pub fn new(config: Config, state: Arc<AppState>, telemetry: Arc<Telemetry>) -> Self {
        Self::with_smart(config, state, None, telemetry)
    }

    /// The set `state`, guarded by `smart` when the deployment authenticates
    /// its callers, measured on `telemetry`.
    #[must_use]
    pub fn with_smart(
        config: Config,
        state: Arc<AppState>,
        smart: Option<Arc<crate::smart::Smart>>,
        telemetry: Arc<Telemetry>,
    ) -> Self {
        Self::with_trail(
            config,
            state,
            smart,
            telemetry,
            ferroterm_audit::Trail::in_memory(SERVICE),
        )
    }

    /// The set `state`, guarded by `smart` when the deployment authenticates
    /// its callers, measured on `telemetry`, recording its writes and
    /// reloads on `trail`.
    #[must_use]
    pub fn with_trail(
        config: Config,
        state: Arc<AppState>,
        smart: Option<Arc<crate::smart::Smart>>,
        telemetry: Arc<Telemetry>,
        trail: Arc<ferroterm_audit::Trail>,
    ) -> Self {
        // A served set exists only once its artifacts are open, so the
        // process serves from here.
        let lifecycle = Lifecycle::default();
        lifecycle.booted();
        let metrics = Metrics::new(&telemetry.meter(crate::metrics::SCOPE));
        metrics.serving(state.instances().map(|(_, url, version)| (url, version)));
        let current = Arc::new(RwLock::new(state));
        let packages = Registry::default().and(Arc::new(Packages(Arc::clone(&current))));
        Self {
            inner: Arc::new(Inner {
                current,
                config,
                rebuilding: Mutex::new(()),
                smart,
                usage: Arc::new(usage_report::window()),
                client_usage: Arc::default(),
                health: Health::new(packages, lifecycle),
                telemetry,
                metrics,
                trail,
            }),
        }
    }

    /// The audit trail every write and reload is recorded on.
    #[must_use]
    pub fn trail(&self) -> &Arc<ferroterm_audit::Trail> {
        &self.inner.trail
    }

    /// The process's OpenTelemetry provider.
    #[must_use]
    pub fn telemetry(&self) -> &Arc<Telemetry> {
        &self.inner.telemetry
    }

    /// The indicators and the phase the health routes read; the phase is
    /// serving from construction and draining once a stop is requested.
    #[must_use]
    pub fn health(&self) -> &Health {
        &self.inner.health
    }

    /// The phase of the process.
    #[must_use]
    pub fn lifecycle(&self) -> &Lifecycle {
        self.inner.health.lifecycle()
    }

    /// The resource server, when the deployment authenticates its callers.
    #[must_use]
    pub fn smart(&self) -> Option<Arc<crate::smart::Smart>> {
        self.inner.smart.clone()
    }

    /// The usage report window of this process.
    #[must_use]
    pub fn usage_window(&self) -> Arc<ferrohealth_usage_report::window::Window> {
        Arc::clone(&self.inner.usage)
    }

    /// The requests per client and operation of this process.
    #[must_use]
    pub fn client_usage(&self) -> &Arc<crate::client_usage::ClientUsage> {
        &self.inner.client_usage
    }

    /// Logs the usage report's boot line and, when the report runs, starts
    /// its detached task.
    ///
    /// `ci` is the CI variable `ferrohealth_usage_report::section::ci_of`
    /// found in the process environment, if any.
    pub async fn start_usage_report(
        &self,
        started: Instant,
        ci: Option<&'static str>,
    ) -> Option<JoinHandle<()>> {
        ferrohealth_usage_report::reporter::start(
            &self.config().usage_report,
            &usage_report::NOTICE,
            usage_report::identity(),
            Arc::new(self.clone()),
            self.usage_window(),
            started,
            ci,
        )
        .await
    }

    /// The set as of now.
    ///
    /// A caller holding the returned handle keeps that set for as long as it
    /// holds it, whatever a concurrent reload does.
    #[must_use]
    pub fn current(&self) -> Arc<AppState> {
        Arc::clone(
            &self
                .inner
                .current
                .read()
                .unwrap_or_else(PoisonError::into_inner),
        )
    }

    /// The configuration a reload reads again.
    #[must_use]
    pub fn config(&self) -> &Config {
        &self.inner.config
    }

    /// Reads the configured directories again, builds a new set, and swaps it
    /// in; the systems it now serves and the package resources it refused
    /// come back.
    ///
    /// The call opens files and reads indexes, so an async caller runs it on a
    /// blocking task
    /// (<https://docs.rs/tokio/latest/tokio/task/fn.spawn_blocking.html>).
    ///
    /// # Errors
    ///
    /// Returns [`ReloadError`] when the new set does not build, in which case
    /// nothing is swapped and the old set keeps answering.
    pub fn reload(&self) -> Result<Reloaded, ReloadError> {
        let rebuilding = self
            .inner
            .rebuilding
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let current = self.current();
        let outcome = current.reloaded(&self.inner.config);
        let next = match outcome {
            Ok(next) => Arc::new(next),
            Err(error) => {
                self.inner.metrics.reloaded(Outcome::Failed);
                tracing::error!(error = chain(&error), "the served set was not reloaded");
                drop(rebuilding);
                return Err(ReloadError::Load(error));
            }
        };
        let served: Vec<Served> = next
            .instances()
            .map(|(id, system, version)| Served {
                id: id.to_owned(),
                system: system.to_owned(),
                version: version.to_owned(),
            })
            .collect();
        let refused: Vec<Refusal> = next.refused().iter().map(Refusal::from).collect();
        *self
            .inner
            .current
            .write()
            .unwrap_or_else(PoisonError::into_inner) = Arc::clone(&next);
        self.inner
            .metrics
            .serving(next.instances().map(|(_, url, version)| (url, version)));
        self.inner.metrics.reloaded(Outcome::Ok);
        tracing::info!(
            code_systems = served.len(),
            refused = refused.len(),
            "the served set was reloaded"
        );
        drop(rebuilding);
        Ok(Reloaded {
            systems: served,
            refused,
        })
    }
}

impl FromRef<Serving> for Arc<AppState> {
    fn from_ref(serving: &Serving) -> Self {
        serving.current()
    }
}

impl ProductSection for Serving {
    type Status = usage_report::Status;

    const PRODUCT: Product = Product::Term;

    fn status(&self) -> impl Future<Output = usage_report::Status> + Send {
        let state = self.current();
        let families: Vec<usage_report::Family> = state
            .origins()
            .map(|(url, origin)| usage_report::Family::of(url, origin))
            .collect();
        std::future::ready(usage_report::Status::new(
            !families.is_empty(),
            families,
            state.persists(),
        ))
    }
}

impl FromRef<Serving> for Arc<ferrohealth_usage_report::window::Window> {
    fn from_ref(serving: &Serving) -> Self {
        serving.usage_window()
    }
}

impl FromRef<Serving> for Arc<ferroterm_audit::Trail> {
    fn from_ref(serving: &Serving) -> Self {
        Arc::clone(serving.trail())
    }
}

impl FromRef<Serving> for Arc<crate::client_usage::ClientUsage> {
    fn from_ref(serving: &Serving) -> Self {
        Arc::clone(serving.client_usage())
    }
}

impl FromRef<Serving> for Option<Arc<crate::smart::Smart>> {
    fn from_ref(serving: &Serving) -> Self {
        serving.smart()
    }
}

/// The admin application over `serving`: `POST /reload`, `GET /usage`
/// ([`crate::client_usage::read`]), and `GET /audit` and `GET /audit/{id}`
/// ([`ferroterm_audit::admin`]).
///
/// The FHIR listener never carries these routes, so a client of the
/// terminology API cannot reach them. Every route here requires the admin
/// scope `[auth]` names, unless the deployment turned authentication off.
pub fn router(serving: Serving) -> Router {
    let routes = Router::new()
        .route("/reload", post(reload))
        .route("/usage", get(crate::client_usage::read))
        .route("/audit", get(ferroterm_audit::admin::list))
        .route("/audit/{id}", get(ferroterm_audit::admin::one))
        // Anything else on the admin listener.
        .fallback(|| async {
            ferroterm_problem::blank(
                StatusCode::NOT_FOUND,
                "the admin listener answers POST /reload, GET /usage, GET /audit, GET /audit/{id} and the health routes alone",
            )
        });
    let routes = match serving.smart() {
        Some(smart) => crate::smart::guard::admin(routes, &smart),
        None => routes,
    };
    routes.with_state(serving)
}

/// `POST /reload`: the systems now served and the package resources refused
/// on success, the reason on failure.
#[expect(
    clippy::disallowed_types,
    reason = "the reload answer is a small JSON document"
)]
async fn reload(State(serving): State<Serving>, extensions: http::Extensions) -> Response {
    let trail = Arc::clone(serving.trail());
    let rebuilt = tokio::task::spawn_blocking(move || serving.reload()).await;
    if let Ok(outcome) = &rebuilt {
        let event =
            crate::audit::reload(outcome, ferroterm_audit::Source::Admin, Some(&extensions));
        trail.record(event).await;
    }
    match rebuilt {
        Ok(Ok(Reloaded { systems, refused })) => (
            StatusCode::OK,
            axum::Json(serde_json::json!({
                "outcome": Outcome::Ok.as_str(),
                "systems": systems,
                "refused": refused,
            })),
        )
            .into_response(),
        Ok(Err(error)) => refused(&chain(&error)),
        Err(error) => {
            tracing::error!(%error, "the reload task did not finish");
            refused("the reload did not finish")
        }
    }
}

/// The answer to a reload that did not happen: the old set still answers,
/// and the problem's detail says why, for the operator who asked.
fn refused(reason: &str) -> Response {
    ferroterm_problem::respond(
        ferroterm_problem::Kind::problem(crate::problem::Kind::ReloadFailed, reason),
        None,
    )
}

/// Reloads the served set on every `SIGHUP`, until the process ends.
///
/// An operator that has written a new artifact beside the running server sends
/// the signal and the server picks it up; a container that cannot send a signal
/// uses the admin listener instead.
pub async fn on_hangup(serving: Serving) {
    let mut signal = match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::hangup()) {
        Ok(signal) => signal,
        Err(error) => {
            tracing::error!(%error, "cannot listen for SIGHUP");
            return;
        }
    };
    while signal.recv().await.is_some() {
        tracing::info!("SIGHUP received, reloading the served set");
        let rebuilding = serving.clone();
        match tokio::task::spawn_blocking(move || rebuilding.reload()).await {
            Ok(outcome) => {
                let event = crate::audit::reload(&outcome, ferroterm_audit::Source::Signal, None);
                serving.trail().record(event).await;
            }
            Err(error) => tracing::error!(%error, "the reload task did not finish"),
        }
    }
}
