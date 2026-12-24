// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The concept maps list and a concept map's page, as their props: its
//! mappings, its graph and its JSON.
//!
//! Every row is a published `ConceptMap` as the search answers it, and a
//! concept map's page is the resource the read answers, its groups drawn
//! mapping by mapping (<https://hl7.org/fhir/R5/conceptmap.html>). The graph
//! is the same mappings as nodes and edges, sent with the page, so the
//! browser lays it out and never reads the server a second time.

use std::cmp::Ordering;
use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::fhir::concept_map::{MappingRow, PublishedConceptMap, Unmapped};
use crate::fhir::translate::NamedValue;
use crate::view::code_system::Source;
use crate::view::concept::{SystemChoice, name_of};
use crate::view::listing::{Ask, Window};
use crate::view::value_set::{ListRow, Status};

/// How many source codes the graph draws at once.
const GRAPH_CODES: usize = 24;

/// Stored through the API, which can be edited, or loaded with the
/// deployment.
fn origin(map: &PublishedConceptMap) -> Source {
    if map.stored().is_some() {
        Source::Stored
    } else {
        Source::Loaded
    }
}

/// The names of the code systems one side of `map`'s groups names, once
/// each, in the order the groups name them.
fn systems_of(map: &PublishedConceptMap, choices: &[SystemChoice], source: bool) -> Vec<String> {
    let mut seen = BTreeSet::new();
    map.groups()
        .into_iter()
        .filter_map(|group| if source { group.source } else { group.target })
        .filter(|system| seen.insert(system.clone()))
        .map(|system| name_of(choices, &system))
        .collect()
}

/// One concept map as the list shows it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ConceptMapRow {
    /// What every published canonical resource's row shows.
    #[serde(flatten)]
    pub(crate) head: ListRow,
    /// The code systems it maps from.
    pub(crate) from: Vec<String>,
    /// The code systems it maps to.
    pub(crate) to: Vec<String>,
    /// How many mappings it holds, a source code left unmapped among them.
    pub(crate) mappings: usize,
}

impl ConceptMapRow {
    /// The rows of the published `maps`, each with an id the read addresses.
    pub(crate) fn rows(maps: &[&PublishedConceptMap], choices: &[SystemChoice]) -> Vec<Self> {
        let mut rows: Vec<Self> = maps
            .iter()
            .filter_map(|map| {
                let id = map.id()?.to_owned();
                let url = map.url().unwrap_or_default().to_owned();
                Some(Self {
                    head: ListRow {
                        name: map.label().map_or_else(|| url.clone(), str::to_owned),
                        version: map.version().map(str::to_owned),
                        status: map.status().and_then(Status::of),
                        publisher: map.publisher().map(str::to_owned),
                        source: origin(map),
                        updated: map.updated().map(str::to_owned),
                        id,
                        url,
                    },
                    from: systems_of(map, choices, true),
                    to: systems_of(map, choices, false),
                    mappings: map.mappings().len(),
                })
            })
            .collect();
        rows.sort_by(|left, right| {
            left.head
                .name
                .to_lowercase()
                .cmp(&right.head.name.to_lowercase())
                .then_with(|| left.head.id.cmp(&right.head.id))
        });
        rows
    }

    /// The order of two rows on the column `column`, `None` for a column
    /// that does not sort.
    pub(crate) fn order(column: &str, left: &Self, right: &Self) -> Option<Ordering> {
        if column == "mappings" {
            Some(left.mappings.cmp(&right.mappings))
        } else {
            ListRow::order(column, &left.head, &right.head)
        }
    }
}

/// One group of a map: the two code systems it maps between.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GroupView {
    /// The code system it maps from.
    pub(crate) source: Option<String>,
    /// That code system's name, else its canonical.
    pub(crate) source_name: Option<String>,
    /// The code system it maps to.
    pub(crate) target: Option<String>,
    /// That code system's name, else its canonical.
    pub(crate) target_name: Option<String>,
    /// How many source codes it maps.
    pub(crate) elements: u32,
    /// What it does with a source code it does not name.
    pub(crate) unmapped: Option<Unmapped>,
}

