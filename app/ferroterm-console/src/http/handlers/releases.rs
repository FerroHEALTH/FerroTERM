// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! `GET /releases`, `GET /release?name=`, `POST /releases` and
//! `POST /release/stop`: the releases the server reads and the items
//! waiting in staging, one served release, the import of an archive and the
//! stop of a release.
//!
//! The import reads the archive the reader chose as a multipart form, which
//! Laravel writes to a temporary file, and sends that file to the sync
//! service's `POST /releases` as it reads it, so the console never holds an
//! archive in memory. The release's name rides in the query string, never
//! in the path. No specification governs these pages: our own design.

use std::path::Path;

use axum::extract::{Extension, Query};
use ferrohealth_session::record::Held;
use laravel::container::Inject;
use laravel::http::{Request, UploadedFile};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Deserialize;

use crate::app::STATUS;
use crate::auth::Operator;
use crate::fhir::sync::Import;
use crate::fhir::sync::record::{ImportLane, When};
use crate::http::handlers::client;
use crate::http::handlers::concepts::choices;
use crate::http::handlers::sync_runs::{run_page, sync_refusal, syncer};
use crate::preferences::Preferences;
use crate::state::ConsoleState;
use crate::upstream::Upload;
use crate::view::Part;
use crate::view::concept::SystemChoice;
use crate::view::listing::{Ask, Window};
use crate::view::sync::{Building, ReleasePage, ReleaseRow, ReleaseState};

/// The largest archive the import takes, the sync service's own default
/// `download_limit` of 4 GiB, which refuses a larger one in any case.
pub(crate) const UPLOAD_LIMIT: usize = 4 * 1024 * 1024 * 1024;

/// The filters of the releases list: `?state=`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub(crate) struct ReleaseFilters {
    /// The states a row may have; none keeps every row.
    #[serde(deserialize_with = "crate::view::listing::comma_list")]
    state: Vec<ReleaseState>,
}

/// The code system names the server publishes, which label the releases.
async fn system_names(state: &ConsoleState, held: &Held, request: &Request) -> Vec<SystemChoice> {
    let fhir = client(state, held);
    // NOTE: the code system names only label the rows; a root that cannot list its
    // systems leaves each one named by its canonical.
    choices(&fhir, Preferences::of(request).fhir_version)
        .await
        .map_or_else(|_unnamed| Vec::new(), |(_, named)| named)
}

/// `GET /releases`: the import being built, then the staged and the served
/// releases.
pub(crate) async fn index(
    state: Inject<ConsoleState>,
    Extension(held): Extension<Held>,
    Query(ask): Query<Ask>,
    Query(filters): Query<ReleaseFilters>,
    request: Request,
) -> Page {
    let fhir = client(&state, &held);
    let (releases, runs, systems) = tokio::join!(
        fhir.releases(),
        fhir.runs(),
        system_names(&state, &held, &request)
    );
    let rows = releases.map(|releases| {
        let rows = ReleaseRow::rows(&releases, &systems)
            .into_iter()
            .filter(|row| row.kept(&ask, &filters.state))
            .collect();
        Window::of(rows, &ask, ReleaseRow::order)
    });
    let building = runs.map(|runs| Building::of(&runs));
    inertia::render(
        "Releases/Index",
        props! {
            releases => Part::of(rows),
            building => Part::of(building),
            state => &filters.state,
        },
    )
}

/// `?name=`: the release a page or a write names.
#[derive(Debug, Deserialize)]
pub(crate) struct Named {
    /// The release's directory name.
    name: String,
}

/// `GET /release?name=`: one served release.
///
/// # Errors
///
/// A `404` when the service lists no served release of that name.
pub(crate) async fn show(
    state: Inject<ConsoleState>,
    Extension(held): Extension<Held>,
    Query(named): Query<Named>,
    request: Request,
) -> laravel::Result<Page> {
    let fhir = client(&state, &held);
    let (releases, runs, systems) = tokio::join!(
        fhir.releases(),
        fhir.runs(),
        system_names(&state, &held, &request)
    );
    // NOTE: the runs only name the import that built the release; a list that
    // fails leaves that unnamed, and the release still draws.
    let runs = runs.unwrap_or_default();
    let release = match releases {
        Ok(releases) => Ok(ReleasePage::of(&named.name, &releases, &runs, &systems)
            .ok_or_else(|| laravel::abort(404))?),
        Err(error) => Err(error),
    };
    Ok(inertia::render(
        "Releases/Show",
        props! {
            name => &named.name,
            release => Part::of(release),
        },
    ))
}

