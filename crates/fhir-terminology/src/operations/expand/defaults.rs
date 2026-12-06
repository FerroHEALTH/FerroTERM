// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The value set's default expansion parameters.

use super::ExpandInput;
use crate::valueset::model::ValueSetModel;

/// The request with the value set's default expansion parameters filled in
/// where the client named none (`valueset-expansion-parameter`,
/// <https://hl7.org/fhir/R4B/extension-valueset-expansion-parameter.html>).
pub(super) fn with_defaults(input: &ExpandInput, model: &ValueSetModel) -> ExpandInput {
    let mut input = input.clone();
    for default in &model.expansion_parameters {
        match default.name.as_str() {
            "displayLanguage" if input.display_language.is_none() => {
                input.display_language = Some(default.value.clone());
            }
            "activeOnly" if input.active_only.is_none() => {
                input.active_only = Some(default.value == "true");
            }
            "excludeNested" if input.exclude_nested.is_none() => {
                input.exclude_nested = Some(default.value == "true");
            }
            "includeDesignations" if input.include_designations.is_none() => {
                input.include_designations = Some(default.value == "true");
            }
            // NOTE: test cases 1.12.0 (`expand-sysver-vs`): the value set's own `system-version`
            // applies to its unversioned include; one the request gives for the system wins.
            "system-version" => default_for(&mut input.system_version, &default.value),
            "check-system-version" => default_for(&mut input.check_system_version, &default.value),
            "force-system-version" => default_for(&mut input.force_system_version, &default.value),
            _ => {}
        }
    }
    input
}

/// Adds `canonical` to `list` unless the list already names its system.
fn default_for(list: &mut Vec<String>, canonical: &str) {
    let system = |value: &str| {
        value
            .split_once('|')
            .map_or(value, |(url, _)| url)
            .to_owned()
    };
    let wanted = system(canonical);
    if !list.iter().any(|named| system(named) == wanted) {
        list.push(canonical.to_owned());
    }
}
