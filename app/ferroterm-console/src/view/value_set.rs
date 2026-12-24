// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The value sets list and a value set's page, as their props.
//!
//! Every row is a published `ValueSet` as the narrowed search names it, and
//! a value set's page is the resource the read answers with its `compose`
//! drawn clause by clause and its expansion read by `$expand`
//! (<https://hl7.org/fhir/R5/valueset.html>,
//! <https://hl7.org/fhir/R5/valueset-operation-expand.html>).

use std::cmp::Ordering;
use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::fhir::expansion::Expansion;
use crate::fhir::named::Listed;
use crate::fhir::value_set::{ClauseRow, PublishedValueSet};
use crate::view::code_system::Source;
use crate::view::concept::{SystemChoice, name_of};
use crate::view::listing::{Ask, Window};

/// The `PublicationStatus` codes a value set states
/// (<https://hl7.org/fhir/R5/valueset-publication-status.html>).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Status {
    /// Not ready for use.
    Draft,
    /// Ready for use.
    Active,
    /// Withdrawn.
    Retired,
    /// Not known.
    Unknown,
}

impl Status {
    /// The status `code` names, `None` for a code outside the set.
    pub(crate) fn of(code: &str) -> Option<Self> {
        Some(match code {
            "draft" => Self::Draft,
            "active" => Self::Active,
            "retired" => Self::Retired,
            "unknown" => Self::Unknown,
            _ => return None,
        })
    }
}

/// The filters of the value sets and concept maps lists:
/// `?status=&source=&publisher=`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub(crate) struct Filters {
    /// The statuses a row may have; none keeps every row.
    #[serde(deserialize_with = "crate::view::listing::comma_list")]
    pub(crate) status: Vec<Status>,
    /// Where a row may come from; none keeps every row.
    #[serde(deserialize_with = "crate::view::listing::comma_list")]
    pub(crate) source: Vec<Source>,
    /// The publishers a row may name; none keeps every row.
    #[serde(deserialize_with = "crate::view::listing::comma_list")]
    pub(crate) publisher: Vec<String>,
}

/// One published value set or concept map as its list shows it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ListRow {
    /// The logical id, the row's key and its link.
    pub(crate) id: String,
    /// The canonical.
    pub(crate) url: String,
    /// The name a reader reads.
    pub(crate) name: String,
    /// The business version.
    pub(crate) version: Option<String>,
    /// The publication status, when it is one of the four codes.
    pub(crate) status: Option<Status>,
    /// Who published it.
    pub(crate) publisher: Option<String>,
    /// Stored through the API, which can be edited, or loaded with the
    /// deployment.
    pub(crate) source: Source,
    /// When the server last wrote it.
    pub(crate) updated: Option<String>,
}

impl ListRow {
    /// The rows of the published `listed`, each with an id the read
    /// addresses.
    pub(crate) fn rows(listed: Vec<Listed>) -> Vec<Self> {
        listed
            .into_iter()
            .filter(|resource| !resource.id.is_empty())
            .map(|resource| Self {
                status: resource.status.as_deref().and_then(Status::of),
                source: if resource.stored.is_some() {
                    Source::Stored
                } else {
                    Source::Loaded
                },
                id: resource.id,
                url: resource.url,
                name: resource.label,
                version: resource.version,
                publisher: resource.publisher,
                updated: resource.updated,
            })
            .collect()
    }

    /// Every publisher `rows` name, once each, in order.
    pub(crate) fn publishers(rows: &[Self]) -> Vec<String> {
        rows.iter()
            .filter_map(|row| row.publisher.clone())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect()
    }

    /// Whether the row passes `filters` and every word of the search `ask`
    /// is in its name, canonical or id.
    pub(crate) fn kept(&self, filters: &Filters, ask: &Ask) -> bool {
        self.passes(filters)
            && ask.matches(&[self.name.as_str(), self.url.as_str(), self.id.as_str()])
    }

    /// Whether the row passes `filters`.
    pub(crate) fn passes(&self, filters: &Filters) -> bool {
        (filters.status.is_empty()
            || self
                .status
                .is_some_and(|status| filters.status.contains(&status)))
            && (filters.source.is_empty() || filters.source.contains(&self.source))
            && (filters.publisher.is_empty()
                || self
                    .publisher
                    .as_ref()
                    .is_some_and(|publisher| filters.publisher.contains(publisher)))
    }

