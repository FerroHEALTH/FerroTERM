// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The value set composer's form: the draft as the page draws it and posts
//! it back, the code systems a clause picks from, and what a preview
//! answers.
//!
//! The form is the composer's draft (`crate::fhir::compose::Draft`) in the
//! shape the page edits, one clause after another with its value sets,
//! codes and filters, so a save and a preview rebuild the draft from what
//! was posted and the composition rules stay in the draft
//! (<https://hl7.org/fhir/R5/valueset.html#compositions>).

use serde::Serialize;

use crate::fhir::compose::Draft;
use crate::fhir::expansion::Expansion;
use crate::fhir::terminology::SystemCard;
use crate::view::concept::{SystemChoice, name_of};

/// The draft as the composer draws it and posts it back.
#[laravel::input]
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
#[validate(authenticated)]
pub(crate) struct ComposerForm {
    /// The logical id, absent for a value set the server does not hold yet.
    #[serde(default)]
    pub(crate) id: Option<String>,
    /// The version the draft was opened on, absent for a new one.
    #[serde(default)]
    pub(crate) version_id: Option<String>,
    /// `ValueSet.url`.
    #[serde(default)]
    pub(crate) url: Option<String>,
    /// `ValueSet.name`.
    #[serde(default)]
    pub(crate) name: Option<String>,
    /// `ValueSet.title`.
    #[serde(default)]
    pub(crate) title: Option<String>,
    /// `ValueSet.version`.
    #[serde(default)]
    pub(crate) version: Option<String>,
    /// `ValueSet.status`.
    #[serde(default)]
    pub(crate) status: Option<String>,
    /// `ValueSet.publisher`.
    #[serde(default)]
    pub(crate) publisher: Option<String>,
    /// `compose.inactive`, absent when the author states nothing.
    #[serde(default)]
    pub(crate) inactive: Option<bool>,
    /// The clauses, includes and excludes in their own order.
    #[serde(default)]
    pub(crate) clauses: Vec<ClauseForm>,
}

/// One clause of the form.
#[laravel::input]
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ClauseForm {
    /// Whether it draws codes in or takes them back out.
    pub(crate) included: bool,
    /// The code system, empty when it names none.
    #[serde(default)]
    pub(crate) system: Option<String>,
    /// The code system version, empty for the server's default.
    #[serde(default)]
    pub(crate) version: Option<String>,
    /// The value sets it draws in whole.
    #[serde(default)]
    pub(crate) value_sets: Vec<Option<String>>,
    /// The codes it names.
    #[serde(default)]
    pub(crate) concepts: Vec<ConceptForm>,
    /// The filters it selects with.
    #[serde(default)]
    pub(crate) filters: Vec<FilterForm>,
}

/// One code a clause names.
#[laravel::input]
#[derive(Serialize)]
pub(crate) struct ConceptForm {
    /// The code.
    #[serde(default)]
    pub(crate) code: Option<String>,
    /// The author's display, empty for the code system's own.
    #[serde(default)]
    pub(crate) display: Option<String>,
}

/// One filter of a clause.
#[laravel::input]
#[derive(Serialize)]
pub(crate) struct FilterForm {
    /// `filter.property`.
    #[serde(default)]
    pub(crate) property: Option<String>,
    /// `filter.op`.
    #[serde(default)]
    pub(crate) op: Option<String>,
    /// `filter.value`.
    #[serde(default)]
    pub(crate) value: Option<String>,
}

impl ComposerForm {
    /// The form of `draft`.
    pub(crate) fn of(draft: &Draft) -> Self {
        Self {
            id: Some(draft.id.clone()),
            version_id: Some(draft.version_id.clone()),
            url: Some(draft.url.clone()),
            name: Some(draft.name.clone()),
            title: Some(draft.title.clone()),
            version: Some(draft.version.clone()),
            status: Some(draft.status.clone()),
            publisher: Some(draft.publisher.clone()),
            inactive: draft.inactive,
            clauses: draft
                .clauses
                .iter()
                .map(|clause| ClauseForm {
                    included: clause.included,
                    system: Some(clause.system.clone()),
                    version: Some(clause.system_version.clone()),
                    value_sets: clause
                        .value_sets
                        .iter()
                        .map(|row| Some(row.canonical.clone()))
                        .collect(),
                    concepts: clause
                        .concepts
                        .iter()
                        .map(|concept| ConceptForm {
                            code: Some(concept.code.clone()),
                            display: Some(concept.display.clone()),
                        })
                        .collect(),
                    filters: clause
                        .filters
                        .iter()
                        .map(|filter| FilterForm {
                            property: Some(filter.property.clone()),
                            op: Some(filter.op.clone()),
                            value: Some(filter.value.clone()),
                        })
                        .collect(),
                })
                .collect(),
        }
    }

