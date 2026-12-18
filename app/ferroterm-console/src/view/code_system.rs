// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The code systems list and a code system's page, as their props.
//!
//! Every row and fact is the root's `TerminologyCapabilities` and its
//! published `CodeSystem` rendered, so a system the server has never served
//! draws with no change here
//! (<https://hl7.org/fhir/R5/terminologycapabilities.html>,
//! <https://hl7.org/fhir/R5/codesystem.html>).

use std::cmp::Ordering;

use serde::{Deserialize, Serialize};

use crate::fhir::code_system::{DeclaredProperty, PublishedCodeSystem};
use crate::fhir::named::Listed;
use crate::fhir::terminology::{SystemCard, VersionRow};

/// Where a code system comes from, which says whether it can be edited.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Source {
    /// Served from an index built offline from a release.
    Index,
    /// Written through the FHIR API and kept in the server's store: it can be
    /// edited and has a history.
    Stored,
    /// Read from a resource directory, or carried by the server, at start.
    Loaded,
}

impl Source {
    /// Where the code system `card` comes from: an index when a served
    /// version names the artifact it was read from, stored when the server
    /// holds a version of a `CodeSystem` of its canonical written through the
    /// API, and loaded otherwise.
    fn of(card: &SystemCard, stored: bool) -> Self {
        if card
            .versions
            .iter()
            .any(|version| version.artifact.is_some())
        {
            Self::Index
        } else if stored {
            Self::Stored
        } else {
            Self::Loaded
        }
    }
}

/// The filters of the code systems list: `?source=index,stored`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub(crate) struct Filters {
    /// The sources a row may come from; none keeps every row.
    #[serde(deserialize_with = "crate::view::listing::comma_list")]
    pub(crate) source: Vec<Source>,
}

/// One code system as the list shows it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CodeSystemRow {
    /// The system canonical, the row's key and its link.
    pub(crate) url: String,
    /// The name a reader reads: the published title or name, else the
    /// canonical.
    pub(crate) name: String,
    /// How many versions the root serves.
    pub(crate) versions: usize,
    /// The version an unversioned request resolves to.
    pub(crate) default_version: Option<String>,
    /// The declared content mode, which R4 and R4B do not declare.
    pub(crate) content: Option<String>,
    /// Where it comes from.
    pub(crate) source: Source,
    /// When the server last changed the published resource.
    pub(crate) updated: Option<String>,
}

impl CodeSystemRow {
    /// The rows of `cards`, named from the published `listed`.
    pub(crate) fn rows(cards: Vec<SystemCard>, listed: &[Listed]) -> Vec<Self> {
        cards
            .into_iter()
            .map(|card| {
                let published = listed.iter().find(|resource| resource.url == card.url);
                Self {
                    name: published.map_or_else(|| card.url.clone(), |found| found.label.clone()),
                    versions: card.versions.len(),
                    default_version: default_of(&card).and_then(|version| version.code.clone()),
                    content: card.content.clone(),
                    source: Source::of(
                        &card,
                        published.is_some_and(|found| found.stored.is_some()),
                    ),
                    updated: published.and_then(|found| found.updated.clone()),
                    url: card.url,
                }
            })
            .collect()
    }

    /// Whether the row passes `filters`.
    pub(crate) fn passes(&self, filters: &Filters) -> bool {
        filters.source.is_empty() || filters.source.contains(&self.source)
    }

    /// The order of two rows on the column `column`, `None` for a column
    /// that does not sort.
    pub(crate) fn order(column: &str, left: &Self, right: &Self) -> Option<Ordering> {
        Some(match column {
            "name" => left.name.to_lowercase().cmp(&right.name.to_lowercase()),
            "url" => left.url.cmp(&right.url),
            "versions" => left.versions.cmp(&right.versions),
            "content" => left.content.cmp(&right.content),
            "source" => left.source.cmp(&right.source),
            "updated" => left.updated.cmp(&right.updated),
            _ => return None,
        })
    }
}

/// The version an unversioned request resolves to, else the first served.
fn default_of(card: &SystemCard) -> Option<&VersionRow> {
    card.versions
        .iter()
        .find(|version| version.is_default)
        .or_else(|| card.versions.first())
}

