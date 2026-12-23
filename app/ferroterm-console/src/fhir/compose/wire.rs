// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The `ValueSet` a save of the composer writes and the `Parameters` a
//! preview posts, through the `fhir-types` model of the release that serves
//! it.

use super::{Clause, Draft, Preview};
use crate::fhir::release::{Previews, Rewrites, kept};

/// The `$expand` input carrying the value set to expand
/// (<https://hl7.org/fhir/R4B/valueset-operation-expand.html>).
const VALUE_SET_PARAMETER: &str = "valueSet";

/// The `$expand` input carrying the text filter.
const FILTER_PARAMETER: &str = "filter";

/// The `$expand` input carrying the page size.
const COUNT_PARAMETER: &str = "count";

/// The `$expand` input carrying the offset of the page.
const OFFSET_PARAMETER: &str = "offset";

impl Draft {
    /// The clauses of one side, included or excluded, in the order the
    /// composer holds them.
    fn side(&self, included: bool) -> impl Iterator<Item = &Clause> {
        self.clauses
            .iter()
            .filter(move |clause| clause.included == included)
    }
}

/// The row at `at` of `stored`, as the server sent it, or an empty one for a
/// row the author added.
fn placed<T: Clone + Default>(stored: &[T], at: Option<usize>) -> T {
    at.and_then(|at| stored.get(at))
        .cloned()
        .unwrap_or_default()
}

