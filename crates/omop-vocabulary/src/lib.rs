// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! OMOP Standardized Vocabularies export reading.
//!
//! Locates the tables of an unpacked vocabulary export, one tab-delimited file
//! per table with a header row as OHDSI Athena delivers them, and reads them
//! streaming into typed rows by the column names of the OMOP CDM v5.4
//! vocabulary tables (<https://ohdsi.github.io/CommonDataModel/cdm54.html>).
//! The release is the `vocabulary_version` of the `None` vocabulary row, which
//! names the release of the whole export.
#![doc(test(attr(deny(warnings))))]

pub mod row;

use std::fs::File;
use std::path::{Path, PathBuf};

use crate::row::{
    Concept, ConceptClass, ConceptRelationship, Domain, FromRecord, Relationship, Synonym,
    Vocabulary,
};

/// A failure to read an export.
#[derive(Debug, thiserror::Error)]
pub enum VocabularyError {
    /// The export directory or one of its tables cannot be read.
    #[error("cannot read {path}")]
    Read {
        /// The directory or table.
        path: PathBuf,
        /// The cause.
        #[source]
        source: std::io::Error,
    },
    /// A table the reader needs is not in the export.
    #[error("the export in {dir} has no {table}")]
    NoTable {
        /// The export directory.
        dir: PathBuf,
        /// The table's file name.
        table: &'static str,
    },
    /// A table does not parse as tab-delimited text.
    #[error("cannot parse {path}")]
    Parse {
        /// The table.
        path: PathBuf,
        /// The cause.
        #[source]
        source: csv::Error,
    },
    /// The header row lacks a column the table defines.
    #[error("{path}: the header has no `{column}` column")]
    Column {
        /// The table.
        path: PathBuf,
        /// The column looked for.
        column: &'static str,
    },
    /// A field of a row is malformed.
    #[error("{path}:{line}: {fault}")]
    Row {
        /// The table.
        path: PathBuf,
        /// The 1-based line, the header being line 1.
        line: u64,
        /// What is wrong with the field.
        #[source]
        fault: Fault,
    },
}

/// What is wrong with a field.
#[derive(Debug, thiserror::Error)]
pub enum Fault {
    /// The field is not UTF-8.
    #[error("a field is not UTF-8")]
    Utf8(#[source] std::str::Utf8Error),
    /// An identifier is not a number.
    #[error("`{value}` is not an identifier")]
    Identifier {
        /// The value.
        value: String,
        /// The cause.
        #[source]
        source: std::num::ParseIntError,
    },
    /// A date is neither `YYYYMMDD` nor `YYYY-MM-DD`.
    #[error("`{value}` is not a date")]
    Date {
        /// The value.
        value: String,
    },
    /// A flag is neither `0` nor `1`.
    #[error("`{value}` is not a flag")]
    Flag {
        /// The value.
        value: String,
    },
}

/// The concepts, `CONCEPT.csv`.
pub const CONCEPT: &str = "CONCEPT.csv";
/// The synonyms, `CONCEPT_SYNONYM.csv`.
pub const CONCEPT_SYNONYM: &str = "CONCEPT_SYNONYM.csv";
/// The relationships between concepts, `CONCEPT_RELATIONSHIP.csv`.
pub const CONCEPT_RELATIONSHIP: &str = "CONCEPT_RELATIONSHIP.csv";
/// The relationship types, `RELATIONSHIP.csv`.
pub const RELATIONSHIP: &str = "RELATIONSHIP.csv";
/// The vocabularies, `VOCABULARY.csv`.
pub const VOCABULARY: &str = "VOCABULARY.csv";
/// The domains, `DOMAIN.csv`.
pub const DOMAIN: &str = "DOMAIN.csv";
/// The concept classes, `CONCEPT_CLASS.csv`.
pub const CONCEPT_CLASS: &str = "CONCEPT_CLASS.csv";

/// The vocabulary whose row names the release of the whole export.
pub const RELEASE_VOCABULARY: &str = "None";

/// An unpacked export: the tables in one directory, as Athena unpacks them.
#[derive(Debug, Clone)]
pub struct Export {
    dir: PathBuf,
    tables: Vec<PathBuf>,
}

impl Export {
    /// Opens the export in `dir`.
    ///
    /// # Errors
    ///
    /// Returns [`VocabularyError`] when the directory does not read or has no
    /// `CONCEPT.csv`.
    pub fn open(dir: &Path) -> Result<Self, VocabularyError> {
        let read = |source| VocabularyError::Read {
            path: dir.to_path_buf(),
            source,
        };
        let mut tables = std::fs::read_dir(dir)
            .map_err(read)?
            .map(|entry| entry.map(|e| e.path()).map_err(read))
            .collect::<Result<Vec<PathBuf>, VocabularyError>>()?;
        tables.retain(|p| p.is_file());
        tables.sort();
        let export = Self {
            dir: dir.to_path_buf(),
            tables,
        };
        export.table(CONCEPT)?;
        Ok(export)
    }

