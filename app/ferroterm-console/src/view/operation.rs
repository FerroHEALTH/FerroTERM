// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The operation runners and translate, as their pages draw them: what was
//! asked, read back from the query string, and what the server answered,
//! one line per output parameter.
//!
//! Each line carries the output parameter's own name, which the page words
//! from its catalog; a property or a designation carries the code or the
//! language the server sent, which is data. No specification governs this
//! shape: our own design.

use serde::{Deserialize, Serialize};

use crate::fhir::concept::Concept;
use crate::fhir::expansion::Expansion;
use crate::fhir::translate::TranslateAnswer;
use crate::fhir::validation::{SubsumesAnswer, ValidateOn, ValidateRequest, ValidationAnswer};
use crate::view::concept::{SystemChoice, Terms};

/// The operations the runner page offers.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Op {
    /// `CodeSystem/$lookup`.
    #[default]
    Lookup,
    /// `CodeSystem/$validate-code` or `ValueSet/$validate-code`.
    ValidateCode,
    /// `CodeSystem/$subsumes`.
    Subsumes,
    /// `ValueSet/$expand`.
    Expand,
}

/// `?op=&system=&version=&code=&codeB=&url=&display=&filter=`: what the
/// runner is asked, every field as the reader typed it.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Asked {
    /// The operation.
    pub(crate) op: Op,
    /// The code system canonical.
    pub(crate) system: String,
    /// The code system version, empty for the server's default.
    pub(crate) version: String,
    /// The code.
    pub(crate) code: String,
    /// The second code `$subsumes` compares.
    pub(crate) code_b: String,
    /// The value set canonical `$expand` and a value set `$validate-code`
    /// read.
    pub(crate) url: String,
    /// The display `$validate-code` checks.
    pub(crate) display: String,
    /// The text filter `$expand` applies.
    pub(crate) filter: String,
}

impl Asked {
    /// The `$validate-code` run this asks for: against the value set when
    /// the reader named one, with the code system the code is from, and
    /// against the code system otherwise
    /// (<https://hl7.org/fhir/R4B/valueset-operation-validate-code.html>).
    pub(crate) fn validation(&self) -> ValidateRequest {
        let value_set = self.url.trim();
        let system = self.system.trim().to_owned();
        let version = self.version.trim().to_owned();
        let base = ValidateRequest {
            code: self.code.trim().to_owned(),
            display: self.display.trim().to_owned(),
            ..ValidateRequest::default()
        };
        if value_set.is_empty() {
            ValidateRequest {
                on: ValidateOn::CodeSystem,
                url: system,
                resource_version: version,
                ..base
            }
        } else {
            ValidateRequest {
                on: ValidateOn::ValueSet,
                url: value_set.to_owned(),
                system,
                system_version: version,
                ..base
            }
        }
    }
}

/// What a line of an answer is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum LineKind {
    /// An output parameter, keyed by its name.
    Output,
    /// A property of the concept, keyed by its code.
    Property,
    /// A designation, keyed by its language.
    Designation,
    /// A concept of an expansion, keyed by its code.
    Concept,
    /// An issue the server raised, keyed by its severity.
    Issue,
}

/// One line of an answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct Line {
    /// What the line is.
    pub(crate) kind: LineKind,
    /// The parameter name, property code, language, code or severity.
    pub(crate) key: String,
    /// What the server said.
    pub(crate) value: String,
    /// What a concept is marked as.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) marks: Vec<Mark>,
}

/// A mark a concept of an expansion carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Mark {
    /// The code is inactive.
    Inactive,
    /// The concept groups others and is no code to select.
    Abstract,
}

/// How much of an expansion an answer lists.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub(crate) struct Extent {
    /// How many concepts it lists.
    pub(crate) listed: u32,
    /// How many the expansion holds, when the server counted them.
    pub(crate) total: Option<u32>,
    /// Whether the server says that the expansion leaves codes out.
    pub(crate) unclosed: bool,
}

impl Line {
    /// An output parameter line, when the server sent the parameter.
    fn output(key: &str, value: Option<String>) -> Option<Self> {
        value.map(|value| Self {
            kind: LineKind::Output,
            key: key.to_owned(),
            value,
            marks: Vec::new(),
        })
    }
}