/// `POST /releases`: the import sheet's form.
#[laravel::input]
#[validate(authenticated)]
pub(crate) struct ImportInput {
    /// The lane: `rf2` or `fhir`.
    #[validate(required.message("lane"), one_of(["rf2", "fhir"]).message("lane"))]
    lane: String,
    /// What happens once it is built: `stage` or `serve`.
    #[validate(required.message("when"), one_of(["stage", "serve"]).message("when"))]
    when: String,
    /// The SHA-256 the publisher gives, 64 hexadecimal digits.
    #[validate(
        required.message("sha256"),
        regex(r"\A[0-9A-Fa-f]{64}\z").message("sha256")
    )]
    sha256: String,
    /// The archive.
    #[validate(required.message("file"), file.message("file"))]
    file: UploadedFile,
}

/// The field of the import sheet a refusal of the kind `problem` belongs
/// to.
fn import_field(problem: Option<&str>) -> &'static str {
    match problem {
        Some("digest-mismatch") => "sha256",
        Some("import-too-large" | "not-a-resource" | "import-interrupted") => "file",
        _other => "import",
    }
}

/// The name of an uploaded file the sync service takes: its last path
/// segment, as a browser may send a path.
fn file_name(file: &UploadedFile) -> String {
    let name = file.client_name();
    Path::new(name)
        .file_name()
        .and_then(std::ffi::OsStr::to_str)
        .unwrap_or(name)
        .to_owned()
}

/// `POST /releases`: imports the chosen archive and opens the run that
/// builds it.
///
/// # Errors
///
/// A `403` for a reader whose token carries no sync scope; a form that does
/// not validate, and an import the service refuses, go back to the sheet
/// with the refusal on its field.
pub(crate) async fn store(
    state: Inject<ConsoleState>,
    Extension(held): Extension<Held>,
    Authenticated(operator): Authenticated<Operator>,
    request: Request,
) -> laravel::Result<Redirect> {
    let fhir = syncer(&state, &held, &operator)?;
    let input: ImportInput = request.validate().await?;
    let opened = tokio::fs::File::open(input.file.path()).await;
    let Ok(file) = opened else {
        invalid!(file => "unreadable");
    };
    let import = Import {
        lane: if input.lane == "fhir" {
            ImportLane::Fhir
        } else {
            ImportLane::Rf2
        },
        when: if input.when == "serve" {
            When::Serve
        } else {
            When::Stage
        },
        sha256: input.sha256.to_ascii_lowercase(),
        file: file_name(&input.file),
        upload: Upload {
            file,
            length: input.file.size(),
        },
    };
    match fhir.import(import).await {
        Ok(run) => Ok(Redirect::to(run_page(&run.id)).with(STATUS, "importStarted")),
        Err(error) => {
            let problem = error.problem();
            let said = sync_refusal(&error);
            match import_field(problem.as_deref()) {
                "sha256" => invalid!(sha256 => said),
                "file" => invalid!(file => said),
                _import => invalid!(import => said),
            }
        }
    }
}

/// `POST /release/stop`: what the stop posts.
#[laravel::input]
#[validate(authenticated)]
pub(crate) struct StopInput {
    /// The release's directory name.
    #[validate(required.message("name"))]
    name: String,
}

/// `POST /release/stop`: takes a release out of the served set and opens
/// the run that did it.
///
/// # Errors
///
/// A `403` for a reader whose token carries no sync scope; a stop the
/// service refuses goes back with the problem named as `stop`.
pub(crate) async fn stop(
    state: Inject<ConsoleState>,
    Extension(held): Extension<Held>,
    Authenticated(operator): Authenticated<Operator>,
    request: Request,
) -> laravel::Result<Redirect> {
    let fhir = syncer(&state, &held, &operator)?;
    let input: StopInput = request.validate().await?;
    match fhir.stop_serving(&input.name).await {
        Ok(run) => Ok(Redirect::to(run_page(&run.id)).with(STATUS, "releaseStopped")),
        Err(error) => {
            let said = sync_refusal(&error);
            invalid!(stop => said);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::import_field;

    #[test]
    fn a_refused_import_lands_on_the_field_it_concerns() {
        assert_eq!("sha256", import_field(Some("digest-mismatch")));
        assert_eq!("file", import_field(Some("import-too-large")));
        assert_eq!("file", import_field(Some("not-a-resource")));
        assert_eq!("import", import_field(Some("run-in-progress")));
        assert_eq!("import", import_field(None));
    }
}
