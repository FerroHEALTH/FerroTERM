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
    #[arg(id = "lab_tests", long = "lab-tests", value_name = "FILE", group = GROUP, requires_all = ["lab_system", "lab_map"])]
    pub tests: Option<PathBuf>,
    /// The URI you give the instrument's own codes (`https://lab.example.org/analyser-1`); the interface names it when it asks.
    #[arg(
        id = "lab_system",
        long = "lab-system",
        value_name = "URI",
        requires = "lab_tests"
    )]
    pub system: Option<String>,
    /// The canonical URL of the map (`https://lab.example.org/ConceptMap/analyser-1`); the interface asks through it.
    #[arg(
        id = "lab_map",
        long = "lab-map",
        value_name = "URL",
        requires = "lab_tests"
    )]
    pub map: Option<String>,
    /// The version of the list, when the file names none.
    #[arg(
        id = "lab_version",
        long = "lab-version",
        value_name = "VERSION",
        requires = "lab_tests"
    )]
    pub version: Option<String>,
    /// The instrument model to take, when a LIVD file covers several.
    #[arg(
        id = "lab_model",
        long = "lab-model",
        value_name = "MODEL",
        requires = "lab_tests"
    )]
    pub model: Option<String>,
    /// The LOINC code you choose for a code the file gives several (`1069=2345-7`, repeatable).
    #[arg(id = "lab_choose", long = "lab-choose", value_name = "CODE=LOINC", action = clap::ArgAction::Append, requires = "lab_tests")]
    pub choose: Vec<String>,
}
