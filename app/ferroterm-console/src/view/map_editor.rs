// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The concept map editor's form: the draft as the page draws it and posts
//! it back, and where each problem of a draft sits in it.
//!
//! The form is the editor's draft (`crate::authoring::concept_map::MapDraft`)
//! in the shape the canvas edits: one table per group, one row per source
//! code and target, a row with no target standing for a code that maps to
//! nothing. A save rebuilds the draft from what was posted, so the rules of
//! a concept map stay in the draft (<https://hl7.org/fhir/R5/conceptmap.html>).

use serde::Serialize;

use crate::authoring::concept_map::{MapDraft, MapElement, MapGroup, MapTarget, Problem, Side};

/// The draft as the editor draws it and posts it back.
#[laravel::input]
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
#[validate(authenticated)]
pub(crate) struct MapForm {
    /// The logical id, absent for a concept map the server does not hold yet.
    #[serde(default)]
    pub(crate) id: Option<String>,
    /// The version the draft was opened on, absent for a new one.
    #[serde(default)]
    pub(crate) version_id: Option<String>,
    /// `ConceptMap.url`.
    #[serde(default)]
    pub(crate) url: Option<String>,
    /// `ConceptMap.title`.
    #[serde(default)]
    pub(crate) title: Option<String>,
    /// `ConceptMap.name`.
    #[serde(default)]
    pub(crate) name: Option<String>,
    /// `ConceptMap.version`.
    #[serde(default)]
    pub(crate) version: Option<String>,
    /// `ConceptMap.status`.
    #[serde(default)]
    pub(crate) status: Option<String>,
    /// The value set the source codes are drawn from.
    #[serde(default)]
    pub(crate) source_scope: Option<String>,
    /// The value set the target codes are drawn from.
    #[serde(default)]
    pub(crate) target_scope: Option<String>,
    /// The groups, in their own order.
    #[serde(default)]
    pub(crate) groups: Vec<GroupForm>,
}

/// One group of the form: two code systems and the mappings between them.
#[laravel::input]
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GroupForm {
    /// The code system the source codes belong to.
    #[serde(default)]
    pub(crate) source: Option<String>,
    /// Its version, empty for any.
    #[serde(default)]
    pub(crate) source_version: Option<String>,
    /// The code system the target codes belong to.
    #[serde(default)]
    pub(crate) target: Option<String>,
    /// Its version, empty for any.
    #[serde(default)]
    pub(crate) target_version: Option<String>,
    /// The mappings, one row per source code and target.
    #[serde(default)]
    pub(crate) rows: Vec<RowForm>,
}

/// One mapping of the form.
#[laravel::input]
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RowForm {
    /// The source code.
    #[serde(default)]
    pub(crate) code: Option<String>,
    /// The source code's display.
    #[serde(default)]
    pub(crate) display: Option<String>,
    /// The target code, empty for a code that maps to nothing.
    #[serde(default)]
    pub(crate) target: Option<String>,
    /// The target code's display.
    #[serde(default)]
    pub(crate) target_display: Option<String>,
    /// The relationship code, under whichever element the version names.
    #[serde(default)]
    pub(crate) relationship: Option<String>,
    /// The comment.
    #[serde(default)]
    pub(crate) comment: Option<String>,
}

/// What the reader typed in one field, trimmed; a field left empty arrives
/// absent.
fn text(field: Option<&str>) -> &str {
    field.map_or("", str::trim)
}

impl GroupForm {
    /// A group with no system picked and one empty row.
    pub(crate) fn empty() -> Self {
        Self {
            source: None,
            source_version: None,
            target: None,
            target_version: None,
            rows: vec![RowForm {
                code: None,
                display: None,
                target: None,
                target_display: None,
                relationship: None,
                comment: None,
            }],
        }
    }
}

