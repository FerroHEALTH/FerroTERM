// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The RF2 lane: the offline build, run as a subprocess.
//!
//! A SNOMED CT release arrives as one archive, and turning it into the
//! artifact the server reads is what `ferroterm-build` does. The service runs
//! it as a child process in the same image, writing into a staging directory,
//! and renames that directory into the index root only after the build
//! succeeds. A directory a build is still writing carries no manifest, so the
//! server passes over it while it is being written.
//!
//! What the build writes to its output and error streams goes to the run's
//! build log, which `GET /runs/{id}/log` serves. A build started for an
//! import can be cancelled, which ends the child process.
//!
//! No FHIR or SNOMED CT specification governs this: our own design.

use std::path::{Path, PathBuf};
use std::process::Stdio;

use tokio::sync::watch;

/// A build that did not produce an artifact.
#[derive(Debug, thiserror::Error)]
pub enum BuildError {
    /// The build binary did not start.
    #[error("{command} did not start")]
    Spawn {
        /// The binary the service tried to run.
        command: PathBuf,
        /// Why it did not start.
        #[source]
        source: std::io::Error,
    },
    /// The build ran and ended with a failure.
    #[error("{command} exited with {status} while building {archive}: {output}")]
    Failed {
        /// The binary that ran.
        command: PathBuf,
        /// The archive it was reading.
        archive: PathBuf,
        /// How it ended, as its exit status or the signal that ended it.
        status: String,
        /// The end of what it wrote to its build log.
        output: String,
    },
    /// The staging directory could not be prepared.
    #[error("cannot prepare the staging directory {path}")]
    Staging {
        /// The directory the service was preparing.
        path: PathBuf,
        /// Why it could not be prepared.
        #[source]
        source: std::io::Error,
    },
    /// The build log could not be opened.
    #[error("cannot write the build log {path}")]
    Log {
        /// The log file.
        path: PathBuf,
        /// Why it could not be opened.
        #[source]
        source: std::io::Error,
    },
    /// The build was cancelled, and the child process ended.
    #[error("the build of {archive} was cancelled")]
    Cancelled {
        /// The archive it was reading.
        archive: PathBuf,
    },
}

/// One finished build.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildReport {
    /// Where the artifact was written.
    pub out: PathBuf,
    /// How long the build took.
    pub duration_ms: u64,
}

/// One build to run: the binary, the archive, where it writes and where its
/// output goes.
#[derive(Debug, Clone, Copy)]
pub struct Build<'a> {
    /// The offline build binary.
    pub command: &'a Path,
    /// The RF2 archive it reads.
    pub archive: &'a Path,
    /// The staging directory it writes the artifact into.
    pub out: &'a Path,
    /// The build log its output and error streams are appended to.
    pub log: &'a Path,
}

/// Builds the RF2 archive of `build`, ending the child process when `cancel`
/// turns `true`.
///
/// The staging directory is removed first, so a directory a previous run left
/// behind is never mistaken for part of this build. The service writes nothing
/// but staging directories there.
///
/// # Errors
///
/// Returns [`BuildError::Staging`] when the staging directory cannot be
/// prepared, [`BuildError::Log`] when the build log cannot be opened,
/// [`BuildError::Spawn`] when the build binary does not start,
/// [`BuildError::Cancelled`] when the build was cancelled, and
/// [`BuildError::Failed`] when it ends with a failure.
pub async fn build_rf2(
    build: Build<'_>,
    cancel: Option<&mut watch::Receiver<bool>>,
) -> Result<BuildReport, BuildError> {
    prepare(build.out).await?;
    let (stdout, stderr) = log_streams(build.log).await?;
    let started = std::time::Instant::now();
    let mut child = tokio::process::Command::new(build.command)
        .arg("--rf2")
        .arg(build.archive)
        .arg("--out")
        .arg(build.out)
        .stdin(Stdio::null())
        .stdout(stdout)
        .stderr(stderr)
        .kill_on_drop(true)
        .spawn()
        .map_err(|source| BuildError::Spawn {
            command: build.command.to_path_buf(),
            source,
        })?;
    let status = match cancel {
        Some(cancel) => {
            tokio::select! {
                status = child.wait() => status,
                () = cancelled(cancel) => {
                    if let Err(error) = child.kill().await {
                        tracing::warn!(%error, "the cancelled build did not end");
                    }
                    return Err(BuildError::Cancelled { archive: build.archive.to_path_buf() });
                }
            }
        }
        None => child.wait().await,
    }
    .map_err(|source| BuildError::Spawn {
        command: build.command.to_path_buf(),
        source,
    })?;
    let duration_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    if !status.success() {
        let written = tokio::fs::read(build.log).await.unwrap_or_default();
        return Err(BuildError::Failed {
            command: build.command.to_path_buf(),
            archive: build.archive.to_path_buf(),
            status: status.to_string(),
            output: tail(&String::from_utf8_lossy(&written)),
        });
    }
    Ok(BuildReport {
        out: build.out.to_path_buf(),
        duration_ms,
    })
}

