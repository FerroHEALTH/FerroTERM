// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The refusal of a request that carries a modifier extension this server
//! does not understand.
//!
//! FHIR: "Implementations SHALL ensure that they do not process data
//! containing unrecognized modifier extensions"
//! (<https://hl7.org/fhir/R5/extensibility.html#modifierExtension>). The
//! server recognises no modifier extension. One on a parameter, or in a
//! resource a parameter carries as its input, refuses the request; one in a
//! `tx-resource` makes that resource unusable, which refuses a request only
//! when it resolves the resource (the terminology ecosystem's `modifiers` and
//! `errors/filter-modifier` cases). Each refusal is a `business-rule` issue at
//! the element that carries the extension.
//!
//! A resource's `implicitRules` the server does not understand is refused the
//! same way, at `<Resource>.implicitRules`: the terminology ecosystem treats it
//! like an unknown modifier extension on the resource (tx-ecosystem IG,
//! `requirements.md` at c624672, Extensions, Implicit rules).

use fhir_types::codec::{Object, Value};
use http::StatusCode;

use crate::artefact::TX_RESOURCE;
use crate::outcome::Failure;

/// The element that names a modifier extension.
const MODIFIER_EXTENSION: &str = "modifierExtension";

/// The element that names a resource's implicit rules.
const IMPLICIT_RULES: &str = "implicitRules";

/// The implicit rules every server in the ecosystem understands: content
/// converted between FHIR versions that left out a code the other version
/// requires (tx-ecosystem IG, `requirements.md` at c624672, Implicit rules).
const UNDERSTOOD_RULES: &str =
    "https://hl7.org/fhir/implicit-rules/omitted-mandatory-interversion-code";

/// What a refused element carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Carried {
    /// A modifier extension.
    Modifier,
    /// Implicit rules on the resource.
    ImplicitRules,
}

/// A modifier extension found in a request: its `url` and the path of the
/// element that carries it, rooted at the resource that holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Found {
    /// The resource type the path starts at.
    resource: String,
    /// The path, as an `issue.expression`.
    expression: String,
    /// The extension's `url`, or the implicit rules.
    url: String,
    /// Whether the element is a modifier extension or implicit rules.
    carried: Carried,
}

/// The first modifier extension in `object`, a resource of `resource` type at
/// `path`, in the order of its elements' names; a resource nested in it (a
/// `Parameters.parameter.resource`) is rooted at its own type, and the
/// resource of a `tx-resource` parameter is left to [`resource_refusal`].
fn first(object: &Object, resource: &str, path: &str) -> Option<Found> {
    let supplied = object.get("name").and_then(Value::as_str) == Some(TX_RESOURCE);
    if path == resource
        && let Some(rules) = object.get(IMPLICIT_RULES).and_then(Value::as_str)
        && rules != UNDERSTOOD_RULES
    {
        return Some(Found {
            resource: resource.to_owned(),
            expression: format!("{path}.{IMPLICIT_RULES}"),
            url: rules.to_owned(),
            carried: Carried::ImplicitRules,
        });
    }
    if let Some(Value::Array(extensions)) = object.get(MODIFIER_EXTENSION)
        && let Some(extension) = extensions.first()
    {
        return Some(Found {
            resource: resource.to_owned(),
            expression: path.to_owned(),
            url: extension
                .get("url")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            carried: Carried::Modifier,
        });
    }
    for (name, value) in object {
        if name == MODIFIER_EXTENSION {
            continue;
        }
        let found = match value {
            Value::Object(_) if name == "resource" && supplied => None,
            Value::Object(child) if name == "resource" || name == "contained" => nested(child),
            Value::Object(child) => first(child, resource, &format!("{path}.{name}")),
            Value::Array(items) => items
                .iter()
                .enumerate()
                .find_map(|(index, item)| match item {
                    Value::Object(child) if name == "contained" => nested(child),
                    Value::Object(child) => {
                        first(child, resource, &format!("{path}.{name}[{index}]"))
                    }
                    _ => None,
                }),
            _ => None,
        };
        if found.is_some() {
            return found;
        }
    }
    None
}

