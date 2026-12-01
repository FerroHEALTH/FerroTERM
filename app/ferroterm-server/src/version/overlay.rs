// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The terminology ecosystem parameters this server implements.
//!
//! The generated operation contracts declare, beside each version's own
//! `OperationDefinition`, every parameter the terminology ecosystem adds or
//! pre-adopts from the FHIR R6 ballot
//! (<https://hl7.org/fhir/uv/tx-ecosystem/requirements.html>). A contract
//! states what may be sent, never what this server does with it, so the
//! overlay parameters it implements are listed here. A `CapabilityStatement`
//! documents only these (<https://hl7.org/fhir/R4B/capabilitystatement-definitions.html#CapabilityStatement.rest.resource.operation.documentation>),
//! and an overlay input the contract declares and this list does not name is
//! refused with `not-supported`, so a contract that grows a parameter changes
//! neither the claim nor the behaviour until the parameter is implemented here.

use fhir_types::operation::{Operation, Parameter, ParameterSource, ParameterUse};
use http::StatusCode;

use crate::outcome::Failure;

/// One overlay parameter this server implements.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Served {
    /// The resource type of the operation (`Operation::resource`).
    resource: &'static str,
    /// The operation code, without the `$` (`Operation::code`).
    code: &'static str,
    /// The direction of the parameter.
    usage: ParameterUse,
    /// The parameter name.
    name: &'static str,
}

const fn served(
    resource: &'static str,
    code: &'static str,
    usage: ParameterUse,
    name: &'static str,
) -> Served {
    Served {
        resource,
        code,
        usage,
        name,
    }
}

/// The overlay parameters this server implements, on every version whose
/// contract declares them.
const SERVED: &[Served] = &[
    served("CodeSystem", "lookup", ParameterUse::In, "useSupplement"),
    served("CodeSystem", "lookup", ParameterUse::Out, "abstract"),
    served("CodeSystem", "lookup", ParameterUse::Out, "code"),
    served("CodeSystem", "lookup", ParameterUse::Out, "system"),
    served("CodeSystem", "lookup", ParameterUse::Out, "used-supplement"),
    served(
        "CodeSystem",
        "validate-code",
        ParameterUse::In,
        "lenient-display-validation",
    ),
    served("CodeSystem", "validate-code", ParameterUse::Out, "code"),
    served(
        "CodeSystem",
        "validate-code",
        ParameterUse::Out,
        "codeableConcept",
    ),
    served("CodeSystem", "validate-code", ParameterUse::Out, "inactive"),
    served("CodeSystem", "validate-code", ParameterUse::Out, "issues"),
    served(
        "CodeSystem",
        "validate-code",
        ParameterUse::Out,
        "normalized-code",
    ),
    served("CodeSystem", "validate-code", ParameterUse::Out, "status"),
    served("CodeSystem", "validate-code", ParameterUse::Out, "system"),
    served("CodeSystem", "validate-code", ParameterUse::Out, "version"),
    served(
        "CodeSystem",
        "validate-code",
        ParameterUse::Out,
        "x-caused-by-unknown-system",
    ),
    served(
        "CodeSystem",
        "validate-code",
        ParameterUse::Out,
        "x-unknown-system",
    ),
    served("ConceptMap", "translate", ParameterUse::In, "sourceCode"),
    served(
        "ConceptMap",
        "translate",
        ParameterUse::In,
        "sourceCodeableConcept",
    ),
    served("ConceptMap", "translate", ParameterUse::In, "sourceCoding"),
    served("ConceptMap", "translate", ParameterUse::In, "sourceScope"),
    served("ConceptMap", "translate", ParameterUse::In, "sourceSystem"),
    served("ConceptMap", "translate", ParameterUse::In, "sourceVersion"),
    served("ConceptMap", "translate", ParameterUse::In, "targetCode"),
    served(
        "ConceptMap",
        "translate",
        ParameterUse::In,
        "targetCodeableConcept",
    ),
    served("ConceptMap", "translate", ParameterUse::In, "targetCoding"),
    served("ConceptMap", "translate", ParameterUse::In, "targetScope"),
    served("ConceptMap", "translate", ParameterUse::In, "targetSystem"),
    served("ConceptMap", "translate", ParameterUse::In, "targetcode"),
    served("ConceptMap", "translate", ParameterUse::Out, "error"),
    served(
        "ConceptMap",
        "translate",
        ParameterUse::Out,
        "used-conceptmap",
    ),
    served("ConceptMap", "translate", ParameterUse::Out, "used-system"),
    served(
        "ValueSet",
        "expand",
        ParameterUse::In,
        "check-valueset-version",
    ),
    served(
        "ValueSet",
        "expand",
        ParameterUse::In,
        "default-valueset-version",
    ),
    served(
        "ValueSet",
        "expand",
        ParameterUse::In,
        "force-valueset-version",
    ),
    served("ValueSet", "expand", ParameterUse::In, "property"),
    served("ValueSet", "expand", ParameterUse::In, "useSupplement"),
    served("ValueSet", "validate-code", ParameterUse::In, "activeOnly"),
    served(
        "ValueSet",
        "validate-code",
        ParameterUse::In,
        "check-system-version",
    ),
    served(
        "ValueSet",
        "validate-code",
        ParameterUse::In,
        "check-valueset-version",
    ),
    served(
        "ValueSet",
        "validate-code",
        ParameterUse::In,
        "default-valueset-version",
    ),
    served(
        "ValueSet",
        "validate-code",
        ParameterUse::In,
        "force-system-version",
    ),
    served(
        "ValueSet",
        "validate-code",
        ParameterUse::In,
        "force-valueset-version",
    ),
    served("ValueSet", "validate-code", ParameterUse::In, "inferSystem"),
    served(
        "ValueSet",
        "validate-code",
        ParameterUse::In,
        "lenient-display-validation",
    ),
    served(
        "ValueSet",
        "validate-code",
        ParameterUse::In,
        "system-version",
    ),
    served(
        "ValueSet",
        "validate-code",
        ParameterUse::In,
        "useSupplement",
    ),
    served(
        "ValueSet",
        "validate-code",
        ParameterUse::In,
        "valueset-membership-only",
    ),
    served("ValueSet", "validate-code", ParameterUse::Out, "code"),
    served(
        "ValueSet",
        "validate-code",
        ParameterUse::Out,
        "codeableConcept",
    ),
    served("ValueSet", "validate-code", ParameterUse::Out, "inactive"),
    served("ValueSet", "validate-code", ParameterUse::Out, "issues"),
    served(
        "ValueSet",
        "validate-code",
        ParameterUse::Out,
        "normalized-code",
    ),
    served("ValueSet", "validate-code", ParameterUse::Out, "status"),
    served("ValueSet", "validate-code", ParameterUse::Out, "system"),
    served("ValueSet", "validate-code", ParameterUse::Out, "version"),
    served(
        "ValueSet",
        "validate-code",
        ParameterUse::Out,
        "x-caused-by-unknown-system",
    ),
    served(
        "ValueSet",
        "validate-code",
        ParameterUse::Out,
        "x-unknown-system",
    ),
];

