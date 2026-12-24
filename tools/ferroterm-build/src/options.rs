// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The options that belong to one source, each refused beside another.
//!
//! clap leaves a `requires` unchecked when its target conflicts with a source
//! that is given, and every source conflicts with every other, so an option
//! of one source beside another would be accepted and then ignored. The build
//! refuses it instead, naming the option and the source it needs.
//!
//! No specification governs the command line: our own design.

use crate::Cli;

/// Every option that belongs to one source, and the flag of that source.
const OPTIONS: [(&str, &str); 34] = [
    ("--rf2-refset", "--rf2"),
    ("--rf2-unpublished", "--rf2"),
    ("--report", "--rf2"),
    ("--loinc-version", "--loinc"),
    ("--system", "--claml"),
    ("--claml-version", "--claml"),
    ("--rxnorm-version", "--rxnorm"),
    ("--rxnorm-sources", "--rxnorm"),
    ("--icd11-api", "--icd11"),
    ("--icd11-release", "--icd11"),
    ("--icd11-languages", "--icd11-api"),
    ("--atc-version", "--atc"),
    ("--dhd-version", "--dhd"),
    ("--gstandaard-version", "--gstandaard"),
    ("--fhir-package-sha256", "--fhir-package"),
    ("--omop-version", "--omop"),
    ("--omop-vocabularies", "--omop"),
    ("--omop-systems", "--omop"),
    ("--npu-version", "--npu"),
    ("--icdo-version", "--icdo"),
    ("--emdn-version", "--emdn"),
    ("--isco-version", "--isco"),
    ("--orpha-version", "--orpha"),
    ("--dicom-version", "--dicom"),
    ("--edqm-version", "--edqm"),
    ("--spor-version", "--spor"),
    ("--udi-issuer", "--udi"),
    ("--udi-version", "--udi"),
    ("--gps-version", "--gps"),
    ("--lab-system", "--lab-tests"),
    ("--lab-map", "--lab-tests"),
    ("--lab-version", "--lab-tests"),
    ("--lab-model", "--lab-tests"),
    ("--lab-choose", "--lab-tests"),
];

/// The first option given without the source it belongs to: its flag and the
/// flag of that source.
#[must_use]
pub fn misplaced(cli: &Cli) -> Option<(&'static str, &'static str)> {
    OPTIONS
        .into_iter()
        .find(|(option, needs)| given(cli, option) == Some(true) && given(cli, needs) != Some(true))
}

/// Whether the flag `flag` was given; `None` for a flag [`OPTIONS`] does not
/// name.
fn given(cli: &Cli, flag: &str) -> Option<bool> {
    let r = &cli.releases;
    Some(match flag {
        "--rf2" => cli.rf2.is_some(),
        "--rf2-refset" => !cli.rf2_refset.is_empty(),
        "--rf2-unpublished" => cli.rf2_unpublished,
        "--report" => cli.report.is_some(),
        "--loinc" => cli.loinc.is_some(),
        "--loinc-version" => cli.loinc_version.is_some(),
        "--claml" => cli.claml.is_some(),
        "--system" => cli.system.is_some(),
        "--claml-version" => cli.claml_version.is_some(),
        "--rxnorm" => cli.rxnorm.is_some(),
        "--rxnorm-version" => cli.rxnorm_version.is_some(),
        "--rxnorm-sources" => !cli.rxnorm_sources.is_empty(),
        "--icd11" => cli.icd11.is_some(),
        "--icd11-api" => cli.icd11_api.is_some(),
        "--icd11-release" => cli.icd11_release.is_some(),
        "--icd11-languages" => !cli.icd11_languages.is_empty(),
        "--atc" => cli.atc.is_some(),
        "--atc-version" => cli.atc_version.is_some(),
        "--dhd" => cli.dhd.is_some(),
        "--dhd-version" => cli.dhd_version.is_some(),
        "--gstandaard" => cli.gstandaard.is_some(),
        "--gstandaard-version" => cli.gstandaard_version.is_some(),
        "--fhir-package" => cli.fhir_package.is_some(),
        "--fhir-package-sha256" => cli.fhir_package_sha256.is_some(),
        "--omop" => cli.omop.is_some(),
        "--omop-version" => cli.omop_version.is_some(),
        "--omop-vocabularies" => !cli.omop_vocabularies.is_empty(),
        "--omop-systems" => cli.omop_systems.is_some(),
        "--npu" => r.npu.is_some(),
        "--npu-version" => r.npu_version.is_some(),
        "--icdo" => !r.icdo.is_empty(),
        "--icdo-version" => r.icdo_version.is_some(),
        "--emdn" => r.emdn.is_some(),
        "--emdn-version" => r.emdn_version.is_some(),
        "--isco" => r.isco.is_some(),
        "--isco-version" => r.isco_version.is_some(),
        "--orpha" => !r.orpha.is_empty(),
        "--orpha-version" => r.orpha_version.is_some(),
        "--dicom" => r.dicom.is_some(),
        "--dicom-version" => r.dicom_version.is_some(),
        "--edqm" => !r.edqm.is_empty(),
        "--edqm-version" => r.edqm_version.is_some(),
        "--spor" => !r.spor.is_empty(),
        "--spor-version" => r.spor_version.is_some(),
        "--udi" => r.udi.is_some(),
        "--udi-issuer" => r.udi_issuer.is_some(),
        "--udi-version" => r.udi_version.is_some(),
        "--gps" => r.gps.is_some(),
        "--gps-version" => r.gps_version.is_some(),
        "--lab-tests" => cli.lab.tests.is_some(),
        "--lab-system" => cli.lab.system.is_some(),
        "--lab-map" => cli.lab.map.is_some(),
        "--lab-version" => cli.lab.version.is_some(),
        "--lab-model" => cli.lab.model.is_some(),
        "--lab-choose" => !cli.lab.choose.is_empty(),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use clap::{CommandFactory, Parser};

    use super::{OPTIONS, given};
    use crate::Cli;

    #[test]
    fn every_flag_of_the_table_is_one_the_command_line_takes_and_reads() {
        let command = Cli::command();
        let cli = Cli::parse_from(["ferroterm-build", "--rf2", "release.zip"]);
        for flag in OPTIONS.iter().flat_map(|(option, needs)| [*option, *needs]) {
            assert!(given(&cli, flag).is_some(), "{flag} is read");
            let long = flag.trim_start_matches("--");
            assert!(
                command
                    .get_arguments()
                    .any(|arg| arg.get_long() == Some(long)),
                "{flag} is a flag of the command line"
            );
        }
    }
}