/// A code system's page.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CodeSystemPage {
    /// The system canonical.
    pub(crate) url: String,
    /// The name a reader reads.
    pub(crate) name: String,
    /// The published description.
    pub(crate) description: Option<String>,
    /// Where it comes from.
    pub(crate) source: Source,
    /// What the published resource states of the system.
    pub(crate) details: Details,
    /// The served versions, in the order the root declared them.
    pub(crate) editions: Vec<Edition>,
    /// The properties the system declares for its concepts.
    pub(crate) properties: Vec<Property>,
    /// The published resource as the server sent it, indented; none when
    /// the root publishes no `CodeSystem` of this canonical.
    pub(crate) json: Option<String>,
}

/// What the published `CodeSystem` states, each absent when it states
/// nothing.
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Details {
    /// `CodeSystem.version`.
    pub(crate) version: Option<String>,
    /// `CodeSystem.status`.
    pub(crate) status: Option<String>,
    /// `CodeSystem.publisher`.
    pub(crate) publisher: Option<String>,
    /// `CodeSystem.date`.
    pub(crate) date: Option<String>,
    /// `CodeSystem.content`, else the root's declaration of it.
    pub(crate) content: Option<String>,
    /// `CodeSystem.hierarchyMeaning`.
    pub(crate) hierarchy_meaning: Option<String>,
    /// `CodeSystem.caseSensitive`.
    pub(crate) case_sensitive: Option<bool>,
    /// `CodeSystem.compositional`.
    pub(crate) compositional: Option<bool>,
    /// `CodeSystem.versionNeeded`.
    pub(crate) version_needed: Option<bool>,
    /// `CodeSystem.experimental`.
    pub(crate) experimental: Option<bool>,
    /// `CodeSystem.supplements`.
    pub(crate) supplements: Option<String>,
    /// `CodeSystem.count`.
    pub(crate) count: Option<u32>,
}

/// One served version of the system.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Edition {
    /// The version identifier.
    pub(crate) code: Option<String>,
    /// Whether an unversioned request resolves to it.
    pub(crate) is_default: bool,
    /// The index it was read from, when the server read one.
    pub(crate) artifact: Option<String>,
    /// The release the offline build recorded for that index.
    pub(crate) release: Option<String>,
    /// The designation languages it holds.
    pub(crate) languages: Vec<String>,
    /// The `$expand` filters it takes, each with its operators.
    pub(crate) filters: Vec<Filter>,
    /// The properties `$lookup` answers for it.
    pub(crate) properties: Vec<String>,
}

/// One `$expand` filter and its operators.
#[derive(Debug, Serialize)]
pub(crate) struct Filter {
    /// The filter property.
    pub(crate) code: String,
    /// The operators it takes.
    pub(crate) operators: Vec<String>,
}

/// One declared property.
#[derive(Debug, Serialize)]
pub(crate) struct Property {
    /// How a concept names it.
    pub(crate) code: Option<String>,
    /// The type of its values.
    #[serde(rename = "type")]
    pub(crate) kind: Option<String>,
    /// What it means.
    pub(crate) description: Option<String>,
    /// The property it stands for.
    pub(crate) uri: Option<String>,
}

impl CodeSystemPage {
    /// The page of the declared `card`, with the root's `published`
    /// `CodeSystem` and its indented `json` when it publishes one.
    pub(crate) fn of(
        card: SystemCard,
        published: Option<&PublishedCodeSystem>,
        json: Option<String>,
    ) -> Self {
        let stored = published.is_some_and(|found| found.stored().is_some());
        let source = Source::of(&card, stored);
        let details = published.map_or_else(Details::default, Details::of);
        Self {
            name: published
                .and_then(|found| found.title().or_else(|| found.name()))
                .map_or_else(|| card.url.clone(), str::to_owned),
            description: published
                .and_then(PublishedCodeSystem::description)
                .map(str::to_owned),
            source,
            details: Details {
                content: details.content.clone().or_else(|| card.content.clone()),
                ..details
            },
            editions: card.versions.iter().map(Edition::of).collect(),
            properties: published.map_or_else(Vec::new, |found| {
                found.properties().iter().map(Property::of).collect()
            }),
            json,
            url: card.url,
        }
    }
}

