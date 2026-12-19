// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The history list and one resource's history, as their props.
//!
//! The list is every revision the type-level `_history` of each stored
//! resource type answers (<https://hl7.org/fhir/R5/http.html#history>):
//! one row per entry, its interaction read off `entry.request.method`. One
//! resource's history is `crate::authoring::history` drawn: its versions
//! and the comparison of the chosen one with the current one.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::authoring::history::{Change, Comparison, Opened, Support};
use crate::fhir::write::{History, HistoryEntry};
use crate::fhir::{CODE_SYSTEM, CONCEPT_MAP, VALUE_SET};

/// The resource types the console writes, and so the ones with a history.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, laravel::Enum,
)]
pub(crate) enum ResourceType {
    /// `CodeSystem`.
    CodeSystem,
    /// `ValueSet`.
    ValueSet,
    /// `ConceptMap`.
    ConceptMap,
}

impl ResourceType {
    /// Every type, in the order the list reads them.
    pub(crate) const ALL: [Self; 3] = [Self::CodeSystem, Self::ValueSet, Self::ConceptMap];

    /// The type as the RESTful API spells it in a path.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::CodeSystem => CODE_SYSTEM,
            Self::ValueSet => VALUE_SET,
            Self::ConceptMap => CONCEPT_MAP,
        }
    }
}

/// The interaction that wrote a revision
/// (<https://hl7.org/fhir/R5/valueset-http-verb.html>).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Interaction {
    /// `POST`: the resource was created.
    Create,
    /// `PUT`: the resource was updated, a restore included.
    Update,
    /// `DELETE`: the resource was deleted.
    Delete,
}

impl Interaction {
    /// The interaction `method` names, `None` for a method no write uses.
    fn of(method: Option<&str>) -> Option<Self> {
        match method? {
            "POST" => Some(Self::Create),
            "PUT" | "PATCH" => Some(Self::Update),
            "DELETE" => Some(Self::Delete),
            _ => None,
        }
    }
}

/// The filters of the history list: `?type=&interaction=`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub(crate) struct Filters {
    /// The types a row may be of; none keeps every row.
    #[serde(rename = "type", deserialize_with = "crate::view::listing::comma_list")]
    pub(crate) resource_type: Vec<ResourceType>,
    /// The interactions a row may be; none keeps every row.
    #[serde(deserialize_with = "crate::view::listing::comma_list")]
    pub(crate) interaction: Vec<Interaction>,
}

/// One revision as the list shows it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RevisionRow {
    /// The row's key: the type, the id and the revision.
    pub(crate) key: String,
    /// The resource type.
    pub(crate) resource_type: ResourceType,
    /// The logical id.
    pub(crate) id: String,
    /// The name a reader reads: the title, else the name, else the id.
    pub(crate) name: String,
    /// The version the revision is.
    pub(crate) revision: Option<String>,
    /// The interaction that wrote it.
    pub(crate) interaction: Option<Interaction>,
    /// When the server wrote it.
    pub(crate) when: Option<String>,
}

impl RevisionRow {
    /// The rows of `history`, the type-level history of `resource_type`. A
    /// delete carries no resource, so its row is named by the other
    /// revisions of the same id.
    pub(crate) fn rows(resource_type: ResourceType, history: &History) -> Vec<Self> {
        let names: BTreeMap<String, String> = history
            .entry
            .iter()
            .filter_map(|entry| {
                let stamp = &entry.resource.as_ref()?.stamp;
                let label = [&stamp.title, &stamp.name, &stamp.url]
                    .into_iter()
                    .find_map(|text| text.as_deref().filter(|text| !text.trim().is_empty()))?;
                Some((stamp.id.clone()?, label.to_owned()))
            })
            .collect();
        history
            .entry
            .iter()
            .filter_map(|entry| {
                let id = id_of(resource_type, entry)?;
                let revision = revision_of(entry);
                Some(Self {
                    key: format!(
                        "{}/{id}/{}",
                        resource_type.name(),
                        revision.as_deref().unwrap_or_default()
                    ),
                    resource_type,
                    name: names.get(&id).cloned().unwrap_or_else(|| id.clone()),
                    interaction: Interaction::of(entry.method.as_deref()),
                    when: entry.last_modified.clone().or_else(|| {
                        entry
                            .resource
                            .as_ref()
                            .and_then(|stored| stored.stamp.last_updated.clone())
                    }),
                    revision,
                    id,
                })
            })
            .collect()
    }