impl MapForm {
    /// The form of `draft`.
    pub(crate) fn of(draft: &MapDraft) -> Self {
        Self {
            id: Some(draft.id.clone()),
            version_id: Some(draft.version_id.clone()),
            url: Some(draft.url.clone()),
            title: Some(draft.title.clone()),
            name: Some(draft.name.clone()),
            version: Some(draft.version.clone()),
            status: Some(draft.status.clone()),
            source_scope: Some(draft.source_scope.clone()),
            target_scope: Some(draft.target_scope.clone()),
            groups: draft
                .groups
                .iter()
                .map(|group| GroupForm {
                    source: Some(group.source.clone()),
                    source_version: Some(group.source_version.clone()),
                    target: Some(group.target.clone()),
                    target_version: Some(group.target_version.clone()),
                    rows: group.elements.iter().flat_map(rows_of).collect(),
                })
                .collect(),
        }
    }

    /// This form written over `draft`, the draft it was opened on: every
    /// element the form draws is replaced by what was posted, and the
    /// resource the draft carries stays underneath. The rows of one source
    /// code become one element with its targets, in the order the code
    /// first appears.
    pub(crate) fn over(&self, mut draft: MapDraft) -> MapDraft {
        text(self.url.as_deref()).clone_into(&mut draft.url);
        text(self.title.as_deref()).clone_into(&mut draft.title);
        text(self.name.as_deref()).clone_into(&mut draft.name);
        text(self.version.as_deref()).clone_into(&mut draft.version);
        text(self.status.as_deref()).clone_into(&mut draft.status);
        text(self.source_scope.as_deref()).clone_into(&mut draft.source_scope);
        text(self.target_scope.as_deref()).clone_into(&mut draft.target_scope);
        let mut groups = Vec::with_capacity(self.groups.len());
        for posted in &self.groups {
            let mut elements: Vec<MapElement> = Vec::new();
            for row in &posted.rows {
                let code = text(row.code.as_deref());
                let target = text(row.target.as_deref());
                if code.is_empty() && target.is_empty() {
                    continue;
                }
                let at = if let Some(at) = elements.iter().position(|held| held.code == code) {
                    at
                } else {
                    elements.push(MapElement {
                        key: draft.keys.next(),
                        code: code.to_owned(),
                        display: text(row.display.as_deref()).to_owned(),
                        ..MapElement::default()
                    });
                    elements.len() - 1
                };
                let Some(element) = elements.get_mut(at) else {
                    continue;
                };
                if target.is_empty() {
                    element.no_map = true;
                } else {
                    element.targets.push(MapTarget {
                        key: draft.keys.next(),
                        code: target.to_owned(),
                        display: text(row.target_display.as_deref()).to_owned(),
                        relationship: text(row.relationship.as_deref()).to_owned(),
                        comment: text(row.comment.as_deref()).to_owned(),
                    });
                }
            }
            groups.push(MapGroup {
                key: draft.keys.next(),
                source: text(posted.source.as_deref()).to_owned(),
                source_version: text(posted.source_version.as_deref()).to_owned(),
                target: text(posted.target.as_deref()).to_owned(),
                target_version: text(posted.target_version.as_deref()).to_owned(),
                elements,
            });
        }
        draft.groups = groups;
        draft
    }

    /// The field of this form a problem of its draft sits on, and the code
    /// the page words it by: `url`, `status`, `sourceScope`, `targetScope`,
    /// `groups.<g>` or `groups.<g>.rows.<r>`.
    pub(crate) fn place(&self, problem: &Problem) -> (String, &'static str) {
        match problem {
            Problem::NoCanonical => (String::from("url"), "required"),
            Problem::NoStatus => (String::from("status"), "required"),
            Problem::ScopeIsCodeSystem { side, .. } => (
                String::from(match side {
                    Side::Source => "sourceScope",
                    Side::Target => "targetScope",
                }),
                "codeSystem",
            ),
            Problem::GrouplessSystems { group } => (format!("groups.{group}"), "systems"),
            Problem::GroupWithoutCodes { group } => (format!("groups.{group}"), "codes"),
            Problem::RelationshipMissing {
                group,
                element,
                code,
            } => (self.row(*group, element, Some(code)), "relationship"),
            Problem::CommentRequired {
                group,
                element,
                code,
                ..
            } => (self.row(*group, element, Some(code)), "comment"),
            Problem::MappedAndUnmapped { group, element } => {
                (self.row(*group, element, None), "mappedAndUnmapped")
            }
        }
    }

