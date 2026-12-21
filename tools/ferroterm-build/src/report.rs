// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The account of an RF2 build that `--report` asks for, as JSON Lines.
//!
//! The build writes one object per line as it goes: each stage as it starts,
//! each release file it took with its row count and sha256, and a last line
//! when it ends. A reader that follows the file while the build runs (the
//! sync service does) sees how far the build is, and once it ends, what it
//! read. Every line is written whole under one lock and flushed, so a reader
//! never meets half a line from two writers.
//!
//! The share done is the stages finished over the stage count, refined inside
//! the files stage by the bytes taken over the bytes to take. It counts work
//! done and never estimates time.
//!
//! No FHIR or SNOMED CT specification governs this: our own design.

use std::fs::File;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use sha2::{Digest, Sha256};

/// A stage of an RF2 build, in the order the build takes them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Stage {
    /// The release files are taken from the zip, or counted in place.
    Files,
    /// The rows are read and numbered.
    Read,
    /// The store, the hierarchy and the designation index are written.
    Index,
    /// The manifest naming the edition is written.
    Manifest,
}

impl Stage {
    /// Every stage, in order.
    const ALL: [Self; 4] = [Self::Files, Self::Read, Self::Index, Self::Manifest];

    /// The place of the stage, counted from 1.
    fn index(self) -> u8 {
        match self {
            Self::Files => 1,
            Self::Read => 2,
            Self::Index => 3,
            Self::Manifest => 4,
        }
    }
}

/// One file the build took: its path in the release, its rows, its size and
/// its digest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileRead {
    /// The path in the release, with `/` between its parts.
    pub path: String,
    /// The rows after the header line.
    pub rows: u64,
    /// The bytes it holds.
    pub bytes: u64,
    /// The sha256 of those bytes, in lower-case hex.
    pub sha256: String,
}

/// One line of the account.
#[derive(serde::Serialize)]
#[serde(tag = "event", rename_all = "kebab-case")]
enum Line<'a> {
    /// A stage starts.
    Stage {
        stage: Stage,
        index: u8,
        of: u8,
        percent: u8,
    },
    /// A file was taken.
    File {
        path: &'a str,
        rows: u64,
        bytes: u64,
        sha256: &'a str,
        percent: u8,
    },
    /// The build ended and its artifact is written.
    Done { percent: u8 },
}

/// The account file `--report` names, with what the files stage has taken.
#[derive(Debug)]
struct Sink {
    path: PathBuf,
    written: Mutex<Written>,
}

/// The account file and the bytes the files stage has taken and takes in
/// all, held under one lock so the shares are written in the order they rise.
#[derive(Debug)]
struct Written {
    file: File,
    taken: u64,
    to_take: u64,
}

/// The account of a build: written to a file when `--report` asks for one,
/// and nothing otherwise.
#[derive(Debug, Default)]
pub struct Account {
    sink: Option<Sink>,
}

/// The account file could not be written.
#[derive(Debug, thiserror::Error)]
#[error("cannot write the build report {path}")]
pub struct ReportError {
    /// The account file.
    path: PathBuf,
    /// Why it could not be written.
    #[source]
    source: io::Error,
}

impl Account {
    /// An account written to `path`, which is created or emptied.
    ///
    /// # Errors
    ///
    /// Returns [`ReportError`] when the file cannot be created.
    pub fn create(path: &Path) -> Result<Self, ReportError> {
        let file = File::create(path).map_err(|source| ReportError {
            path: path.to_path_buf(),
            source,
        })?;
        Ok(Self {
            sink: Some(Sink {
                path: path.to_path_buf(),
                written: Mutex::new(Written {
                    file,
                    taken: 0,
                    to_take: 0,
                }),
            }),
        })
    }

    /// Whether the account is written anywhere.
    #[must_use]
    pub const fn is_kept(&self) -> bool {
        self.sink.is_some()
    }

    /// Records that `stage` starts.
    ///
    /// # Errors
    ///
    /// Returns [`ReportError`] when the line cannot be written.
    pub fn stage(&self, stage: Stage) -> Result<(), ReportError> {
        self.write(|_| Line::Stage {
            stage,
            index: stage.index(),
            of: count(),
            percent: start_of(stage),
        })
    }

    /// Records that the files stage takes `bytes` in all, before the first
    /// file is taken.
    pub fn to_take(&self, bytes: u64) {
        if let Some(sink) = &self.sink {
            sink.written
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .to_take = bytes;
        }
    }

    /// Records a file the build took.
    ///
    /// # Errors
    ///
    /// Returns [`ReportError`] when the line cannot be written.
    pub fn file(&self, read: &FileRead) -> Result<(), ReportError> {
        self.write(|written| {
            written.taken = written.taken.saturating_add(read.bytes);
            let span = u128::from(start_of(Stage::Read).saturating_sub(start_of(Stage::Files)));
            let within = u128::from(written.taken.min(written.to_take))
                .saturating_mul(span)
                .checked_div(u128::from(written.to_take))
                .unwrap_or(span);
            Line::File {
                path: &read.path,
                rows: read.rows,
                bytes: read.bytes,
                sha256: &read.sha256,
                percent: start_of(Stage::Files)
                    .saturating_add(u8::try_from(within).unwrap_or(u8::MAX)),
            }
        })
    }

    /// Records that the build ended with its artifact written.
    ///
    /// # Errors
    ///
    /// Returns [`ReportError`] when the line cannot be written.
    pub fn done(&self) -> Result<(), ReportError> {
        self.write(|_| Line::Done { percent: 100 })
    }

