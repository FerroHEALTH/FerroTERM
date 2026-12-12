// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The maps a release publishes to other code systems.
//!
//! These are the Part mappings of `PartRelatedCodeMapping.csv`, the answers'
//! external codes of `AnswerList.csv` and the LOINC/IEEE Medical Device Code
//! Mapping Table, each row a source LOINC code, a target code and the
//! equivalence the release states for it.

use std::collections::BTreeSet;

use crate::release::{ANSWER_LISTS, Release, ReleaseError, Table, csv_at, field};

/// `AccessoryFiles/PartFile/PartRelatedCodeMapping.csv`.
pub const PART_MAPPINGS: &str = "PartRelatedCodeMapping.csv";
/// `AccessoryFiles/LoincIeeeMedicalDeviceCodeMappingTable/…csv`.
pub const IEEE_MAPPINGS: &str = "LoincIeeeMedicalDeviceCodeMappingTable.csv";

/// One row of a map.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mapping {
    /// The LOINC code the row maps from (a Part or a term).
    pub source: String,
    /// The code in the other system.
    pub target: String,
    /// The name the release gives the target, empty when it gives none.
    pub target_display: String,
    /// The equivalence as the release spells it, from the target's point of
    /// view (`equivalent`, `wider`, `narrower`, `broader`, `relatedto`).
    pub equivalence: String,
}

/// Reads the rows of `PartRelatedCodeMapping.csv` whose `ExtCodeSystem` is
/// `system`; a release without the file has none.
///
/// # Errors
///
/// Returns [`ReleaseError`] when the file does not parse or lacks a column.
pub fn read_part_mappings(release: &Release, system: &str) -> Result<Vec<Mapping>, ReleaseError> {
    let Some(path) = release.optional(PART_MAPPINGS) else {
        return Ok(Vec::new());
    };
    let mut table = Table::open(path)?;
    let part_at = table.column("PartNumber")?;
    let code_at = table.column("ExtCodeId")?;
    let display_at = table.column("ExtCodeDisplayName")?;
    let system_at = table.column("ExtCodeSystem")?;
    let equivalence_at = table.column("Equivalence")?;
    let path = table.path.clone();
    let mut rows = Vec::new();
    for record in table.reader.records() {
        let record = record.map_err(|e| csv_at(&path, e))?;
        if field(&record, system_at) != system {
            continue;
        }
        rows.push(Mapping {
            source: field(&record, part_at).to_owned(),
            target: field(&record, code_at).to_owned(),
            target_display: field(&record, display_at).to_owned(),
            equivalence: field(&record, equivalence_at).to_owned(),
        });
    }
    Ok(rows)
}

/// Reads the external codes `AnswerList.csv` gives answers in `system`, each
/// answer once per code, as `equivalent`; a release without the file has none.
///
/// The release states no equivalence for an answer's external code, which is
/// the same answer in the other system; test cases 1.12.0 read it as
/// equivalent (`loinc-translate-answer-sct`, `loinc-translate-sct-answer`).
///
/// # Errors
///
/// Returns [`ReleaseError`] when the file does not parse or lacks a column.
pub fn read_answer_mappings(release: &Release, system: &str) -> Result<Vec<Mapping>, ReleaseError> {
    let Some(path) = release.optional(ANSWER_LISTS) else {
        return Ok(Vec::new());
    };
    let mut table = Table::open(path)?;
    let answer_at = table.column("AnswerStringId")?;
    let code_at = table.column("ExtCodeId")?;
    let display_at = table.column("ExtCodeDisplayName")?;
    let system_at = table.column("ExtCodeSystem")?;
    let path = table.path.clone();
    let mut seen = BTreeSet::new();
    let mut rows = Vec::new();
    for record in table.reader.records() {
        let record = record.map_err(|e| csv_at(&path, e))?;
        let (answer, code) = (field(&record, answer_at), field(&record, code_at));
        if field(&record, system_at) != system
            || answer.is_empty()
            || code.is_empty()
            || !seen.insert((answer.to_owned(), code.to_owned()))
        {
            continue;
        }
        rows.push(Mapping {
            source: answer.to_owned(),
            target: code.to_owned(),
            target_display: field(&record, display_at).to_owned(),
            equivalence: String::from("equivalent"),
        });
    }
    Ok(rows)
}

/// Reads the LOINC/IEEE Medical Device Code Mapping Table, the target being
/// the IEEE 11073-10101 code (`IEEE_CF_CODE10`) with its reference id as its
/// name; a release without the file has none.
///
/// # Errors
///
/// Returns [`ReleaseError`] when the file does not parse or lacks a column.
pub fn read_ieee_mappings(release: &Release) -> Result<Vec<Mapping>, ReleaseError> {
    let Some(path) = release.optional(IEEE_MAPPINGS) else {
        return Ok(Vec::new());
    };
    let mut table = Table::open(path)?;
    let term_at = table.column("LOINC_NUM")?;
    let code_at = table.column("IEEE_CF_CODE10")?;
    let refid_at = table.column("IEEE_REFID")?;
    let equivalence_at = table.column("EQUIVALENCE")?;
    let path = table.path.clone();
    let mut rows = Vec::new();
    for record in table.reader.records() {
        let record = record.map_err(|e| csv_at(&path, e))?;
        rows.push(Mapping {
            source: field(&record, term_at).to_owned(),
            target: field(&record, code_at).to_owned(),
            target_display: field(&record, refid_at).to_owned(),
            equivalence: field(&record, equivalence_at).to_owned(),
        });
    }
    Ok(rows)
}