    /// This form written over `draft`, the draft it was opened on: every
    /// element the form draws is replaced by what was posted, and the
    /// resource the draft carries stays underneath.
    pub(crate) fn over(&self, mut draft: Draft) -> Draft {
        text(self.url.as_deref()).clone_into(&mut draft.url);
        text(self.name.as_deref()).clone_into(&mut draft.name);
        text(self.title.as_deref()).clone_into(&mut draft.title);
        text(self.version.as_deref()).clone_into(&mut draft.version);
        text(self.status.as_deref()).clone_into(&mut draft.status);
        text(self.publisher.as_deref()).clone_into(&mut draft.publisher);
        draft.inactive = self.inactive;
        draft.clauses = Vec::new();
        for posted in &self.clauses {
            let key = draft.add_clause(posted.included);
            for canonical in &posted.value_sets {
                draft.add_value_set(key, text(canonical.as_deref()));
            }
            for concept in &posted.concepts {
                draft.add_concept(key, text(concept.code.as_deref()), "");
            }
            for filter in &posted.filters {
                draft.add_filter(
                    key,
                    text(filter.property.as_deref()),
                    text(filter.op.as_deref()),
                );
            }
            if let Some(clause) = draft.clause_mut(key) {
                text(posted.system.as_deref()).clone_into(&mut clause.system);
                text(posted.version.as_deref()).clone_into(&mut clause.system_version);
                for (held, concept) in clause.concepts.iter_mut().zip(&posted.concepts) {
                    text(concept.display.as_deref()).clone_into(&mut held.display);
                }
                for (held, filter) in clause.filters.iter_mut().zip(&posted.filters) {
                    text(filter.value.as_deref()).clone_into(&mut held.value);
                }
            }
        }
        draft
    }
}

/// What the reader typed in one field, trimmed; a field left empty arrives
/// absent.
fn text(field: Option<&str>) -> &str {
    field.map_or("", str::trim)
}

/// One invariant a clause of the form breaks.
#[derive(Debug, Serialize)]
pub(crate) struct BrokenClause {
    /// The clause's position in the form.
    pub(crate) clause: usize,
    /// The invariant's own number, `vsd-1` to `vsd-3`.
    pub(crate) constraint: &'static str,
}

/// Every invariant a clause of `draft` breaks, by the clause's position.
pub(crate) fn broken(draft: &Draft) -> Vec<BrokenClause> {
    draft
        .broken()
        .into_iter()
        .filter_map(|broken| {
            let clause = draft
                .clauses
                .iter()
                .position(|clause| clause.key == broken.key)?;
            Some(BrokenClause {
                clause,
                constraint: broken.defect.constraint(),
            })
        })
        .collect()
}

/// One code system a clause picks from, with the filters each of its
/// versions declares.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ComposeSystem {
    /// The canonical.
    pub(crate) url: String,
    /// The name a reader reads.
    pub(crate) name: String,
    /// The served versions.
    pub(crate) versions: Vec<ComposeVersion>,
}

/// One served version and the filters `$expand` takes for it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ComposeVersion {
    /// The version identifier.
    pub(crate) code: String,
    /// Whether an unversioned clause resolves to it.
    pub(crate) is_default: bool,
    /// The filter properties and the operators each takes.
    pub(crate) filters: Vec<ComposeFilter>,
}

/// One filter property a version declares.
#[derive(Debug, Serialize)]
pub(crate) struct ComposeFilter {
    /// The property.
    pub(crate) code: String,
    /// Its operators.
    pub(crate) operators: Vec<String>,
}

