// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The options of a laboratory's list of test names.

use std::path::PathBuf;

use crate::releases::GROUP;

/// The list and what the person who loads it says of it.
#[derive(Debug, Default, Clone, clap::Args)]
#[group(skip)]
pub struct Lab {
    /// A list of an instrument's test names over LOINC: a LIVD workbook (`.xlsx`), its mapping table as a delimited export, a LIVD Bundle or a FHIR R4 `ConceptMap` (`.json`); replaces the list loaded before under the same `--lab-map`.
    #[arg(long, value_name = "FILE", group = GROUP, requires_all = ["lab_system", "lab_map"])]
    pub lab_tests: Option<PathBuf>,
    /// The URI you give the instrument's own codes (`https://lab.example.org/analyser-1`); the interface names it when it asks.
    #[arg(long, value_name = "URI", requires = "lab_tests")]
    pub lab_system: Option<String>,
    /// The canonical URL of the map (`https://lab.example.org/ConceptMap/analyser-1`); the interface asks through it.
    #[arg(long, value_name = "URL", requires = "lab_tests")]
    pub lab_map: Option<String>,
    /// The version of the list, when the file names none.
    #[arg(long, value_name = "VERSION", requires = "lab_tests")]
    pub lab_version: Option<String>,
    /// The instrument model to take, when a LIVD file covers several.
    #[arg(long, value_name = "MODEL", requires = "lab_tests")]
    pub lab_model: Option<String>,
    /// The LOINC code you choose for a code the file gives several (`1069=2345-7`, repeatable).
    #[arg(long, value_name = "CODE=LOINC", action = clap::ArgAction::Append, requires = "lab_tests")]
    pub lab_choose: Vec<String>,
}