/// A concept map's page.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ConceptMapPage {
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
    /// Stored through the API, which can be edited, or loaded.
    pub(crate) source: Source,
    /// The version the server holds of a stored concept map.
    pub(crate) version_id: Option<String>,
    /// The value set its source codes are drawn from.
    pub(crate) source_scope: Option<String>,
    /// The value set its target codes are drawn from.
    pub(crate) target_scope: Option<String>,
    /// Its groups, in the order it declares them.
    pub(crate) groups: Vec<GroupView>,
    /// How many mappings it holds.
    pub(crate) mappings: usize,
    /// How many source codes it says map to nothing.
    pub(crate) unmapped: usize,
    /// When the server last wrote it.
    pub(crate) updated: Option<String>,
    /// The code system translate starts from: the one source system its
    /// groups share, when they share one.
    pub(crate) translate_system: Option<String>,
    /// The resource as the server sent it, indented.
    pub(crate) json: String,
}

impl ConceptMapPage {
    /// The page of `map`, read as `id`, whose JSON is `json`.
    pub(crate) fn of(
        id: &str,
        map: &PublishedConceptMap,
        json: String,
        choices: &[SystemChoice],
    ) -> Self {
        let named = |system: Option<&String>| system.map(|system| name_of(choices, system));
        let mappings = map.mappings();
        Self {
            id: id.to_owned(),
            url: map.url().map(str::to_owned),
            name: map.label().or_else(|| map.url()).unwrap_or(id).to_owned(),
            version: map.version().map(str::to_owned),
            status: map.status().map(str::to_owned),
            publisher: map.publisher().map(str::to_owned),
            description: map.description().map(str::to_owned),
            source: origin(map),
            version_id: map.stored().map(str::to_owned),
            source_scope: map.source_scope().map(str::to_owned),
            target_scope: map.target_scope().map(str::to_owned),
            groups: map
                .groups()
                .into_iter()
                .map(|group| GroupView {
                    source_name: named(group.source.as_ref()),
                    target_name: named(group.target.as_ref()),
                    source: group.source,
                    target: group.target,
                    elements: group.elements,
                    unmapped: group.unmapped,
                })
                .collect(),
            unmapped: mappings
                .iter()
                .filter(|row| row.target_code.is_none())
                .count(),
            mappings: mappings.len(),
            updated: map.updated().map(str::to_owned),
            translate_system: map.only_source_system(),
            json,
        }
    }
}

/// The relationships the mappings tab may be narrowed to: `?relationship=`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub(crate) struct MappingFilters {
    /// The relationship codes a row may carry; none keeps every row.
    #[serde(deserialize_with = "crate::view::listing::comma_list")]
    pub(crate) relationship: Vec<String>,
}

/// One mapping as the mappings tab lists it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MappingView {
    /// The row's key: its place in the map.
    pub(crate) key: usize,
    /// The code system of the source code.
    pub(crate) source_system: Option<String>,
    /// The source code.
    pub(crate) source_code: String,
    /// The source code's display, when the map wrote one.
    pub(crate) source_display: Option<String>,
    /// How the two relate.
    pub(crate) relationship: Option<String>,
    /// The code system of the target code.
    pub(crate) target_system: Option<String>,
    /// That code system's name, else its canonical.
    pub(crate) target_name: Option<String>,
    /// The target code, absent for a code that maps to nothing.
    pub(crate) target_code: Option<String>,
    /// The target code's display, when the map wrote one.
    pub(crate) target_display: Option<String>,
    /// The publisher's comment.
    pub(crate) comment: Option<String>,
    /// The values the mapping holds under.
    pub(crate) depends_on: Vec<NamedValue>,
    /// The values the mapping also produces.
    pub(crate) products: Vec<NamedValue>,
}

/// The mappings tab: one page of the mappings and the relationships the
/// map uses, for its filter.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MappingsView {
    /// The page of mappings the reader asked for.
    pub(crate) rows: Window<MappingView>,
    /// Every relationship code the map uses, once each, in order.
    pub(crate) relationships: Vec<String>,
}