impl ComposeSystem {
    /// The systems of `cards`, named and ordered as `choices` name them.
    pub(crate) fn of(cards: &[SystemCard], choices: &[SystemChoice]) -> Vec<Self> {
        choices
            .iter()
            .filter_map(|choice| {
                let card = cards.iter().find(|card| card.url == choice.url)?;
                Some(Self {
                    url: card.url.clone(),
                    name: choice.name.clone(),
                    versions: card
                        .versions
                        .iter()
                        .filter_map(|version| {
                            Some(ComposeVersion {
                                code: version.code.clone()?,
                                is_default: version.is_default,
                                filters: version
                                    .filters
                                    .iter()
                                    .map(|filter| ComposeFilter {
                                        code: filter.code.clone(),
                                        operators: filter.operators.clone(),
                                    })
                                    .collect(),
                            })
                        })
                        .collect(),
                })
            })
            .collect()
    }
}

/// What one run of the preview answered: the page of codes the unsaved
/// draft selects.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PreviewPage {
    /// How many codes the draft selects, as the server counted them.
    pub(crate) total: Option<u32>,
    /// Where this page starts.
    pub(crate) offset: u32,
    /// The codes of this page.
    pub(crate) rows: Vec<PreviewRow>,
}

/// One code the preview lists.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PreviewRow {
    /// The system and the code, the row's key.
    pub(crate) key: String,
    /// The code.
    pub(crate) code: String,
    /// The display the server sent.
    pub(crate) display: Option<String>,
    /// The name of its code system.
    pub(crate) system_name: String,
}

impl PreviewPage {
    /// The page `expansion` answered at `offset`.
    pub(crate) fn of(expansion: Expansion, offset: u32, choices: &[SystemChoice]) -> Self {
        Self {
            total: expansion.total,
            offset,
            rows: expansion
                .concepts
                .into_iter()
                .map(|row| PreviewRow {
                    key: format!("{}|{}", row.system, row.code),
                    system_name: name_of(choices, &row.system),
                    code: row.code,
                    display: row.display,
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ClauseForm, ComposerForm, ConceptForm, FilterForm, broken};
    use crate::fhir::compose::Draft;

    fn form(clauses: Vec<ClauseForm>) -> ComposerForm {
        ComposerForm {
            id: None,
            version_id: None,
            url: Some(String::from(" https://example.org/fhir/ValueSet/a ")),
            name: None,
            title: Some(String::from("A")),
            version: None,
            status: Some(String::from("draft")),
            publisher: None,
            inactive: None,
            clauses,
        }
    }

    fn clause(included: bool, system: &str) -> ClauseForm {
        ClauseForm {
            included,
            system: Some(system.to_owned()),
            version: None,
            value_sets: Vec::new(),
            concepts: Vec::new(),
            filters: Vec::new(),
        }
    }

    #[test]
    fn a_posted_form_rebuilds_the_draft_it_was_drawn_from() {
        let mut include = clause(true, "https://example.org/cs");
        include.concepts.push(ConceptForm {
            code: Some(String::from("a")),
            display: Some(String::from("Alpha")),
        });
        let posted = form(vec![include, clause(false, "https://example.org/cs")]);
        let draft = posted.over(Draft::new());
        assert_eq!("https://example.org/fhir/ValueSet/a", draft.url);
        assert_eq!(
            2,
            draft.clauses.len(),
            "the posted clauses replace the empty one"
        );
        assert_eq!("Alpha", draft.clauses[0].concepts[0].display);
        let drawn = ComposerForm::of(&draft);
        assert_eq!(Some("a"), drawn.clauses[0].concepts[0].code.as_deref());
        assert!(!drawn.clauses[1].included);
        assert!(draft.savable());
    }

    #[test]
    fn a_clause_with_codes_and_filters_breaks_vsd_3_at_its_position() {
        let mut both = clause(true, "https://example.org/cs");
        both.concepts.push(ConceptForm {
            code: Some(String::from("a")),
            display: None,
        });
        both.filters.push(FilterForm {
            property: Some(String::from("concept")),
            op: Some(String::from("is-a")),
            value: Some(String::from("a")),
        });
        let draft = form(vec![clause(true, "https://example.org/cs"), both]).over(Draft::new());
        let found = broken(&draft);
        assert_eq!(1, found.len());
        assert_eq!(1, found[0].clause);
        assert_eq!("vsd-3", found[0].constraint);
        assert!(!draft.savable());
    }

    #[test]
    fn a_clause_naming_nothing_breaks_vsd_1() {
        let draft = form(vec![clause(true, "")]).over(Draft::new());
        assert_eq!("vsd-1", broken(&draft)[0].constraint);
    }
}
