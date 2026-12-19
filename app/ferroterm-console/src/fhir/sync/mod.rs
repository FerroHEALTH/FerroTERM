// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The synchronisation service's runs and releases, as its admin listener
//! answers them, and the two admin listeners' triggers.
//!
//! No FHIR specification governs these: they are FerroTERM's own. The sync
//! service's listener answers `GET /runs` with the run summaries newest
//! first, `GET /runs/{id}` with one whole record, `GET /runs/{id}/log` with
//! the build log, `POST /runs/{id}/cancel` with the record of the import it
//! ended, `POST /run` and `POST /activate` with the summary of the run they
//! performed once it has finished, `GET /releases` with the served and the
//! staged releases, `POST /releases` with the record of the import it
//! started (`202`), and `POST /releases/{name}/stop` with the summary of
//! the stop. A refusal is an RFC 9457 problem document. The server's admin
//! listener answers `POST /reload` with what the reload did and `GET /usage`
//! with the calls per client (`usage`), and both listeners answer `GET /audit`
//! with their trail (`audit`). The console's
//! server calls both with the signed-in reader's access token, at
//! `[ferroterm.sync] url` and `[ferroterm.admin] url`; each listener admits
//! a token carrying its product scope.

use http::StatusCode;

use crate::fhir::FhirClient;
use crate::fhir::error::FhirError;
use crate::fhir::exchange::{ACTIVATE, ADMIN, Exchange, Method, RELEASES, RELOAD, RUN, RUNS, SYNC};
use crate::upstream::Upload;
use crate::url::RequestUrl;

pub(crate) mod audit;
pub(crate) mod record;
pub(crate) mod settings;
pub(crate) mod usage;

use record::{ImportLane, Releases, RunRecord, RunSummary, When};

/// The media type every admin listener answers in.
const JSON: &str = "application/json";

/// The media type of a build log.
const TEXT: &str = "text/plain";

/// What the server's admin listener answered a reload.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Reloaded {
    /// The status it answered.
    pub(crate) status: StatusCode,
    /// What it said, as it said it.
    pub(crate) body: String,
}

/// One archive to import: what the sync service's `POST /releases` reads
/// from its query, and the file the console wrote the upload to.
#[derive(Debug)]
pub(crate) struct Import {
    /// The lane the file goes through.
    pub(crate) lane: ImportLane,
    /// What happens once it is built.
    pub(crate) when: When,
    /// The SHA-256 the publisher gives for the file, 64 hexadecimal digits.
    pub(crate) sha256: String,
    /// The file's own name, which the run record carries.
    pub(crate) file: String,
    /// The file, read as it is sent.
    pub(crate) upload: Upload,
}

impl FhirClient {
    /// The address one admin route is disclosed at: the path below the
    /// console's forwarding, which decides the listener it reaches.
    fn admin_url(&self, listener: &str, segments: &[&str]) -> String {
        admin_route(listener, segments).render(self.root.as_str())
    }

    /// The path of `url` below the console's forwarding.
    fn admin_path(&self, url: &str) -> String {
        url.strip_prefix(self.root.as_str())
            .filter(|path| path.starts_with('/'))
            .unwrap_or(url)
            .to_owned()
    }

    /// Sends one admin request of `method` to `url` and decodes a JSON answer.
    async fn admin_json<T: serde::de::DeserializeOwned>(
        &self,
        method: Method,
        url: &str,
    ) -> Result<(T, String), FhirError> {
        let answer = self
            .admin(Exchange::new(method, self.admin_path(url), JSON), url)
            .await?;
        decoded(url, answer)
    }

    /// Sends `exchange`, the admin request to `url`, and answers its status
    /// and body.
    async fn admin(
        &self,
        exchange: Exchange,
        url: &str,
    ) -> Result<(StatusCode, String), FhirError> {
        let answer = self
            .exchange(exchange)
            .await
            .map_err(|error| FhirError::Transport {
                url: url.to_owned(),
                message: error.to_string(),
            })?;
        Ok((answered(answer.status, url)?, answer.body))
    }

    /// The runs the sync service performed, newest first.
    ///
    /// # Errors
    ///
    /// Returns the [`FhirError`] of a listener that could not be reached,
    /// refused, or answered something that is no run list.
    pub(crate) async fn runs(&self) -> Result<Vec<RunSummary>, FhirError> {
        let url = self.admin_url(SYNC, &[RUNS]);
        Ok(self.admin_json(Method::Get, &url).await?.0)
    }

    /// The whole record of the run `id`.
    ///
    /// # Errors
    ///
    /// Returns the [`FhirError`] of a listener that could not be reached,
    /// refused (`404` for a run it holds no record of), or answered something
    /// that is no record.
    pub(crate) async fn run_record(&self, id: &str) -> Result<RunRecord, FhirError> {
        let url = self.admin_url(SYNC, &[RUNS, id]);
        let (mut record, text): (RunRecord, String) = self.admin_json(Method::Get, &url).await?;
        record.text = text;
        Ok(record)
    }

    /// The build log of the run `id`, as the service wrote it.
    ///
    /// # Errors
    ///
    /// Returns the [`FhirError`] of a listener that could not be reached or
    /// refused (`404` for a run it holds no record or no build log of).
    pub(crate) async fn run_log(&self, id: &str) -> Result<String, FhirError> {
        let url = self.admin_url(SYNC, &[RUNS, id, "log"]);
        let (status, body) = self
            .admin(
                Exchange::new(Method::Get, self.admin_path(&url), TEXT),
                &url,
            )
            .await?;
        succeeded(&url, status, body)
    }