    /// The export directory.
    #[must_use]
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The path of `table`, its file name compared without case.
    ///
    /// # Errors
    ///
    /// Returns [`VocabularyError::NoTable`] when the export has no such table.
    pub fn table(&self, table: &'static str) -> Result<PathBuf, VocabularyError> {
        self.find(table).ok_or_else(|| VocabularyError::NoTable {
            dir: self.dir.clone(),
            table,
        })
    }

    /// The path of `table` when the export has it.
    #[must_use]
    pub fn find(&self, table: &str) -> Option<PathBuf> {
        let named = |path: &&PathBuf| {
            path.file_name()
                .and_then(std::ffi::OsStr::to_str)
                .is_some_and(|name| name.eq_ignore_ascii_case(table))
        };
        self.tables.iter().find(named).cloned()
    }

    /// The concepts.
    ///
    /// # Errors
    ///
    /// Returns [`VocabularyError`] when the table does not open or its header
    /// lacks a column.
    pub fn concepts(&self) -> Result<Rows<Concept>, VocabularyError> {
        Rows::open(self.table(CONCEPT)?)
    }

    /// The synonyms, when the export has them.
    ///
    /// # Errors
    ///
    /// Returns [`VocabularyError`] when the table does not open or its header
    /// lacks a column.
    pub fn synonyms(&self) -> Result<Option<Rows<Synonym>>, VocabularyError> {
        self.find(CONCEPT_SYNONYM).map(Rows::open).transpose()
    }

    /// The relationships between concepts, when the export has them.
    ///
    /// # Errors
    ///
    /// Returns [`VocabularyError`] when the table does not open or its header
    /// lacks a column.
    pub fn concept_relationships(
        &self,
    ) -> Result<Option<Rows<ConceptRelationship>>, VocabularyError> {
        self.find(CONCEPT_RELATIONSHIP).map(Rows::open).transpose()
    }

    /// The relationship types, when the export has them.
    ///
    /// # Errors
    ///
    /// Returns [`VocabularyError`] when the table does not open or its header
    /// lacks a column.
    pub fn relationships(&self) -> Result<Option<Rows<Relationship>>, VocabularyError> {
        self.find(RELATIONSHIP).map(Rows::open).transpose()
    }

    /// The vocabularies.
    ///
    /// # Errors
    ///
    /// Returns [`VocabularyError`] when the table is missing, does not open,
    /// or its header lacks a column.
    pub fn vocabularies(&self) -> Result<Rows<Vocabulary>, VocabularyError> {
        Rows::open(self.table(VOCABULARY)?)
    }

    /// The domains, when the export has them.
    ///
    /// # Errors
    ///
    /// Returns [`VocabularyError`] when the table does not open or its header
    /// lacks a column.
    pub fn domains(&self) -> Result<Option<Rows<Domain>>, VocabularyError> {
        self.find(DOMAIN).map(Rows::open).transpose()
    }

    /// The concept classes, when the export has them.
    ///
    /// # Errors
    ///
    /// Returns [`VocabularyError`] when the table does not open or its header
    /// lacks a column.
    pub fn concept_classes(&self) -> Result<Option<Rows<ConceptClass>>, VocabularyError> {
        self.find(CONCEPT_CLASS).map(Rows::open).transpose()
    }