/// What one run answered.
#[derive(Debug, Serialize)]
pub(crate) struct Answered {
    /// The verdict's code: `found`, `valid`, `invalid`, the subsumption
    /// outcome, or `expanded`.
    pub(crate) verdict: String,
    /// Every line of the answer, in the order the server sent them.
    pub(crate) lines: Vec<Line>,
    /// How much of an expansion the lines hold, for an `$expand`.
    pub(crate) extent: Option<Extent>,
    /// The answer as the server sent it.
    pub(crate) json: String,
}

/// The words a boolean output parameter carries on the wire.
fn flag(value: bool) -> String {
    value.to_string()
}

impl Answered {
    /// The answer of a `$lookup`.
    pub(crate) fn lookup(concept: &Concept, json: String) -> Self {
        let mut lines: Vec<Line> = [
            Line::output("name", concept.name.clone()),
            Line::output("version", concept.version.clone()),
            Line::output("display", concept.display.clone()),
            Line::output("inactive", concept.inactive().map(flag)),
        ]
        .into_iter()
        .flatten()
        .collect();
        lines.extend(concept.designations.iter().map(|designation| Line {
            kind: LineKind::Designation,
            key: designation.language.clone().unwrap_or_default(),
            value: designation.value.clone(),
            marks: Vec::new(),
        }));
        lines.extend(concept.properties.iter().map(|property| Line {
            kind: LineKind::Property,
            key: property.code.clone(),
            value: property.value.clone().unwrap_or_default(),
            marks: Vec::new(),
        }));
        Self {
            verdict: String::from("found"),
            lines,
            extent: None,
            json,
        }
    }

    /// The answer of a `$validate-code`.
    pub(crate) fn validation(answer: &ValidationAnswer, json: String) -> Self {
        let read = answer.validation();
        let verdict = match read.result {
            Some(true) => "valid",
            Some(false) => "invalid",
            None => "unstated",
        };
        let mut lines: Vec<Line> = [
            Line::output("message", read.message.clone()),
            Line::output("code", read.code.clone()),
            Line::output("display", read.display.clone()),
            Line::output("system", read.system.clone()),
            Line::output("version", read.version.clone()),
            Line::output("inactive", read.inactive.map(flag)),
            Line::output("status", read.status.clone()),
            Line::output("normalized-code", read.normalized_code.clone()),
        ]
        .into_iter()
        .flatten()
        .collect();
        lines.extend(read.issues.iter().map(|issue| {
            Line {
                kind: LineKind::Issue,
                key: issue.severity.clone(),
                value: issue
                    .text
                    .clone()
                    .unwrap_or_else(|| issue.issue_code.clone()),
                marks: Vec::new(),
            }
        }));
        Self {
            verdict: verdict.to_owned(),
            lines,
            extent: None,
            json,
        }
    }

    /// The answer of a `$subsumes`.
    pub(crate) fn subsumption(answer: &SubsumesAnswer, json: String) -> Self {
        let outcome = answer.subsumption();
        Self {
            verdict: outcome.clone().unwrap_or_else(|| String::from("unstated")),
            lines: Line::output("outcome", outcome).into_iter().collect(),
            extent: None,
            json,
        }
    }

    /// The answer of an `$expand`.
    pub(crate) fn expansion(expansion: &Expansion, json: String) -> Self {
        let mut lines: Vec<Line> = [
            Line::output("total", expansion.total.map(|total| total.to_string())),
            Line::output("offset", expansion.offset.map(|offset| offset.to_string())),
        ]
        .into_iter()
        .flatten()
        .collect();
        lines.extend(expansion.parameters.iter().map(|parameter| Line {
            kind: LineKind::Output,
            key: parameter.name.clone(),
            value: parameter.value.clone(),
            marks: Vec::new(),
        }));
        lines.extend(expansion.concepts.iter().map(|concept| {
            Line {
                kind: LineKind::Concept,
                key: concept.code.clone(),
                value: concept.display.clone().unwrap_or_default(),
                marks: [
                    concept.inactive.then_some(Mark::Inactive),
                    concept.abstract_concept.then_some(Mark::Abstract),
                ]
                .into_iter()
                .flatten()
                .collect(),
            }
        }));
        Self {
            verdict: String::from("expanded"),
            lines,
            extent: Some(Extent {
                listed: expansion.listed(),
                total: expansion.total,
                unclosed: expansion.unclosed.is_some(),
            }),
            json,
        }
    }
}

/// `?system=&code=&target=&map=`: what translate is asked.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct TranslateAsked {
    /// The code system the code belongs to.
    pub(crate) system: String,
    /// The code.
    pub(crate) code: String,
    /// The code system an answer is wanted in, empty for any.
    pub(crate) target: String,
    /// The concept map, empty for any that applies.
    pub(crate) map: String,
}