    /// The order of two rows on the column `column`, `None` for a column
    /// that does not sort.
    pub(crate) fn order(column: &str, left: &Self, right: &Self) -> Option<Ordering> {
        Some(match column {
            "name" => left.name.to_lowercase().cmp(&right.name.to_lowercase()),
            "version" => left.version.cmp(&right.version),
            "status" => left.status.cmp(&right.status),
            "publisher" => left.publisher.cmp(&right.publisher),
            "source" => left.source.cmp(&right.source),
            "updated" => left.updated.cmp(&right.updated),
            _ => return None,
        })
    }
}

/// A value set's page.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ValueSetPage {
    /// The logical id.
    pub(crate) id: String,
    /// The canonical.
    pub(crate) url: Option<String>,
    /// The name a reader reads: the title, else the name, else the id.
    pub(crate) name: String,
    /// The business version.
    pub(crate) version: Option<String>,
    /// The publication status, as the resource states it.
    pub(crate) status: Option<String>,
    /// Who published it.
    pub(crate) publisher: Option<String>,
    /// The description.
    pub(crate) description: Option<String>,
    /// Whether inactive codes are in the selection, when it says.
    pub(crate) inactive: Option<bool>,
    /// Stored through the API, which can be edited, or loaded.
    pub(crate) source: Source,
    /// The version the server holds of a stored value set.
    pub(crate) version_id: Option<String>,
    /// The clauses of its definition, includes before excludes.
    pub(crate) clauses: Vec<ClauseView>,
    /// The resource as the server sent it, indented.
    pub(crate) json: String,
}

/// One clause of a definition.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ClauseView {
    /// Whether it draws codes in or takes them back out.
    pub(crate) included: bool,
    /// The code system it is over.
    pub(crate) system: Option<String>,
    /// The name of that code system, else its canonical.
    pub(crate) system_name: Option<String>,
    /// The code system version it is pinned to.
    pub(crate) version: Option<String>,
    /// The value sets it draws in whole.
    pub(crate) value_sets: Vec<String>,
    /// The codes it names.
    pub(crate) concepts: Vec<ClauseConcept>,
    /// The filters it selects with.
    pub(crate) filters: Vec<ClauseFilter>,
}

/// One code a clause names.
#[derive(Debug, Serialize)]
pub(crate) struct ClauseConcept {
    /// The code.
    pub(crate) code: String,
    /// The display the clause gives it.
    pub(crate) display: Option<String>,
}

/// One filter of a clause.
#[derive(Debug, Serialize)]
pub(crate) struct ClauseFilter {
    /// `filter.property`.
    pub(crate) property: String,
    /// `filter.op`.
    pub(crate) op: String,
    /// `filter.value`.
    pub(crate) value: String,
}

impl ClauseView {
    /// The clause `row`, its system named from `choices`.
    fn of(row: ClauseRow, choices: &[SystemChoice]) -> Self {
        Self {
            included: row.included,
            system_name: row.system.as_deref().map(|system| name_of(choices, system)),
            system: row.system,
            version: row.version,
            value_sets: row.value_sets,
            concepts: row
                .concepts
                .into_iter()
                .map(|(code, display)| ClauseConcept { code, display })
                .collect(),
            filters: row
                .filter_parts
                .into_iter()
                .map(|(property, op, value)| ClauseFilter {
                    property,
                    op,
                    value,
                })
                .collect(),
        }
    }
}

impl ValueSetPage {
    /// The page of `published`, read by `id`, whose answer was `json`; the
    /// systems its clauses name are named from `choices`.
    pub(crate) fn of(
        id: &str,
        published: &PublishedValueSet,
        json: String,
        choices: &[SystemChoice],
    ) -> Self {
        Self {
            id: id.to_owned(),
            url: published.url().map(str::to_owned),
            name: published.label().unwrap_or(id).to_owned(),
            version: published.version().map(str::to_owned),
            status: published.status().map(str::to_owned),
            publisher: published.publisher().map(str::to_owned),
            description: published.description().map(str::to_owned),
            inactive: published.inactive(),
            source: if published.stored().is_some() {
                Source::Stored
            } else {
                Source::Loaded
            },
            version_id: published.stored().map(str::to_owned),
            clauses: published
                .clauses()
                .into_iter()
                .map(|row| ClauseView::of(row, choices))
                .collect(),
            json,
        }
    }
}