    /// The release as `YYYYMMDD`, from the `vocabulary_version` of the `None`
    /// vocabulary (`v5.0 31-AUG-24`); `None` when that row is absent or its
    /// version ends in no `DD-MON-YY` date.
    ///
    /// # Errors
    ///
    /// Returns [`VocabularyError`] when `VOCABULARY.csv` does not read.
    pub fn release(&self) -> Result<Option<String>, VocabularyError> {
        for vocabulary in self.vocabularies()? {
            let vocabulary = vocabulary?;
            if vocabulary.id == RELEASE_VOCABULARY {
                return Ok(vocabulary.version.as_deref().and_then(release_date));
            }
        }
        Ok(None)
    }
}

/// `YYYYMMDD` from the `DD-MON-YY` date that ends `version`, read as a year in
/// the 2000s (the OMOP vocabularies date from 2014 on).
fn release_date(version: &str) -> Option<String> {
    let date = version.split_whitespace().last()?;
    let mut parts = date.split('-');
    let (day, month, year) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() {
        return None;
    }
    let month = match month.to_ascii_uppercase().as_str() {
        "JAN" => "01",
        "FEB" => "02",
        "MAR" => "03",
        "APR" => "04",
        "MAY" => "05",
        "JUN" => "06",
        "JUL" => "07",
        "AUG" => "08",
        "SEP" => "09",
        "OCT" => "10",
        "NOV" => "11",
        "DEC" => "12",
        _ => return None,
    };
    let digits = |s: &str, n: usize| s.len() == n && s.bytes().all(|b| b.is_ascii_digit());
    (digits(day, 2) && digits(year, 2)).then(|| format!("20{year}{month}{day}"))
}

/// The rows of one table, streamed.
#[derive(Debug)]
pub struct Rows<T> {
    reader: csv::Reader<File>,
    record: csv::ByteRecord,
    columns: Vec<usize>,
    path: PathBuf,
    line: u64,
    kind: std::marker::PhantomData<T>,
}

impl<T: FromRecord> Rows<T> {
    fn open(path: PathBuf) -> Result<Self, VocabularyError> {
        let file = File::open(&path).map_err(|source| VocabularyError::Read {
            path: path.clone(),
            source,
        })?;
        // An Athena export is tab-delimited and quotes nothing, so a quotation
        // mark in a name is part of the name.
        let mut reader = csv::ReaderBuilder::new()
            .delimiter(b'\t')
            .has_headers(true)
            .flexible(true)
            .quoting(false)
            .from_reader(file);
        let headers = reader
            .byte_headers()
            .map_err(|source| VocabularyError::Parse {
                path: path.clone(),
                source,
            })?
            .clone();
        let columns = T::COLUMNS
            .iter()
            .map(|column| {
                headers
                    .iter()
                    .position(|h| trim_bom(h).eq_ignore_ascii_case(column.as_bytes()))
                    .ok_or_else(|| VocabularyError::Column {
                        path: path.clone(),
                        column,
                    })
            })
            .collect::<Result<Vec<usize>, VocabularyError>>()?;
        Ok(Self {
            reader,
            record: csv::ByteRecord::new(),
            columns,
            path,
            line: 1,
            kind: std::marker::PhantomData,
        })
    }
}

/// The header cell without a UTF-8 byte order mark.
fn trim_bom(cell: &[u8]) -> &[u8] {
    cell.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(cell)
}

impl<T: FromRecord> Iterator for Rows<T> {
    type Item = Result<T, VocabularyError>;

    fn next(&mut self) -> Option<Self::Item> {
        let read = self.reader.read_byte_record(&mut self.record);
        self.line = self.line.saturating_add(1);
        match read {
            Err(source) => Some(Err(VocabularyError::Parse {
                path: self.path.clone(),
                source,
            })),
            Ok(false) => None,
            Ok(true) => Some(T::from_record(&row::Fields::new(
                &self.record,
                &self.columns,
                &self.path,
                self.line,
            ))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::release_date;

    #[test]
    fn the_release_is_the_date_ending_the_version() {
        assert_eq!(release_date("v5.0 16-JUL-24").as_deref(), Some("20240716"));
        assert_eq!(release_date("v5.0 31-aug-24").as_deref(), Some("20240831"));
        assert_eq!(release_date("v5.0"), None);
        assert_eq!(release_date("v5.0 16-JULY-24"), None);
        assert_eq!(release_date("v5.0 1-JUL-24"), None);
        assert_eq!(release_date("v5.0 16-JUL-2024"), None);
        assert_eq!(release_date(""), None);
    }
}