/// One match of a translation.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MatchRow {
    /// The target code, absent where the map says the code maps to nothing.
    pub(crate) code: Option<String>,
    /// The target's display.
    pub(crate) display: Option<String>,
    /// The target's code system canonical.
    pub(crate) system: Option<String>,
    /// The name of that code system, where the root serves it.
    pub(crate) system_name: Option<String>,
    /// The relationship (R5 and on) or equivalence (R4, R4B) code.
    pub(crate) relationship: Option<String>,
    /// Whether the map states the code maps to nothing.
    pub(crate) no_map: bool,
    /// The concept map the match came from.
    pub(crate) map: Option<String>,
    /// What the match depends on and what stands beside it.
    pub(crate) terms: Terms,
}

/// What a translation answered.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Translated {
    /// Whether the server found a translation.
    pub(crate) result: Option<bool>,
    /// The server's own words about the answer.
    pub(crate) message: Option<String>,
    /// Every match, in the server's order.
    pub(crate) matches: Vec<MatchRow>,
    /// What the server found wrong with the targets, in its own words.
    pub(crate) errors: Vec<String>,
    /// The concept maps the server used.
    pub(crate) used_maps: Vec<String>,
    /// The answer as the server sent it.
    pub(crate) json: String,
}

impl Translated {
    /// The page's reading of `answer`, naming each target system from
    /// `choices`.
    pub(crate) fn of(answer: &TranslateAnswer, json: String, choices: &[SystemChoice]) -> Self {
        let matches = answer
            .matches()
            .into_iter()
            .map(|found| {
                let terms = Terms::from(&found);
                let target = found.target.unwrap_or_default();
                let system_name = target.system.as_deref().and_then(|system| {
                    choices
                        .iter()
                        .find(|choice| choice.url == system)
                        .map(|choice| choice.name.clone())
                });
                MatchRow {
                    code: target.code,
                    display: target.display,
                    system: target.system,
                    system_name,
                    relationship: found.relationship.or(found.equivalence),
                    no_map: found.no_map,
                    map: found.origin_map,
                    terms,
                }
            })
            .collect();
        Self {
            result: answer.result(),
            message: answer.message(),
            matches,
            errors: answer.errors(),
            used_maps: answer.used_maps(),
            json,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Answered, Extent, LineKind, Mark};
    use crate::fhir::concept::{Concept, PropertyRow};
    use crate::fhir::expansion::{ConceptRow, Expansion, Unclosed};

    #[test]
    fn a_lookup_lists_its_outputs_before_its_properties() {
        let concept = Concept {
            name: Some(String::from("Animals")),
            display: Some(String::from("Cat")),
            properties: vec![PropertyRow {
                code: String::from("legs"),
                value: Some(String::from("4")),
                description: None,
            }],
            ..Concept::default()
        };
        let answered = Answered::lookup(&concept, String::new());
        assert_eq!("found", answered.verdict);
        assert_eq!("name", answered.lines[0].key);
        let last = answered.lines.last().expect("a line");
        assert_eq!(LineKind::Property, last.kind);
        assert_eq!("4", last.value);
    }

    #[test]
    fn an_expansion_lists_its_total_and_each_concept() {
        let expansion = Expansion {
            total: Some(1),
            concepts: vec![ConceptRow {
                code: String::from("cat"),
                display: Some(String::from("Cat")),
                ..ConceptRow::default()
            }],
            ..Expansion::default()
        };
        let answered = Answered::expansion(&expansion, String::new());
        assert_eq!("expanded", answered.verdict);
        assert_eq!("total", answered.lines[0].key);
        assert_eq!(LineKind::Concept, answered.lines[1].kind);
    }

    #[test]
    fn an_expansion_says_how_much_it_lists_and_marks_its_concepts() {
        let expansion = Expansion {
            total: Some(173),
            concepts: vec![ConceptRow {
                code: String::from("pets"),
                inactive: true,
                abstract_concept: true,
                ..ConceptRow::default()
            }],
            unclosed: Some(Unclosed::default()),
            ..Expansion::default()
        };
        let answered = Answered::expansion(&expansion, String::new());
        assert_eq!(
            Some(Extent {
                listed: 1,
                total: Some(173),
                unclosed: true
            }),
            answered.extent
        );
        let concept = answered.lines.last().expect("the concept");
        assert_eq!(vec![Mark::Inactive, Mark::Abstract], concept.marks);
    }
}