/// The first modifier extension in a resource nested in a request.
fn nested(object: &Object) -> Option<Found> {
    let resource = object.get("resourceType").and_then(Value::as_str)?;
    first(object, resource, resource)
}

/// Refuses the request whose `Parameters` are `parameters` when it carries
/// what this server does not understand.
///
/// That is a modifier extension on a parameter, or in a resource a parameter
/// other than `tx-resource` carries, and implicit rules on the `Parameters` or
/// on such a resource.
///
/// # Errors
///
/// Returns a `422` `business-rule` failure at the element that carries it, a
/// value set's classified `vs-invalid`.
pub fn refuse(parameters: &Object) -> Result<(), Failure> {
    first(parameters, "Parameters", "Parameters").map_or(Ok(()), |found| Err(failure(&found)))
}

/// Why a `tx-resource` cannot be used: a modifier extension or implicit rules
/// the server does not understand.
#[must_use]
pub fn resource_refusal(resource: &Object) -> Option<Failure> {
    nested(resource).map(|found| failure(&found))
}

/// The refusal of the modifier extension `found`.
fn failure(found: &Found) -> Failure {
    let what = match found.resource.as_str() {
        "Parameters" => String::from("the request cannot be processed"),
        other => format!("the {other} cannot be used"),
    };
    let text = match found.carried {
        Carried::Modifier => format!(
            "The modifier extension {} on {} is not understood, so {what}",
            found.url, found.expression
        ),
        Carried::ImplicitRules => format!(
            "The implicit rules {} on {} are not understood, so {what}",
            found.url, found.expression
        ),
    };
    let failure = Failure::new(StatusCode::UNPROCESSABLE_ENTITY, "business-rule", text)
        .at(found.expression.clone());
    // NOTE: a modifier the server does not know leaves a value set's meaning undefined, the
    // `vs-invalid` of tx-issue-type, as the ecosystem's `modifier-vs-*` cases expect.
    if found.resource == "ValueSet" {
        failure.kind("vs-invalid")
    } else {
        failure
    }
}

#[cfg(test)]
mod tests {
    use fhir_types::codec::{Object, Value};

    use super::{refuse, resource_refusal};

    fn object(json: &str) -> Object {
        match serde_json::from_str::<Value>(json).expect("json") {
            Value::Object(object) => object,
            _ => panic!("an object"),
        }
    }

    const URL: &str = "http://example.org/unknown-modifier";

    #[test]
    fn a_parameter_carrying_one_is_named_by_its_index() {
        let request = object(&format!(
            r#"{{"resourceType":"Parameters","parameter":[{{"name":"a","valueString":"x"}},{{"name":"b","valueString":"y","modifierExtension":[{{"url":"{URL}"}}]}}]}}"#
        ));
        let failure = refuse(&request).expect_err("refused");
        assert_eq!(
            failure.expression.as_deref(),
            Some("Parameters.parameter[1]")
        );
        assert!(failure.text.contains(URL), "{}", failure.text);
    }

    #[test]
    fn a_resource_in_a_parameter_is_named_from_its_own_root() {
        let request = object(&format!(
            r#"{{"resourceType":"Parameters","parameter":[{{"name":"valueSet","resource":{{"resourceType":"ValueSet","compose":{{"include":[{{"system":"s","concept":[{{"code":"a"}},{{"code":"b","designation":[{{"value":"v","modifierExtension":[{{"url":"{URL}"}}]}}]}}]}}]}}}}}}]}}"#
        ));
        let failure = refuse(&request).expect_err("refused");
        assert_eq!(
            failure.expression.as_deref(),
            Some("ValueSet.compose.include[0].concept[1].designation[0]")
        );
        assert_eq!(failure.code, "business-rule");
        assert_eq!(failure.kind, "vs-invalid");
        assert_eq!(failure.status, http::StatusCode::UNPROCESSABLE_ENTITY);
        assert!(failure.text.contains(URL), "{}", failure.text);
    }

