// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! What the server reads, and taking a release out of it.
//!
//! `GET /releases` lists the releases under the index root and what waits in
//! staging. `POST /releases/{name}/stop` moves one release out of the index
//! root and asks the server to reload, which takes it out of the served set;
//! the last release of a code system is refused, so stopping never leaves a
//! code system unserved. The release is kept under the staging directory,
//! never deleted, and a refused reload puts it back.
//!
//! No FHIR or SNOMED CT specification governs this: our own design.

use std::path::PathBuf;

use crate::reason;
use crate::record::{RunRecord, Stopped, Trigger};
use crate::releases::{ReleasesError, Served};
use crate::state::Lane;

use super::Service;

/// What the server reads and what waits for it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Releases {
    /// The releases under the index root, by code system, newest first.
    pub served: Vec<Served>,
    /// The items staged and waiting for `POST /activate`.
    pub staged: Vec<Waiting>,
}

/// One staged item waiting for activation.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Waiting {
    /// Where it came from: a source's name, or `import`.
    pub source: String,
    /// The lane that produced it.
    pub lane: Lane,
    /// The canonical identifier of the content item.
    pub canonical: String,
    /// The version identifier of the content item.
    pub version: String,
}

/// A release that cannot be stopped.
#[derive(Debug, thiserror::Error)]
pub enum StopError {
    /// Another run or import holds the service.
    #[error("another run or import is in progress")]
    Busy(#[source] tokio::sync::TryLockError),
    /// No release of that name is under the index root.
    #[error("no release named {name} is served")]
    NotServed {
        /// The name that was asked for.
        name: String,
    },
    /// The release is the only one of its code system the server reads.
    #[error("{name} is the last release of {system} the server reads")]
    LastServed {
        /// The release.
        name: String,
        /// Its code system.
        system: String,
    },
    /// The index root does not list.
    #[error(transparent)]
    Releases(#[from] ReleasesError),
}

impl Service {
    /// What the server reads and what waits in staging.
    ///
    /// # Errors
    ///
    /// Returns [`ReleasesError`] when the index root does not list.
    pub async fn releases(&self) -> Result<Releases, ReleasesError> {
        let served = self.served().await?.into_values().flatten().collect();
        let staged = self
            .state
            .lock()
            .await
            .pending
            .iter()
            .map(|item| Waiting {
                source: item.source.clone(),
                lane: item.lane,
                canonical: item.canonical.clone(),
                version: item.version.clone(),
            })
            .collect();
        Ok(Releases { served, staged })
    }

    /// Takes the release `name` out of the served set.
    ///
    /// The record says how it ended: a refused reload puts the release back
    /// and fails the record.
    ///
    /// # Errors
    ///
    /// Returns [`StopError::Busy`] when another run or import is in progress,
    /// [`StopError::NotServed`] when no release of that name is served,
    /// [`StopError::LastServed`] when it is the last of its code system, and
    /// [`StopError::Releases`] when the index root does not list.
    pub async fn stop_serving(&self, name: &str) -> Result<RunRecord, StopError> {
        let not_served = || StopError::NotServed {
            name: name.to_owned(),
        };
        if !crate::releases::is_release_name(name) {
            return Err(not_served());
        }
        let running = self.running.try_lock().map_err(StopError::Busy)?;
        let served = self.served().await?;
        let (siblings, release) = served
            .values()
            .find_map(|releases| {
                releases
                    .iter()
                    .find(|release| release.name == name)
                    .map(|release| (releases.len(), release.clone()))
            })
            .ok_or_else(not_served)?;
        if siblings < 2 {
            return Err(StopError::LastServed {
                name: release.name,
                system: release.system,
            });
        }
        let mut record = self.open_record(Trigger::StopServing);
        tracing::info!(run = %record.id, release = name, "stopping a release");
        let kept = self
            .config
            .staging
            .join("retired")
            .join(format!("{name}-{}", record.id));
        self.retire(&release, kept, &mut record).await;
        let mut state = self.state.lock().await;
        self.close(&mut state, &mut record, Trigger::StopServing)
            .await;
        drop(state);
        drop(running);
        Ok(record)
    }

    /// Moves `release` to `kept` and reloads, moving it back when the reload
    /// is refused.
    async fn retire(&self, release: &Served, kept: PathBuf, record: &mut RunRecord) {
        if let Some(parent) = kept.parent()
            && let Err(error) = tokio::fs::create_dir_all(parent).await
        {
            record.fail(format!("cannot use {}: {error}", parent.display()));
            return;
        }
        if let Err(error) = tokio::fs::rename(&release.path, &kept).await {
            record.fail(format!("cannot move {}: {error}", release.path.display()));
            return;
        }
        match self.admin.reload().await {
            Ok(reply) => {
                record.activation.reloads.push(reply);
                record.stopped = Some(Stopped {
                    name: release.name.clone(),
                    system: release.system.clone(),
                    version: release.version.clone(),
                    kept,
                });
            }
            Err(error) => {
                record.activation.reloads.extend(error.reply());
                if let Err(back) = tokio::fs::rename(&kept, &release.path).await {
                    tracing::error!(error = %back, "the stopped release was not put back");
                } else {
                    record.activation.rolled_back = true;
                }
                let text = reason(&error);
                record.activation.error = Some(text.clone());
                record.fail(text);
            }
        }
    }

    /// The releases under the index root, read off the runtime.
    async fn served(
        &self,
    ) -> Result<std::collections::BTreeMap<String, Vec<Served>>, ReleasesError> {
        let root = self.config.index_root.clone();
        let failed = root.clone();
        tokio::task::spawn_blocking(move || crate::releases::served(&root))
            .await
            .unwrap_or_else(|error| {
                Err(ReleasesError {
                    path: failed,
                    source: std::io::Error::other(error),
                })
            })
    }
}