    /// Ends the build of the import `id`, answered with its record once it
    /// has ended.
    ///
    /// # Errors
    ///
    /// Returns the [`FhirError`] of a listener that could not be reached or
    /// refused (`409` for a run that is not running, `404` for no such run).
    pub(crate) async fn cancel_run(&self, id: &str) -> Result<RunRecord, FhirError> {
        let url = self.admin_url(SYNC, &[RUNS, id, "cancel"]);
        Ok(self.admin_json(Method::Post, &url).await?.0)
    }

    /// Runs the synchronisation now, answered once the run has finished.
    ///
    /// # Errors
    ///
    /// Returns the [`FhirError`] of a listener that could not be reached or
    /// refused (`409` while another run holds it).
    pub(crate) async fn run_now(&self) -> Result<RunSummary, FhirError> {
        let url = self.admin_url(SYNC, &[RUN]);
        Ok(self.admin_json(Method::Post, &url).await?.0)
    }

    /// Activates what the sync service holds staged.
    ///
    /// # Errors
    ///
    /// Returns the [`FhirError`] of a listener that could not be reached or
    /// refused (`409` while another run holds it).
    pub(crate) async fn activate(&self) -> Result<RunSummary, FhirError> {
        let url = self.admin_url(SYNC, &[ACTIVATE]);
        Ok(self.admin_json(Method::Post, &url).await?.0)
    }

    /// The releases the server reads and the items waiting in staging.
    ///
    /// # Errors
    ///
    /// Returns the [`FhirError`] of a listener that could not be reached,
    /// refused, or answered something that is no release listing.
    pub(crate) async fn releases(&self) -> Result<Releases, FhirError> {
        let url = self.admin_url(SYNC, &[RELEASES]);
        Ok(self.admin_json(Method::Get, &url).await?.0)
    }

    /// Imports `import`, answered with the record of the run that builds it
    /// once its digest is checked and its build has started.
    ///
    /// # Errors
    ///
    /// Returns the [`FhirError`] of a listener that could not be reached or
    /// refused: `400` for a request it does not take, `409` while another
    /// run holds it, `413` for an archive over its limit and `422` for a
    /// digest that does not match or a file that is no resource.
    pub(crate) async fn import(&self, import: Import) -> Result<RunRecord, FhirError> {
        let url = admin_route(SYNC, &[RELEASES])
            .query("lane", lane_name(import.lane))
            .query("when", when_name(import.when))
            .query("sha256", &import.sha256)
            .query("file", &import.file)
            .render(self.root.as_str());
        let exchange = Exchange::new(Method::Post, self.admin_path(&url), JSON)
            .with_content_type("application/octet-stream");
        let answer = self
            .upload(exchange, import.upload)
            .await
            .map_err(|error| FhirError::Transport {
                url: url.clone(),
                message: error.to_string(),
            })?;
        Ok(decoded(&url, (answered(answer.status, &url)?, answer.body))?.0)
    }

    /// Takes the release `name` out of the served set.
    ///
    /// # Errors
    ///
    /// Returns the [`FhirError`] of a listener that could not be reached or
    /// refused: `409` for the last release of its code system or while
    /// another run holds it, `404` for a release it does not serve.
    pub(crate) async fn stop_serving(&self, name: &str) -> Result<RunSummary, FhirError> {
        let url = self.admin_url(SYNC, &[RELEASES, name, "stop"]);
        Ok(self.admin_json(Method::Post, &url).await?.0)
    }

    /// Asks the server's admin listener to reload its served set, and
    /// answers what it said, whatever the status.
    ///
    /// # Errors
    ///
    /// Returns [`FhirError::Transport`] when no answer came.
    pub(crate) async fn reload(&self) -> Result<Reloaded, FhirError> {
        let url = self.admin_url(ADMIN, &[RELOAD]);
        let (status, body) = self
            .admin(
                Exchange::new(Method::Post, self.admin_path(&url), JSON),
                &url,
            )
            .await?;
        Ok(Reloaded { status, body })
    }
}

/// The route `segments` name on the admin listener `listener`, below the
/// console's prefix for it, to which a query may be added.
fn admin_route(listener: &str, segments: &[&str]) -> RequestUrl {
    segments
        .iter()
        .fold(RequestUrl::default().segment(listener), |url, segment| {
            url.segment(segment)
        })
}

/// The query value of `lane`, as the sync service reads it.
const fn lane_name(lane: ImportLane) -> &'static str {
    match lane {
        ImportLane::Fhir => "fhir",
        ImportLane::Rf2 | ImportLane::Other => "rf2",
    }
}

/// The query value of `when`, as the sync service reads it.
const fn when_name(when: When) -> &'static str {
    match when {
        When::Serve => "serve",
        When::Stage | When::Other => "stage",
    }
}

/// The body of a success, or the refusal `url` answered with `status`.
fn succeeded(url: &str, status: StatusCode, body: String) -> Result<String, FhirError> {
    if status.is_success() {
        Ok(body)
    } else {
        Err(FhirError::Status {
            url: url.to_owned(),
            status,
            body,
        })
    }
}

/// The JSON document a success at `url` carries, with its text.
fn decoded<T: serde::de::DeserializeOwned>(
    url: &str,
    (status, body): (StatusCode, String),
) -> Result<(T, String), FhirError> {
    let body = succeeded(url, status, body)?;
    let value = serde_json::from_str(&body).map_err(|error| FhirError::Decode {
        url: url.to_owned(),
        message: error.to_string(),
    })?;
    Ok((value, body))
}

/// The status `status` as a [`StatusCode`]: a number outside 100 to 999 is
/// no HTTP status (<https://www.rfc-editor.org/rfc/rfc9110#section-15>).
fn answered(status: u16, url: &str) -> Result<StatusCode, FhirError> {
    StatusCode::from_u16(status).map_err(|_invalid| FhirError::Transport {
        url: url.to_owned(),
        message: format!("the server answered a status of {status}"),
    })
}