/// Whether this server implements `parameter` of `operation`: always for a
/// parameter of the version's own definition, and for an overlay parameter
/// only when [`SERVED`] names it.
pub(crate) fn serves(operation: &Operation, parameter: &Parameter) -> bool {
    parameter.source == ParameterSource::Version
        || SERVED.contains(&served(
            operation.resource,
            operation.code,
            parameter.usage,
            parameter.name,
        ))
}

/// The overlay parameters of `operation` this server implements, of one
/// direction and one source, in declaration order.
pub(crate) fn implemented(
    operation: &Operation,
    usage: ParameterUse,
    source: ParameterSource,
) -> impl Iterator<Item = &'static Parameter> {
    operation
        .parameters_of(usage)
        .filter(move |p| p.source == source && serves(operation, p))
}

/// The input parameter `name` of `operation`, when the server takes it.
///
/// # Errors
///
/// Returns a `400` failure with `invalid` for a name the operation does not
/// declare, and with `not-supported` for an overlay input it declares that
/// this server does not implement.
pub(crate) fn input(operation: &Operation, name: &str) -> Result<&'static Parameter, Failure> {
    let Some(declared) = operation.parameter(ParameterUse::In, name) else {
        return Err(Failure::new(
            StatusCode::BAD_REQUEST,
            "invalid",
            format!(
                "{}/${} does not declare a parameter `{name}`",
                operation.resource, operation.code
            ),
        ));
    };
    if serves(operation, declared) {
        Ok(declared)
    } else {
        Err(Failure::new(
            StatusCode::BAD_REQUEST,
            "not-supported",
            format!(
                "parameter `{name}` of {}/${} is defined by the terminology ecosystem and not implemented by this server",
                operation.resource, operation.code
            ),
        ))
    }
}

#[cfg(test)]
mod tests {
    use fhir_types::operation::{Cardinality, Operation, Parameter, ParameterSource, ParameterUse};

    use super::{SERVED, Served, implemented, input, serves};

