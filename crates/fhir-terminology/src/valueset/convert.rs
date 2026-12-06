// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! From a generated `ValueSet` of any served FHIR version to the model.
//!
//! The four versions share the compose elements the model needs; one macro
//! produces a module per version so they cannot drift:
//! `convert::r4b::convert(&resource)`.

use super::model::ModelError;
use crate::provider::filter::{Filter, FilterOperator};

fn text<T: AsRef<str>>(value: Option<T>) -> Option<String> {
    value.map(|v| v.as_ref().to_owned())
}

/// Refuses an element at `expression` whose first modifier extension is `url`.
fn unmodified(url: Option<&str>, expression: &str) -> Result<(), ModelError> {
    url.map_or(Ok(()), |url| {
        Err(ModelError::ModifierExtension {
            url: url.to_owned(),
            expression: expression.to_owned(),
        })
    })
}

/// One `compose.include.filter`, located at `expression` in `system`.
fn filter(
    system: Option<&str>,
    expression: &str,
    property: Option<&str>,
    op: Option<&str>,
    value: Option<&str>,
) -> Result<Filter, ModelError> {
    let property = property.unwrap_or_default().to_owned();
    let op_code = op.unwrap_or_default();
    let op = FilterOperator::parse(op_code).ok_or_else(|| ModelError::FilterOperator {
        property: property.clone(),
        op: op_code.to_owned(),
    })?;
    let value = value.ok_or_else(|| ModelError::FilterValue {
        system: system.unwrap_or_default().to_owned(),
        property: property.clone(),
        op: op_code.to_owned(),
        expression: expression.to_owned(),
    })?;
    Ok(Filter {
        property,
        op,
        value: value.to_owned(),
    })
}

/// The cross-version extension an R4 resource carries R5's
/// `ValueSet.compose.property` in (<https://hl7.org/fhir/versions.html#extensions>).
const COMPOSE_PROPERTY_EXTENSION: &str =
    "http://hl7.org/fhir/5.0/StructureDefinition/extension-ValueSet.compose.property";

/// The cross-version extension an R4 resource carries an R5 filter operator in
/// (<https://hl7.org/fhir/versions.html#extensions>).
const FILTER_OP_EXTENSION: &str =
    "http://hl7.org/fhir/5.0/StructureDefinition/extension-ValueSet.compose.include.filter.op";

/// The cross-version extension an R4 resource carries R5's
/// `ValueSet.expansion.property` in (<https://hl7.org/fhir/versions.html#extensions>).
const EXPANSION_PROPERTY_EXTENSION: &str =
    "http://hl7.org/fhir/5.0/StructureDefinition/extension-ValueSet.expansion.property";

/// The cross-version extension an R4 resource carries R5's
/// `ValueSet.expansion.contains.property` in (<https://hl7.org/fhir/versions.html#extensions>).
const CONTAINS_PROPERTY_EXTENSION: &str =
    "http://hl7.org/fhir/5.0/StructureDefinition/extension-ValueSet.expansion.contains.property";