impl Details {
    /// What `published` states.
    fn of(published: &PublishedCodeSystem) -> Self {
        let text = |value: Option<&str>| value.map(str::to_owned);
        Self {
            version: text(published.version()),
            status: text(published.status()),
            publisher: text(published.publisher()),
            date: text(published.date()),
            content: text(published.content()),
            hierarchy_meaning: text(published.hierarchy_meaning()),
            case_sensitive: published.case_sensitive(),
            compositional: published.compositional(),
            version_needed: published.version_needed(),
            experimental: published.experimental(),
            supplements: text(published.supplements()),
            count: published.count(),
        }
    }
}

impl Edition {
    /// The edition `row` declares.
    fn of(row: &VersionRow) -> Self {
        Self {
            code: row.code.clone(),
            is_default: row.is_default,
            artifact: row
                .artifact
                .as_ref()
                .and_then(|artifact| artifact.name.clone()),
            release: row
                .artifact
                .as_ref()
                .and_then(|artifact| artifact.release.clone()),
            languages: row.languages.clone(),
            filters: row
                .filters
                .iter()
                .map(|filter| Filter {
                    code: filter.code.clone(),
                    operators: filter.operators.clone(),
                })
                .collect(),
            properties: row.properties.clone(),
        }
    }
}

impl Property {
    /// The property `declared` states.
    fn of(declared: &DeclaredProperty) -> Self {
        Self {
            code: declared.code.clone(),
            kind: declared.kind.clone(),
            description: declared.description.clone(),
            uri: declared.uri.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::fhir::named::Listed;
    use crate::fhir::terminology::{Artifact, SystemCard, VersionRow};

    use super::{CodeSystemRow, Filters, Source};

    fn card(url: &str, artifact: bool) -> SystemCard {
        SystemCard {
            url: url.to_owned(),
            versions: vec![VersionRow {
                code: Some(String::from("1")),
                is_default: true,
                artifact: artifact.then(Artifact::default),
                ..VersionRow::default()
            }],
            ..SystemCard::default()
        }
    }

    fn listed(url: &str, label: &str, stored: Option<&str>) -> Listed {
        Listed {
            url: url.to_owned(),
            label: label.to_owned(),
            stored: stored.map(str::to_owned),
            ..Listed::default()
        }
    }

    #[test]
    fn a_row_names_its_source_from_the_index_and_the_store() {
        let rows = CodeSystemRow::rows(
            vec![
                card("https://example.org/a", true),
                card("https://example.org/b", false),
                card("https://example.org/c", false),
            ],
            &[
                listed("https://example.org/b", "Bravo", Some("3")),
                listed("https://example.org/c", "Charlie", None),
            ],
        );
        let sources: Vec<Source> = rows.iter().map(|row| row.source).collect();
        assert_eq!(vec![Source::Index, Source::Stored, Source::Loaded], sources);
        assert_eq!(
            "https://example.org/a", rows[0].name,
            "an unpublished system is named by its canonical"
        );
        assert_eq!("Bravo", rows[1].name);
        assert_eq!(Some(String::from("1")), rows[0].default_version);
    }

    #[test]
    fn the_source_filter_keeps_the_rows_of_the_sources_picked() {
        let rows = CodeSystemRow::rows(
            vec![
                card("https://example.org/a", true),
                card("https://example.org/b", false),
            ],
            &[],
        );
        let indexed = Filters {
            source: vec![Source::Index],
        };
        assert_eq!(
            vec!["https://example.org/a"],
            rows.iter()
                .filter(|row| row.passes(&indexed))
                .map(|row| row.url.as_str())
                .collect::<Vec<_>>()
        );
        assert!(rows.iter().all(|row| row.passes(&Filters::default())));
    }

    #[test]
    #[expect(
        clippy::disallowed_types,
        reason = "the filter reads a query value, written here as JSON"
    )]
    fn the_source_filter_reads_a_comma_list_and_refuses_an_unknown_source() {
        let read: Filters =
            serde_json::from_value(serde_json::json!({ "source": "index,stored" })).expect("reads");
        assert_eq!(vec![Source::Index, Source::Stored], read.source);
        assert!(
            serde_json::from_value::<Filters>(serde_json::json!({ "source": "index,ward" }))
                .is_err()
        );
    }
}
