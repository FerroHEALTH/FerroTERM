// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The account `--report` writes of an RF2 build: the stages in order, the
//! files taken with rows and sha256 that match their bytes, and a share that
//! only rises. No specification governs the account: our own design.

use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use clap::Parser;
use ferroterm_build::{Cli, RunError};
use sha2::{Digest, Sha256};

use crate::archive::{walk, zip_release};
use crate::fixture::write_release;

/// One line of the account, as a reader takes it.
#[derive(Debug, serde::Deserialize)]
#[serde(tag = "event", rename_all = "kebab-case", deny_unknown_fields)]
enum Line {
    Stage {
        stage: String,
        index: u8,
        of: u8,
        percent: u8,
    },
    File {
        path: String,
        rows: u64,
        bytes: u64,
        sha256: String,
        percent: u8,
    },
    Done {
        percent: u8,
    },
}

impl Line {
    fn percent(&self) -> u8 {
        match self {
            Self::Stage { percent, .. } | Self::File { percent, .. } | Self::Done { percent } => {
                *percent
            }
        }
    }
}

/// Builds `input` with `--report`, and returns the account's lines.
fn account_of(input: &Path) -> Vec<Line> {
    let scratch = tempfile::tempdir().expect("tempdir");
    let report = scratch.path().join("build.jsonl");
    let out = scratch.path().join("out");
    let cli = Cli::parse_from([
        "ferroterm-build".as_ref(),
        "--rf2".as_ref(),
        input.as_os_str(),
        "--report".as_ref(),
        report.as_os_str(),
    ]);
    ferroterm_build::run_into(&cli, &out).expect("builds");
    fs::read_to_string(&report)
        .expect("the account")
        .lines()
        .map(|line| serde_json::from_str(line).expect("one line, one object"))
        .collect()
}

/// The files of the release under `root`, each as the account names it under
/// `prefix`, with its rows and sha256 counted here from its bytes.
fn expected_files(root: &Path, prefix: &str) -> Vec<(String, u64, u64, String)> {
    let mut files: Vec<(String, u64, u64, String)> = walk(root)
        .into_iter()
        .map(|path| {
            let bytes = fs::read(&path).expect("reads");
            let relative = path.strip_prefix(root).expect("under root");
            let lines = bytes
                .split(|byte| *byte == b'\n')
                .filter(|l| !l.is_empty())
                .count();
            let digest = Sha256::digest(&bytes)
                .iter()
                .fold(String::new(), |mut hex, byte| {
                    write!(hex, "{byte:02x}").expect("a String takes every write");
                    hex
                });
            (
                format!("{prefix}{}", relative.display()),
                u64::try_from(lines - 1).expect("fits"),
                u64::try_from(bytes.len()).expect("fits"),
                digest,
            )
        })
        .collect();
    files.sort();
    files
}

/// The files the account names, sorted by path.
fn files_of(lines: &[Line]) -> Vec<(String, u64, u64, String)> {
    let mut files: Vec<(String, u64, u64, String)> = lines
        .iter()
        .filter_map(|line| match line {
            Line::File {
                path,
                rows,
                bytes,
                sha256,
                ..
            } => Some((path.clone(), *rows, *bytes, sha256.clone())),
            _ => None,
        })
        .collect();
    files.sort();
    files
}

/// The stages the account names, in the order it names them.
fn stages_of(lines: &[Line]) -> Vec<(String, u8, u8)> {
    lines
        .iter()
        .filter_map(|line| match line {
            Line::Stage {
                stage, index, of, ..
            } => Some((stage.clone(), *index, *of)),
            _ => None,
        })
        .collect()
}

fn assert_stages_and_share(lines: &[Line]) {
    assert_eq!(
        stages_of(lines),
        [
            (String::from("files"), 1, 4),
            (String::from("read"), 2, 4),
            (String::from("index"), 3, 4),
            (String::from("manifest"), 4, 4),
        ],
        "the stages arrive in the order the build takes them"
    );
    assert!(
        matches!(lines.last(), Some(Line::Done { percent: 100 })),
        "the account ends with the build"
    );
    assert!(
        lines
            .windows(2)
            .all(|pair| pair.first().map(Line::percent) <= pair.get(1).map(Line::percent)),
        "the share only rises: {lines:?}"
    );
}

#[test]
fn a_zip_build_accounts_for_every_snapshot_file_it_took() {
    let release = tempfile::tempdir().expect("tempdir");
    let tree = release.path().join("tree");
    write_release(&tree);
    let zip = release.path().join("release.zip");
    zip_release(&tree, &zip);
    let lines = account_of(&zip);
    assert_eq!(
        files_of(&lines),
        expected_files(&tree, "SnomedCT_Test/"),
        "each Snapshot file is named by its path in the zip, with its rows and sha256; the Full tree is not taken"
    );
    assert_stages_and_share(&lines);
}

#[test]
fn a_directory_build_accounts_for_its_files_in_place() {
    let release = tempfile::tempdir().expect("tempdir");
    write_release(release.path());
    let lines = account_of(release.path());
    assert_eq!(
        files_of(&lines),
        expected_files(release.path(), ""),
        "each Snapshot file is named by its path in the release directory"
    );
    assert_stages_and_share(&lines);
}

#[test]
fn a_report_is_an_account_of_an_rf2_build_alone() {
    let scratch = tempfile::tempdir().expect("tempdir");
    let cli = Cli::parse_from([
        "ferroterm-build",
        "--loinc",
        "Loinc_2.81.zip",
        "--report",
        "build.jsonl",
    ]);
    assert!(
        matches!(
            ferroterm_build::run_into(&cli, scratch.path()),
            Err(RunError::Misplaced {
                option: "--report",
                needs: "--rf2"
            })
        ),
        "--report is refused beside a source other than --rf2"
    );
    assert!(
        Cli::try_parse_from(["ferroterm-build", "--report", "build.jsonl"]).is_err(),
        "--report alone is refused by the command line"
    );
}