/// Writes the composer's drafts over the `ValueSet`, and its previews as the
/// `Parameters`, of the `fhir-types` module `$module`.
macro_rules! writes_value_set {
    ($module:ident, $value:expr) => {
        mod $module {
            use fhir_types::$module::parameters::{
                Parameters, ParametersParameter, ParametersParameterValue,
            };
            use fhir_types::$module::primitives;
            use fhir_types::$module::resource::Resource;
            use fhir_types::$module::value_set::{
                ValueSet, ValueSetCompose, ValueSetComposeInclude, ValueSetComposeIncludeConcept,
                ValueSetComposeIncludeFilter,
            };

            use super::{
                COUNT_PARAMETER, Clause, Draft, FILTER_PARAMETER, OFFSET_PARAMETER, Preview,
                Previews, Rewrites, VALUE_SET_PARAMETER, kept, placed,
            };

            /// A filter's `value`, which R6 makes optional.
            fn filter_value(filter: &ValueSetComposeIncludeFilter) -> Option<&str> {
                let read: fn(&ValueSetComposeIncludeFilter) -> Option<&str> = $value;
                read(filter)
            }

            /// `clause`, written over `held`, the entry it was read from, so an
            /// element the form does not draw travels back rather than being
            /// deleted by the update.
            fn written(
                mut held: ValueSetComposeInclude,
                clause: &Clause,
            ) -> ValueSetComposeInclude {
                let system = clause.system.trim();
                let drawn = held
                    .system
                    .as_ref()
                    .and_then(|system| system.value.as_deref())
                    .unwrap_or_default();
                let same_system = drawn.trim() == system;
                held.system = kept(held.system, |uri| &uri.value, system);
                held.version = if system.is_empty() && !same_system {
                    None
                } else {
                    kept(held.version, |text| &text.value, &clause.system_version)
                };
                let value_sets = std::mem::take(&mut held.value_set);
                held.value_set = clause
                    .value_sets
                    .iter()
                    .map(|row| row.canonical.trim())
                    .filter(|canonical| !canonical.is_empty())
                    .map(|canonical| {
                        value_sets
                            .iter()
                            .find(|stored| stored.value.as_deref() == Some(canonical))
                            .cloned()
                            .unwrap_or_else(|| canonical.into())
                    })
                    .collect();
                // What the resource holds of a concept, its designations among
                // it, is about one code of one system, so a row whose code or
                // system the author changed starts empty.
                let concepts = std::mem::take(&mut held.concept);
                held.concept = clause
                    .concepts
                    .iter()
                    .filter(|picked| !picked.code.trim().is_empty())
                    .map(|picked| {
                        let code = picked.code.trim();
                        let stored: ValueSetComposeIncludeConcept =
                            placed(&concepts, picked.stored);
                        let same = same_system
                            && stored.code.value.as_deref().map(str::trim) == Some(code);
                        let mut concept = if same {
                            stored
                        } else {
                            ValueSetComposeIncludeConcept {
                                code: code.into(),
                                ..ValueSetComposeIncludeConcept::default()
                            }
                        };
                        // NOTE: "Any display names specified for the codes are ignored" in an
                        // exclude (<https://hl7.org/fhir/R4B/valueset.html>,
                        // `ValueSet.compose.exclude`), so none is added to one.
                        if clause.included || same {
                            concept.display =
                                kept(concept.display, |text| &text.value, &picked.display);
                        }
                        concept
                    })
                    .collect::<Vec<ValueSetComposeIncludeConcept>>();
                let filters = std::mem::take(&mut held.filter);
                held.filter = clause
                    .filters
                    .iter()
                    .filter(|filter| !filter.property.trim().is_empty())
                    .map(|filter| {
                        let mut written: ValueSetComposeIncludeFilter =
                            placed(&filters, filter.stored);
                        written.property =
                            kept(Some(written.property), |code| &code.value, &filter.property)
                                .unwrap_or_default();
                        written.op = kept(Some(written.op), |code| &code.value, &filter.op)
                            .unwrap_or_default();
                        let value = filter.value.trim();
                        if filter.stored.is_none()
                            || filter_value(&written).unwrap_or_default().trim() != value
                        {
                            written.value = From::from(primitives::String::from(value));
                        }
                        written
                    })
                    .collect::<Vec<ValueSetComposeIncludeFilter>>();
                held
            }

            /// The clauses of one side, each written over the stored entry it
            /// was opened from, wherever the author has moved it since.
            fn side(
                draft: &Draft,
                included: bool,
                stored: &[ValueSetComposeInclude],
            ) -> Vec<ValueSetComposeInclude> {
                draft
                    .side(included)
                    .map(|clause| written(placed(stored, clause.stored), clause))
                    .collect()
            }

            impl Rewrites<Draft> for ValueSet {
                fn rewritten(mut self, draft: &Draft) -> Self {
                    self.id = (!draft.id.is_empty()).then(|| draft.id.clone());
                    self.url = kept(self.url, |url| &url.value, &draft.url);
                    self.version = kept(self.version, |text| &text.value, &draft.version);
                    self.name = kept(self.name, |text| &text.value, &draft.name);
                    self.title = kept(self.title, |text| &text.value, &draft.title);
                    self.status = kept(Some(self.status), |code| &code.value, &draft.status)
                        .unwrap_or_default();
                    self.publisher = kept(self.publisher, |text| &text.value, &draft.publisher);
                    // `ValueSet.compose` is 0..1, so a draft composing nothing
                    // sends no element rather than an empty one; the elements the
                    // composer does not draw, `lockedDate` among them, travel back.
                    self.compose = if draft.clauses.is_empty() {
                        None
                    } else {
                        let mut compose: ValueSetCompose = self.compose.unwrap_or_default();
                        let inactive = compose.inactive.as_ref().and_then(|flag| flag.value);
                        if inactive != draft.inactive {
                            compose.inactive = draft.inactive.map(|inactive| primitives::Boolean {
                                value: Some(inactive),
                                ..primitives::Boolean::default()
                            });
                        }
                        let include = std::mem::take(&mut compose.include);
                        let exclude = std::mem::take(&mut compose.exclude);
                        compose.include = side(draft, true, &include);
                        compose.exclude = side(draft, false, &exclude);
                        Some(compose)
                    };
                    self
                }
            }

            /// One parameter named `name` carrying the integer `number`.
            fn counted(name: &str, number: i32) -> ParametersParameter {
                ParametersParameter {
                    name: name.into(),
                    value: Some(ParametersParameterValue::Integer(primitives::Integer {
                        value: Some(number),
                        ..primitives::Integer::default()
                    })),
                    ..ParametersParameter::default()
                }
            }

            impl Previews for Parameters {
                type ValueSet = ValueSet;

                fn previewed(value_set: ValueSet, page: &Preview) -> Self {
                    let mut parameter = vec![ParametersParameter {
                        name: VALUE_SET_PARAMETER.into(),
                        resource: Some(Resource::ValueSet(Box::new(value_set))),
                        ..ParametersParameter::default()
                    }];
                    if let Some(filter) = page.filter.as_ref().filter(|text| !text.is_empty()) {
                        parameter.push(ParametersParameter {
                            name: FILTER_PARAMETER.into(),
                            value: Some(ParametersParameterValue::String(filter.as_str().into())),
                            ..ParametersParameter::default()
                        });
                    }
                    parameter.push(counted(COUNT_PARAMETER, page.count));
                    if page.offset > 0 {
                        parameter.push(counted(OFFSET_PARAMETER, page.offset));
                    }
                    Self {
                        parameter,
                        ..Self::default()
                    }
                }
            }
        }
    };
}

writes_value_set!(r4, |filter| filter.value.value.as_deref());
writes_value_set!(r4b, |filter| filter.value.value.as_deref());
writes_value_set!(r5, |filter| filter.value.value.as_deref());
writes_value_set!(r6, |filter| filter
    .value
    .as_ref()
    .and_then(|value| value.value.as_deref()));