/// Completes once `cancel` holds `true`, and never when its sender is gone.
async fn cancelled(cancel: &mut watch::Receiver<bool>) {
    if cancel.wait_for(|cancelled| *cancelled).await.is_err() {
        core::future::pending::<()>().await;
    }
}

/// The build log opened for appending, once for each stream of the child.
async fn log_streams(log: &Path) -> Result<(Stdio, Stdio), BuildError> {
    let failed = |source| BuildError::Log {
        path: log.to_path_buf(),
        source,
    };
    if let Some(parent) = log.parent() {
        tokio::fs::create_dir_all(parent).await.map_err(failed)?;
    }
    let file = tokio::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log)
        .await
        .map_err(failed)?
        .into_std()
        .await;
    let second = file.try_clone().map_err(failed)?;
    Ok((Stdio::from(file), Stdio::from(second)))
}

/// Empties the staging directory `out` and creates it.
async fn prepare(out: &Path) -> Result<(), BuildError> {
    match tokio::fs::remove_dir_all(out).await {
        Ok(()) => {}
        Err(source) if source.kind() == std::io::ErrorKind::NotFound => {}
        Err(source) => {
            return Err(BuildError::Staging {
                path: out.to_path_buf(),
                source,
            });
        }
    }
    if let Some(parent) = out.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|source| BuildError::Staging {
                path: parent.to_path_buf(),
                source,
            })?;
    }
    Ok(())
}

/// The last 4000 characters of `text`, so one build cannot fill a record.
fn tail(text: &str) -> String {
    let count = text.chars().count();
    text.chars()
        .skip(count.saturating_sub(4000))
        .collect::<String>()
        .trim()
        .to_owned()
}

#[cfg(test)]
#[expect(clippy::panic_in_result_fn, reason = "test assertions")]
mod tests {
    use super::{Build, build_rf2, tail};

    #[tokio::test]
    async fn a_build_that_does_not_start_is_reported() -> Result<(), Box<dyn core::error::Error>> {
        let dir = tempfile::tempdir()?;
        let built = build_rf2(
            Build {
                command: &dir.path().join("no-such-build-binary"),
                archive: &dir.path().join("release.zip"),
                out: &dir.path().join("staging").join("out"),
                log: &dir.path().join("records").join("run.log"),
            },
            None,
        )
        .await;
        assert!(
            built.is_err(),
            "a build binary that is not there is a failure the run reports"
        );
        Ok(())
    }

    #[test]
    fn a_long_build_log_is_clipped_to_its_end() {
        let long = format!("{}{}", "x".repeat(9000), "the last line");
        let clipped = tail(&long);
        assert_eq!(
            clipped.chars().count(),
            4000,
            "one build cannot fill a run record"
        );
        assert!(
            clipped.ends_with("the last line"),
            "the end of the log is kept"
        );
    }
}
