// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The UCUM provider over the seam.

use std::collections::BTreeSet;
use std::sync::{Mutex, PoisonError};

use concept_graph::subsumption::Outcome;

use super::canonical::{Canonical, Reducer};
use super::essence::{ESSENCE_DATA, Essence};
use super::grammar::{Atom, Expression, parse};
use crate::provider::compose::{Compose, Include, SystemRef};
use crate::provider::declaration::{
    Compositional, ContentMode, Declaration, FilterDefinition, ImplicitArgument, ImplicitForm,
    PropertyDefinition, PropertyKind,
};
use crate::provider::filter::{Filter, FilterOperator};
use crate::provider::hierarchy::Hierarchy;
use crate::provider::matched::TextMatch;
use crate::provider::{
    CodeSystemProvider, Concept, ConceptSet, Designation, DesignationUse, Identity, Located,
    Property, PropertyValue, Status, error::ProviderError,
};
use crate::registries::interned::Interned;

/// The system URI (<https://terminology.hl7.org/UCUM.html>).
pub const URL: &str = "http://unitsofmeasure.org";

/// The language of the unit names this provider renders.
///
/// `ucum-essence.xml` gives each prefix and unit one `<name>`, in English, and
/// no translation. No FHIR/SNOMED spec governs this: our own design.
const BASE_LANGUAGE: &str = "en";

/// The UCUM provider: every valid expression is a code.
#[derive(Debug)]
pub struct UcumProvider {
    identity: Identity,
    declaration: Declaration,
    interned: Interned,
    essence: &'static Essence,
    reducer: Mutex<Reducer<'static>>,
}

impl Default for UcumProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl UcumProvider {
    /// The provider over the vendored essence.
    #[must_use]
    pub fn new() -> Self {
        let essence: &'static Essence = &ESSENCE_DATA;
        Self {
            identity: Identity {
                url: URL.to_owned(),
                version: essence.version.clone(),
                title: Some(String::from("Unified Code for Units of Measure (UCUM)")),
                name: None,
                version_needed: false,
            },
            declaration: Declaration {
                expansion_properties: Vec::new(),
                content: ContentMode::NotPresent,
                case_sensitive: true,
                hierarchy_meaning: None,
                // NOTE: UCUM §2 defines the unit expression grammar, and this
                // provider parses and canonicalizes it, so the grammar is both
                // defined and supported.
                compositional: Compositional::Supported,
                languages: vec![String::from(BASE_LANGUAGE)],
                properties: vec![
                    PropertyDefinition {
                        code: String::from("canonical"),
                        uri: None,
                        description: Some(String::from(
                            "The canonical form over the base units, the magnitude dropped",
                        )),
                        kind: PropertyKind::Code,
                    },
                    PropertyDefinition {
                        code: String::from("property"),
                        uri: None,
                        description: Some(String::from("The kind of quantity the unit measures")),
                        kind: PropertyKind::Code,
                    },
                    PropertyDefinition {
                        code: String::from("printSymbol"),
                        uri: None,
                        description: Some(String::from(
                            "The print symbol of a unit atom, with its prefix, from ucum-essence.xml",
                        )),
                        kind: PropertyKind::String,
                    },
                ],
                filters: vec![
                    FilterDefinition {
                        code: String::from("canonical"),
                        description: Some(String::from("Units commensurable with the expression")),
                        operators: vec![FilterOperator::Equal, FilterOperator::In],
                        value: String::from("a UCUM expression"),
                    },
                    FilterDefinition {
                        code: String::from("property"),
                        description: Some(String::from("Units of this kind of quantity")),
                        operators: vec![FilterOperator::Equal],
                        value: String::from("a property such as `mass`"),
                    },
                ],
                capabilities: BTreeSet::new(),
                // NOTE: the `/vs` and `/vs/[expression]` forms of
                // <https://terminology.hl7.org/UCUM.html>.
                implicit_forms: vec![
                    ImplicitForm::new("http://unitsofmeasure.org/vs", ImplicitArgument::None),
                    ImplicitForm::new(
                        "http://unitsofmeasure.org/vs/[expression]",
                        ImplicitArgument::Expression,
                    ),
                ],
            },
            interned: Interned::default(),
            essence,
            reducer: Mutex::new(Reducer::new(essence)),
        }
    }