    #[test]
    fn a_supplied_code_system_is_refused_where_it_is_used_and_a_plain_extension_never() {
        let request = object(&format!(
            r#"{{"resourceType":"Parameters","parameter":[{{"name":"tx-resource","resource":{{"resourceType":"CodeSystem","modifierExtension":[{{"url":"{URL}"}}],"concept":[{{"code":"a"}}]}}}}]}}"#
        ));
        assert!(
            refuse(&request).is_ok(),
            "a supplied resource refuses only when used"
        );
        let Some(Value::Array(parameters)) = request.get("parameter") else {
            panic!("parameters");
        };
        let Some(Value::Object(carried)) = parameters[0].get("resource") else {
            panic!("a resource");
        };
        let failure = resource_refusal(carried).expect("refused");
        assert_eq!(failure.expression.as_deref(), Some("CodeSystem"));
        assert_eq!(failure.kind, "business-rule");
        let clean = object(
            r#"{"resourceType":"Parameters","parameter":[{"name":"code","valueCode":"a","extension":[{"url":"http://example.org/plain"}]}]}"#,
        );
        assert!(refuse(&clean).is_ok(), "a plain extension is no modifier");
    }

    const RULES: &str = "http://example.org/unknown-rules";

    #[test]
    fn implicit_rules_on_the_request_or_a_resource_in_it_refuse_it() {
        let request = object(&format!(
            r#"{{"resourceType":"Parameters","implicitRules":"{RULES}","parameter":[{{"name":"code","valueCode":"a"}}]}}"#
        ));
        let failure = refuse(&request).expect_err("refused");
        assert_eq!(
            failure.expression.as_deref(),
            Some("Parameters.implicitRules")
        );
        assert_eq!(failure.code, "business-rule");
        assert_eq!(failure.status, http::StatusCode::UNPROCESSABLE_ENTITY);
        assert!(failure.text.contains(RULES), "{}", failure.text);
        let request = object(&format!(
            r#"{{"resourceType":"Parameters","parameter":[{{"name":"valueSet","resource":{{"resourceType":"ValueSet","implicitRules":"{RULES}"}}}}]}}"#
        ));
        let failure = refuse(&request).expect_err("refused");
        assert_eq!(
            failure.expression.as_deref(),
            Some("ValueSet.implicitRules")
        );
        assert_eq!(failure.kind, "vs-invalid");
    }

    #[test]
    fn implicit_rules_on_a_supplied_resource_refuse_it_where_it_is_used() {
        let request = object(&format!(
            r#"{{"resourceType":"Parameters","parameter":[{{"name":"tx-resource","resource":{{"resourceType":"CodeSystem","implicitRules":"{RULES}","concept":[{{"code":"a"}}]}}}}]}}"#
        ));
        assert!(
            refuse(&request).is_ok(),
            "a supplied resource refuses only when used"
        );
        let Some(Value::Array(parameters)) = request.get("parameter") else {
            panic!("parameters");
        };
        let Some(Value::Object(carried)) = parameters[0].get("resource") else {
            panic!("a resource");
        };
        let failure = resource_refusal(carried).expect("refused");
        assert_eq!(
            failure.expression.as_deref(),
            Some("CodeSystem.implicitRules")
        );
        assert!(failure.text.contains(RULES), "{}", failure.text);
    }

    #[test]
    fn the_interversion_rules_are_understood() {
        let request = object(
            r#"{"resourceType":"Parameters","implicitRules":"https://hl7.org/fhir/implicit-rules/omitted-mandatory-interversion-code","parameter":[{"name":"valueSet","resource":{"resourceType":"ValueSet","implicitRules":"https://hl7.org/fhir/implicit-rules/omitted-mandatory-interversion-code"}}]}"#,
        );
        assert!(
            refuse(&request).is_ok(),
            "the ecosystem's rules are understood"
        );
    }
}