macro_rules! convert_value_set {
    (@helpers with, $module:ident) => {};
    (@helpers extended, $module:ident) => {
            /// The text of the sub-extension `url` of a cross-version extension.
            fn part_text(parts: &[fhir_types::$module::extension::Extension], url: &str) -> Option<String> {
                parts.iter().find(|p| p.url == url).and_then(|p| p.value.as_ref()).and_then(extension_value).map(|v| v.as_text())
            }

            /// An extension value as a property value, for the types a property takes.
            fn extension_value(value: &fhir_types::$module::extension::ExtensionValue) -> Option<crate::provider::PropertyValue> {
                use crate::provider::PropertyValue;
                use fhir_types::$module::extension::ExtensionValue as X;
                Some(match value {
                    X::Code(c) => PropertyValue::Code(c.value.clone()?),
                    X::Uri(u) => PropertyValue::Uri(u.value.clone()?),
                    X::String(t) => PropertyValue::String(t.value.clone()?),
                    X::Coding(c) => coding_value(c)?,
                    X::Integer(i) => PropertyValue::Integer(i64::from(i.value?)),
                    X::Boolean(b) => PropertyValue::Boolean(b.value?),
                    X::DateTime(d) => PropertyValue::DateTime(d.value.clone()?),
                    X::Decimal(d) => PropertyValue::Decimal(d.value.clone()?),
                    _ => return None,
                })
            }
    };
    (@expansion_properties with, $module:ident, $source:ident) => {
        $source
            .property
            .iter()
            .filter_map(|p| {
                Some(crate::valueset::expansion::ExpansionProperty {
                    code: p.code.value.clone()?,
                    uri: p.uri.as_ref().and_then(|u| u.value.clone()),
                })
            })
            .collect()
    };
    (@expansion_properties extended, $module:ident, $source:ident) => {
        $source
            .extension
            .iter()
            .filter(|x| x.url == super::EXPANSION_PROPERTY_EXTENSION)
            .filter_map(|x| {
                Some(crate::valueset::expansion::ExpansionProperty {
                    code: part_text(&x.extension, "code")?,
                    uri: part_text(&x.extension, "uri"),
                })
            })
            .collect()
    };
    (@entry_properties with, $module:ident, $entry:ident) => {
        $entry
            .property
            .iter()
            .filter_map(|p| {
                use fhir_types::$module::value_set::ValueSetExpansionContainsPropertyValue as V;
                let value = match &p.value {
                    V::Code(c) => crate::provider::PropertyValue::Code(c.value.clone()?),
                    V::Coding(c) => coding_value(c)?,
                    V::String(t) => crate::provider::PropertyValue::String(t.value.clone()?),
                    V::Integer(i) => crate::provider::PropertyValue::Integer(i64::from(i.value?)),
                    V::Boolean(b) => crate::provider::PropertyValue::Boolean(b.value?),
                    V::DateTime(d) => crate::provider::PropertyValue::DateTime(d.value.clone()?),
                    V::Decimal(d) => crate::provider::PropertyValue::Decimal(d.value.clone()?),
                };
                Some(crate::provider::Property {
                    code: p.code.value.clone()?,
                    value: Some(value),
                    ..crate::provider::Property::default()
                })
            })
            .collect()
    };
    (@entry_properties extended, $module:ident, $entry:ident) => {
        $entry
            .extension
            .iter()
            .filter(|x| x.url == super::CONTAINS_PROPERTY_EXTENSION)
            .filter_map(|x| {
                let value = x
                    .extension
                    .iter()
                    .find(|p| p.url == "value")
                    .and_then(|p| p.value.as_ref())
                    .and_then(extension_value);
                Some(crate::provider::Property {
                    code: part_text(&x.extension, "code")?,
                    value,
                    ..crate::provider::Property::default()
                })
            })
            .collect()
    };
    (@value required, $f:ident) => {
        $f.value.value.as_deref()
    };
    (@value optional, $f:ident) => {
        $f.value.as_ref().and_then(|v| v.value.as_deref())
    };
    (@property with, $module:ident, $source:ident) => {
        $source
            .property
            .iter()
            .filter_map(|p| p.value.clone())
            .collect()
    };
    (@algorithm with, $module:ident, $resource:ident) => {
        crate::version_algorithm::declared_algorithm!(
            element, $module, value_set, ValueSetVersionAlgorithm, $resource
        )
    };
    (@algorithm extended, $module:ident, $resource:ident) => {
        crate::version_algorithm::declared_algorithm!(extension, $module, $resource)
    };
    (@property extended, $module:ident, $source:ident) => {
        $source
            .extension
            .iter()
            .filter(|x| x.url == super::COMPOSE_PROPERTY_EXTENSION)
            .filter_map(|x| match &x.value {
                Some(fhir_types::$module::extension::ExtensionValue::String(s)) => s.value.clone(),
                _ => None,
            })
            .collect()
    };
    ($module:ident, $value:tt, $property:tt) => {
        /// The conversion for this FHIR version's `ValueSet`.
        pub mod $module {
            use fhir_types::$module::value_set::{ValueSet, ValueSetComposeInclude};

            use super::super::model::{ModelError, ValueSetModel};
            use super::text;
            use crate::provider::compose::{Compose, ConceptRef, Include, SystemRef};
            use crate::valueset::stored_expansion::{StoredEntry, StoredExpansion, StoredParameter};

            /// A `Coding` as a property value.
            fn coding_value(coding: &fhir_types::$module::coding::Coding) -> Option<crate::provider::PropertyValue> {
                Some(crate::provider::PropertyValue::Coding {
                    system: coding.system.as_ref().and_then(|s| s.value.clone())?,
                    code: coding.code.as_ref().and_then(|c| c.value.clone())?,
                    display: coding.display.as_ref().and_then(|d| d.value.clone()),
                })
            }

            convert_value_set!(@helpers $property, $module);

            /// One `expansion.contains` entry with its children.
            fn entry(source: &fhir_types::$module::value_set::ValueSetExpansionContains) -> StoredEntry {
                StoredEntry {
                    system: text(source.system.as_ref().and_then(|s| s.value.as_deref())),
                    version: text(source.version.as_ref().and_then(|v| v.value.as_deref())),
                    code: text(source.code.as_ref().and_then(|c| c.value.as_deref())),
                    display: text(source.display.as_ref().and_then(|d| d.value.as_deref())),
                    inactive: source.inactive.as_ref().and_then(|b| b.value) == Some(true),
                    abstract_concept: source.r#abstract.as_ref().and_then(|b| b.value) == Some(true),
                    designations: source
                        .designation
                        .iter()
                        .filter_map(|d| {
                            Some(crate::provider::Designation {
                                language: text(d.language.as_ref().and_then(|l| l.value.as_deref())),
                                use_: d.r#use.as_ref().and_then(|u| {
                                    Some(crate::provider::DesignationUse {
                                        system: u.system.as_ref().and_then(|s| s.value.clone())?,
                                        code: u.code.as_ref().and_then(|c| c.value.clone())?,
                                        display: u.display.as_ref().and_then(|t| t.value.clone()),
                                    })
                                }),
                                value: d.value.value.clone()?,
                                standards_status: None,
                            })
                        })
                        .collect(),
                    properties: convert_value_set!(@entry_properties $property, $module, source),
                    contains: source.contains.iter().map(entry).collect(),
                }
            }

            /// The `expansion` the resource carries.
            fn expansion_of(source: &fhir_types::$module::value_set::ValueSetExpansion) -> StoredExpansion {
                use fhir_types::$module::value_set::ValueSetExpansionParameterValue as P;
                StoredExpansion {
                    total: source.total.as_ref().and_then(|t| t.value).map(i64::from),
                    offset: source.offset.as_ref().and_then(|o| o.value).map(i64::from),
                    parameters: source
                        .parameter
                        .iter()
                        .filter_map(|p| {
                            let value = match p.value.as_ref()? {
                                P::String(v) => v.value.clone(),
                                P::Boolean(v) => v.value.map(|b| b.to_string()),
                                P::Integer(v) => v.value.map(|i| i.to_string()),
                                P::Decimal(v) => v.value.clone(),
                                P::Uri(v) => v.value.clone(),
                                P::Code(v) => v.value.clone(),
                                P::DateTime(v) => v.value.clone(),
                            }?;
                            Some(StoredParameter {
                                name: p.name.value.clone()?,
                                value,
                            })
                        })
                        .collect(),
                    properties: convert_value_set!(@expansion_properties $property, $module, source),
                    contains: source.contains.iter().map(entry).collect(),
                }
            }

            fn include(source: &ValueSetComposeInclude, at: &str) -> Result<Include, ModelError> {
                super::unmodified(source.modifier_extension.first().map(|x| x.url.as_str()), at)?;
                for (index, c) in source.concept.iter().enumerate() {
                    super::unmodified(
                        c.modifier_extension.first().map(|x| x.url.as_str()),
                        &format!("{at}.concept[{index}]"),
                    )?;
                }
                let system = source.system.as_ref().and_then(|s| s.value.as_deref());
                let mut filters = Vec::with_capacity(source.filter.len());
                for (index, f) in source.filter.iter().enumerate() {
                    super::unmodified(
                        f.modifier_extension.first().map(|x| x.url.as_str()),
                        &format!("{at}.filter[{index}]"),
                    )?;
                    // NOTE: an R4 resource converted from R5 carries `child-of` and
                    // `descendent-leaf` in the cross-version extension on `op`
                    // (<https://hl7.org/fhir/versions.html#extensions>).
                    let extended = f.op.extension.iter().find(|x| x.url == super::FILTER_OP_EXTENSION).and_then(|x| match &x.value {
                        Some(fhir_types::$module::extension::ExtensionValue::Code(c)) => c.value.as_deref(),
                        _ => None,
                    });
                    filters.push(super::filter(
                        system,
                        &format!("{at}.filter[{index}]"),
                        f.property.value.as_deref(),
                        f.op.value.as_deref().or(extended),
                        convert_value_set!(@value $value, f),
                    )?);
                }
                Ok(Include {
                    system: text(system).map(
                        |url| SystemRef {
                            url,
                            version: text(source.version.as_ref().and_then(|v| v.value.as_deref())),
                        },
                    ),
                    concepts: source
                        .concept
                        .iter()
                        .map(|c| ConceptRef {
                            code: text(c.code.value.as_deref()).unwrap_or_default(),
                            display: text(c.display.as_ref().and_then(|d| d.value.as_deref())),
                            // NOTE: `valueset-deprecated` and a `deprecated` standards status both mark a
                            // concept the value set still lists but discourages
                            // (<https://hl7.org/fhir/extensions/StructureDefinition-structuredefinition-standards-status.html>).
                            deprecated: c.extension.iter().any(|x| {
                                match (x.url.as_str(), &x.value) {
                                    (
                                        "http://hl7.org/fhir/StructureDefinition/valueset-deprecated",
                                        Some(fhir_types::$module::extension::ExtensionValue::Boolean(b)),
                                    ) => b.value == Some(true),
                                    // The ecosystem's fixtures spell the boolean as a code.
                                    (
                                        "http://hl7.org/fhir/StructureDefinition/valueset-deprecated",
                                        Some(fhir_types::$module::extension::ExtensionValue::Code(c)),
                                    ) => c.value.as_deref() == Some("true"),
                                    (
                                        "http://hl7.org/fhir/StructureDefinition/structuredefinition-standards-status",
                                        Some(fhir_types::$module::extension::ExtensionValue::Code(c)),
                                    ) => c.value.as_deref() == Some("deprecated"),
                                    _ => false,
                                }
                            }),
                            echoes: crate::provider::compose::Echoes::read(
                                crate::provider::compose::Origin::ValueSet,
                                c.extension.iter().map(|x| crate::provider::compose::stated!($module, x)),
                                c.display.iter().flat_map(|d| &d.extension).map(|x| crate::provider::compose::stated!($module, x)),
                            ),
                        })
                        .collect(),
                    filters,
                    value_sets: source
                        .value_set
                        .iter()
                        .filter_map(|v| text(v.value.as_deref()))
                        .collect(),
                })
            }

            /// The `compose` of a `ValueSet` of this FHIR version as the model.
            fn compose_of(
                source: &fhir_types::$module::value_set::ValueSetCompose,
            ) -> Result<Compose, ModelError> {
                super::unmodified(
                    source.modifier_extension.first().map(|x| x.url.as_str()),
                    "ValueSet.compose",
                )?;
                let mut compose = Compose {
                    inactive: source.inactive.as_ref().and_then(|b| b.value),
                    property: convert_value_set!(@property $property, $module, source),
                    ..Compose::default()
                };
                for (index, i) in source.include.iter().enumerate() {
                    compose
                        .include
                        .push(include(i, &format!("ValueSet.compose.include[{index}]"))?);
                }
                for (index, e) in source.exclude.iter().enumerate() {
                    compose
                        .exclude
                        .push(include(e, &format!("ValueSet.compose.exclude[{index}]"))?);
                }
                Ok(compose)
            }

            /// Reduces a `ValueSet` of this FHIR version to the model.
            ///
            /// # Errors
            ///
            /// Returns [`ModelError`] for a filter with an unknown operator or
            /// with no value, and for a modifier extension on the resource or
            /// its compose.
            pub fn convert(resource: &ValueSet) -> Result<ValueSetModel, ModelError> {
                // NOTE: `ValueSet.url` is 0..1 (<https://hl7.org/fhir/R4B/valueset.html>);
                // an inline value set may have none, a stored one must (the loader checks).
                let url = text(resource.url.as_ref().and_then(|u| u.value.as_deref()))
                    .unwrap_or_default();
                super::unmodified(
                    resource.modifier_extension.first().map(|x| x.url.as_str()),
                    "ValueSet",
                )?;
                let compose = match &resource.compose {
                    Some(source) => compose_of(source)?,
                    None => Compose::default(),
                };
                let string = |value: &Option<fhir_types::$module::primitives::String>| {
                    text(value.as_ref().and_then(|v| v.value.as_deref()))
                };
                let flag = |value: &Option<fhir_types::$module::primitives::Boolean>| {
                    value.as_ref().and_then(|b| b.value)
                };
                // NOTE: `valueset-supplement` names the supplements a value set needs
                // (<https://hl7.org/fhir/R4B/extension-valueset-supplement.html>).
                let supplements = resource
                    .extension
                    .iter()
                    .filter(|x| x.url == "http://hl7.org/fhir/StructureDefinition/valueset-supplement")
                    .filter_map(|x| match &x.value {
                        Some(fhir_types::$module::extension::ExtensionValue::Canonical(c)) => c.value.clone(),
                        _ => None,
                    })
                    .collect();
                // NOTE: `valueset-expansion-parameter` on the compose carries the
                // value set's default expansion parameters
                // (<https://hl7.org/fhir/R4B/extension-valueset-expansion-parameter.html>).
                let expansion_parameters = resource
                    .compose
                    .iter()
                    .flat_map(|c| c.extension.iter())
                    .filter(|x| x.url == "http://hl7.org/fhir/StructureDefinition/valueset-expansion-parameter")
                    .filter_map(|x| {
                        let part = |name: &str| {
                            x.extension.iter().find(|p| p.url == name).and_then(|p| match &p.value {
                                Some(fhir_types::$module::extension::ExtensionValue::Code(c)) => c.value.clone(),
                                Some(fhir_types::$module::extension::ExtensionValue::String(s)) => s.value.clone(),
                                Some(fhir_types::$module::extension::ExtensionValue::Uri(u)) => u.value.clone(),
                                Some(fhir_types::$module::extension::ExtensionValue::Canonical(c)) => c.value.clone(),
                                Some(fhir_types::$module::extension::ExtensionValue::Boolean(b)) => {
                                    b.value.map(|b| b.to_string())
                                }
                                Some(fhir_types::$module::extension::ExtensionValue::Integer(i)) => {
                                    i.value.map(|i| i.to_string())
                                }
                                _ => None,
                            })
                        };
                        Some(crate::valueset::model::ExpansionDefault {
                            name: part("name")?,
                            value: part("value")?,
                        })
                    })
                    .collect();
                // NOTE: a canonical reference to a contained resource is the
                // `#id` fragment of the container
                // (<https://hl7.org/fhir/R4B/references.html#canonical>).
                let mut contained = std::collections::BTreeMap::new();
                for entry in &resource.contained {
                    if let fhir_types::$module::resource::Resource::ValueSet(inner) = entry
                        && let Some(id) = inner.id.as_deref()
                    {
                        contained.insert(id.to_owned(), convert(inner)?);
                    }
                }
                let standards_status = resource
                    .extension
                    .iter()
                    .find(|x| x.url == "http://hl7.org/fhir/StructureDefinition/structuredefinition-standards-status")
                    .and_then(|x| match &x.value {
                        Some(fhir_types::$module::extension::ExtensionValue::Code(c)) => c.value.clone(),
                        _ => None,
                    });
                Ok(ValueSetModel {
                    id: resource.id.clone(),
                    url,
                    version: string(&resource.version),
                    language: text(resource.language.as_ref().and_then(|l| l.value.as_deref())),
                    supplements,
                    expansion_parameters,
                    standards_status,
                    name: string(&resource.name),
                    title: string(&resource.title),
                    status: text(resource.status.value.as_deref()).unwrap_or_default(),
                    version_algorithm: convert_value_set!(@algorithm $property, $module, resource),
                    experimental: flag(&resource.experimental),
                    date: text(resource.date.as_ref().and_then(|d| d.value.as_deref())),
                    publisher: string(&resource.publisher),
                    description: text(
                        resource
                            .description
                            .as_ref()
                            .and_then(|d| d.value.as_deref()),
                    ),
                    copyright: text(
                        resource.copyright.as_ref().and_then(|c| c.value.as_deref()),
                    ),
                    immutable: flag(&resource.immutable),
                    compose,
                    expansion: resource.expansion.as_ref().map(expansion_of),
                    contained,
                })
            }
        }
    };
}

// NOTE: `ValueSet.compose.property` is an R5 element; R4 and R4B carry it in its
// cross-version extension (<https://hl7.org/fhir/versions.html#extensions>).
convert_value_set!(r4, required, extended);
convert_value_set!(r4b, required, extended);
convert_value_set!(r5, required, with);
convert_value_set!(r6, optional, with);
