// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! A laboratory's test names over LOINC, loaded from one file.
//!
//! An instrument names a test by its maker's own code (OBX-3.1). Which LOINC
//! code that is, the maker publishes as a LIVD mapping (IICC, "Digital Format
//! for Publication of LOINC to Vendor IVD Test Results", Rev 2.0), or the
//! laboratory keeps in a list. The file becomes a FHIR package directory with
//! the `ConceptMap` `$translate` answers from and a `Provenance` that says
//! which file it came from and when. The person who loads it names the
//! system of the codes, since no file does.
//!
//! A file is taken whole or refused whole. LIVD's columns on specimen and
//! result help a person choose and are "not intended to be parsed by an IVD
//! Software System that automates the mapping", so a code with two LOINC codes
//! keeps both, and the build names them. No specification governs the command
//! or the directory: our own design.

pub mod options;
mod source;
mod write;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use options::Lab;

/// LOINC.
pub const LOINC: &str = "http://loinc.org";
/// The package name every directory of this source carries.
pub const PACKAGE: &str = "eu.ferroterm.lab-tests";

/// Why a file was refused, or not written.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The file does not read.
    #[error("cannot read {path}")]
    Read {
        /// The file.
        path: PathBuf,
        /// The cause.
        #[source]
        source: std::io::Error,
    },
    /// The table does not read, or lacks a column.
    #[error(transparent)]
    Sheet(#[from] ::classification::sheet::SheetError),
    /// The file is no JSON.
    #[error("{path} is not JSON")]
    Json {
        /// The file.
        path: PathBuf,
        /// The cause.
        #[source]
        source: serde_json::Error,
    },
    /// The `ConceptMap` is not one FHIR R4 defines.
    #[error("{path} is not a FHIR R4 ConceptMap")]
    Decode {
        /// The file.
        path: PathBuf,
        /// The cause.
        #[source]
        source: fhir_types::codec::DecodeError,
    },
    /// The file holds something this source does not read, or rows that are
    /// wrong.
    #[error("{path} is refused, nothing of it is loaded:\n  {}", problems.join("\n  "))]
    Refused {
        /// The file.
        path: PathBuf,
        /// What is wrong, one line each.
        problems: Vec<String>,
    },
    /// The file covers several instrument models and none was chosen.
    #[error(
        "the file covers {} instrument models, and two may use one code for two tests; name one with `--lab-model`:\n  {}",
        .0.len(),
        .0.join("\n  ")
    )]
    Models(Vec<String>),
    /// The file states no version, or several.
    #[error("the file names no one version of its list; name it with `--lab-version`")]
    NoVersion,
    /// An address is no absolute URI.
    #[error("`{option}` needs an absolute URI, and `{value}` is none")]
    Address {
        /// The option.
        option: &'static str,
        /// What it was given.
        value: String,
    },
    /// The directory to replace is no list this source wrote.
    #[error("{0} holds something else than a list of test names; it is left as it is")]
    Occupied(PathBuf),
    /// A file could not be written.
    #[error("cannot write {path}")]
    Write {
        /// The path.
        path: PathBuf,
        /// The cause.
        #[source]
        source: std::io::Error,
    },
}

/// One LOINC code a list gives a test, with where it stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Given {
    /// The LOINC code.
    pub code: String,
    /// Its name, as the file writes it.
    pub name: Option<String>,
    /// Where the file says so, and what it adds for a person to choose by:
    /// `row 7: Serum/Plasma, mmol/L`.
    pub places: Vec<String>,
}

/// One test of an instrument.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Test {
    /// The name the maker gives it.
    pub name: String,
    /// Every LOINC code the list gives it, in file order; none when the list
    /// has no LOINC code for it.
    pub loinc: Vec<Given>,
}

/// The tests of a list, by the code the instrument sends.
pub type Tests = BTreeMap<String, Test>;

/// What a load wrote.
#[derive(Debug)]
pub struct Report {
    /// The canonical of the `ConceptMap`.
    pub map: String,
    /// Its version.
    pub version: String,
    /// The directory the server reads.
    pub dir: PathBuf,
    /// The sha256 of the file, in lower-case hex.
    pub sha256: String,
    /// Whether an earlier list stood there.
    pub replaced: bool,
    /// Every test of the list.
    pub tests: Tests,
}

impl Report {
    /// The tests with more than one LOINC code, by the code the instrument
    /// sends.
    pub fn undecided(&self) -> impl Iterator<Item = (&str, &Test)> {
        self.tests
            .iter()
            .filter(|(_, test)| test.loinc.len() > 1)
            .map(|(code, test)| (code.as_str(), test))
    }
}

/// The name of the directory a list lands in under the index root: `lab-` and
/// the last part of the address `map`.
#[must_use]
pub fn child(map: &str) -> String {
    let last = map
        .trim_end_matches('/')
        .rsplit(['/', ':'])
        .next()
        .unwrap_or_default();
    let plain: String = last
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .take(56)
        .collect();
    format!("lab-{plain}")
}

/// Loads the list `lab` names into the directory `out`, in place of an earlier
/// one, or does nothing when `lab` names none.
///
/// # Errors
///
/// Returns [`Error`] when the file is refused or the directory cannot be
/// written. An earlier list then stands as it was.
pub fn build(lab: &Lab, out: &Path) -> Result<Option<Report>, Error> {
    let (Some(file), Some(system), Some(map)) = (&lab.lab_tests, &lab.lab_system, &lab.lab_map)
    else {
        return Ok(None);
    };
    for (option, value) in [("--lab-system", system), ("--lab-map", map)] {
        if !is_absolute(value) {
            return Err(Error::Address {
                option,
                value: value.clone(),
            });
        }
    }
    let bytes = std::fs::read(file).map_err(|source| Error::Read {
        path: file.clone(),
        source,
    })?;
    let list = source::read(file, &bytes, lab, system, map)?;
    let sha256: String = Sha256::digest(&bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let replaced = write::package(
        &list,
        &write::Address { system, map },
        &write::Origin {
            file: &file
                .file_name()
                .map_or_else(String::new, |name| name.to_string_lossy().into_owned()),
            sha256: &sha256,
        },
        out,
    )?;
    Ok(Some(Report {
        map: map.clone(),
        version: list.version,
        dir: out.to_path_buf(),
        sha256,
        replaced,
        tests: list.tests,
    }))
}

/// Whether `value` is an absolute URI without white space: a scheme, a colon
/// and more (RFC 3986 §4.3).
fn is_absolute(value: &str) -> bool {
    value.split_once(':').is_some_and(|(scheme, rest)| {
        scheme.starts_with(|c: char| c.is_ascii_alphabetic())
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
            && !rest.is_empty()
    }) && !value.contains(char::is_whitespace)
}
