// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The `CodeSystem` a save of the code system editor writes, through the
//! `fhir-types` model of the release that serves it.

use std::collections::BTreeMap;

use super::CODING_SEPARATOR;
use super::read::lifecycle_of;
use super::{
    Concept, Declared, Draft, Lifecycle, TYPE_BOOLEAN, TYPE_CODE, TYPE_CODING, TYPE_DATE_TIME,
    TYPE_DECIMAL, TYPE_INTEGER,
};
use crate::fhir::release::{Rewrites, kept};

/// One property value as the editor writes it: the `value[x]` type its
/// declaration names, and the value.
///
/// `property.value[x]` is a choice of seven types
/// (<https://hl7.org/fhir/R4B/codesystem-definitions.html#CodeSystem.concept.property.value_x_>).
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Typed {
    /// `valueCode`.
    Code(String),
    /// `valueCoding`, its system and its code.
    Coding(Option<String>, Option<String>),
    /// `valueString`.
    String(String),
    /// `valueInteger`.
    Integer(i32),
    /// `valueBoolean`.
    Boolean(bool),
    /// `valueDateTime`.
    DateTime(String),
    /// `valueDecimal`, in the lexical form the reader typed.
    Decimal(String),
}

/// A `Coding` written `system|code`, as its system and its code, or `None`
/// when nothing was typed.
///
/// FHIR search spells a coding that way
/// (<https://hl7.org/fhir/R4B/search.html#token>), so one field carries both
/// halves. Text with no separator is the code alone, which is how a reader
/// types a coding whose system the resource states elsewhere.
pub(super) fn coding_of(typed: &str) -> Option<(Option<String>, Option<String>)> {
    if typed.is_empty() {
        return None;
    }
    let (system, code) = typed
        .split_once(CODING_SEPARATOR)
        .map_or(("", typed), |(system, code)| (system.trim(), code.trim()));
    let stated = |text: &str| (!text.is_empty()).then(|| text.to_owned());
    match (stated(system), stated(code)) {
        (None, None) => None,
        coding => Some(coding),
    }
}

/// One property value, under the type `kind` names.
///
/// Text that is not of the declared type is written as a string, so the
/// server refuses it in its own words rather than the viewer silently
/// dropping the value.
pub(super) fn typed_value(kind: &str, text: &str) -> Typed {
    let typed = match kind {
        TYPE_CODE => Some(Typed::Code(text.to_owned())),
        TYPE_CODING => coding_of(text).map(|(system, code)| Typed::Coding(system, code)),
        TYPE_BOOLEAN => text.parse::<bool>().ok().map(Typed::Boolean),
        TYPE_INTEGER => text.parse::<i32>().ok().map(Typed::Integer),
        TYPE_DECIMAL => text
            .parse::<serde_json::Number>()
            .ok()
            .map(|_number| Typed::Decimal(text.to_owned())),
        TYPE_DATE_TIME => Some(Typed::DateTime(text.to_owned())),
        _string => None,
    };
    typed.unwrap_or_else(|| Typed::String(text.to_owned()))
}

impl Draft {
    /// The values typed into the rows of one concept, under the types they
    /// are declared with.
    fn values_of(&self, concept: &Concept) -> Vec<(String, Typed)> {
        let mut values: Vec<(String, Typed)> = Vec::new();
        for valued in &concept.values {
            let code = valued.code.trim();
            if code.is_empty() {
                continue;
            }
            values.push((
                code.to_owned(),
                typed_value(self.kind_of(code), valued.text.trim()),
            ));
        }
        values
    }
}

impl Concept {
    /// The properties this concept's lifecycle writes.
    fn lifecycle_values(&self) -> Vec<(String, Typed)> {
        self.lifecycle
            .properties()
            .into_iter()
            .map(|(code, value)| (code.to_owned(), value))
            .collect()
    }

