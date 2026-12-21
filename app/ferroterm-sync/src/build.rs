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
//! import can be cancelled, which ends the child process, and writes an
//! account of its stages and the files it read (`--report`), which the
//! import's run record carries.
//!
//! No FHIR or SNOMED CT specification governs this: our own design.

use std::path::{Path, PathBuf};
use std::process::Stdio;

use tokio::sync::watch;

use crate::import::{BuildProgress, BuildStage, FileRead};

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

/// The extension of the account a build writes beside its build log.
pub const ACCOUNT_EXTENSION: &str = "build.jsonl";

/// What the account the build writes with `--report` says so far: the files
/// it read and how far it is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Account {
    /// The release files read, sorted by path.
    pub files: Vec<FileRead>,
    /// How far the build is, once it has said.
    pub progress: Option<BuildProgress>,
}

/// One line of the account, as `ferroterm-build --report` writes it.
#[derive(serde::Deserialize)]
#[serde(tag = "event", rename_all = "kebab-case", deny_unknown_fields)]
enum Line {
    /// A stage starts.
    Stage {
        stage: BuildStage,
        index: u8,
        of: u8,
        percent: u8,
    },
    /// A file was read.
    File {
        path: String,
        rows: u64,
        bytes: u64,
        sha256: String,
        percent: u8,
    },
    /// The build ended with its artifact written.
    Done { percent: u8 },
}

impl Account {
    /// The account the bytes `written` hold.
    ///
    /// Only whole lines are read, so a line the build is still writing waits
    /// for the next read; the account stops at the first line that does not
    /// parse, so it never says more than the build wrote.
    #[must_use]
    pub fn parse(written: &[u8]) -> Self {
        let mut account = Self::default();
        let whole = written
            .iter()
            .rposition(|byte| *byte == b'\n')
            .and_then(|end| written.get(..end))
            .unwrap_or_default();
        for line in whole.split(|byte| *byte == b'\n') {
            let Ok(line) = serde_json::from_slice::<Line>(line) else {
                tracing::warn!("the build's account holds a line that does not parse");
                break;
            };
            account.take(line);
        }
        account.files.sort_by(|a, b| a.path.cmp(&b.path));
        account
    }

    /// Reads the account at `path`; one the build has not written yet is
    /// empty.
    ///
    /// # Errors
    ///
    /// Returns the error of reading the file, other than its absence.
    pub async fn read(path: &Path) -> std::io::Result<Self> {
        match tokio::fs::read(path).await {
            Ok(written) => Ok(Self::parse(&written)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(error),
        }
    }

    /// Moves the account on by `line`.
    fn take(&mut self, line: Line) {
        match line {
            Line::Stage {
                stage,
                index,
                of,
                percent,
            } => {
                self.progress = Some(BuildProgress {
                    stage,
                    index,
                    of,
                    percent,
                });
            }
            Line::File {
                path,
                rows,
                bytes,
                sha256,
                percent,
            } => {
                self.files.push(FileRead {
                    path,
                    rows,
                    bytes,
                    sha256,
                });
                if let Some(progress) = self.progress.as_mut() {
                    progress.percent = percent;
                }
            }
            Line::Done { percent } => {
                if let Some(progress) = self.progress.as_mut() {
                    progress.stage = BuildStage::Done;
                    progress.index = progress.of;
                    progress.percent = percent;
                }
            }
        }
    }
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
    /// The file the build writes its account to, for a build whose
    /// progress and files a record shows.
    pub report: Option<&'a Path>,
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
    let mut command = tokio::process::Command::new(build.command);
    command
        .arg("--rf2")
        .arg(build.archive)
        .arg("--out")
        .arg(build.out);
    if let Some(report) = build.report {
        command.arg("--report").arg(report);
    }
    let mut child = command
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
    use super::{Account, Build, build_rf2, tail};
    use crate::import::{BuildProgress, BuildStage};

    const STAGE: &str = r#"{"event":"stage","stage":"read","index":2,"of":4,"percent":25}"#;

    #[test]
    fn the_account_stops_at_a_line_that_does_not_parse() {
        let written =
            format!("{STAGE}\n{{\"event\":\"unknown\"}}\n{{\"event\":\"done\",\"percent\":100}}\n");
        let account = Account::parse(written.as_bytes());
        assert_eq!(
            account.progress,
            Some(BuildProgress {
                stage: BuildStage::Read,
                index: 2,
                of: 4,
                percent: 25,
            }),
            "nothing after the line that does not parse is taken"
        );
    }

    #[test]
    fn the_end_of_the_build_is_its_last_stage() {
        let written = format!("{STAGE}\n{{\"event\":\"done\",\"percent\":100}}\n");
        let progress = Account::parse(written.as_bytes()).progress;
        assert_eq!(
            progress.map(|progress| (progress.stage, progress.index, progress.percent)),
            Some((BuildStage::Done, 4, 100))
        );
    }

    #[test]
    fn an_empty_account_says_nothing() {
        assert_eq!(Account::parse(b""), Account::default());
        assert_eq!(
            Account::parse(STAGE.as_bytes()),
            Account::default(),
            "a line with no line break is still being written"
        );
    }

    #[tokio::test]
    async fn a_build_that_does_not_start_is_reported() -> Result<(), Box<dyn core::error::Error>> {
        let dir = tempfile::tempdir()?;
        let built = build_rf2(
            Build {
                command: &dir.path().join("no-such-build-binary"),
                archive: &dir.path().join("release.zip"),
                out: &dir.path().join("staging").join("out"),
                log: &dir.path().join("records").join("run.log"),
                report: None,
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
