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
    /// The place of the group in the opened resource, absent for a new one.
    #[serde(default)]
    pub(crate) stored: Option<usize>,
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
    /// The place of its element in the opened group, absent for a new row.
    #[serde(default)]
    pub(crate) element: Option<usize>,
    /// The place of its target in that element, absent where it had none.
    #[serde(default)]
    pub(crate) place: Option<usize>,
    /// What the target carries beside the fields of the row, which a save
    /// leaves as it is. The page shows it; a post does not state it.
    #[serde(default)]
    pub(crate) carried: Vec<String>,
}

/// The R4 equivalence of a code that has no target
/// (<https://hl7.org/fhir/R4/valueset-concept-map-equivalence.html>).
const UNMATCHED: &str = "unmatched";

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
            stored: None,
            rows: vec![RowForm {
                code: None,
                display: None,
                target: None,
                target_display: None,
                relationship: None,
                comment: None,
                element: None,
                place: None,
                carried: Vec::new(),
            }],
        }
    }

    /// Whether every row of the element at `element` now names `code`, so
    /// the reader renamed the element rather than moved a row out of it.
    fn renamed(&self, element: usize, code: &str) -> bool {
        self.rows
            .iter()
            .filter(|row| row.element == Some(element))
            .all(|row| text(row.code.as_deref()) == code)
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
                    stored: group.stored,
                    rows: group
                        .elements
                        .iter()
                        .flat_map(|element| rows_of(draft, group, element))
                        .collect(),
                })
                .collect(),
        }
    }

    /// This form written over `draft`, the draft it was opened on.
    ///
    /// A row the reader did not add keeps its place in the opened resource,
    /// so a save changes the members the reader changed and no other. The
    /// rows of one element stay together, and a row with another code joins
    /// the element of that code, in the order the code first appears.
    pub(crate) fn over(&self, mut draft: MapDraft) -> MapDraft {
        let opened = std::mem::take(&mut draft.groups);
        text(self.url.as_deref()).clone_into(&mut draft.url);
        text(self.title.as_deref()).clone_into(&mut draft.title);
        text(self.name.as_deref()).clone_into(&mut draft.name);
        text(self.version.as_deref()).clone_into(&mut draft.version);
        text(self.status.as_deref()).clone_into(&mut draft.status);
        text(self.source_scope.as_deref()).clone_into(&mut draft.source_scope);
        text(self.target_scope.as_deref()).clone_into(&mut draft.target_scope);
        let mut groups = Vec::with_capacity(self.groups.len());
        for posted in &self.groups {
            let group = posted.stored.and_then(|at| opened.get(at));
            let mut elements: Vec<MapElement> = Vec::new();
            for row in &posted.rows {
                let code = text(row.code.as_deref());
                let target = text(row.target.as_deref());
                let held = row
                    .element
                    .and_then(|at| Some((at, group?.elements.get(at)?)));
                let same = held.filter(|(_, element)| element.code.trim() == code);
                if code.is_empty() && target.is_empty() && same.is_none() {
                    continue;
                }
                let gathered = elements.iter().position(|element| match same {
                    Some((at, _)) => element.stored == Some(at) && element.code == code,
                    None => element.code == code,
                });
                let at = gathered.unwrap_or_else(|| {
                    elements.push(MapElement {
                        stored: held
                            .map(|(at, _)| at)
                            .filter(|at| same.is_some() || posted.renamed(*at, code)),
                        key: draft.keys.next(),
                        code: code.to_owned(),
                        display: text(row.display.as_deref()).to_owned(),
                        ..MapElement::default()
                    });
                    elements.len() - 1
                });
                let Some(element) = elements.get_mut(at) else {
                    continue;
                };
                // The display stands on each row of an element, so the one the
                // reader changed is the one that counts.
                let drawn = held.map_or("", |(_, element)| element.display.trim());
                let display = text(row.display.as_deref());
                if element.display == drawn && display != drawn {
                    display.clone_into(&mut element.display);
                }
                let stored = held.zip(row.place).and_then(|((at, element), place)| {
                    element
                        .targets
                        .get(place)
                        .map(|target| ((at, place), target))
                });
                let relationship = text(row.relationship.as_deref());
                let codeless = relationship == UNMATCHED
                    || stored.is_some_and(|(_, target)| target.code.trim().is_empty());
                if target.is_empty() && !codeless {
                    element.no_map = same
                        .filter(|(_, element)| element.targets.is_empty())
                        .is_none_or(|(_, element)| element.no_map);
                } else {
                    element.targets.push(MapTarget {
                        stored: stored.map(|(at, _)| at),
                        key: draft.keys.next(),
                        code: target.to_owned(),
                        display: text(row.target_display.as_deref()).to_owned(),
                        relationship: relationship.to_owned(),
                        comment: text(row.comment.as_deref()).to_owned(),
                    });
                }
            }
            groups.push(MapGroup {
                stored: posted.stored.filter(|_| group.is_some()),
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
fn rows_of(draft: &MapDraft, group: &MapGroup, element: &MapElement) -> Vec<RowForm> {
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
        element: element.stored,
        place: target.and_then(|target| target.stored).map(|(_, at)| at),
        carried: group
            .stored
            .zip(target.and_then(|target| target.stored))
            .map_or_else(Vec::new, |(group, at)| draft.carried(group, at)),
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
            element: None,
            place: None,
            carried: Vec::new(),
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
                stored: None,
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

#[cfg(test)]
#[expect(
    clippy::disallowed_types,
    reason = "a stored resource and what a save sends are compared as JSON"
)]
mod round_trip {
    use serde_json::{Value, json};

    use super::*;
    use crate::fhir::version::FhirVersion;

    /// The relationship element, the member of a rule that names what it is
    /// about, and the member that holds its value, as `version` spells them.
    fn spelled(version: FhirVersion) -> [&'static str; 3] {
        match version {
            FhirVersion::R4 | FhirVersion::R4B => ["equivalence", "property", "value"],
            FhirVersion::R5 | FhirVersion::R6 => ["relationship", "attribute", "valueString"],
        }
    }

    /// A map as `version` writes one, of `size` codes. Every shape the form
    /// flattens or does not show stands in it: one target twice under
    /// different rules, a code twice, the same two systems in two groups,
    /// `unmapped`, extensions, and codes with no target.
    fn map(version: FhirVersion, size: usize) -> Value {
        let [relationship, about, value] = spelled(version);
        let old = matches!(version, FhirVersion::R4 | FhirVersion::R4B);
        let rule = |text: &str| json!([{ (about): "urn:age", (value): text }]);
        let note = json!([{"url": "urn:note", "valueString": "kept"}]);
        let mut elements: Vec<Value> = (0..size)
            .map(|at| {
                json!({
                    "code": format!("c{at}"),
                    "display": format!(" Code {at}, with a name as long as the names of a real map are "),
                    "target": [
                        {"code": "x", (relationship): "equivalent", "dependsOn": rule("adult"), "extension": note},
                        {"code": "x", (relationship): "related-to", "comment": "for a child", "dependsOn": rule("child"), "product": rule("dose")},
                    ],
                })
            })
            .collect();
        if old {
            for element in &mut elements {
                element["target"][1][relationship] = json!("relatedto");
            }
            elements.push(json!({"code": "none", "target": [{(relationship): "unmatched", "comment": "no such code"}]}));
        } else {
            elements.push(json!({"code": "none", "noMap": true}));
        }
        elements.push(json!({"code": "c0", "display": "the same code again", "target": [{"code": "y", (relationship): "equivalent"}]}));
        elements.push(json!({"code": "open", "extension": note}));
        let unmapped = if old {
            json!({"mode": "fixed", "code": "other"})
        } else {
            json!({"mode": "fixed", "code": "other", "relationship": "related-to"})
        };
        json!({
            "resourceType": "ConceptMap",
            "id": "m",
            "meta": {"versionId": "4", "tag": [{"code": "t"}]},
            "url": "urn:m",
            "title": "A map",
            "status": "active",
            "description": "kept",
            "group": [
                {"source": "urn:a", "target": "urn:b", "element": elements, "unmapped": unmapped},
                {"source": "urn:a", "target": "urn:b", "element": [{"code": "z", "target": [{"code": "y", (relationship): "equivalent"}]}]},
            ],
        })
    }

    fn opened(version: FhirVersion, stored: &Value) -> MapDraft {
        version
            .decode(&stored.to_string())
            .expect("the stored map reads at its version")
    }

    /// What a save sends for `stored` once `change` has edited the form, the
    /// form having crossed the wire to the page and back.
    fn saved(version: FhirVersion, stored: &Value, change: impl FnOnce(&mut Value)) -> Value {
        let mut page = serde_json::to_value(MapForm::of(&opened(version, stored)))
            .expect("the form is a prop of the page");
        change(&mut page);
        let form: MapForm = serde_json::from_value(page).expect("the page posts the form back");
        let draft = form.over(opened(version, stored));
        assert!(
            draft.problems(version).is_empty(),
            "a stored map can be saved: {:?}",
            draft.problems(version)
        );
        let body = draft.body(version).expect("the draft writes");
        serde_json::from_str(&body).expect("a save sends JSON")
    }

    #[test]
    fn a_map_saved_untouched_is_the_map_that_was_opened() {
        for version in FhirVersion::ALL {
            let stored = map(version, 400);
            assert_eq!(stored, saved(version, &stored, |_page| {}), "{version}");
        }
    }

    #[test]
    fn a_change_of_one_row_changes_that_row_alone() {
        for version in FhirVersion::ALL {
            let stored = map(version, 5);
            let body = saved(version, &stored, |page| {
                page["groups"][0]["rows"][3]["comment"] = json!("for a small child");
            });
            let mut expected = stored;
            expected["group"][0]["element"][1]["target"][1]["comment"] = json!("for a small child");
            assert_eq!(expected, body, "{version}");
        }
    }

    #[test]
    fn a_removed_row_takes_its_own_rule_and_leaves_the_others() {
        for version in FhirVersion::ALL {
            let stored = map(version, 3);
            let body = saved(version, &stored, |page| {
                let rows = page["groups"][0]["rows"].as_array_mut().expect("rows");
                rows.remove(0);
            });
            let mut expected = stored;
            expected["group"][0]["element"][0]["target"]
                .as_array_mut()
                .expect("targets")
                .remove(0);
            assert_eq!(expected, body, "{version}");
        }
    }

    #[test]
    fn a_renamed_code_keeps_what_its_targets_carry() {
        for version in FhirVersion::ALL {
            let stored = map(version, 3);
            let body = saved(version, &stored, |page| {
                for row in [2, 3] {
                    page["groups"][0]["rows"][row]["code"] = json!("renamed");
                }
            });
            let mut expected = stored;
            expected["group"][0]["element"][1]["code"] = json!("renamed");
            assert_eq!(expected, body, "{version}");
        }
    }

    #[test]
    fn a_removed_group_leaves_the_unmapped_of_the_other_with_it() {
        for version in FhirVersion::ALL {
            let stored = map(version, 1);
            let body = saved(version, &stored, |page| {
                page["groups"].as_array_mut().expect("groups").remove(0);
            });
            assert_eq!(json!([stored["group"][1]]), body["group"], "{version}");
        }
    }

    #[test]
    fn a_row_names_the_rules_it_carries() {
        for version in FhirVersion::ALL {
            let form = MapForm::of(&opened(version, &map(version, 1)));
            let rows = &form.groups[0].rows;
            assert_eq!(
                vec!["dependsOn urn:age = adult"],
                rows[0].carried,
                "{version}"
            );
            assert_eq!(
                vec!["dependsOn urn:age = child", "product urn:age = dose"],
                rows[1].carried,
                "{version}"
            );
        }
    }
}