    /// The key of the row of group `group` that maps `element` to `target`,
    /// or that maps `element` to nothing when `target` is `None`.
    fn row(&self, group: usize, element: &str, target: Option<&str>) -> String {
        let at = self.groups.get(group).and_then(|posted| {
            posted.rows.iter().position(|row| {
                text(row.code.as_deref()) == element
                    && target.is_none_or(|code| text(row.target.as_deref()) == code)
                    && (target.is_some() || text(row.target.as_deref()).is_empty())
            })
        });
        at.map_or_else(
            || format!("groups.{group}"),
            |row| format!("groups.{group}.rows.{row}"),
        )
    }
}

/// The rows of one element: one per target, or one with no target for a
/// code that maps to nothing.
fn rows_of(element: &MapElement) -> Vec<RowForm> {
    let source = |target: Option<&MapTarget>| RowForm {
        code: Some(element.code.clone()),
        display: Some(element.display.clone()),
        target: Some(target.map_or("", |target| target.code.as_str()).to_owned()),
        target_display: Some(
            target
                .map_or("", |target| target.display.as_str())
                .to_owned(),
        ),
        relationship: Some(
            target
                .map_or("", |target| target.relationship.as_str())
                .to_owned(),
        ),
        comment: Some(
            target
                .map_or("", |target| target.comment.as_str())
                .to_owned(),
        ),
    };
    let mut rows: Vec<RowForm> = element
        .targets
        .iter()
        .map(|target| source(Some(target)))
        .collect();
    if rows.is_empty() || element.no_map {
        rows.push(source(None));
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fhir::version::FhirVersion;

    /// A form of one group mapping `red` twice and `blue` to nothing.
    fn form() -> MapForm {
        let row = |code: &str, target: &str, relationship: &str| RowForm {
            code: Some(String::from(code)),
            display: None,
            target: Some(String::from(target)),
            target_display: None,
            relationship: Some(String::from(relationship)),
            comment: None,
        };
        MapForm {
            id: None,
            version_id: None,
            url: Some(String::from("urn:map")),
            title: None,
            name: None,
            version: None,
            status: Some(String::from("active")),
            source_scope: None,
            target_scope: None,
            groups: vec![GroupForm {
                source: Some(String::from("urn:a")),
                source_version: None,
                target: Some(String::from("urn:b")),
                target_version: None,
                rows: vec![
                    row("red", "vermilion", "equivalent"),
                    row("blue", "", ""),
                    row("red", "crimson", ""),
                ],
            }],
        }
    }

    #[test]
    fn the_rows_of_one_code_become_one_element_with_its_targets() {
        let draft = form().over(MapDraft::new());
        let elements = &draft.groups[0].elements;
        assert_eq!(elements.len(), 2);
        assert_eq!(elements[0].targets.len(), 2);
        assert!(elements[1].no_map, "a row with no target maps to nothing");
    }

    #[test]
    fn a_problem_sits_on_the_row_that_causes_it() {
        let form = form();
        let draft = form.over(MapDraft::new());
        let problems = draft.problems(FhirVersion::R5);
        let placed: Vec<(String, &str)> =
            problems.iter().map(|problem| form.place(problem)).collect();
        assert!(
            placed.contains(&(String::from("groups.0.rows.2"), "relationship")),
            "{placed:?}"
        );
    }

    #[test]
    fn the_form_of_a_draft_draws_an_unmapped_code_as_a_row_without_a_target() {
        let draft = form().over(MapDraft::new());
        let drawn = MapForm::of(&draft);
        assert_eq!(drawn.groups[0].rows.len(), 3);
        assert_eq!(drawn.groups[0].rows[2].target.as_deref(), Some(""));
    }
}