    /// Writes the line `line` makes, whole, and flushes it, when the account
    /// is kept.
    fn write<'a>(&self, line: impl FnOnce(&mut Written) -> Line<'a>) -> Result<(), ReportError> {
        let Some(sink) = &self.sink else {
            return Ok(());
        };
        let failed = |source| ReportError {
            path: sink.path.clone(),
            source,
        };
        let mut written = sink.written.lock().unwrap_or_else(PoisonError::into_inner);
        let mut text = serde_json::to_vec(&line(&mut written))
            .map_err(|error| failed(io::Error::other(error)))?;
        text.push(b'\n');
        written.file.write_all(&text).map_err(failed)?;
        written.file.flush().map_err(failed)
    }
}

/// How many stages an RF2 build takes.
fn count() -> u8 {
    u8::try_from(Stage::ALL.len()).unwrap_or(u8::MAX)
}

/// The share done, in percent, as `stage` starts.
fn start_of(stage: Stage) -> u8 {
    let done = u16::from(stage.index().saturating_sub(1)).saturating_mul(100);
    u8::try_from(done.checked_div(u16::from(count())).unwrap_or(0)).unwrap_or(100)
}

/// A reader that hashes and counts the lines of what passes through it.
#[derive(Debug)]
pub struct Tally<R> {
    inner: R,
    hasher: Sha256,
    bytes: u64,
    newlines: u64,
    last: Option<u8>,
}

impl<R: Read> Tally<R> {
    /// A tally over `inner`.
    pub fn new(inner: R) -> Self {
        Self {
            inner,
            hasher: Sha256::new(),
            bytes: 0,
            newlines: 0,
            last: None,
        }
    }

    /// The file read through the tally, under `path`: its rows are its lines
    /// after the header, the last one counted whether or not a line break
    /// ends it.
    #[must_use]
    pub fn finish(self, path: String) -> FileRead {
        let open_line = u64::from(self.last.is_some_and(|byte| byte != b'\n'));
        FileRead {
            path,
            rows: self.newlines.saturating_add(open_line).saturating_sub(1),
            bytes: self.bytes,
            sha256: crate::package::hex(&self.hasher.finalize()),
        }
    }
}

impl<R: Read> Read for Tally<R> {
    #[expect(
        clippy::naive_bytecount,
        reason = "the compiler vectorises this count, and one count takes no new dependency"
    )]
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let read = self.inner.read(buf)?;
        let seen = buf.get(..read).unwrap_or_default();
        self.hasher.update(seen);
        self.bytes = self
            .bytes
            .saturating_add(u64::try_from(read).unwrap_or(u64::MAX));
        let lines = seen.iter().filter(|byte| **byte == b'\n').count();
        self.newlines = self
            .newlines
            .saturating_add(u64::try_from(lines).unwrap_or(u64::MAX));
        if let Some(byte) = seen.last() {
            self.last = Some(*byte);
        }
        Ok(read)
    }
}

#[cfg(test)]
mod tests {
    use std::io::Read;

    use super::{Account, FileRead, Stage, Tally};

    fn tally(bytes: &[u8]) -> FileRead {
        let mut tally = Tally::new(bytes);
        let mut sink = Vec::new();
        tally.read_to_end(&mut sink).expect("reads");
        tally.finish(String::from("Snapshot/x.txt"))
    }

    #[test]
    fn the_rows_are_the_lines_after_the_header() {
        assert_eq!(tally(b"id\tactive\r\n1\t1\r\n2\t0\r\n").rows, 2);
        assert_eq!(
            tally(b"id\tactive\r\n1\t1\r\n2\t0").rows,
            2,
            "a last line with no line break is a row"
        );
        assert_eq!(
            tally(b"id\tactive\r\n").rows,
            0,
            "a header alone holds no row"
        );
        assert_eq!(tally(b"").rows, 0);
    }

    #[test]
    fn the_digest_is_the_sha256_of_the_bytes() {
        let read = tally(b"abc");
        assert_eq!(
            read.sha256, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
            "FIPS 180-2 gives this digest for \"abc\""
        );
        assert_eq!(read.bytes, 3);
    }

    /// The share every line carries.
    #[derive(serde::Deserialize)]
    struct Share {
        percent: u64,
    }

    #[test]
    fn the_share_only_rises_through_the_stages() {
        let dir = tempfile::tempdir().expect("a directory");
        let path = dir.path().join("report.jsonl");
        let account = Account::create(&path).expect("an account");
        account.stage(Stage::Files).expect("a line");
        account.to_take(10);
        for name in ["a", "b"] {
            account
                .file(&FileRead {
                    path: name.to_owned(),
                    rows: 1,
                    bytes: 5,
                    sha256: String::from("00"),
                })
                .expect("a line");
        }
        for stage in [Stage::Read, Stage::Index, Stage::Manifest] {
            account.stage(stage).expect("a line");
        }
        account.done().expect("a line");
        let text = std::fs::read_to_string(&path).expect("the account");
        let percents: Vec<u64> = text
            .lines()
            .map(|line| {
                serde_json::from_str::<Share>(line)
                    .expect("one object a line")
                    .percent
            })
            .collect();
        assert_eq!(percents, [0, 12, 25, 25, 50, 75, 100]);
    }

    #[test]
    fn an_account_not_asked_for_writes_nothing() {
        let account = Account::default();
        assert!(!account.is_kept());
        assert!(account.stage(Stage::Files).is_ok());
        assert!(account.done().is_ok());
    }
}
