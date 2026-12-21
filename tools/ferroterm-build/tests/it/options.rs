// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! An option that belongs to one source is refused beside another source,
//! never accepted and then ignored. No specification governs the command
//! line: our own design (#1959).

use clap::Parser;
use ferroterm_build::{Cli, RunError};

/// Every option that belongs to one source, with a value when it takes one.
const OPTIONS: &[(&str, Option<&str>)] = &[
    ("--rf2-refset", Some("refsets.zip")),
    ("--rf2-unpublished", None),
    ("--report", Some("build.jsonl")),
    ("--loinc-version", Some("2.81")),
    ("--system", Some("http://hl7.org/fhir/sid/icd-10")),
    ("--claml-version", Some("2021")),
    ("--rxnorm-version", Some("09082026")),
    ("--rxnorm-sources", Some("MSH")),
    ("--icd11-api", Some("http://127.0.0.1:9")),
    ("--icd11-release", Some("2026-01")),
    ("--icd11-languages", Some("en")),
    ("--atc-version", Some("2026")),
    ("--dhd-version", Some("2.27")),
    ("--gstandaard-version", Some("202609")),
    ("--fhir-package-sha256", Some("00")),
    ("--omop-version", Some("20240716")),
    ("--omop-vocabularies", Some("SNOMED")),
    ("--npu-version", Some("2026-11")),
    ("--icdo-version", Some("3.2")),
    ("--emdn-version", Some("2026")),
    ("--isco-version", Some("08")),
    ("--orpha-version", Some("4.6")),
    ("--dicom-version", Some("2026a")),
    ("--edqm-version", Some("2026")),
    ("--spor-version", Some("2026")),
    ("--udi-issuer", Some("gs1")),
    ("--udi-version", Some("2026")),
    ("--gps-version", Some("20261001")),
];

/// The source each case gives instead: any other than the option's own.
fn other_source(option: &str) -> [&'static str; 2] {
    if option.starts_with("--loinc") {
        ["--rf2", "release.zip"]
    } else {
        ["--loinc", "Loinc_2.81.zip"]
    }
}

#[test]
fn an_option_beside_another_source_is_refused_and_named() {
    let scratch = tempfile::tempdir().expect("tempdir");
    for (option, value) in OPTIONS {
        let mut args = vec!["ferroterm-build"];
        args.extend(other_source(option));
        args.push(option);
        args.extend(value);
        match Cli::try_parse_from(&args) {
            Err(_) => {}
            Ok(cli) => match ferroterm_build::run_into(&cli, scratch.path()) {
                Err(RunError::Misplaced { option: named, .. }) => assert!(
                    *option == named
                        || (*option == "--icd11-languages" && named == "--icd11-languages"),
                    "{args:?} names {named}"
                ),
                other => panic!("{args:?} is not refused: {other:?}"),
            },
        }
    }
}

#[test]
fn the_refusal_names_the_source_the_option_needs() {
    let cli = Cli::parse_from([
        "ferroterm-build",
        "--loinc",
        "Loinc_2.81.zip",
        "--rf2-refset",
        "refsets.zip",
    ]);
    let refused = ferroterm_build::run_into(&cli, std::path::Path::new("out"));
    assert!(
        matches!(
            refused,
            Err(RunError::Misplaced {
                option: "--rf2-refset",
                needs: "--rf2"
            })
        ),
        "{refused:?}"
    );
}