/// Whether `row` holds the words of `ask` in its source code or display.
fn found(row: &MappingRow, ask: &Ask) -> bool {
    ask.matches(&[
        row.source_code.as_str(),
        row.source_display.as_deref().unwrap_or_default(),
    ])
}

impl MappingsView {
    /// The page `ask` names of `map`'s mappings, narrowed by `filters`.
    pub(crate) fn of(
        map: &PublishedConceptMap,
        ask: &Ask,
        filters: &MappingFilters,
        choices: &[SystemChoice],
    ) -> Self {
        let mappings = map.mappings();
        let relationships = mappings
            .iter()
            .filter_map(|row| row.relationship.clone())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let rows = mappings
            .into_iter()
            .enumerate()
            .filter(|(_, row)| {
                found(row, ask)
                    && (filters.relationship.is_empty()
                        || row
                            .relationship
                            .as_ref()
                            .is_some_and(|code| filters.relationship.contains(code)))
            })
            .map(|(key, row)| MappingView {
                key,
                target_name: row
                    .target_system
                    .as_ref()
                    .map(|system| name_of(choices, system)),
                source_system: row.source_system,
                source_code: row.source_code,
                source_display: row.source_display,
                relationship: row.relationship,
                target_system: row.target_system,
                target_code: row.target_code,
                target_display: row.target_display,
                comment: row.comment,
                depends_on: row.depends_on,
                products: row.products,
            })
            .collect();
        Self {
            rows: Window::of(rows, ask, |_column, _left, _right| None),
            relationships,
        }
    }
}

/// Which side of the map a node of the graph stands on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Side {
    /// A source code.
    Source,
    /// A target code.
    Target,
}

/// One code of the graph.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GraphNode {
    /// The node's id within the graph.
    pub(crate) id: String,
    /// The side it stands on.
    pub(crate) side: Side,
    /// Its code system.
    pub(crate) system: Option<String>,
    /// That code system's name, else its canonical.
    pub(crate) system_name: Option<String>,
    /// The code.
    pub(crate) code: String,
    /// The display the map wrote for it.
    pub(crate) display: Option<String>,
}

/// One mapping of the graph, from a source code to a target code.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GraphEdge {
    /// The edge's id within the graph.
    pub(crate) id: String,
    /// The source node.
    pub(crate) source: String,
    /// The target node.
    pub(crate) target: String,
    /// How the two relate.
    pub(crate) relationship: Option<String>,
    /// The publisher's comment.
    pub(crate) comment: Option<String>,
    /// The values the mapping holds under.
    pub(crate) depends_on: Vec<NamedValue>,
    /// The values the mapping also produces.
    pub(crate) products: Vec<NamedValue>,
}

/// The graph tab: the mappings of the first source codes that hold the
/// reader's words, as nodes and edges.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GraphView {
    /// The codes, source codes first.
    pub(crate) nodes: Vec<GraphNode>,
    /// The mappings between them.
    pub(crate) edges: Vec<GraphEdge>,
    /// How many source codes the graph draws.
    pub(crate) shown: usize,
    /// How many source codes hold the words.
    pub(crate) matching: usize,
    /// The words.
    pub(crate) q: String,
}

/// The id of the node of `code` in `system` on `side`.
fn node_id(side: Side, system: Option<&str>, code: &str) -> String {
    let mark = match side {
        Side::Source => 's',
        Side::Target => 't',
    };
    format!("{mark}|{}|{code}", system.unwrap_or_default())
}

