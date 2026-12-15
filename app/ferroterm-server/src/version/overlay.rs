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
    /// The parameter name, or for an overlay part under a parameter of the
    /// version's own definition its dotted path (`match.originMap`).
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
    served(
        "CodeSystem",
        "lookup",
        ParameterUse::In,
        "post-coordination-metadata",
    ),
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
    served(
        "CodeSystem",
        "validate-code",
        ParameterUse::In,
        "useSupplement",
    ),
    served(
        "CodeSystem",
        "validate-code",
        ParameterUse::Out,
        "classificationCode",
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
    served("ConceptMap", "translate", ParameterUse::Out, "issues"),
    served("ConceptMap", "translate", ParameterUse::Out, "match.noMap"),
    served(
        "ConceptMap",
        "translate",
        ParameterUse::Out,
        "match.normalized-concept",
    ),
    served("ConceptMap", "translate", ParameterUse::Out, "match.note"),
    served(
        "ConceptMap",
        "translate",
        ParameterUse::Out,
        "match.originMap",
    ),
    served("ConceptMap", "translate", ParameterUse::Out, "match.source"),
    served(
        "ConceptMap",
        "translate",
        ParameterUse::Out,
        "match.sourceComment",
    ),
    served(
        "ConceptMap",
        "translate",
        ParameterUse::Out,
        "match.sourceConcept",
    ),
    served(
        "ConceptMap",
        "translate",
        ParameterUse::Out,
        "match.targetComment",
    ),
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
    served(
        "ValueSet",
        "validate-code",
        ParameterUse::Out,
        "classificationCode",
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

/// Whether this server implements `parameter` of `operation`, found at
/// `path` (its name, or the dotted path of a part): always for a parameter of
/// the version's own definition, and for an overlay parameter only when
/// [`SERVED`] names it.
fn serves(operation: &Operation, path: &str, parameter: &Parameter) -> bool {
    parameter.source == ParameterSource::Version
        || SERVED.iter().any(|entry| {
            entry.resource == operation.resource
                && entry.code == operation.code
                && entry.usage == parameter.usage
                && entry.name == path
        })
}

/// The overlay parameters of `operation` this server implements, of one
/// direction and one source, in declaration order: top-level parameters by
/// name, and overlay parts under a parameter of the version's own definition
/// by their dotted path (`match.originMap`).
pub(crate) fn implemented(
    operation: &Operation,
    usage: ParameterUse,
    source: ParameterSource,
) -> Vec<String> {
    let mut out = Vec::new();
    for parameter in operation.parameters_of(usage) {
        collect(
            operation,
            parameter,
            parameter.name.to_owned(),
            source,
            &mut out,
        );
    }
    out
}

/// Adds `parameter`, found at `path`, to `out` when it is an implemented
/// overlay parameter of `source`; walks the parts of a parameter of the
/// version's own definition. The parts of an overlay parameter follow it.
fn collect(
    operation: &Operation,
    parameter: &Parameter,
    path: String,
    source: ParameterSource,
    out: &mut Vec<String>,
) {
    if parameter.source == ParameterSource::Version {
        for part in parameter.parts {
            collect(
                operation,
                part,
                format!("{path}.{}", part.name),
                source,
                out,
            );
        }
    } else if parameter.source == source && serves(operation, &path, parameter) {
        out.push(path);
    }
}

/// The refusal of an overlay input at `path` this server does not implement.
fn unimplemented(operation: &Operation, path: &str) -> Failure {
    Failure::new(
        StatusCode::BAD_REQUEST,
        "not-supported",
        format!(
            "parameter `{path}` of {}/${} is defined by the terminology ecosystem and not implemented by this server",
            operation.resource, operation.code
        ),
    )
}

/// Refuses an overlay part among `given`, the parts a request sent under
/// `declared` at `path`, that this server does not implement, at any depth
/// under parameters of the version's own definition.
///
/// `name` and `parts` read a sent part, so one walk serves every version's
/// `Parameters`. A part `declared` does not declare is left to the decoder,
/// which refuses it as undeclared.
///
/// # Errors
///
/// Returns a `400` failure with `not-supported` naming the first such part by
/// its dotted path.
pub(crate) fn refuse_unimplemented_parts<P>(
    operation: &Operation,
    declared: &Parameter,
    path: &str,
    given: &[P],
    name: fn(&P) -> Option<&str>,
    parts: fn(&P) -> &[P],
) -> Result<(), Failure> {
    if declared.source != ParameterSource::Version {
        return Ok(());
    }
    for sent in given {
        let Some(part_name) = name(sent) else {
            continue;
        };
        let Some(part) = declared.part(part_name) else {
            continue;
        };
        let part_path = format!("{path}.{part_name}");
        if !serves(operation, &part_path, part) {
            return Err(unimplemented(operation, &part_path));
        }
        refuse_unimplemented_parts(operation, part, &part_path, parts(sent), name, parts)?;
    }
    Ok(())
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
    if serves(operation, name, declared) {
        Ok(declared)
    } else {
        Err(unimplemented(operation, name))
    }
}

#[cfg(test)]
mod tests {
    use fhir_types::operation::{Cardinality, Operation, Parameter, ParameterSource, ParameterUse};

    use super::{SERVED, Served, implemented, input, refuse_unimplemented_parts, serves};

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

    /// An operation declaring one parameter of each source, top-level and as
    /// a part of a parameter of its own definition, none of them in
    /// [`SERVED`] but its own.
    const PROBE: Operation = Operation {
        url: "http://example.org/OperationDefinition/probe",
        resource: "CodeSystem",
        code: "probe",
        system: false,
        type_level: true,
        instance: false,
        parameters: &[
            parameter("own", ParameterUse::In, ParameterSource::Version, &[]),
            parameter(
                "ecosystem-in",
                ParameterUse::In,
                ParameterSource::Ecosystem,
                &[],
            ),
            parameter(
                "pre-adopted-in",
                ParameterUse::In,
                ParameterSource::PreAdopted,
                &[],
            ),
            parameter(
                "ecosystem-out",
                ParameterUse::Out,
                ParameterSource::Ecosystem,
                &[],
            ),
            parameter(
                "group",
                ParameterUse::In,
                ParameterSource::Version,
                &[
                    parameter("own-part", ParameterUse::In, ParameterSource::Version, &[]),
                    parameter(
                        "ecosystem-part",
                        ParameterUse::In,
                        ParameterSource::Ecosystem,
                        &[],
                    ),
                ],
            ),
            parameter(
                "result",
                ParameterUse::Out,
                ParameterSource::Version,
                &[parameter(
                    "nested",
                    ParameterUse::Out,
                    ParameterSource::Version,
                    &[parameter(
                        "ecosystem-part",
                        ParameterUse::Out,
                        ParameterSource::Ecosystem,
                        &[],
                    )],
                )],
            ),
        ],
    };

    const fn parameter(
        name: &'static str,
        usage: ParameterUse,
        source: ParameterSource,
        parts: &'static [Parameter],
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
            parts,
            source,
        }
    }

    /// A part as a request sends it.
    struct Sent {
        name: &'static str,
        parts: Vec<Sent>,
    }

    fn sent(name: &'static str, parts: Vec<Sent>) -> Sent {
        Sent { name, parts }
    }

    /// Refuses what the request sent under the parameter at `path` of `operation`.
    fn refuse_parts(
        operation: &Operation,
        usage: ParameterUse,
        path: &str,
        given: &[Sent],
    ) -> Result<(), super::Failure> {
        let declared = operation.parameter(usage, path).unwrap();
        refuse_unimplemented_parts(
            operation,
            declared,
            path,
            given,
            |s| Some(s.name),
            |s| &s.parts,
        )
    }

    /// The parameter `entry` names in `operation`, when it is an overlay
    /// parameter there: top-level, or a part whose ancestors are all of the
    /// version's own definition.
    fn overlay_entry(operation: &Operation, entry: &Served) -> bool {
        let mut steps = entry.name.split('.');
        let Some(first) = steps.next() else {
            return false;
        };
        let Some(mut found) = operation.parameter(entry.usage, first) else {
            return false;
        };
        for step in steps {
            if found.source != ParameterSource::Version {
                return false;
            }
            let Some(part) = found.part(step) else {
                return false;
            };
            found = part;
        }
        found.usage == entry.usage && found.source != ParameterSource::Version
    }

    #[test]
    fn every_served_entry_is_an_overlay_parameter_some_version_declares() {
        let stale: Vec<&Served> = SERVED
            .iter()
            .filter(|entry| {
                !CONTRACTS.iter().any(|operation| {
                    operation.resource == entry.resource
                        && operation.code == entry.code
                        && overlay_entry(operation, entry)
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
        for (usage, source) in [
            (ParameterUse::In, ParameterSource::Ecosystem),
            (ParameterUse::In, ParameterSource::PreAdopted),
            (ParameterUse::Out, ParameterSource::Ecosystem),
        ] {
            assert_eq!(implemented(&PROBE, usage, source), Vec::<String>::new());
        }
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
    fn an_overlay_part_the_list_does_not_name_is_neither_claimed_nor_taken() {
        let refused = refuse_parts(
            &PROBE,
            ParameterUse::In,
            "group",
            &[sent("own-part", vec![]), sent("ecosystem-part", vec![])],
        )
        .err()
        .unwrap();
        assert_eq!(refused.status, http::StatusCode::BAD_REQUEST);
        assert_eq!(refused.code, "not-supported");
        assert!(
            refused.text.contains("`group.ecosystem-part`"),
            "{}",
            refused.text
        );
        assert!(
            refuse_parts(
                &PROBE,
                ParameterUse::In,
                "group",
                &[sent("own-part", vec![])]
            )
            .is_ok()
        );
        // A part the contract does not declare is the decoder's to refuse.
        assert!(refuse_parts(&PROBE, ParameterUse::In, "group", &[sent("absent", vec![])]).is_ok());
    }

    #[test]
    fn a_served_overlay_parameter_is_claimed_and_taken() {
        let lookup = fhir_types::r4::operations::code_system_lookup::CODE_SYSTEM_LOOKUP;
        let abstract_out = lookup.parameter(ParameterUse::Out, "abstract").unwrap();
        assert!(serves(&lookup, "abstract", abstract_out));
        assert!(
            implemented(&lookup, ParameterUse::In, ParameterSource::PreAdopted)
                .contains(&String::from("useSupplement"))
        );
        assert!(input(&lookup, "useSupplement").is_ok());
    }

    #[test]
    fn a_served_overlay_part_is_claimed_by_its_dotted_path() {
        let translate = fhir_types::r4::operations::concept_map_translate::CONCEPT_MAP_TRANSLATE;
        let ecosystem = implemented(&translate, ParameterUse::Out, ParameterSource::Ecosystem);
        assert!(
            ecosystem.contains(&String::from("match.noMap")),
            "{ecosystem:?}"
        );
        let pre_adopted = implemented(&translate, ParameterUse::Out, ParameterSource::PreAdopted);
        assert!(
            pre_adopted.contains(&String::from("match.originMap")),
            "{pre_adopted:?}"
        );
    }
}
