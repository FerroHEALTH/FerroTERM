// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The typed rows, by the column names of the OMOP CDM v5.4 vocabulary tables
//! (<https://ohdsi.github.io/CommonDataModel/cdm54.html>).

use std::path::Path;

use crate::{Fault, VocabularyError};

/// A row type read from a record by the columns it names.
pub trait FromRecord: Sized {
    /// The columns the row reads, in the order [`Fields`] numbers them.
    const COLUMNS: &'static [&'static str];

    /// Reads the row from `fields`.
    ///
    /// # Errors
    ///
    /// Returns [`VocabularyError`] when a field is not UTF-8 or a typed field
    /// does not parse.
    fn from_record(fields: &Fields<'_>) -> Result<Self, VocabularyError>;
}

/// The fields of one record, by the position of their column in
/// [`FromRecord::COLUMNS`].
#[derive(Debug)]
pub struct Fields<'a> {
    record: &'a csv::ByteRecord,
    columns: &'a [usize],
    path: &'a Path,
    line: u64,
}

impl<'a> Fields<'a> {
    pub(crate) fn new(
        record: &'a csv::ByteRecord,
        columns: &'a [usize],
        path: &'a Path,
        line: u64,
    ) -> Self {
        Self {
            record,
            columns,
            path,
            line,
        }
    }

    fn fault(&self, fault: Fault) -> VocabularyError {
        VocabularyError::Row {
            path: self.path.to_path_buf(),
            line: self.line,
            fault,
        }
    }

    /// The text of column `index`, empty when the record is short.
    fn text(&self, index: usize) -> Result<String, VocabularyError> {
        let bytes = self
            .columns
            .get(index)
            .and_then(|&column| self.record.get(column))
            .unwrap_or_default();
        std::str::from_utf8(bytes)
            .map(|s| s.trim_end_matches('\r').to_owned())
            .map_err(|source| self.fault(Fault::Utf8(source)))
    }

    fn optional(&self, index: usize) -> Result<Option<String>, VocabularyError> {
        let text = self.text(index)?;
        Ok((!text.is_empty()).then_some(text))
    }

    fn id(&self, index: usize) -> Result<u64, VocabularyError> {
        let text = self.text(index)?;
        text.parse().map_err(|source| {
            self.fault(Fault::Identifier {
                value: text.clone(),
                source,
            })
        })
    }

    /// A date as `YYYY-MM-DD`, from `YYYYMMDD` (Athena) or `YYYY-MM-DD`.
    fn date(&self, index: usize) -> Result<String, VocabularyError> {
        let text = self.text(index)?;
        let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
        let parts = match (text.len(), text.get(..4), text.get(4..)) {
            (8, Some(year), Some(rest)) if digits(&text) => {
                rest.get(..2).zip(rest.get(2..)).map(|(m, d)| (year, m, d))
            }
            (10, Some(year), Some(rest)) => rest
                .strip_prefix('-')
                .and_then(|r| r.split_once('-'))
                .filter(|(m, d)| {
                    m.len() == 2 && d.len() == 2 && digits(year) && digits(m) && digits(d)
                })
                .map(|(m, d)| (year, m, d)),
            _ => None,
        };
        parts
            .map(|(year, month, day)| format!("{year}-{month}-{day}"))
            .ok_or_else(|| {
                self.fault(Fault::Date {
                    value: text.clone(),
                })
            })
    }

    fn flag(&self, index: usize) -> Result<bool, VocabularyError> {
        let text = self.text(index)?;
        match text.as_str() {
            "1" => Ok(true),
            "0" => Ok(false),
            _ => Err(self.fault(Fault::Flag { value: text })),
        }
    }
}

/// A `CONCEPT` row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Concept {
    /// `concept_id`.
    pub id: u64,
    /// `concept_name`.
    pub name: String,
    /// `domain_id`.
    pub domain: String,
    /// `vocabulary_id`.
    pub vocabulary: String,
    /// `concept_class_id`.
    pub class: String,
    /// `standard_concept`: `S`, `C`, or none.
    pub standard: Option<String>,
    /// `concept_code`, the code in the source vocabulary.
    pub code: String,
    /// `valid_start_date`, as `YYYY-MM-DD`.
    pub valid_start: String,
    /// `valid_end_date`, as `YYYY-MM-DD`.
    pub valid_end: String,
    /// `invalid_reason`: `D` (deleted), `U` (updated), or none.
    pub invalid_reason: Option<String>,
}

impl FromRecord for Concept {
    const COLUMNS: &'static [&'static str] = &[
        "concept_id",
        "concept_name",
        "domain_id",
        "vocabulary_id",
        "concept_class_id",
        "standard_concept",
        "concept_code",
        "valid_start_date",
        "valid_end_date",
        "invalid_reason",
    ];

    fn from_record(fields: &Fields<'_>) -> Result<Self, VocabularyError> {
        Ok(Self {
            id: fields.id(0)?,
            name: fields.text(1)?,
            domain: fields.text(2)?,
            vocabulary: fields.text(3)?,
            class: fields.text(4)?,
            standard: fields.optional(5)?,
            code: fields.text(6)?,
            valid_start: fields.date(7)?,
            valid_end: fields.date(8)?,
            invalid_reason: fields.optional(9)?,
        })
    }
}

