// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! An import from `POST /releases`, from the first byte to the served set.
//!
//! The request holds the run until the digest is checked, so a refused
//! archive is refused in its own answer. From there the build runs on its
//! own, holding the run so no other run or import starts beside it, and its
//! record moves from step to step where `GET /runs/{id}` reads it. A cancel
//! ends the build; once the import has started to stage or serve, it runs to
//! its end.
//!
//! No FHIR or SNOMED CT specification governs this: our own design.

use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError};

use axum::body::{Body, HttpBody};
use http_body_util::BodyExt as _;
use terminology_syndication::download::{Sink, SinkError};
use terminology_syndication::model::Checksum;
use tokio::sync::{OwnedMutexGuard, watch};

use crate::build::{ACCOUNT_EXTENSION, Account, Build, BuildError};
use crate::import::{ImportLane, ImportReport, ImportRequest, ResourceError, Step, When};
use crate::record::{Outcome, RecordError, RunRecord, Summary, Trigger};
use crate::releases::Manifest;
use crate::state::{Lane, Staged};
use crate::{naming, reason};

use super::Service;

/// The source name an imported item is staged under.
const IMPORT_SOURCE: &str = "import";

/// An import in progress: how to cancel it and how to learn it ended.
#[derive(Debug)]
pub(super) struct Active {
    cancel: watch::Sender<bool>,
    done: watch::Receiver<bool>,
}

