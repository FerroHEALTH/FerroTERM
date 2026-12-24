// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! A laboratory's invented list of test names.
//!
//! No real instrument sends these codes, and the seven-digit LOINC codes are
//! made up: they have LOINC's form and check digit and name no term.

use std::path::{Path, PathBuf};

use ferroterm_build::lab::options::Lab;
use ferroterm_build::lab::{Error, Report};

/// The system the laboratory gives the instrument's codes.
pub const SYSTEM: &str = "http://example.org/fhir/CodeSystem/analyser-1";
/// The canonical of its map.
pub const MAP: &str = "http://example.org/fhir/ConceptMap/analyser-1";
/// A made-up LOINC code, for the first unit of a test.
pub const FIRST: &str = "9999901-3";
/// A made-up LOINC code, for its second unit.
pub const SECOND: &str = "9999902-1";
/// A made-up LOINC code of another test.
pub const OTHER: &str = "9999903-9";

/// The header of a mapping table, by the names of LIVD Rev 2.0.
pub const HEADER: [&str; 9] = [
    "Publication Version ID",
    "Manufacturer",
    "Model",
    "Vendor Analyte Code",
    "Vendor Analyte Name",
    "Vendor Specimen Description",
    "Vendor Result Description",
    "LOINC term",
    "LOINC Long Name",
];

/// One row of the table: the model, the code, the name, the unit and the
/// LOINC code.
pub type Row = [&'static str; 5];

/// The rows of a list with a test in two units, one without a LOINC code and
/// one with its own.
pub const ROWS: [Row; 4] = [
    ["Model A", "1069", "Invented one", "mmol/L", FIRST],
    ["Model A", "1069", "Invented one", "mg/dL", SECOND],
    ["Model A", "1070", "Invented two", "g/L", OTHER],
    ["Model A", "1071", "Invented three", "U/L", ""],
];

/// The table of `rows` in the publication `version`, header first.
#[must_use]
pub fn table<'a>(version: &'a str, rows: &[[&'a str; 5]]) -> Vec<Vec<&'a str>> {
    let mut table = vec![HEADER.to_vec()];
    table.extend(rows.iter().map(|[model, code, name, unit, loinc]| {
        let long = if loinc.is_empty() {
            ""
        } else {
            "Invented term"
        };
        vec![
            version,
            "Invented Maker",
            model,
            code,
            name,
            "Serum",
            unit,
            loinc,
            long,
        ]
    }));
    table
}

/// Writes `table` to `path` with `delimiter` between its cells.
///
/// # Errors
///
/// Returns the I/O error when the file cannot be written.
pub fn write_delimited(path: &Path, table: &[Vec<&str>], delimiter: &str) -> std::io::Result<()> {
    let lines: Vec<String> = table.iter().map(|row| row.join(delimiter)).collect();
    std::fs::write(path, lines.join("\n"))
}

/// The options that load `file` under [`SYSTEM`] and [`MAP`].
#[must_use]
pub fn options(file: PathBuf) -> Lab {
    Lab {
        lab_tests: Some(file),
        lab_system: Some(SYSTEM.to_owned()),
        lab_map: Some(MAP.to_owned()),
        ..Lab::default()
    }
}

/// Loads `rows` as the list `version` under the index root `root`, as the
/// build does; the file is written into `scratch`.
///
/// # Errors
///
/// Returns the refusal of the build, or the write of the file as one.
pub fn load(scratch: &Path, root: &Path, version: &str, rows: &[Row]) -> Result<Report, Error> {
    let file = scratch.join(format!("list-{version}.csv"));
    write_delimited(&file, &table(version, rows), ",").map_err(|source| Error::Write {
        path: file.clone(),
        source,
    })?;
    let out = root.join(ferroterm_build::lab::child(MAP));
    ferroterm_build::lab::build(&options(file), &out)?.ok_or_else(|| Error::Occupied(out.clone()))
}