    /// Whether the designations are still the `opened` ones.
    fn names(&self, opened: &[(String, String, String)]) -> bool {
        self.designations
            .iter()
            .map(|held| (&held.language, &held.usage, &held.value))
            .eq(opened
                .iter()
                .map(|(language, usage, value)| (language, usage, value)))
    }

    /// Whether the property values are still the `opened` ones, the
    /// lifecycle's own left out.
    fn holds(&self, opened: &[(String, String)]) -> bool {
        self.values
            .iter()
            .map(|held| (&held.code, &held.text))
            .eq(opened
                .iter()
                .filter(|(code, _)| !Lifecycle::owned().contains(&code.as_str()))
                .map(|(code, text)| (code, text)))
    }
}

/// Writes a draft over the `CodeSystem` of the `fhir-types` module
/// `$module`.
macro_rules! rewrites_code_system {
    ($module:ident) => {
        mod $module {
            use fhir_types::$module::code_system::{
                CodeSystem, CodeSystemConcept, CodeSystemConceptDesignation,
                CodeSystemConceptProperty, CodeSystemConceptPropertyValue, CodeSystemProperty,
            };
            use fhir_types::$module::coding::Coding;
            use fhir_types::$module::primitives;

            use super::super::read::$module::opened;
            use super::{
                BTreeMap, Concept, Declared, Draft, Lifecycle, Rewrites, Typed, coding_of, kept,
                lifecycle_of,
            };

            /// `text`, or nothing when the reader left it empty.
            ///
            /// An element the reader emptied is removed rather than sent as an
            /// empty string, which is not a value any of these elements admits.
            fn stated<T: From<String>>(text: &str) -> Option<T> {
                (!text.is_empty()).then(|| T::from(text.to_owned()))
            }

            /// A coding of `system` and `code`.
            fn coding((system, code): (Option<String>, Option<String>)) -> Coding {
                Coding {
                    system: system.map(primitives::Uri::from),
                    code: code.map(primitives::Code::from),
                    ..Coding::default()
                }
            }

            /// One property value, under its `value[x]` type.
            fn value(typed: Typed) -> CodeSystemConceptPropertyValue {
                match typed {
                    Typed::Code(code) => CodeSystemConceptPropertyValue::Code(code.into()),
                    Typed::Coding(system, code) => {
                        CodeSystemConceptPropertyValue::Coding(Box::new(coding((system, code))))
                    }
                    Typed::String(text) => CodeSystemConceptPropertyValue::String(text.into()),
                    Typed::Integer(number) => {
                        CodeSystemConceptPropertyValue::Integer(primitives::Integer {
                            value: Some(number),
                            ..primitives::Integer::default()
                        })
                    }
                    Typed::Boolean(flag) => {
                        CodeSystemConceptPropertyValue::Boolean(primitives::Boolean {
                            value: Some(flag),
                            ..primitives::Boolean::default()
                        })
                    }
                    Typed::DateTime(moment) => {
                        CodeSystemConceptPropertyValue::DateTime(moment.into())
                    }
                    Typed::Decimal(number) => {
                        CodeSystemConceptPropertyValue::Decimal(number.into())
                    }
                }
            }

            /// `code`, as the member `held` where that still says it.
            fn code_kept(held: primitives::Code, code: &str) -> primitives::Code {
                if held.value.as_deref() == Some(code) {
                    held
                } else {
                    code.into()
                }
            }

            /// Every concept of `concepts` by its code, taken apart from the
            /// ones that stand under it.
            fn apart(
                concepts: Vec<CodeSystemConcept>,
                stored: &mut BTreeMap<String, CodeSystemConcept>,
            ) {
                for mut concept in concepts {
                    let below = std::mem::take(&mut concept.concept);
                    if let Some(code) = concept.code.value.clone() {
                        stored.entry(code).or_insert(concept);
                    }
                    apart(below, stored);
                }
            }

            /// The concepts that stand under `parent` in `rows`, each with
            /// the ones that stand under it.
            fn under(
                parent: &str,
                rows: &mut BTreeMap<String, Vec<CodeSystemConcept>>,
            ) -> Vec<CodeSystemConcept> {
                let mut concepts = rows.remove(parent).unwrap_or_default();
                for concept in &mut concepts {
                    let code = concept.code.value.clone().unwrap_or_default();
                    concept.concept = under(&code, rows);
                }
                concepts
            }

            /// `concept` of `draft` written over `held`, the stored concept of its
            /// code, and whether that writes its lifecycle; `declared` are the
            /// properties the stored system declares.
            fn concept_over(
                draft: &Draft,
                concept: &Concept,
                held: Option<CodeSystemConcept>,
                declared: &[CodeSystemProperty],
            ) -> (CodeSystemConcept, bool) {
                let code = concept.code.trim();
                let known = held.is_some();
                let mut written = held.unwrap_or_default();
                written.code = code_kept(written.code, code);
                written.display = kept(written.display, |held| &held.value, &concept.display);
                written.definition =
                    kept(written.definition, |held| &held.value, &concept.definition);
                // A designation and a value hold more than the editor
                // draws, the display of a coding among it, so the ones
                // that still read as they were opened stay as they are.
                let opened = opened(&written);
                if !concept.names(&opened.designations) {
                    written.designation = concept
                        .designations
                        .iter()
                        .filter(|designation| !designation.value.trim().is_empty())
                        .map(|designation| CodeSystemConceptDesignation {
                            language: stated(designation.language.trim()),
                            r#use: coding_of(designation.usage.trim()).map(coding),
                            value: designation.value.trim().into(),
                            ..CodeSystemConceptDesignation::default()
                        })
                        .collect();
                }
                let retyped = concept.values.iter().any(|valued| {
                    let code = valued.code.trim();
                    let held = declared
                        .iter()
                        .find(|held| held.code.value.as_deref() == Some(code))
                        .and_then(|held| held.r#type.value.as_deref());
                    held.is_some_and(|kind| kind != draft.kind_of(code))
                });
                // A lifecycle nobody moved keeps the properties it was read
                // from, a status the control has no word for among them.
                let settled = known && lifecycle_of(&opened.values) == concept.lifecycle;

                let owned = Lifecycle::owned();
                let is_owned = |held: &CodeSystemConceptProperty| {
                    held.code
                        .value
                        .as_deref()
                        .is_some_and(|code| owned.contains(&code))
                };
                let same = concept.holds(&opened.values) && !retyped;
                let held = std::mem::take(&mut written.property);
                let property = |(code, typed): (String, Typed)| CodeSystemConceptProperty {
                    id: None,
                    extension: Vec::new(),
                    modifier_extension: Vec::new(),
                    code: code.into(),
                    value: value(typed),
                };
                written.property = if settled && same {
                    held
                } else {
                    let (life, values): (Vec<_>, Vec<_>) = held.into_iter().partition(is_owned);
                    let mut next = if settled {
                        life
                    } else {
                        concept
                            .lifecycle_values()
                            .into_iter()
                            .map(property)
                            .collect()
                    };
                    if same {
                        next.extend(values);
                    } else {
                        next.extend(draft.values_of(concept).into_iter().map(property));
                    }
                    next
                };
                (written, !settled)
            }

            /// The declarations of `draft` over the `declared` ones: each keeps its
            /// place, the lifecycle's own as the system wrote them, and the ones
            /// a written lifecycle still needs (`moved`) go first.
            fn declarations(
                declared: Vec<CodeSystemProperty>,
                draft: &Draft,
                moved: bool,
            ) -> Vec<CodeSystemProperty> {
                let code_of =
                    |held: &CodeSystemProperty| held.code.value.clone().unwrap_or_default();
                let known: Vec<String> = declared.iter().map(code_of).collect();
                let mut next: Vec<CodeSystemProperty> = Lifecycle::declarations()
                    .into_iter()
                    .filter(|(code, _, _)| moved && !known.iter().any(|held| held == code))
                    .map(|(code, uri, kind)| CodeSystemProperty {
                        code: code.into(),
                        uri: Some(uri.into()),
                        r#type: kind.into(),
                        ..CodeSystemProperty::default()
                    })
                    .collect();
                // A code declared more than once is told apart by its turn.
                let row_of = |code: &str, turn: usize| {
                    draft
                        .properties
                        .iter()
                        .filter(|row| row.code.trim() == code)
                        .nth(turn)
                };
                let mut turns: BTreeMap<String, usize> = BTreeMap::new();
                let over = |mut written: CodeSystemProperty, row: &Declared| {
                    written.code = code_kept(written.code, row.code.trim());
                    written.uri = kept(written.uri, |held| &held.value, &row.uri);
                    written.r#type = code_kept(written.r#type, row.kind.trim());
                    written.description =
                        kept(written.description, |held| &held.value, &row.description);
                    written
                };
                for held in declared {
                    let code = code_of(&held);
                    if Lifecycle::owned().contains(&code.as_str()) {
                        next.push(held);
                    } else {
                        let turn = turns.entry(code.clone()).or_default();
                        if let Some(row) = row_of(&code, *turn) {
                            next.push(over(held, row));
                        }
                        *turn = turn.saturating_add(1);
                    }
                }
                let mut written: BTreeMap<&str, usize> = BTreeMap::new();
                for row in &draft.properties {
                    let code = row.code.trim();
                    let turn = written.entry(code).or_default();
                    let stored = *turn < turns.get(code).copied().unwrap_or_default();
                    *turn = turn.saturating_add(1);
                    if !code.is_empty() && !stored {
                        next.push(over(CodeSystemProperty::default(), row));
                    }
                }
                next
            }

            impl Rewrites<Draft> for CodeSystem {
                fn rewritten(mut self, draft: &Draft) -> Self {
                    let fresh = draft.id.is_empty();
                    self.id = (!fresh).then(|| draft.id.clone());
                    self.url = kept(self.url, |held| &held.value, &draft.url);
                    self.version = kept(self.version, |held| &held.value, &draft.version);
                    self.title = kept(self.title, |held| &held.value, &draft.title);
                    self.name = kept(self.name, |held| &held.value, &draft.name);
                    self.status = code_kept(self.status, &draft.status);
                    self.content = code_kept(self.content, &draft.content);
                    self.hierarchy_meaning = kept(
                        self.hierarchy_meaning,
                        |held| &held.value,
                        &draft.hierarchy_meaning,
                    );
                    // The form draws a system that does not say whether its codes are case
                    // sensitive as one whose codes are; only a change states it.
                    let sensitive = self.case_sensitive.as_ref().and_then(|flag| flag.value);
                    if fresh || sensitive.unwrap_or(true) != draft.case_sensitive {
                        self.case_sensitive = Some(primitives::Boolean {
                            value: Some(draft.case_sensitive),
                            ..primitives::Boolean::default()
                        });
                    }

                    let declared = std::mem::take(&mut self.property);
                    let mut stored = BTreeMap::new();
                    apart(std::mem::take(&mut self.concept), &mut stored);
                    let mut moved = fresh;
                    let mut rows: BTreeMap<String, Vec<CodeSystemConcept>> = BTreeMap::new();
                    for concept in &draft.concepts {
                        let code = concept.code.trim();
                        if code.is_empty() {
                            continue;
                        }
                        let (written, wrote) =
                            concept_over(draft, concept, stored.remove(code), &declared);
                        moved |= wrote;
                        rows.entry(concept.parent.trim().to_owned())
                            .or_default()
                            .push(written);
                    }
                    self.concept = under("", &mut rows);
                    // A concept whose parent is not here stands at the top, so none is lost.
                    while let Some(parent) = rows.keys().next().cloned() {
                        self.concept.extend(under(&parent, &mut rows));
                    }

                    self.property = declarations(declared, draft, moved);
                    self
                }
            }
        }
    };
}

rewrites_code_system!(r4);
rewrites_code_system!(r4b);
rewrites_code_system!(r5);
rewrites_code_system!(r6);