    /// Whether the row passes `filters`.
    pub(crate) fn passes(&self, filters: &Filters) -> bool {
        (filters.resource_type.is_empty() || filters.resource_type.contains(&self.resource_type))
            && (filters.interaction.is_empty()
                || self
                    .interaction
                    .is_some_and(|interaction| filters.interaction.contains(&interaction)))
    }

    /// The order of two rows on the column `column`, `None` for a column
    /// that does not sort.
    pub(crate) fn order(column: &str, left: &Self, right: &Self) -> Option<Ordering> {
        Some(match column {
            "name" => left.name.to_lowercase().cmp(&right.name.to_lowercase()),
            "type" => left.resource_type.cmp(&right.resource_type),
            "interaction" => left.interaction.cmp(&right.interaction),
            "when" => left.when.cmp(&right.when),
            _ => return None,
        })
    }
}

/// The logical id an entry is a revision of: its resource's id, else the
/// id its `request.url` addresses (`ValueSet/[id]`).
fn id_of(resource_type: ResourceType, entry: &HistoryEntry) -> Option<String> {
    entry
        .resource
        .as_ref()
        .and_then(|stored| stored.stamp.id.clone())
        .or_else(|| {
            let mut segments = entry.url.as_deref()?.split(['/', '?']);
            segments.find(|segment| *segment == resource_type.name())?;
            segments.next().map(str::to_owned)
        })
        .filter(|id| !id.is_empty())
}

/// The version an entry is: its resource's `meta.versionId`, else its
/// `response.etag`.
fn revision_of(entry: &HistoryEntry) -> Option<String> {
    entry
        .resource
        .as_ref()
        .and_then(|stored| stored.stamp.version_id.clone())
        .or_else(|| {
            entry.etag.as_deref().map(|etag| {
                etag.trim()
                    .trim_start_matches("W/")
                    .trim_matches('"')
                    .to_owned()
            })
        })
        .filter(|revision| !revision.is_empty())
}

/// One resource's history as its page draws it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ResourceHistory {
    /// The resource type.
    pub(crate) resource_type: ResourceType,
    /// The logical id.
    pub(crate) id: String,
    /// The name a reader reads.
    pub(crate) name: String,
    /// What the root declares about this type's versions.
    pub(crate) support: Support,
    /// The version the resource is at now.
    pub(crate) current: String,
    /// Its versions, newest first.
    pub(crate) versions: Vec<VersionRow>,
    /// Whether the list stopped short of the first version.
    pub(crate) truncated: bool,
    /// The version compared with the current one.
    pub(crate) chosen: Option<String>,
    /// What the chosen version and the current one differ by.
    pub(crate) comparison: ComparisonView,
}

/// One version of the resource.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct VersionRow {
    /// The version identifier.
    pub(crate) id: String,
    /// When the server wrote it.
    pub(crate) when: Option<String>,
    /// The interaction that wrote it.
    pub(crate) interaction: Option<Interaction>,
}

/// What a comparison came to.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase", tag = "state")]
pub(crate) enum ComparisonView {
    /// No earlier version to compare.
    Unasked,
    /// One of the two versions carries no resource.
    Unread,
    /// The elements the two disagree about, empty where they agree.
    Differences {
        /// One row per element.
        rows: Vec<DifferenceRow>,
    },
}

/// One element two versions disagree about.
#[derive(Debug, Serialize)]
pub(crate) struct DifferenceRow {
    /// The element's path.
    pub(crate) path: String,
    /// `added`, `removed` or `changed`.
    pub(crate) change: &'static str,
    /// What the chosen version held.
    pub(crate) before: String,
    /// What the current version holds.
    pub(crate) after: String,
}