/// An import refused while its request was still open.
#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    /// Another run or import holds the service.
    #[error("another run or import is in progress")]
    Busy(#[source] tokio::sync::TryLockError),
    /// The archive is larger than the service takes.
    #[error("the archive is larger than the limit of {limit} bytes")]
    TooLarge {
        /// The limit, in bytes.
        limit: u64,
    },
    /// The request body ended before the archive arrived whole.
    #[error("the archive did not arrive whole")]
    Interrupted(#[source] axum::Error),
    /// The archive does not carry the digest the request gave.
    #[error("the archive does not carry the sha256 the request gave")]
    DigestMismatch(#[source] SinkError),
    /// The FHIR lane was given no terminology resource.
    #[error("the file is not a resource the FHIR lane takes")]
    NotAResource(#[source] ResourceError),
    /// The archive could not be written to the staging volume.
    #[error("the archive could not be written")]
    Write(#[source] SinkError),
}

/// What arrived, ready for its lane.
enum Received {
    /// An RF2 archive at this path, for the offline build.
    Rf2(PathBuf),
    /// A FHIR resource with its canonical and version identifier.
    Fhir {
        bytes: Vec<u8>,
        canonical: String,
        version: String,
    },
}

impl Service {
    /// Takes the archive `body` as `request` describes, checks its digest,
    /// and starts its build; answers the record as the build starts.
    ///
    /// # Errors
    ///
    /// Returns [`ImportError::Busy`] when another run or import is in
    /// progress, before the body is read, and the other variants of
    /// [`ImportError`] when the archive is refused; the record of a refused
    /// archive is closed as failed.
    pub async fn import(
        self: &Arc<Self>,
        request: &ImportRequest,
        body: Body,
    ) -> Result<RunRecord, ImportError> {
        let limit = self.config.download_limit.bytes();
        if HttpBody::size_hint(&body).lower() > limit {
            return Err(ImportError::TooLarge { limit });
        }
        let running = Arc::clone(&self.running)
            .try_lock_owned()
            .map_err(ImportError::Busy)?;
        let mut record = self.open_record(Trigger::Import);
        record.outcome = Outcome::Running;
        let mut report = ImportReport::new(request);
        record.import = Some(report.clone());
        tracing::info!(run = %record.id, lane = ?request.lane, "an import started");
        self.save(&record);
        let folder = self
            .config
            .downloads()
            .join(format!("import-{}", record.id));
        let received = self.receive(request, body, &folder, &mut report).await;
        let received = match received {
            Ok(received) => received,
            Err(error) => {
                record.import = Some(report);
                record.fail(reason(&error));
                self.close_import(&mut record).await;
                remove(&folder).await;
                return Err(error);
            }
        };
        record.import = Some(report);
        self.save(&record);
        let (cancel, cancelled) = watch::channel(false);
        let (finished, done) = watch::channel(false);
        self.imports
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(record.id.clone(), Active { cancel, done });
        let service = Arc::clone(self);
        let started = record.clone();
        tokio::spawn(async move {
            let id = record.id.clone();
            service
                .finish_import(record, received, folder, cancelled, running)
                .await;
            service
                .imports
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .remove(&id);
            finished.send_replace(true);
        });
        Ok(started)
    }

    /// Cancels the import `id` and answers its record once it has ended;
    /// answers `None` when no import of that id is in progress.
    ///
    /// # Errors
    ///
    /// Returns [`RecordError`] when the ended record does not read.
    pub async fn cancel(&self, id: &str) -> Result<Option<RunRecord>, RecordError> {
        let done = {
            let imports = self.imports.lock().unwrap_or_else(PoisonError::into_inner);
            let Some(active) = imports.get(id) else {
                return Ok(None);
            };
            active.cancel.send_replace(true);
            active.done.clone()
        };
        wait(done).await;
        self.records.read(id).map(Some)
    }

    /// Waits until the import `id` has ended; answers at once when none of
    /// that id is in progress.
    pub async fn settled(&self, id: &str) {
        let done = self
            .imports
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(id)
            .map(|active| active.done.clone());
        if let Some(done) = done {
            wait(done).await;
        }
    }

    /// Streams `body` into `folder`, checks its digest, and reads a FHIR
    /// resource for its identity.
    async fn receive(
        &self,
        request: &ImportRequest,
        body: Body,
        folder: &Path,
        report: &mut ImportReport,
    ) -> Result<Received, ImportError> {
        tokio::fs::create_dir_all(folder).await.map_err(|source| {
            ImportError::Write(SinkError::Write {
                path: folder.to_path_buf(),
                source,
            })
        })?;
        let archive = folder.join(&request.file);
        let expected = Checksum::Sha256(report.sha256.clone());
        let limit = self.config.download_limit.bytes();
        let mut sink = Sink::create(&archive, Some(&expected), limit)
            .await
            .map_err(ImportError::Write)?;
        if let Err(error) = stream(body, &mut sink, limit).await {
            report.bytes = sink.bytes();
            sink.discard().await;
            return Err(error);
        }
        report.bytes = sink.bytes();
        report.step = Step::Verify;
        sink.finish().await.map_err(|error| match error {
            SinkError::ChecksumMismatch { .. } => ImportError::DigestMismatch(error),
            SinkError::TooLarge { limit } => ImportError::TooLarge { limit },
            SinkError::Write { .. } => ImportError::Write(error),
        })?;
        match request.lane {
            ImportLane::Rf2 => {
                report.step = Step::Build;
                Ok(Received::Rf2(archive))
            }
            ImportLane::Fhir => {
                report.step = Step::Read;
                let bytes = tokio::fs::read(&archive).await.map_err(|source| {
                    ImportError::Write(SinkError::Write {
                        path: archive.clone(),
                        source,
                    })
                })?;
                let (canonical, version) =
                    crate::import::identify(&bytes).map_err(ImportError::NotAResource)?;
                report.release = Some(naming::resource_file_name(&canonical, &version));
                report.canonical = Some(canonical.clone());
                report.version = Some(version.clone());
                report.step = Step::Stage;
                Ok(Received::Fhir {
                    bytes,
                    canonical,
                    version,
                })
            }
        }
    }

    /// Builds what arrived, then stages or serves it, and closes the record.
    async fn finish_import(
        &self,
        mut record: RunRecord,
        received: Received,
        folder: PathBuf,
        mut cancel: watch::Receiver<bool>,
        running: OwnedMutexGuard<()>,
    ) {
        let staged = match received {
            Received::Rf2(archive) => self.build_import(&mut record, &archive, &mut cancel).await,
            Received::Fhir {
                bytes,
                canonical,
                version,
            } => self
                .stage_file(
                    &bytes,
                    IMPORT_SOURCE,
                    &canonical,
                    &version,
                    self.clock.now(),
                )
                .await
                .map_err(|error| record.fail(error)),
        };
        remove(&folder).await;
        let Ok(staged) = staged else {
            self.close_import(&mut record).await;
            drop(running);
            return;
        };
        if *cancel.borrow() {
            remove(&staged.path).await;
            record.cancel(String::from(
                "the import was cancelled before it was staged",
            ));
            self.close_import(&mut record).await;
            drop(running);
            return;
        }
        let when = record.import.as_ref().map(|import| import.when);
        let mut state = self.state.lock().await;
        if when == Some(When::Serve) {
            reach(&mut record, Step::Serve);
            self.save(&record);
            self.place(&mut state, vec![staged], &mut record).await;
        } else {
            state.pending.push(staged);
        }
        self.close(&mut state, &mut record, Trigger::Import).await;
        drop(state);
        drop(running);
    }

    /// Builds the RF2 archive of an import into staging, naming the release
    /// from the manifest the build wrote.
    async fn build_import(
        &self,
        record: &mut RunRecord,
        archive: &Path,
        cancel: &mut watch::Receiver<bool>,
    ) -> Result<Staged, ()> {
        let log = self.records.log_path(&record.id).map_err(|error| {
            record.fail(reason(&error));
        })?;
        let account = log.with_extension(ACCOUNT_EXTENSION);
        let out = self.config.staging.join(format!("import-{}", record.id));
        let build = Build {
            command: &self.config.build_command,
            archive,
            out: &out,
            log: &log,
            report: Some(&account),
        };
        let ended = crate::build::build_rf2(build, Some(cancel)).await;
        self.keep_account(record, &account).await;
        match ended {
            Ok(_) => {}
            Err(BuildError::Cancelled { .. }) => {
                remove(&out).await;
                record.cancel(String::from("the build was cancelled"));
                return Err(());
            }
            Err(error) => {
                record.fail(reason(&error));
                return Err(());
            }
        }
        let read = out.clone();
        let manifest = tokio::task::spawn_blocking(move || Manifest::of(&read))
            .await
            .ok()
            .flatten();
        let Some(manifest) = manifest else {
            record.fail(format!(
                "the build wrote no manifest into {}",
                out.display()
            ));
            return Err(());
        };
        let canonical = manifest.counted_under().to_owned();
        let version = manifest.version.unwrap_or_default();
        let name = naming::release_name(&canonical, &version);
        if let Some(import) = record.import.as_mut() {
            import.release = Some(name.clone());
            import.canonical = Some(canonical.clone());
            import.version = Some(version.clone());
        }
        reach(record, Step::Stage);
        self.save(record);
        Ok(Staged {
            source: String::from(IMPORT_SOURCE),
            lane: Lane::Index,
            path: out,
            target: self.config.index_root.join(name),
            replaced: None,
            canonical,
            version,
            date: self.clock.now(),
        })
    }

    /// The record of the run `id`, with the account of an import that is
    /// still building read into it.
    ///
    /// The record on disk moves only from step to step, so the files read
    /// and the share done come from the account the build is writing.
    ///
    /// # Errors
    ///
    /// Returns [`RecordError`] when the record does not read or the
    /// identifier is not one this service writes.
    pub async fn record(&self, id: &str) -> Result<RunRecord, RecordError> {
        let mut record = self.records.read(id)?;
        self.read_account(id, record.outcome, record.import.as_mut())
            .await?;
        Ok(record)
    }

    /// The summary of every run, newest first, with the account of an import
    /// that is still building read into it, as [`Service::record`] does.
    ///
    /// # Errors
    ///
    /// Returns [`RecordError`] when a record does not read.
    pub async fn summaries(&self) -> Result<Vec<Summary>, RecordError> {
        let mut summaries = self.records.summaries()?;
        for summary in &mut summaries {
            self.read_account(&summary.id, summary.outcome, summary.import.as_mut())
                .await?;
        }
        Ok(summaries)
    }

    /// Reads the account of the run `id` into `import` while it builds.
    async fn read_account(
        &self,
        id: &str,
        outcome: Outcome,
        import: Option<&mut ImportReport>,
    ) -> Result<(), RecordError> {
        let Some(import) =
            import.filter(|import| outcome == Outcome::Running && import.step == Step::Build)
        else {
            return Ok(());
        };
        let path = self.records.log_path(id)?.with_extension(ACCOUNT_EXTENSION);
        match Account::read(&path).await {
            Ok(account) => carry(import, account),
            Err(error) => {
                tracing::warn!(run = %id, %error, "the build's account does not read");
            }
        }
        Ok(())
    }

    /// Moves the account the build wrote at `path` into the import of
    /// `record`, writes the record, and then removes the file, so the record
    /// alone carries the account once the build ends.
    async fn keep_account(&self, record: &mut RunRecord, path: &Path) {
        match Account::read(path).await {
            Ok(account) => {
                if let Some(import) = record.import.as_mut() {
                    carry(import, account);
                }
                self.save(record);
                remove(path).await;
            }
            Err(error) => {
                tracing::warn!(run = %record.id, %error, "the build's account does not read");
            }
        }
    }

    /// Closes the record of an import under the state lock.
    async fn close_import(&self, record: &mut RunRecord) {
        let mut state = self.state.lock().await;
        self.close(&mut state, record, Trigger::Import).await;
    }
}

/// Puts what `account` says into `import`.
fn carry(import: &mut ImportReport, account: Account) {
    import.files = account.files;
    import.build = account.progress;
}

/// Moves the import of `record` on to `step`.
fn reach(record: &mut RunRecord, step: Step) {
    if let Some(import) = record.import.as_mut() {
        import.step = step;
    }
}

/// Writes every frame of `body` into `sink`.
async fn stream(mut body: Body, sink: &mut Sink, limit: u64) -> Result<(), ImportError> {
    while let Some(frame) = body.frame().await {
        let frame = frame.map_err(|error| {
            if past_limit(&error) {
                ImportError::TooLarge { limit }
            } else {
                ImportError::Interrupted(error)
            }
        })?;
        let Ok(data) = frame.into_data() else {
            continue;
        };
        sink.write(&data).await.map_err(|error| match error {
            SinkError::TooLarge { limit } => ImportError::TooLarge { limit },
            other => ImportError::Write(other),
        })?;
    }
    Ok(())
}

/// Whether the body failed because it passed the listener's body limit.
fn past_limit(error: &axum::Error) -> bool {
    let mut cause: Option<&(dyn core::error::Error + 'static)> = Some(error);
    while let Some(current) = cause {
        if current.is::<http_body_util::LengthLimitError>() {
            return true;
        }
        cause = current.source();
    }
    false
}

/// Waits until `done` holds `true`, or its sender is gone.
async fn wait(mut done: watch::Receiver<bool>) {
    // A sender that is gone ended its task, which is the same answer.
    let _ended = done.wait_for(|ended| *ended).await;
}

/// Removes a file or a directory an import left behind, logging a failure.
async fn remove(path: &Path) {
    let removed = match tokio::fs::metadata(path).await {
        Ok(found) if found.is_dir() => tokio::fs::remove_dir_all(path).await,
        Ok(_) => tokio::fs::remove_file(path).await,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    };
    if let Err(error) = removed {
        tracing::warn!(path = %path.display(), %error, "what an import left behind was not removed");
    }
}