    /// Every terminology operation of every served version.
    const CONTRACTS: &[Operation] = &[
        fhir_types::r4::operations::code_system_lookup::CODE_SYSTEM_LOOKUP,
        fhir_types::r4::operations::code_system_validate_code::CODE_SYSTEM_VALIDATE_CODE,
        fhir_types::r4::operations::code_system_subsumes::CODE_SYSTEM_SUBSUMES,
        fhir_types::r4::operations::value_set_expand::VALUE_SET_EXPAND,
        fhir_types::r4::operations::value_set_validate_code::VALUE_SET_VALIDATE_CODE,
        fhir_types::r4::operations::concept_map_translate::CONCEPT_MAP_TRANSLATE,
        fhir_types::r4b::operations::code_system_lookup::CODE_SYSTEM_LOOKUP,
        fhir_types::r4b::operations::code_system_validate_code::CODE_SYSTEM_VALIDATE_CODE,
        fhir_types::r4b::operations::code_system_subsumes::CODE_SYSTEM_SUBSUMES,
        fhir_types::r4b::operations::value_set_expand::VALUE_SET_EXPAND,
        fhir_types::r4b::operations::value_set_validate_code::VALUE_SET_VALIDATE_CODE,
        fhir_types::r4b::operations::concept_map_translate::CONCEPT_MAP_TRANSLATE,
        fhir_types::r5::operations::code_system_lookup::CODE_SYSTEM_LOOKUP,
        fhir_types::r5::operations::code_system_validate_code::CODE_SYSTEM_VALIDATE_CODE,
        fhir_types::r5::operations::code_system_subsumes::CODE_SYSTEM_SUBSUMES,
        fhir_types::r5::operations::value_set_expand::VALUE_SET_EXPAND,
        fhir_types::r5::operations::value_set_validate_code::VALUE_SET_VALIDATE_CODE,
        fhir_types::r5::operations::concept_map_translate::CONCEPT_MAP_TRANSLATE,
        fhir_types::r6::operations::code_system_lookup::CODE_SYSTEM_LOOKUP,
        fhir_types::r6::operations::code_system_validate_code::CODE_SYSTEM_VALIDATE_CODE,
        fhir_types::r6::operations::code_system_subsumes::CODE_SYSTEM_SUBSUMES,
        fhir_types::r6::operations::value_set_expand::VALUE_SET_EXPAND,
        fhir_types::r6::operations::value_set_validate_code::VALUE_SET_VALIDATE_CODE,
        fhir_types::r6::operations::concept_map_translate::CONCEPT_MAP_TRANSLATE,
    ];

    /// An operation declaring one parameter of each source, none of them in
    /// [`SERVED`] but the version's own.
    const PROBE: Operation = Operation {
        url: "http://example.org/OperationDefinition/probe",
        resource: "CodeSystem",
        code: "probe",
        system: false,
        type_level: true,
        instance: false,
        parameters: &[
            parameter("own", ParameterUse::In, ParameterSource::Version),
            parameter("ecosystem-in", ParameterUse::In, ParameterSource::Ecosystem),
            parameter(
                "pre-adopted-in",
                ParameterUse::In,
                ParameterSource::PreAdopted,
            ),
            parameter(
                "ecosystem-out",
                ParameterUse::Out,
                ParameterSource::Ecosystem,
            ),
        ],
    };

    const fn parameter(
        name: &'static str,
        usage: ParameterUse,
        source: ParameterSource,
    ) -> Parameter {
        Parameter {
            name,
            usage,
            cardinality: Cardinality {
                min: 0,
                max: Some(1),
            },
            type_code: Some("boolean"),
            scope: &[],
            parts: &[],
            source,
        }
    }

    #[test]
    fn every_served_entry_is_an_overlay_parameter_some_version_declares() {
        let stale: Vec<&Served> = SERVED
            .iter()
            .filter(|entry| {
                !CONTRACTS.iter().any(|operation| {
                    operation.resource == entry.resource
                        && operation.code == entry.code
                        && operation
                            .parameter(entry.usage, entry.name)
                            .is_some_and(|p| p.source != ParameterSource::Version)
                })
            })
            .collect();
        assert_eq!(
            stale,
            Vec::<&Served>::new(),
            "no contract declares these as overlay parameters"
        );
    }

    #[test]
    fn an_overlay_parameter_the_list_does_not_name_is_neither_claimed_nor_taken() {
        let names = |usage, source| -> Vec<&str> {
            implemented(&PROBE, usage, source).map(|p| p.name).collect()
        };
        assert_eq!(
            names(ParameterUse::In, ParameterSource::Ecosystem),
            Vec::<&str>::new()
        );
        assert_eq!(
            names(ParameterUse::In, ParameterSource::PreAdopted),
            Vec::<&str>::new()
        );
        assert_eq!(
            names(ParameterUse::Out, ParameterSource::Ecosystem),
            Vec::<&str>::new()
        );
        assert_eq!(input(&PROBE, "own").map(|p| p.name).ok(), Some("own"));
        for name in ["ecosystem-in", "pre-adopted-in"] {
            let refused = input(&PROBE, name).err().unwrap();
            assert_eq!(refused.status, http::StatusCode::BAD_REQUEST);
            assert_eq!(refused.code, "not-supported", "{name}");
        }
        let undeclared = input(&PROBE, "absent").err().unwrap();
        assert_eq!(undeclared.code, "invalid");
    }

    #[test]
    fn a_served_overlay_parameter_is_claimed_and_taken() {
        let lookup = fhir_types::r4::operations::code_system_lookup::CODE_SYSTEM_LOOKUP;
        let abstract_out = lookup.parameter(ParameterUse::Out, "abstract").unwrap();
        assert!(serves(&lookup, abstract_out));
        assert!(
            implemented(&lookup, ParameterUse::In, ParameterSource::PreAdopted)
                .any(|p| p.name == "useSupplement")
        );
        assert!(input(&lookup, "useSupplement").is_ok());
    }
}