impl GraphView {
    /// The graph of `map`'s mappings whose source code holds the words of
    /// `ask`, at most [`GRAPH_CODES`] source codes of them.
    pub(crate) fn of(map: &PublishedConceptMap, ask: &Ask, choices: &[SystemChoice]) -> Self {
        let named = |system: Option<&String>| system.map(|system| name_of(choices, system));
        let mappings: Vec<MappingRow> = map
            .mappings()
            .into_iter()
            .filter(|row| found(row, ask))
            .collect();
        let mut sources: Vec<String> = Vec::new();
        let mut nodes: Vec<GraphNode> = Vec::new();
        let mut targets: Vec<GraphNode> = Vec::new();
        let mut placed = BTreeSet::new();
        let mut edges = Vec::new();
        let mut matching = BTreeSet::new();
        for row in &mappings {
            let source = node_id(Side::Source, row.source_system.as_deref(), &row.source_code);
            matching.insert(source.clone());
            if !sources.contains(&source) {
                if sources.len() == GRAPH_CODES {
                    continue;
                }
                sources.push(source.clone());
                nodes.push(GraphNode {
                    id: source.clone(),
                    side: Side::Source,
                    system: row.source_system.clone(),
                    system_name: named(row.source_system.as_ref()),
                    code: row.source_code.clone(),
                    display: row.source_display.clone(),
                });
            }
            let Some(code) = row.target_code.as_deref() else {
                continue;
            };
            let target = node_id(Side::Target, row.target_system.as_deref(), code);
            if placed.insert(target.clone()) {
                targets.push(GraphNode {
                    id: target.clone(),
                    side: Side::Target,
                    system: row.target_system.clone(),
                    system_name: named(row.target_system.as_ref()),
                    code: code.to_owned(),
                    display: row.target_display.clone(),
                });
            }
            edges.push(GraphEdge {
                // NOTE: ConceptMap `target` repeats a code under other conditions, so the place of
                // the mapping keeps the two edges apart.
                id: format!("{source}>{target}#{}", edges.len()),
                source,
                target,
                relationship: row.relationship.clone(),
                comment: row.comment.clone(),
                depends_on: row.depends_on.clone(),
                products: row.products.clone(),
            });
        }
        nodes.extend(targets);
        Self {
            shown: sources.len(),
            matching: matching.len(),
            nodes,
            edges,
            q: ask.q.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fhir::release::fixture::completed;
    use crate::fhir::version::FhirVersion;

    /// A map of three source codes, one of them unmapped.
    fn map() -> PublishedConceptMap {
        FhirVersion::R4B
            .decode(&completed(
                "ConceptMap",
                r#"{"id":"m","url":"urn:m","title":"Map","status":"active",
                  "meta":{"versionId":"2"},
                  "group":[{"source":"urn:a","target":"urn:b","element":[
                    {"code":"x","display":"Ex","target":[
                      {"code":"p","equivalence":"equivalent"},{"code":"q","equivalence":"wider"}]},
                    {"code":"y","target":[{"code":"p","equivalence":"narrower","comment":"Less"}]},
                    {"code":"z"}]}]}"#,
            ))
            .expect("the fixture is a valid R4B ConceptMap")
    }

    #[test]
    fn a_row_counts_every_mapping_and_names_its_systems() {
        let map = map();
        let rows = ConceptMapRow::rows(&[&map], &[]);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].mappings, 4, "three targets and one unmapped code");
        assert_eq!(rows[0].from, vec![String::from("urn:a")]);
        assert_eq!(rows[0].head.source, Source::Stored);
    }

    #[test]
    fn the_page_counts_the_unmapped_codes_and_the_shared_source_system() {
        let page = ConceptMapPage::of("m", &map(), String::new(), &[]);
        assert_eq!(page.unmapped, 1);
        assert_eq!(page.translate_system.as_deref(), Some("urn:a"));
        assert_eq!(page.groups[0].elements, 3);
    }

    #[test]
    fn the_mappings_narrow_to_a_relationship_and_name_every_one_used() {
        let filters = MappingFilters {
            relationship: vec![String::from("wider")],
        };
        let view = MappingsView::of(&map(), &Ask::default(), &filters, &[]);
        assert_eq!(view.rows.page.total, 1);
        assert_eq!(view.rows.rows[0].target_code.as_deref(), Some("q"));
        assert_eq!(view.relationships, vec!["equivalent", "narrower", "wider"]);
    }

    #[test]
    fn the_graph_draws_a_target_once_and_an_unmapped_code_without_an_edge() {
        let graph = GraphView::of(&map(), &Ask::default(), &[]);
        assert_eq!(graph.shown, 3);
        assert_eq!(graph.matching, 3);
        assert_eq!(graph.nodes.len(), 5, "three source codes and two targets");
        assert_eq!(graph.edges.len(), 3);
    }

    #[test]
    fn a_mapping_that_depends_on_a_value_says_so_in_the_table_and_on_its_own_edge() {
        let map: PublishedConceptMap = FhirVersion::R4B
            .decode(&completed(
                "ConceptMap",
                r#"{"id":"m","url":"urn:m","status":"active",
                  "group":[{"source":"urn:a","target":"urn:b",
                    "unmapped":{"mode":"fixed","code":"o","display":"Other"},
                    "element":[{"code":"x","target":[
                      {"code":"p","equivalence":"equivalent",
                        "dependsOn":[{"property":"urn:age","value":"adult"}]},
                      {"code":"p","equivalence":"wider",
                        "dependsOn":[{"property":"urn:age","value":"child"}],
                        "product":[{"property":"urn:dose","system":"urn:d","value":"low","display":"Low"}]}]}]}]}"#,
            ))
            .expect("the fixture is a valid R4B ConceptMap");
        let rows = MappingsView::of(&map, &Ask::default(), &MappingFilters::default(), &[])
            .rows
            .rows;
        let rule = |name: &str, value: &str| NamedValue {
            name: name.to_owned(),
            value: Some(value.to_owned()),
        };
        assert_eq!(rows[0].depends_on, vec![rule("urn:age", "adult")]);
        assert_eq!(rows[1].depends_on, vec![rule("urn:age", "child")]);
        assert_eq!(rows[1].products, vec![rule("urn:dose", "urn:d|low (Low)")]);
        let graph = GraphView::of(&map, &Ask::default(), &[]);
        assert_eq!(graph.edges.len(), 2, "one code under two conditions");
        assert_ne!(graph.edges[0].id, graph.edges[1].id);
        assert_eq!(graph.edges[1].depends_on, vec![rule("urn:age", "child")]);
        let page = ConceptMapPage::of("m", &map, String::new(), &[]);
        let unmapped = page.groups[0].unmapped.as_ref().expect("the group's rule");
        assert_eq!(unmapped.mode.as_deref(), Some("fixed"));
        assert_eq!(unmapped.code.as_deref(), Some("o"));
    }

    #[test]
    fn an_r5_rule_reads_every_type_its_value_takes() {
        let map: PublishedConceptMap = FhirVersion::R5
            .decode(&completed(
                "ConceptMap",
                r#"{"id":"m","url":"urn:m","status":"active",
                  "property":[],
                  "group":[{"source":"urn:a","target":"urn:b",
                    "unmapped":{"mode":"other-map","otherMap":"urn:other"},
                    "element":[{"code":"x","target":[
                      {"code":"p","relationship":"equivalent","dependsOn":[
                        {"attribute":"stage","valueCode":"two"},
                        {"attribute":"text","valueString":"left"},
                        {"attribute":"fasting","valueBoolean":true},
                        {"attribute":"side","valueCoding":{"system":"urn:s","code":"l"}},
                        {"attribute":"weight","valueQuantity":{"value":50,"comparator":"<","unit":"kg"}},
                        {"attribute":"site","valueSet":"urn:sites"}]}]}]}]}"#,
            ))
            .expect("the fixture is a valid R5 ConceptMap");
        let values: Vec<Option<String>> = map.mappings()[0]
            .depends_on
            .iter()
            .map(|rule| rule.value.clone())
            .collect();
        let expected = ["two", "left", "true", "urn:s|l", "<50 kg", "urn:sites"];
        assert_eq!(values, expected.map(|value| Some(value.to_owned())));
        let groups = map.groups();
        let unmapped = groups[0].unmapped.as_ref().expect("the group's rule");
        assert_eq!(unmapped.canonical.as_deref(), Some("urn:other"));
    }

    #[test]
    fn the_graph_draws_the_source_codes_that_hold_the_words() {
        let ask = Ask {
            q: String::from("y"),
            ..Ask::default()
        };
        let graph = GraphView::of(&map(), &ask, &[]);
        assert_eq!(graph.shown, 1);
        assert_eq!(graph.edges.len(), 1);
        assert_eq!(graph.edges[0].comment.as_deref(), Some("Less"));
    }
}