    /// The parsed form of `code`, when it is an expression.
    #[must_use]
    pub fn expression(&self, code: &str) -> Option<Expression> {
        parse(code, self.essence).ok()
    }

    /// The canonical form of an expression.
    fn canonical(&self, expression: &Expression) -> Option<Canonical> {
        self.reducer
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .reduce(expression)
            .ok()
    }

    /// The canonical form of `code`, when it is an expression.
    #[must_use]
    pub fn canonical_of(&self, code: &str) -> Option<Canonical> {
        let expression = self.expression(code)?;
        self.canonical(&expression)
    }

    fn located(&self, concept: Concept) -> Option<(String, Expression, Canonical)> {
        let code = self.interned.code(concept)?;
        let expression = self.expression(&code)?;
        let canonical = self.canonical(&expression)?;
        Some((code, expression, canonical))
    }

    /// The kind of quantity: the atom's property for a single atom, else the
    /// base unit's property when the form is one base unit.
    fn property(&self, expression: &Expression, canonical: &Canonical) -> Option<String> {
        if let [component] = expression.components.as_slice()
            && component.exponent == 1
            && let Atom::Unit { code, .. } = &component.atom
        {
            if let Some(unit) = self.essence.units.get(code) {
                return Some(unit.property.clone());
            }
            if let Some(base) = self.essence.base_units.get(code) {
                return Some(base.property.clone());
            }
        }
        canonical.base_property(self.essence).map(str::to_owned)
    }

    /// The print symbol of a unit atom, with its prefix (`mm[Hg]` reads
    /// `mm\u{a0}Hg`, `Cel` reads `\u{b0}C`).
    ///
    /// UCUM gives a print symbol to each prefix and atom in the `print` column
    /// of its tables (<https://ucum.org/ucum> §27 to §29, `printSymbol` in
    /// `ucum-essence.xml`) and leaves the display of a composed unit out of its
    /// scope (§14), so an expression of more than one atom, a power, an
    /// annotation or an atom with no print symbol has none.
    fn print_symbol(&self, expression: &Expression) -> Option<String> {
        let [component] = expression.components.as_slice() else {
            return None;
        };
        if component.exponent != 1 || component.annotation.is_some() {
            return None;
        }
        let Atom::Unit { prefix, code } = &component.atom else {
            return None;
        };
        let unit = self
            .essence
            .units
            .get(code)
            .and_then(|u| u.print_symbol.as_deref())
            .or_else(|| {
                self.essence
                    .base_units
                    .get(code)
                    .and_then(|b| b.print_symbol.as_deref())
            })?;
        match prefix {
            None => Some(unit.to_owned()),
            // NOTE: SI Brochure (9th edition) §3: a prefix symbol attached to a unit
            // symbol forms one new symbol, and UCUM §27 takes its prefixes from SI.
            Some(prefix) => {
                let prefix = self.essence.prefixes.get(prefix)?.print_symbol.as_deref()?;
                Some(format!("{prefix}{unit}"))
            }
        }
    }

    /// The English name of an expression, composed from the essence names
    /// (`milligram per deciliter`).
    fn describe(&self, expression: &Expression) -> String {
        let mut numerator = Vec::new();
        let mut denominator = Vec::new();
        for component in &expression.components {
            let name = match &component.atom {
                Atom::Unit { prefix, code } => {
                    let prefix = prefix
                        .as_ref()
                        .and_then(|p| self.essence.prefixes.get(p))
                        .map_or_default(|p| p.name.clone());
                    let unit = self
                        .essence
                        .units
                        .get(code)
                        .map(|u| u.name.clone())
                        .or_else(|| self.essence.base_units.get(code).map(|b| b.name.clone()))
                        .unwrap_or_else(|| code.clone());
                    format!("{prefix}{unit}")
                }
                Atom::Factor(n) => n.to_string(),
                Atom::Annotation => continue,
                Atom::Group(inner) => format!("({})", self.describe(inner)),
            };
            let power = match component.exponent.abs() {
                1 => name,
                2 => format!("square {name}"),
                3 => format!("cubic {name}"),
                n => format!("{name} to the power {n}"),
            };
            if component.exponent < 0 {
                denominator.push(power);
            } else {
                numerator.push(power);
            }
        }
        let mut text = if numerator.is_empty() {
            String::from("1")
        } else {
            numerator.join(" ")
        };
        for part in denominator {
            text.push_str(" per ");
            text.push_str(&part);
        }
        text
    }