/// The expansion of a value set, one page of it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ExpansionView {
    /// The concepts of the page, with the whole count.
    pub(crate) rows: Window<ExpansionRow>,
    /// The code system versions the server says it expanded against, from
    /// the `used-codesystem` parameters it echoed.
    pub(crate) against: Vec<String>,
    /// Whether the server says the expansion leaves codes out.
    pub(crate) unclosed: bool,
}

/// One concept of an expansion.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ExpansionRow {
    /// The row's key: the system and the code.
    pub(crate) key: String,
    /// The code system.
    pub(crate) system: String,
    /// Its name, else its canonical.
    pub(crate) system_name: String,
    /// The code.
    pub(crate) code: String,
    /// The display the server sent.
    pub(crate) display: Option<String>,
    /// Whether the concept is inactive.
    pub(crate) inactive: bool,
    /// Whether the concept groups others and is no code to select.
    pub(crate) r#abstract: bool,
}

/// The `$expand` output parameter naming each code system version used
/// (<https://hl7.org/fhir/R5/valueset-operation-expand.html>).
const USED_CODE_SYSTEM: &str = "used-codesystem";

impl ExpansionView {
    /// The page of `expansion` that `ask` asked for, its systems named from
    /// `choices`. A server that states no total counts the rows up to this page.
    pub(crate) fn of(expansion: Expansion, choices: &[SystemChoice], ask: &Ask) -> Self {
        let total = expansion.total.map_or_else(
            || {
                ask.offset()
                    .saturating_add(usize::try_from(expansion.listed()).unwrap_or(usize::MAX))
            },
            |total| usize::try_from(total).unwrap_or(usize::MAX),
        );
        Self {
            against: expansion
                .parameters
                .iter()
                .filter(|parameter| parameter.name == USED_CODE_SYSTEM)
                .map(|parameter| {
                    let (system, version) = parameter
                        .value
                        .split_once('|')
                        .unwrap_or((parameter.value.as_str(), ""));
                    let name = name_of(choices, system);
                    if version.is_empty() {
                        name
                    } else {
                        format!("{name} {version}")
                    }
                })
                .collect(),
            unclosed: expansion.unclosed.is_some(),
            rows: Window::paged(
                expansion
                    .concepts
                    .into_iter()
                    .map(|row| ExpansionRow {
                        key: format!("{}|{}", row.system, row.code),
                        system_name: name_of(choices, &row.system),
                        system: row.system,
                        code: row.code,
                        display: row.display,
                        inactive: row.inactive,
                        r#abstract: row.abstract_concept,
                    })
                    .collect(),
                ask,
                total,
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Filters, ListRow, Source, Status};
    use crate::fhir::named::Listed;

    fn listed(id: &str, label: &str, status: &str, stored: bool) -> Listed {
        Listed {
            id: id.to_owned(),
            url: format!("https://example.org/fhir/ValueSet/{id}"),
            label: label.to_owned(),
            status: Some(status.to_owned()),
            stored: stored.then(|| String::from("1")),
            publisher: Some(String::from("Example Publisher")),
            ..Listed::default()
        }
    }

    #[test]
    fn a_row_is_stored_when_the_server_holds_a_version_of_it() {
        let rows = ListRow::rows(vec![
            listed("a", "Alpha", "active", true),
            listed("b", "Beta", "draft", false),
        ]);
        assert_eq!(Source::Stored, rows[0].source);
        assert_eq!(Source::Loaded, rows[1].source);
        assert_eq!(Some(Status::Draft), rows[1].status);
    }

    #[test]
    fn a_resource_with_no_id_is_not_a_row_the_read_can_address() {
        let rows = ListRow::rows(vec![listed("", "Nameless", "active", false)]);
        assert!(rows.is_empty());
    }

    #[test]
    fn the_filters_keep_the_rows_of_every_picked_value() {
        let rows = ListRow::rows(vec![
            listed("a", "Alpha", "active", true),
            listed("b", "Beta", "draft", false),
        ]);
        let draft = Filters {
            status: vec![Status::Draft],
            ..Filters::default()
        };
        let kept: Vec<_> = rows.iter().filter(|row| row.passes(&draft)).collect();
        assert_eq!(1, kept.len());
        assert_eq!("b", kept[0].id);
        let elsewhere = Filters {
            publisher: vec![String::from("Someone else")],
            ..Filters::default()
        };
        assert!(rows.iter().all(|row| !row.passes(&elsewhere)));
        assert_eq!(
            vec![String::from("Example Publisher")],
            ListRow::publishers(&rows)
        );
    }
}
