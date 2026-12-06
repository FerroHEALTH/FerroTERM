// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! A model back to a generated `ValueSet`, for reads and expansions.
//!
//! One macro produces a module per served version so they cannot drift:
//! `render::r4b::value_set(&model, true)`, `render::r4b::expansion(&outcome)`.
//! R5 declares `expansion.property` and `contains.property`
//! (<https://hl7.org/fhir/R5/valueset.html>); the `element` arms fill them.
//! R4 and R4B carry the same content as the cross-version extensions
//! `http://hl7.org/fhir/5.0/StructureDefinition/extension-ValueSet.expansion.property`
//! and `…extension-ValueSet.expansion.contains.property`
//! (<https://hl7.org/fhir/R5/versions.html#extensions>); the `extension` arms fill those.

/// The echoed extensions an expansion entry carries
/// (<https://hl7.org/fhir/uv/tx-ecosystem/requirements.html>, Extensions).
const RENDERING_STYLE: &str = "http://hl7.org/fhir/StructureDefinition/rendering-style";
const RENDERING_XHTML: &str = "http://hl7.org/fhir/StructureDefinition/rendering-xhtml";
const VALUESET_LABEL: &str = "http://hl7.org/fhir/StructureDefinition/valueset-label";
const VALUESET_CONCEPT_ORDER: &str =
    "http://hl7.org/fhir/StructureDefinition/valueset-conceptOrder";
const VALUESET_CONCEPT_DEFINITION: &str =
    "http://hl7.org/fhir/StructureDefinition/valueset-concept-definition";
/// The cross-version extension carrying R5's `ValueSet.expansion.property`.
const EXPANSION_PROPERTY_EXTENSION: &str =
    "http://hl7.org/fhir/5.0/StructureDefinition/extension-ValueSet.expansion.property";
/// The cross-version extension carrying R5's `ValueSet.expansion.contains.property`.
const CONTAINS_PROPERTY_EXTENSION: &str =
    "http://hl7.org/fhir/5.0/StructureDefinition/extension-ValueSet.expansion.contains.property";
/// The extension marking an expansion that leaves out codes the value set
/// admits (`ValueSet.expansion`, a mandatory `boolean`,
/// <https://hl7.org/fhir/R4B/extension-valueset-unclosed.html>).
const UNCLOSED_EXTENSION: &str = "http://hl7.org/fhir/StructureDefinition/valueset-unclosed";
/// The extension on `ValueSet.expansion` naming the contained
/// `OperationOutcome` that holds the expansion's issues.
// NOTE: no published `StructureDefinition` defines it; the ecosystem suite's
// `simple-expand-enum-invalid` case is the source (test cases 1.12.0).
const EXPANSION_ISSUE_EXTENSION: &str = "http://hl7.org/fhir/StructureDefinition/expansion-issue";
/// The id of the contained `OperationOutcome` with the expansion's issues.
const EXPANSION_ISSUES_ID: &str = "oo1";
/// The extension stating why an expansion is unclosed, beside the mark.
// NOTE: no published `StructureDefinition` defines it; the ecosystem suite's
// `fragment/fragment-expansion` case is the source
// (<https://github.com/HL7/fhir-tx-ecosystem-ig>, tests/fragment).
const UNCLOSED_REASON_EXTENSION: &str =
    "http://hl7.org/fhir/StructureDefinition/valueset-unclosed-reason";

/// The `ValueSet.status` to write for `model`.
///
/// `status` is 1..1, so a value set read from a resource that stated none
/// still has to state one; `unknown` is the `PublicationStatus` code for
/// exactly that ("The resource status is undetermined",
/// <https://hl7.org/fhir/R4B/codesystem-publication-status.html>).
fn status(model: &crate::valueset::model::ValueSetModel) -> &str {
    match model.status.as_str() {
        "" => "unknown",
        stated => stated,
    }
}