    /// Every atom of the essence as a code: each base unit and unit, and each
    /// metric one under every prefix, in the essence's order.
    fn atoms(&self) -> Vec<String> {
        let mut out = Vec::new();
        let metric = self
            .essence
            .base_units
            .keys()
            .map(|code| (code, true))
            .chain(
                self.essence
                    .units
                    .values()
                    .map(|unit| (&unit.code, unit.is_metric)),
            );
        for (code, is_metric) in metric {
            out.push(code.clone());
            if is_metric {
                out.extend(
                    self.essence
                        .prefixes
                        .keys()
                        .map(|prefix| format!("{prefix}{code}")),
                );
            }
        }
        out
    }

    fn matches(
        &self,
        expression: &Expression,
        canonical: &Canonical,
        filter: &Filter,
    ) -> Result<bool, ProviderError> {
        let unsupported = || ProviderError::UnsupportedFilter {
            property: filter.property.clone(),
            operator: filter.op.code().to_owned(),
        };
        match (filter.property.as_str(), filter.op) {
            ("property", FilterOperator::Equal) => Ok(self
                .property(expression, canonical)
                .is_some_and(|p| p == filter.value.trim())),
            ("canonical", FilterOperator::Equal | FilterOperator::In) => {
                for wanted in filter.value.split(',') {
                    let wanted = wanted.trim();
                    let Some(other) = self.canonical_of(wanted) else {
                        return Err(ProviderError::invalid_filter_value(
                            &filter.property,
                            wanted,
                            "not a UCUM expression",
                        ));
                    };
                    if canonical.commensurable(&other) {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
            _ => Err(unsupported()),
        }
    }
}

impl CodeSystemProvider for UcumProvider {
    fn identity(&self) -> &Identity {
        &self.identity
    }

    fn declaration(&self) -> &Declaration {
        &self.declaration
    }

    /// The language of the unit names this provider returns, so a
    /// `displayLanguage` it has no name in is answered as a language the
    /// system has no display in
    /// (`OperationDefinition/CodeSystem-validate-code`: `displayLanguage`
    /// "Specifies the language to be used for description when validating the
    /// display property").
    fn language(&self) -> Option<&str> {
        Some(BASE_LANGUAGE)
    }

    fn locate(&self, code: &str) -> Result<Option<Located>, ProviderError> {
        let Some(expression) = self.expression(code) else {
            return Ok(None);
        };
        if self.canonical(&expression).is_none() {
            return Ok(None);
        }
        let concept = self.interned.intern(code)?;
        Ok(Some(Located {
            concept,
            code: code.to_owned(),
        }))
    }

    fn code(&self, concept: Concept) -> Result<Option<String>, ProviderError> {
        Ok(self.interned.code(concept))
    }

    fn display(
        &self,
        concept: Concept,
        _language: Option<&str>,
    ) -> Result<Option<String>, ProviderError> {
        Ok(self.interned.code(concept))
    }

    fn status(&self, _concept: Concept) -> Result<Status, ProviderError> {
        Ok(Status {
            standards_status: None,
            active: true,
            inactive_reason: None,
            noted_status: None,
            abstract_concept: false,
        })
    }

    fn designations(
        &self,
        concept: Concept,
        language: Option<&str>,
    ) -> Result<Vec<Designation>, ProviderError> {
        if language.is_some_and(|l| !l.eq_ignore_ascii_case(BASE_LANGUAGE)) {
            return Ok(Vec::new());
        }
        let Some((_, expression, _)) = self.located(concept) else {
            return Ok(Vec::new());
        };
        Ok(vec![Designation {
            standards_status: None,
            language: Some(String::from(BASE_LANGUAGE)),
            use_: Some(DesignationUse {
                system: String::from("http://snomed.info/sct"),
                code: String::from("900000000000013009"),
                display: Some(String::from("Synonym")),
            }),
            value: self.describe(&expression),
        }])
    }

    fn properties(&self, concept: Concept) -> Result<Vec<Property>, ProviderError> {
        let Some((_, expression, canonical)) = self.located(concept) else {
            return Ok(Vec::new());
        };
        let mut out = vec![Property {
            code: String::from("canonical"),
            value: Some(PropertyValue::Code(canonical.text(self.essence))),
            ..Property::default()
        }];
        if let Some(property) = self.property(&expression, &canonical) {
            out.push(Property {
                code: String::from("property"),
                value: Some(PropertyValue::Code(property)),
                ..Property::default()
            });
        }
        // NOTE: FHIR R4 UCUM page: "the UCUM code is used directly for the display",
        // so the print symbol is a property and the display stays the code.
        if let Some(symbol) = self.print_symbol(&expression) {
            out.push(Property {
                code: String::from("printSymbol"),
                value: Some(PropertyValue::String(symbol)),
                ..Property::default()
            });
        }
        Ok(out)
    }

    fn hierarchy(&self) -> Option<&dyn Hierarchy> {
        None
    }

    /// `http://unitsofmeasure.org/vs` (every unit) and
    /// `http://unitsofmeasure.org/vs/[expression]` (the units commensurable
    /// with the expression) (<https://terminology.hl7.org/UCUM.html>).
    fn implicit_value_set(&self, url: &str) -> Option<Result<Compose, ProviderError>> {
        let rest = url.strip_prefix(URL)?.strip_prefix("/vs")?;
        let filters = match rest {
            "" => Vec::new(),
            other => {
                let expression = other.strip_prefix('/')?;
                if self.canonical_of(expression).is_none() {
                    return Some(Err(ProviderError::malformed_implicit_value_set(
                        url,
                        format!("`{expression}` is not a UCUM expression"),
                    )));
                }
                vec![Filter {
                    property: String::from("canonical"),
                    op: FilterOperator::Equal,
                    value: expression.to_owned(),
                }]
            }
        };
        Some(Ok(Compose {
            include: vec![Include {
                system: Some(SystemRef {
                    url: URL.to_owned(),
                    version: None,
                }),
                filters,
                ..Include::default()
            }],
            ..Compose::default()
        }))
    }

    fn all(&self) -> Result<ConceptSet, ProviderError> {
        Err(ProviderError::NotEnumerable)
    }

    fn text_match(&self, _text: &str, _language: Option<&str>) -> Result<TextMatch, ProviderError> {
        Err(ProviderError::NotEnumerable)
    }

    /// A UCUM selection is incomplete: the grammar multiplies and exponentiates
    /// its atoms into unboundedly many units, and `$expand` names UCUM as a
    /// case `valueset-unclosed` marks
    /// (<https://hl7.org/fhir/R4B/valueset-operation-expand.html>, Notes).
    fn unclosed(&self, _filters: &[Filter]) -> bool {
        true
    }

    fn unclosed_reason(&self) -> Option<String> {
        Some(format!(
            "The code System '{URL}' has a grammar and so has infinite members. This expansion lists the units of the UCUM essence, each metric unit also under every prefix"
        ))
    }

    /// The atoms of the essence that pass `filter`: every base unit and unit,
    /// each metric one also under every prefix. The grammar makes infinitely
    /// many more, so the expansion is unclosed (see [`Self::unclosed`]).
    ///
    /// No specification lists the members of a `canonical` or `property`
    /// selection (<https://terminology.hl7.org/UCUM.html>: "any expression that
    /// is comparable to the given unit"): our own design.
    fn filter(&self, filter: &Filter) -> Result<ConceptSet, ProviderError> {
        let mut set = ConceptSet::new();
        for code in self.atoms() {
            let Some(expression) = self.expression(&code) else {
                continue;
            };
            let Some(canonical) = self.canonical(&expression) else {
                continue;
            };
            if self.matches(&expression, &canonical, filter)? {
                set.insert(self.interned.intern(&code)?.index());
            }
        }
        Ok(set)
    }

    fn filter_matches(&self, concept: Concept, filter: &Filter) -> Result<bool, ProviderError> {
        let Some((_, expression, canonical)) = self.located(concept) else {
            return Ok(false);
        };
        self.matches(&expression, &canonical, filter)
    }

    /// Two expressions are the same unit or unrelated: UCUM has no
    /// hierarchy, so `equivalent` and `not-subsumed` are the only answers.
    fn subsumes(&self, a: Concept, b: Concept) -> Result<Option<Outcome>, ProviderError> {
        let (Some((_, _, a)), Some((_, _, b))) = (self.located(a), self.located(b)) else {
            return Ok(None);
        };
        Ok(Some(if a.same_unit(&b) {
            Outcome::Equivalent
        } else {
            Outcome::NotSubsumed
        }))
    }
}