/// A `CONCEPT_SYNONYM` row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Synonym {
    /// `concept_id`.
    pub concept: u64,
    /// `concept_synonym_name`.
    pub name: String,
    /// `language_concept_id`, the concept naming the synonym's language.
    pub language: u64,
}

impl FromRecord for Synonym {
    const COLUMNS: &'static [&'static str] =
        &["concept_id", "concept_synonym_name", "language_concept_id"];

    fn from_record(fields: &Fields<'_>) -> Result<Self, VocabularyError> {
        Ok(Self {
            concept: fields.id(0)?,
            name: fields.text(1)?,
            language: fields.id(2)?,
        })
    }
}

/// A `CONCEPT_RELATIONSHIP` row: `concept_id_1` has `relationship_id` to
/// `concept_id_2`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConceptRelationship {
    /// `concept_id_1`.
    pub source: u64,
    /// `concept_id_2`.
    pub target: u64,
    /// `relationship_id`.
    pub relationship: String,
    /// `invalid_reason`: `D`, `U`, or none.
    pub invalid_reason: Option<String>,
}

impl FromRecord for ConceptRelationship {
    const COLUMNS: &'static [&'static str] = &[
        "concept_id_1",
        "concept_id_2",
        "relationship_id",
        "invalid_reason",
    ];

    fn from_record(fields: &Fields<'_>) -> Result<Self, VocabularyError> {
        Ok(Self {
            source: fields.id(0)?,
            target: fields.id(1)?,
            relationship: fields.text(2)?,
            invalid_reason: fields.optional(3)?,
        })
    }
}

/// A `RELATIONSHIP` row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Relationship {
    /// `relationship_id`.
    pub id: String,
    /// `relationship_name`.
    pub name: String,
    /// `is_hierarchical`.
    pub hierarchical: bool,
    /// `defines_ancestry`.
    pub defines_ancestry: bool,
    /// `reverse_relationship_id`.
    pub reverse: String,
    /// `relationship_concept_id`.
    pub concept: u64,
}

impl FromRecord for Relationship {
    const COLUMNS: &'static [&'static str] = &[
        "relationship_id",
        "relationship_name",
        "is_hierarchical",
        "defines_ancestry",
        "reverse_relationship_id",
        "relationship_concept_id",
    ];

    fn from_record(fields: &Fields<'_>) -> Result<Self, VocabularyError> {
        Ok(Self {
            id: fields.text(0)?,
            name: fields.text(1)?,
            hierarchical: fields.flag(2)?,
            defines_ancestry: fields.flag(3)?,
            reverse: fields.text(4)?,
            concept: fields.id(5)?,
        })
    }
}

/// A `VOCABULARY` row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Vocabulary {
    /// `vocabulary_id`.
    pub id: String,
    /// `vocabulary_name`.
    pub name: String,
    /// `vocabulary_reference`.
    pub reference: Option<String>,
    /// `vocabulary_version`.
    pub version: Option<String>,
    /// `vocabulary_concept_id`.
    pub concept: u64,
}

impl FromRecord for Vocabulary {
    const COLUMNS: &'static [&'static str] = &[
        "vocabulary_id",
        "vocabulary_name",
        "vocabulary_reference",
        "vocabulary_version",
        "vocabulary_concept_id",
    ];

    fn from_record(fields: &Fields<'_>) -> Result<Self, VocabularyError> {
        Ok(Self {
            id: fields.text(0)?,
            name: fields.text(1)?,
            reference: fields.optional(2)?,
            version: fields.optional(3)?,
            concept: fields.id(4)?,
        })
    }
}

/// A `DOMAIN` row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Domain {
    /// `domain_id`.
    pub id: String,
    /// `domain_name`.
    pub name: String,
    /// `domain_concept_id`.
    pub concept: u64,
}

impl FromRecord for Domain {
    const COLUMNS: &'static [&'static str] = &["domain_id", "domain_name", "domain_concept_id"];

    fn from_record(fields: &Fields<'_>) -> Result<Self, VocabularyError> {
        Ok(Self {
            id: fields.text(0)?,
            name: fields.text(1)?,
            concept: fields.id(2)?,
        })
    }
}

/// A `CONCEPT_CLASS` row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConceptClass {
    /// `concept_class_id`.
    pub id: String,
    /// `concept_class_name`.
    pub name: String,
    /// `concept_class_concept_id`.
    pub concept: u64,
}

impl FromRecord for ConceptClass {
    const COLUMNS: &'static [&'static str] = &[
        "concept_class_id",
        "concept_class_name",
        "concept_class_concept_id",
    ];

    fn from_record(fields: &Fields<'_>) -> Result<Self, VocabularyError> {
        Ok(Self {
            id: fields.text(0)?,
            name: fields.text(1)?,
            concept: fields.id(2)?,
        })
    }
}