impl ResourceHistory {
    /// The page of `opened`, of the type `resource_type`, comparing the
    /// version `chosen` with the current one; with none chosen, the newest
    /// earlier version.
    pub(crate) fn of(resource_type: ResourceType, opened: &Opened, chosen: Option<&str>) -> Self {
        let current = opened.current_version_id();
        let chosen = chosen.map(str::to_owned).or_else(|| {
            opened
                .versions
                .iter()
                .map(|version| version.id.clone())
                .find(|id| *id != current)
        });
        let comparison = match chosen.as_deref() {
            None => ComparisonView::Unasked,
            Some(at) => match Comparison::of(
                opened.resource_at(at),
                opened.current.as_ref().map(|stored| &stored.document),
            ) {
                Comparison::Unasked => ComparisonView::Unasked,
                Comparison::Unread => ComparisonView::Unread,
                Comparison::Differences(found) => ComparisonView::Differences {
                    rows: found
                        .into_iter()
                        .map(|row| DifferenceRow {
                            path: row.path,
                            change: match row.change {
                                Change::Added => "added",
                                Change::Removed => "removed",
                                Change::Changed => "changed",
                            },
                            before: row.before,
                            after: row.after,
                        })
                        .collect(),
                },
            },
        };
        let stamp = opened.current.as_ref().map(|stored| &stored.stamp);
        let name = stamp
            .and_then(|stamp| {
                [&stamp.title, &stamp.name, &stamp.url]
                    .into_iter()
                    .find_map(|text| text.as_deref().filter(|text| !text.trim().is_empty()))
            })
            .unwrap_or(&opened.subject.id)
            .to_owned();
        Self {
            resource_type,
            id: opened.subject.id.clone(),
            name,
            support: opened.support,
            versions: opened
                .versions
                .iter()
                .map(|version| VersionRow {
                    id: version.id.clone(),
                    when: version.last_updated.clone(),
                    interaction: Interaction::of(version.method.as_deref()),
                })
                .collect(),
            truncated: opened.truncated,
            current,
            chosen,
            comparison,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Filters, Interaction, ResourceType, RevisionRow};
    use crate::fhir::write::{History, HistoryEntry, Stamp, Stored};

    fn written(id: &str, version: &str, title: &str, method: &str) -> HistoryEntry {
        HistoryEntry {
            resource: Some(Stored {
                stamp: Stamp {
                    id: Some(id.to_owned()),
                    version_id: Some(version.to_owned()),
                    title: Some(title.to_owned()),
                    ..Stamp::default()
                },
                ..Stored::default()
            }),
            method: Some(method.to_owned()),
            last_modified: Some(format!("2026-12-0{version}T10:00:00Z")),
            ..HistoryEntry::default()
        }
    }

    #[test]
    fn a_delete_is_named_by_the_other_revisions_of_its_id() {
        let history = History {
            entry: vec![
                HistoryEntry {
                    method: Some(String::from("DELETE")),
                    url: Some(String::from("ValueSet/a")),
                    etag: Some(String::from("W/\"3\"")),
                    ..HistoryEntry::default()
                },
                written("a", "2", "Alpha", "PUT"),
                written("a", "1", "Alpha", "POST"),
            ],
        };
        let rows = RevisionRow::rows(ResourceType::ValueSet, &history);
        assert_eq!(3, rows.len());
        assert_eq!("Alpha", rows[0].name);
        assert_eq!(Some(String::from("3")), rows[0].revision);
        assert_eq!(Some(Interaction::Delete), rows[0].interaction);
        assert_eq!(Some(Interaction::Create), rows[2].interaction);
    }

    #[test]
    fn the_filters_keep_the_picked_types_and_interactions() {
        let history = History {
            entry: vec![
                written("a", "2", "Alpha", "PUT"),
                written("a", "1", "Alpha", "POST"),
            ],
        };
        let rows = RevisionRow::rows(ResourceType::CodeSystem, &history);
        let created = Filters {
            interaction: vec![Interaction::Create],
            ..Filters::default()
        };
        assert_eq!(1, rows.iter().filter(|row| row.passes(&created)).count());
        let maps = Filters {
            resource_type: vec![ResourceType::ConceptMap],
            ..Filters::default()
        };
        assert_eq!(0, rows.iter().filter(|row| row.passes(&maps)).count());
    }
}
