// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The FHIR code system the site states for each OMOP vocabulary it loads.
//!
//! The export's `VOCABULARY` table names no FHIR system, and no publication
//! connects the two, so the build holds no list of its own: the site gives a
//! file with the columns `vocabulary_id` and `system`. An empty system says
//! that the vocabulary has none in FHIR. A vocabulary the file does not name
//! is reported and never guessed. No specification governs the form: our own
//! design.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// The header row of the file.
pub const HEADER: &str = "vocabulary_id,system";

/// A file that states no usable systems.
#[derive(Debug, thiserror::Error)]
pub enum SystemsError {
    /// The file does not read.
    #[error("cannot read the OMOP systems of {}", path.display())]
    Read {
        /// The file.
        path: PathBuf,
        /// The cause.
        #[source]
        source: std::io::Error,
    },
    /// The first row is not [`HEADER`].
    #[error("the OMOP systems open with the row `{HEADER}`")]
    Header,
    /// A row is not a vocabulary, a comma and a system.
    #[error("line {line} of the OMOP systems is no vocabulary, a comma and a system")]
    Row {
        /// The line, from 1.
        line: usize,
    },
    /// A system is no absolute URI.
    #[error("line {line} of the OMOP systems: `{system}` is no absolute URI")]
    NotAbsolute {
        /// The line, from 1.
        line: usize,
        /// The system as written.
        system: String,
    },
    /// A vocabulary is named twice.
    #[error("line {line} of the OMOP systems names the vocabulary `{vocabulary}` again")]
    Repeated {
        /// The line, from 1.
        line: usize,
        /// The vocabulary.
        vocabulary: String,
    },
    /// The export has no such vocabulary.
    #[error("the OMOP systems name the vocabulary `{vocabulary}`, which the export does not have")]
    Unknown {
        /// The vocabulary.
        vocabulary: String,
    },
}

/// The system of each vocabulary the site states, `None` for one that has no
/// system in FHIR.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Systems(BTreeMap<String, Option<String>>);

impl Systems {
    /// Reads the file at `path`.
    ///
    /// # Errors
    ///
    /// Returns [`SystemsError::Read`] when the file does not read, and the
    /// errors of [`Systems::parse`].
    pub fn read(path: &Path) -> Result<Self, SystemsError> {
        let text = std::fs::read_to_string(path).map_err(|source| SystemsError::Read {
            path: path.to_path_buf(),
            source,
        })?;
        Self::parse(&text)
    }

    /// Reads the rows of `text`.
    ///
    /// # Errors
    ///
    /// Returns the [`SystemsError`] of the first row that states nothing
    /// usable.
    pub fn parse(text: &str) -> Result<Self, SystemsError> {
        let mut rows = text
            .strip_prefix('\u{feff}')
            .unwrap_or(text)
            .lines()
            .enumerate();
        if rows.next().map(|(_, row)| row.trim()) != Some(HEADER) {
            return Err(SystemsError::Header);
        }
        let mut systems = BTreeMap::new();
        for (index, row) in rows.filter(|(_, row)| !row.trim().is_empty()) {
            let line = index.saturating_add(1);
            let (vocabulary, system) = row
                .split_once(',')
                .map(|(vocabulary, system)| (vocabulary.trim(), system.trim()))
                .filter(|(vocabulary, _)| !vocabulary.is_empty())
                .ok_or(SystemsError::Row { line })?;
            if !system.is_empty() && !crate::lab::is_absolute(system) {
                return Err(SystemsError::NotAbsolute {
                    line,
                    system: system.to_owned(),
                });
            }
            let stated = (!system.is_empty()).then(|| system.to_owned());
            if systems.insert(vocabulary.to_owned(), stated).is_some() {
                return Err(SystemsError::Repeated {
                    line,
                    vocabulary: vocabulary.to_owned(),
                });
            }
        }
        Ok(Self(systems))
    }

    /// Refuses a vocabulary `known`, the export's own list, does not have.
    ///
    /// # Errors
    ///
    /// Returns [`SystemsError::Unknown`] with the first such vocabulary.
    pub fn check<T>(&self, known: &BTreeMap<String, T>) -> Result<(), SystemsError> {
        match self.0.keys().find(|id| !known.contains_key(*id)) {
            Some(vocabulary) => Err(SystemsError::Unknown {
                vocabulary: vocabulary.clone(),
            }),
            None => Ok(()),
        }
    }

    /// The vocabularies of `held` with the system stated for each.
    #[must_use]
    pub fn stated<'a>(&'a self, held: &BTreeSet<&str>) -> BTreeMap<&'a str, &'a str> {
        self.0
            .iter()
            .filter(|(id, _)| held.contains(id.as_str()))
            .filter_map(|(id, system)| Some((id.as_str(), system.as_deref()?)))
            .collect()
    }

    /// The vocabularies of `held` stated to have no system in FHIR.
    #[must_use]
    pub fn without(&self, held: &BTreeSet<&str>) -> Vec<&str> {
        self.0
            .iter()
            .filter(|(id, system)| system.is_none() && held.contains(id.as_str()))
            .map(|(id, _)| id.as_str())
            .collect()
    }

    /// The vocabularies of `held` this file does not name.
    #[must_use]
    pub fn unstated(&self, held: &BTreeSet<&str>) -> Vec<String> {
        held.iter()
            .filter(|id| !self.0.contains_key(**id))
            .map(|id| (*id).to_owned())
            .collect()
    }
}
