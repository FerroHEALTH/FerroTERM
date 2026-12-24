// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The `ferroterm-build` binary: parse the command line, run the build.
#![expect(clippy::print_stdout, reason = "a command-line tool reports to stdout")]

use clap::Parser;

fn main() -> anyhow::Result<()> {
    ferroterm_build::tls::install_provider();
    let cli = ferroterm_build::Cli::parse();
    let out = ferroterm_build::output::output(&cli)?;
    match ferroterm_build::run_into(&cli, &out)? {
        ferroterm_build::Report::Snomed(report) => {
            println!(
                "{}: {} concepts, {} designations, {} is-a edges, {} words, written to {}",
                report.version_uri,
                report.concepts,
                report.designations,
                report.is_a_edges,
                report.words,
                out.display()
            );
            if report.skipped_relationships > 0 {
                println!(
                    "{} relationship rows left out: outside 900000000000011006 |Inferred relationship|",
                    report.skipped_relationships
                );
            }
        }
        ferroterm_build::Report::FhirPackage(report) => print_package(&report),
        ferroterm_build::Report::LabTests(report) => print_lab_tests(&report),
        ferroterm_build::Report::Labcodeset(report) => println!(
            "Labcodeset {}: {} active concepts, {} retired, {} ordinal value sets, written to {}",
            report.release,
            report.active,
            report.retired,
            report.ordinals,
            report.dir.display()
        ),
        ferroterm_build::Report::Gps(report) => println!(
            "SNOMED CT GPS {}: {} active concepts, {} inactive left out, written to {}",
            report.version,
            report.active,
            report.inactive,
            report.path.display()
        ),
        ferroterm_build::Report::Loinc(report) => println!(
            "LOINC {}: {} terms, {} parts, {} answer lists, {} designations, {} words, written to {}",
            report.version,
            report.terms,
            report.parts,
            report.answer_lists,
            report.designations,
            report.words,
            out.display()
        ),
        ferroterm_build::Report::Icd11(reports) => {
            for report in reports {
                println!(
                    "{} {}: {} concepts, {} designations, {} postcoordination scales, {} words, written to {}",
                    report.system,
                    report.version,
                    report.concepts,
                    report.designations,
                    report.scales,
                    report.words,
                    report.dir.display()
                );
            }
        }
        ferroterm_build::Report::Omop(report) => print_omop(&report, &out),
        ferroterm_build::Report::RxNorm(report) => println!(
            "RxNorm {}: {} concepts, {} atoms, {} relationships, {} words, written to {}",
            report.version,
            report.concepts,
            report.atoms,
            report.relationships,
            report.words,
            out.display()
        ),
        ferroterm_build::Report::Classification(report) => println!(
            "{} {}: {} concepts, {} designations, {} words, written to {}",
            report.system,
            report.version,
            report.concepts,
            report.designations,
            report.words,
            out.display()
        ),
        ferroterm_build::Report::Classifications(reports) => {
            for report in reports {
                println!(
                    "{} {}: {} concepts, {} designations, {} words, written to {}",
                    report.system,
                    report.version,
                    report.concepts,
                    report.designations,
                    report.words,
                    report.store.display()
                );
            }
        }
    }
    Ok(())
}

/// Reports an imported FHIR package: its release, digest and resources.
fn print_package(report: &ferroterm_build::package::Report) {
    let counts: Vec<String> = report
        .counts
        .iter()
        .map(|(kind, count)| format!("{count} {kind}"))
        .collect();
    println!(
        "FHIR package {}#{} (sha256 {}): {} written to {}",
        report.name,
        report.version,
        report.sha256,
        counts.join(", "),
        report.dir.display()
    );
}

/// Reports an OMOP build.
fn print_omop(report: &ferroterm_build::omop::Report, out: &std::path::Path) {
    println!(
        "OMOP {}: {} concepts, {} designations, {} relationships, {} words, written to {}",
        report.version,
        report.concepts,
        report.designations,
        report.relationships,
        report.words,
        out.display()
    );
    if !report.unstated.is_empty() {
        println!(
            "No FHIR code system is stated for {} of its vocabularies, so their codes are served without one: {}. State each with --omop-systems.",
            report.unstated.len(),
            report.unstated.join(", ")
        );
    }
}

/// Reports a laboratory's list: what was loaded, and every test the
/// laboratory still has to decide.
fn print_lab_tests(report: &ferroterm_build::lab::Report) {
    let without = report
        .tests
        .values()
        .filter(|test| test.loinc.is_empty())
        .count();
    println!(
        "{} {}: {} tests, {without} of them without a LOINC code, {} {} (sha256 {})",
        report.map,
        report.version,
        report.tests.len(),
        if report.replaced {
            "in place of the list in"
        } else {
            "written to"
        },
        report.dir.display(),
        report.sha256
    );
    let undecided: Vec<_> = report.undecided().collect();
    if undecided.is_empty() {
        return;
    }
    println!(
        "{} tests have more than one LOINC code. A translation answers all of them, so an \
         interface takes none. Choose with `--lab-choose CODE=LOINC`, or leave one row:",
        undecided.len()
    );
    for (code, test) in undecided {
        println!("  {code} {}", test.name);
        for given in &test.loinc {
            println!(
                "    {} {} ({})",
                given.code,
                given.name.as_deref().unwrap_or_default(),
                given.places.join("; ")
            );
        }
    }
}