macro_rules! render_value_set {
    // R6 makes `compose.include.filter.value` optional
    // (<https://hl7.org/fhir/6.0.0-snapshot1/valueset-definitions.html#ValueSet.compose.include.filter.value>).
    (@filter_value required, $f:ident) => {
        $f.value.as_str().into()
    };
    (@filter_value optional, $f:ident) => {
        Some($f.value.as_str().into())
    };
    (@helpers extension, $module:ident) => {
        /// A property value as an extension value.
        fn extension_value(
            value: &crate::provider::PropertyValue,
        ) -> fhir_types::$module::extension::ExtensionValue {
            use crate::provider::PropertyValue;
            use fhir_types::$module::extension::ExtensionValue;
            match value {
                PropertyValue::Code(c) => ExtensionValue::Code(c.as_str().into()),
                PropertyValue::Uri(u) => ExtensionValue::Uri(u.as_str().into()),
                PropertyValue::String(s) => ExtensionValue::String(s.as_str().into()),
                PropertyValue::Coding {
                    system,
                    code,
                    display,
                } => ExtensionValue::Coding(Box::new(Coding {
                    system: Some(system.as_str().into()),
                    code: Some(code.as_str().into()),
                    display: display.as_deref().map(Into::into),
                    ..Default::default()
                })),
                PropertyValue::Integer(i) => match i32::try_from(*i) {
                    Ok(i) => ExtensionValue::Integer(i.into()),
                    Err(_) => ExtensionValue::String(i.to_string().as_str().into()),
                },
                PropertyValue::Boolean(b) => ExtensionValue::Boolean((*b).into()),
                PropertyValue::DateTime(d) => ExtensionValue::DateTime(d.as_str().into()),
                PropertyValue::Decimal(d) => ExtensionValue::Decimal(d.as_str().into()),
            }
        }

        /// One sub-extension of a cross-version extension: the child element
        /// `url` with its value.
        fn part(
            url: &str,
            value: fhir_types::$module::extension::ExtensionValue,
        ) -> fhir_types::$module::extension::Extension {
            fhir_types::$module::extension::Extension {
                url: url.to_owned(),
                value: Some(value),
                ..Default::default()
            }
        }
    };
    (@helpers element, $module:ident) => {
        render_value_set!(
            @value_fn property_value,
            fhir_types::$module::value_set::ValueSetExpansionContainsPropertyValue
        );
        render_value_set!(
            @value_fn sub_property_value,
            fhir_types::$module::value_set::ValueSetExpansionContainsPropertySubPropertyValue
        );
    };
    (@value_fn $name:ident, $value:ty) => {
        /// A property value as the wire element `$name` fills.
        fn $name(value: &crate::provider::PropertyValue) -> $value {
            use crate::provider::PropertyValue;
            match value {
                PropertyValue::Code(c) => <$value>::Code(c.as_str().into()),
                PropertyValue::Uri(u) | PropertyValue::String(u) => {
                    <$value>::String(u.as_str().into())
                }
                PropertyValue::Coding {
                    system,
                    code,
                    display,
                } => <$value>::Coding(Box::new(Coding {
                    system: Some(system.as_str().into()),
                    code: Some(code.as_str().into()),
                    display: display.as_deref().map(Into::into),
                    ..Default::default()
                })),
                PropertyValue::Integer(i) => match i32::try_from(*i) {
                    Ok(i) => <$value>::Integer(i.into()),
                    Err(_) => <$value>::String(i.to_string().as_str().into()),
                },
                PropertyValue::Boolean(b) => <$value>::Boolean((*b).into()),
                PropertyValue::DateTime(d) => <$value>::DateTime(d.as_str().into()),
                PropertyValue::Decimal(d) => <$value>::Decimal(d.as_str().into()),
            }
        }
    };
    (@properties extension, $module:ident, $entry:expr, $item:ident) => {{
        let mut entry = $entry;
        entry.extension.extend($item
            .properties
            .iter()
            .map(|p| {
                let mut parts = vec![
                    part("code", fhir_types::$module::extension::ExtensionValue::Code(p.code.as_str().into())),
                ];
                parts.extend(p.value.as_ref().map(|v| part("value", extension_value(v))));
                parts.extend(p.subproperties.iter().map(|s| {
                    fhir_types::$module::extension::Extension {
                        url: String::from("subProperty"),
                        extension: vec![
                            part("code", fhir_types::$module::extension::ExtensionValue::Code(s.code.as_str().into())),
                            part("value", extension_value(&s.value)),
                        ],
                        ..Default::default()
                    }
                }));
                fhir_types::$module::extension::Extension {
                    url: String::from(super::CONTAINS_PROPERTY_EXTENSION),
                    extension: parts,
                    ..Default::default()
                }
            }));
        entry
    }};
    (@properties element, $module:ident, $entry:expr, $item:ident) => {{
        let mut entry = $entry;
        entry.property = $item
            .properties
            .iter()
            // NOTE: `ValueSet.expansion.contains.property.value[x]` is `1..1`
            // (<https://hl7.org/fhir/R5/valueset-definitions.html#ValueSet.expansion.contains.property.value_x_>),
            // so a property with no value of its own has no place there.
            .filter_map(|p| Some(fhir_types::$module::value_set::ValueSetExpansionContainsProperty {
                id: None,
                extension: Vec::new(),
                modifier_extension: Vec::new(),
                code: p.code.as_str().into(),
                value: property_value(p.value.as_ref()?),
                sub_property: p
                    .subproperties
                    .iter()
                    .map(|s| {
                        fhir_types::$module::value_set::ValueSetExpansionContainsPropertySubProperty {
                            id: None,
                            extension: Vec::new(),
                            modifier_extension: Vec::new(),
                            code: s.code.as_str().into(),
                            value: sub_property_value(&s.value),
                        }
                    })
                    .collect(),
            }))
            .collect();
        entry
    }};
    (@expansion_properties extension, $module:ident, $expansion:expr, $outcome:ident) => {{
        let mut expansion = $expansion;
        expansion.extension = $outcome
            .properties
            .iter()
            .map(|p| {
                let mut parts = vec![part(
                    "code",
                    fhir_types::$module::extension::ExtensionValue::Code(p.code.as_str().into()),
                )];
                if let Some(uri) = &p.uri {
                    parts.push(part(
                        "uri",
                        fhir_types::$module::extension::ExtensionValue::Uri(uri.as_str().into()),
                    ));
                }
                fhir_types::$module::extension::Extension {
                    url: String::from(super::EXPANSION_PROPERTY_EXTENSION),
                    extension: parts,
                    ..Default::default()
                }
            })
            .collect();
        expansion
    }};
    (@expansion_properties element, $module:ident, $expansion:expr, $outcome:ident) => {{
        let mut expansion = $expansion;
        expansion.property = $outcome
            .properties
            .iter()
            .map(|p| fhir_types::$module::value_set::ValueSetExpansionProperty {
                code: p.code.as_str().into(),
                uri: p.uri.as_deref().map(Into::into),
                ..Default::default()
            })
            .collect();
        expansion
    }};
    ($module:ident, $properties:ident, $filter_value:ident) => {
        /// The `ValueSet` renders of one FHIR version.
        pub mod $module {
            use fhir_types::$module::coding::Coding;
            use fhir_types::$module::primitives::Integer;
            use fhir_types::$module::value_set::{
                ValueSet, ValueSetCompose, ValueSetComposeInclude, ValueSetComposeIncludeConcept,
                ValueSetComposeIncludeConceptDesignation, ValueSetComposeIncludeFilter,
                ValueSetExpansion, ValueSetExpansionContains, ValueSetExpansionParameter,
                ValueSetExpansionParameterValue,
            };

            use fhir_types::$module::extension::ExtensionValue;

            use crate::provider::compose::{Compose, Echoes, Include};
            use crate::valueset::expansion::{Contains, ExpansionOutcome, ParameterValue};
            use crate::valueset::model::ValueSetModel;

            render_value_set!(@helpers $properties, $module);

            /// The `ValueSet` of `model`, with its `compose` when `with_compose`.
            #[must_use]
            pub fn value_set(model: &ValueSetModel, with_compose: bool) -> ValueSet {
                ValueSet {
                    url: Some(model.url.as_str().into()),
                    version: model.version.as_deref().map(Into::into),
                    language: model.language.as_deref().map(Into::into),
                    name: model.name.as_deref().map(Into::into),
                    title: model.title.as_deref().map(Into::into),
                    status: super::status(model).into(),
                    experimental: model.experimental.map(Into::into),
                    date: model.date.as_deref().map(Into::into),
                    // NOTE: `publisher` travels with the definition, as `compose` does
                    // (the ecosystem's expansions omit it unless `includeDefinition`).
                    publisher: with_compose
                        .then(|| model.publisher.as_deref().map(Into::into))
                        .flatten(),
                    description: with_compose
                        .then(|| model.description.as_deref().map(Into::into))
                        .flatten(),
                    copyright: with_compose
                        .then(|| model.copyright.as_deref().map(Into::into))
                        .flatten(),
                    immutable: model.immutable.map(Into::into),
                    compose: with_compose.then(|| compose(&model.compose)),
                    ..Default::default()
                }
            }

            /// `compose` as the version's element.
            #[must_use]
            pub fn compose(compose: &Compose) -> ValueSetCompose {
                let render = |include: &Include| ValueSetComposeInclude {
                    system: include.system.as_ref().map(|s| s.url.as_str().into()),
                    version: include
                        .system
                        .as_ref()
                        .and_then(|s| s.version.as_deref())
                        .map(Into::into),
                    concept: include
                        .concepts
                        .iter()
                        .map(|c| ValueSetComposeIncludeConcept {
                            code: c.code.as_str().into(),
                            display: c.display.as_deref().map(Into::into),
                            ..Default::default()
                        })
                        .collect(),
                    filter: include
                        .filters
                        .iter()
                        .map(|f| ValueSetComposeIncludeFilter {
                            property: f.property.as_str().into(),
                            op: f.op.code().into(),
                            value: render_value_set!(@filter_value $filter_value, f),
                            ..Default::default()
                        })
                        .collect(),
                    value_set: include
                        .value_sets
                        .iter()
                        .map(|v| v.as_str().into())
                        .collect(),
                    ..Default::default()
                };
                ValueSetCompose {
                    include: compose.include.iter().map(render).collect(),
                    exclude: compose.exclude.iter().map(render).collect(),
                    ..Default::default()
                }
            }

            /// The expanded value set as a resource of the version.
            ///
            /// The definition (the compose when `includeDefinition` asked for it) and
            /// the `expansion` with its identifier, timestamp, total, offset, echoed
            /// The systems whose codes carry `contains.version`: those the tree
            /// draws from several versions, and those the compose names several
            /// versions of, which stay distinct when a request forces them to one.
            fn versioned<'a>(
                items: &'a [Contains],
                compose: &'a crate::provider::compose::Compose,
            ) -> std::collections::BTreeSet<&'a str> {
                let mut drawn = std::collections::BTreeMap::new();
                systems(items, &mut drawn);
                let mut named: std::collections::BTreeMap<&str, std::collections::BTreeSet<&str>> =
                    std::collections::BTreeMap::new();
                for system in compose.include.iter().filter_map(|i| i.system.as_ref()) {
                    if let Some(version) = system.version.as_deref() {
                        named.entry(system.url.as_str()).or_default().insert(version);
                    }
                }
                drawn
                    .into_iter()
                    .chain(named)
                    .filter(|(_, versions)| versions.len() > 1)
                    .map(|(system, _)| system)
                    .collect()
            }

            /// Every system and version the tree names.
            fn systems<'a>(
                items: &'a [Contains],
                versions: &mut std::collections::BTreeMap<
                    &'a str,
                    std::collections::BTreeSet<&'a str>,
                >,
            ) {
                for item in items {
                    versions
                        .entry(item.system.as_str())
                        .or_default()
                        .insert(item.version.as_str());
                    systems(&item.contains, versions);
                }
            }

            fn extension(url: &str, value: ExtensionValue) -> fhir_types::$module::extension::Extension {
                fhir_types::$module::extension::Extension {
                    url: String::from(url),
                    value: Some(value),
                    ..Default::default()
                }
            }

            /// The echoes an entry carries on itself, in a fixed order: the
            /// style, the label, the order, then the value set's definition.
            fn echoes(echoes: &Echoes) -> Vec<fhir_types::$module::extension::Extension> {
                let mut out = Vec::new();
                if let Some(style) = &echoes.style {
                    out.push(extension(super::RENDERING_STYLE, ExtensionValue::String(style.as_str().into())));
                }
                if let Some(label) = &echoes.label {
                    out.push(extension(super::VALUESET_LABEL, ExtensionValue::String(label.as_str().into())));
                }
                if let Some(order) = echoes.order {
                    out.push(extension(super::VALUESET_CONCEPT_ORDER, ExtensionValue::Integer(order.into())));
                }
                if let Some(definition) = &echoes.definition {
                    out.push(extension(super::VALUESET_CONCEPT_DEFINITION, ExtensionValue::String(definition.as_str().into())));
                }
                out
            }

            /// One level of the expansion tree, with its children below it.
            fn entries(
                items: &[Contains],
                versioned: &std::collections::BTreeSet<&str>,
            ) -> Vec<ValueSetExpansionContains> {
                items
                .iter()
                .map(|item| {
                    let entry = ValueSetExpansionContains {
                        extension: echoes(&item.echoes),
                        system: Some(item.system.as_str().into()),
                        version: (item.stated_version || versioned.contains(item.system.as_str()))
                            .then(|| item.version.as_str().into()),
                        r#abstract: item.abstract_concept.then_some(true.into()),
                        inactive: item.inactive.then_some(true.into()),
                        code: Some(item.code.as_str().into()),
                        display: item.display.as_deref().map(|display| {
                            let mut display: fhir_types::$module::primitives::String = display.into();
                            display.extension = item.echoes.xhtml.iter().map(|x| {
                                extension(super::RENDERING_XHTML, ExtensionValue::String(x.as_str().into()))
                            }).collect();
                            display
                        }),
                        designation: item
                            .designations
                            .iter()
                            .map(|d| ValueSetComposeIncludeConceptDesignation {
                                language: d.language.as_deref().map(Into::into),
                                r#use: d.use_.as_ref().map(|u| Coding {
                                    system: Some(u.system.as_str().into()),
                                    code: Some(u.code.as_str().into()),
                                    display: u.display.as_deref().map(Into::into),
                                    ..Default::default()
                                }),
                                value: d.value.as_str().into(),
                                ..Default::default()
                            })
                            .collect(),
                        contains: entries(&item.contains, versioned),
                        ..Default::default()
                    };
                    render_value_set!(@properties $properties, $module, entry, item)
                })
                .collect()
            }

            /// parameters, and page.
            #[must_use]
            pub fn expansion(outcome: &ExpansionOutcome) -> ValueSet {
                let mut value_set = value_set(&outcome.model, outcome.include_definition);
                let parameter = outcome
                    .parameters
                    .iter()
                    .map(|p| ValueSetExpansionParameter {
                        name: p.name.as_str().into(),
                        value: Some(match &p.value {
                            ParameterValue::String(s) => {
                                ValueSetExpansionParameterValue::String(s.as_str().into())
                            }
                            ParameterValue::Boolean(b) => {
                                ValueSetExpansionParameterValue::Boolean((*b).into())
                            }
                            ParameterValue::Integer(i) => ValueSetExpansionParameterValue::Integer(
                                i32::try_from(*i).unwrap_or(i32::MAX).into(),
                            ),
                            ParameterValue::Code(c) => {
                                ValueSetExpansionParameterValue::Code(c.as_str().into())
                            }
                            ParameterValue::Uri(u) => {
                                ValueSetExpansionParameterValue::Uri(u.as_str().into())
                            }
                        }),
                        ..Default::default()
                    })
                    .collect();
                // NOTE: `contains.version` is populated where one system's codes may come
                // from several versions, so the codes stay distinguishable
                // (<https://hl7.org/fhir/R4B/valueset-definitions.html#ValueSet.expansion.contains.version>).
                let versioned = versioned(&outcome.contains, &outcome.model.compose);
                let contains = entries(&outcome.contains, &versioned);
                let expansion = ValueSetExpansion {
                    identifier: Some(outcome.identifier.as_str().into()),
                    timestamp: outcome.timestamp.as_str().into(),
                    total: Some(Integer::from(
                        i32::try_from(outcome.total).unwrap_or(i32::MAX),
                    )),
                    offset: outcome
                        .offset
                        .map(|o| Integer::from(i32::try_from(o).unwrap_or(i32::MAX))),
                    parameter,
                    contains,
                    ..Default::default()
                };
                let mut expansion = render_value_set!(
                    @expansion_properties $properties, $module, expansion, outcome
                );
                if outcome.unclosed {
                    expansion
                        .extension
                        .push(fhir_types::$module::extension::Extension {
                            url: String::from(super::UNCLOSED_EXTENSION),
                            value: Some(fhir_types::$module::extension::ExtensionValue::Boolean(
                                true.into(),
                            )),
                            ..Default::default()
                        });
                    for reason in &outcome.unclosed_reasons {
                        expansion
                            .extension
                            .push(fhir_types::$module::extension::Extension {
                                url: String::from(super::UNCLOSED_REASON_EXTENSION),
                                value: Some(
                                    fhir_types::$module::extension::ExtensionValue::String(
                                        reason.as_str().into(),
                                    ),
                                ),
                                ..Default::default()
                            });
                    }
                }
                if !outcome.issues.is_empty() {
                    value_set.contained.push(issues(&outcome.issues));
                    expansion.extension.push(fhir_types::$module::extension::Extension {
                        url: String::from(super::EXPANSION_ISSUE_EXTENSION),
                        value: Some(fhir_types::$module::extension::ExtensionValue::Reference(
                            Box::new(fhir_types::$module::reference::Reference {
                                reference: Some(format!("#{}", super::EXPANSION_ISSUES_ID).as_str().into()),
                                ..Default::default()
                            }),
                        )),
                        ..Default::default()
                    });
                }
                value_set.expansion = Some(expansion);
                value_set
            }

            /// The expansion's issues as the contained `OperationOutcome`.
            fn issues(
                issues: &[crate::valueset::expansion::ExpansionIssue],
            ) -> fhir_types::$module::resource::Resource {
                use fhir_types::$module::operation_outcome::{OperationOutcome, OperationOutcomeIssue};
                fhir_types::$module::resource::Resource::OperationOutcome(Box::new(OperationOutcome {
                    id: Some(String::from(super::EXPANSION_ISSUES_ID)),
                    issue: issues
                        .iter()
                        .map(|issue| OperationOutcomeIssue {
                            extension: vec![extension(
                                "http://hl7.org/fhir/StructureDefinition/operationoutcome-message-id",
                                ExtensionValue::String(issue.message_id.into()),
                            )],
                            severity: issue.severity.into(),
                            code: issue.code.into(),
                            details: Some(fhir_types::$module::codeable_concept::CodeableConcept {
                                coding: vec![Coding {
                                    system: Some("http://hl7.org/fhir/tools/CodeSystem/tx-issue-type".into()),
                                    code: Some(issue.kind.into()),
                                    ..Default::default()
                                }],
                                text: Some(issue.text.as_str().into()),
                                ..Default::default()
                            }),
                            ..Default::default()
                        })
                        .collect(),
                    ..Default::default()
                }))
            }
        }
    };
}

render_value_set!(r4, extension, required);
render_value_set!(r4b, extension, required);
render_value_set!(r5, element, required);
render_value_set!(r6, element, optional);
