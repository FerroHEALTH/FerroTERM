// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! `GET /hierarchy?system=&version=&code=&language=`: one concept, its
//! names, properties and mappings, beside the hierarchy it sits in.
//!
//! The path above the concept is walked through the standard `parent`
//! property its `$lookup` answers (<http://hl7.org/fhir/concept-properties>).
//! Where the served version declares the direct-child filter
//! (`TerminologyCapabilities.codeSystem.version.filter`,
//! <https://hl7.org/fhir/R5/terminologycapabilities.html>), every level on
//! that path lists its children through an inline `$expand`; elsewhere the
//! tree is the path and the concept's own children. The system and the code
//! ride in the query string, never in the path.

use axum::extract::{Extension, Query};
use ferrohealth_session::record::Held;
use laravel::container::Inject;
use laravel::http::Request;
use laravel::inertia::{self, Page, props};
use serde::Deserialize;

use crate::fhir::FhirClient;
use crate::fhir::concept::{
    ConceptQuery, Hierarchy, LookupRequest, PARENT_PROPERTY, children_of, chosen_version,
};
use crate::fhir::error::FhirError;
use crate::fhir::version::FhirVersion;
use crate::http::handlers::client;
use crate::http::handlers::concepts::{LEVEL, choices, concept, mappings};
use crate::preferences::Preferences;
use crate::state::ConsoleState;
use crate::view::concept::{ConceptView, Node, SystemChoice, TreeNote, TreeRow, Walk};
use crate::view::{Failure, Part};

/// How far the path above a concept is walked before it stops.
const DEPTH: usize = 16;

/// `?system=&version=&code=&language=`: what the page shows.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Shown {
    /// The system canonical; none asks the reader to choose one.
    system: String,
    /// The served version; none reads the default.
    version: String,
    /// The code; none asks the reader to find one.
    code: String,
    /// The BCP 47 tag displays are wanted in.
    language: String,
    /// Which page of the concept's children is listed, from 1; zero, which
    /// no link names, reads as the first.
    children: usize,
}

impl Shown {
    /// `value`, unless it is empty.
    fn named(value: &str) -> Option<&str> {
        Some(value.trim()).filter(|value| !value.is_empty())
    }
}

/// The version and the walk a page reads its system with.
struct Reading<'a> {
    /// The system canonical.
    system: &'a str,
    /// The served version, when the address named one.
    version: Option<&'a str>,
    /// The display language.
    language: Option<&'a str>,
}

/// `GET /hierarchy`: one concept in its hierarchy.
///
/// # Errors
///
/// A `404` when the root declares no such system, or no such version of it.
pub(crate) async fn show(
    state: Inject<ConsoleState>,
    Extension(held): Extension<Held>,
    Query(shown): Query<Shown>,
    request: Request,
) -> laravel::Result<Page> {
    let fhir = client(&state, &held);
    let fhir_version = Preferences::of(&request).fhir_version;
    let (cards, choices) = match choices(&fhir, fhir_version).await {
        Ok(read) => read,
        Err(error) => return Ok(page(Part::of(Err(error)), &shown, None)),
    };
    let Some(system) = Shown::named(&shown.system) else {
        return Ok(page(Part::Ready { value: choices }, &shown, None));
    };
    let Some(card) = cards.iter().find(|card| card.url == system) else {
        return Err(laravel::abort(404));
    };
    let Some(row) = chosen_version(card, Shown::named(&shown.version)) else {
        return Err(laravel::abort(404));
    };
    let Some(code) = Shown::named(&shown.code) else {
        return Ok(page(Part::Ready { value: choices }, &shown, None));
    };
    let reading = Reading {
        system,
        version: Shown::named(&shown.version),
        language: Shown::named(&shown.language),
    };
    let hierarchy = Hierarchy::of(&row);
    let at = (code, shown.children.max(1));
    let read = read(&fhir, fhir_version, &reading, at, &hierarchy, &choices).await;
    Ok(page(Part::Ready { value: choices }, &shown, Some(read)))
}

/// What the page shows of one concept.
#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct Shows {
    /// The concept, or why it could not be read.
    concept: Part<ConceptView>,
    /// The hierarchy, top of the path first.
    tree: Vec<TreeRow>,
    /// What the hierarchy leaves out.
    notes: Vec<TreeNote>,
    /// How the hierarchy was read.
    walk: Walk,
    /// The concept's translations, or why there are none to show.
    mappings: Part<crate::view::concept::Mappings>,
}

/// Reads the concept `code`, its tree and its mappings.
async fn read(
    fhir: &FhirClient,
    version: FhirVersion,
    reading: &Reading<'_>,
    (code, page): (&str, usize),
    hierarchy: &Hierarchy,
    choices: &[SystemChoice],
) -> Shows {
    let at = (reading.system, reading.version);
    let walk = hierarchy
        .walk()
        .map_or(Walk::Properties, |property| Walk::Filter {
            property: property.to_owned(),
        });
    let mut view = match concept(fhir, version, at, (code, page), reading.language, choices).await {
        Ok(view) => view,
        Err(error) => {
            return Shows {
                concept: Part::of(Err(error)),
                tree: Vec::new(),
                notes: Vec::new(),
                walk,
                mappings: Part::Ready {
                    value: crate::view::concept::Mappings::default(),
                },
            };
        }
    };
    let (path, cut) = ancestors(fhir, version, reading, &view).await;
    let mut notes: Vec<TreeNote> = cut.into_iter().collect();
    let tree = match &walk {
        Walk::Filter { property } => {
            let mut chain = path.clone();
            chain.push(Node {
                code: view.code.clone(),
                display: view.display.clone(),
            });
            let mut levels = Vec::with_capacity(chain.len());
            for (step, node) in chain.iter().enumerate() {
                let own = step.saturating_add(1) == chain.len();
                let at = (node.code.as_str(), if own { page } else { 1 });
                let read = children(fhir, version, reading, property, at).await;
                if own {
                    view.children = read
                        .as_ref()
                        .map_or_else(|_unread| Vec::new(), |level| level.nodes.clone());
                    view.children_total = read.as_ref().map_or(None, |level| level.total);
                    view.children_failure = read.as_ref().err().map(Failure::of);
                }
                notes.extend(match &read {
                    Ok(level) => level.note(node),
                    Err(_unread) => Some(TreeNote::Unread { node: node.clone() }),
                });
                levels.push(read.map(|level| level.nodes));
            }
            filtered_tree(&chain, &levels, &view.code)
        }
        Walk::Properties => {
            let own = Level {
                nodes: view.children.clone(),
                total: view.children_total,
            };
            notes.extend(own.note(&Node {
                code: view.code.clone(),
                display: view.display.clone(),
            }));
            path_tree(&path, &view)
        }
    };
    Shows {
        concept: Part::Ready { value: view },
        tree,
        notes,
        walk,
        mappings: Part::of(mappings(fhir, version, reading.system, code).await),
    }
}

/// The path above `concept`, top first, walked through the first parent of
/// each step. It stops at a top concept, after [`DEPTH`] steps, at a cycle,
/// or at a step the server did not answer, so the tree shows what it read.
async fn ancestors(
    fhir: &FhirClient,
    version: FhirVersion,
    reading: &Reading<'_>,
    concept: &ConceptView,
) -> (Vec<Node>, Option<TreeNote>) {
    let mut path: Vec<Node> = Vec::new();
    let mut parent = concept.parents.first().cloned();
    let mut cut = None;
    while let Some(node) = parent.take() {
        if node.code == concept.code || path.iter().any(|seen| seen.code == node.code) {
            break;
        }
        if path.len() >= DEPTH {
            cut = path
                .last()
                .cloned()
                .map(|node| TreeNote::PathLonger { node });
            break;
        }
        let asked = LookupRequest {
            system: reading.system.to_owned(),
            system_version: reading.version.map(str::to_owned),
            code: node.code.clone(),
            display_language: reading.language.map(str::to_owned),
        };
        // NOTE: a step the server does not answer ends the path there; the concept
        // itself was read, and the tree draws the steps that were.
        if let Ok(document) = fhir.lookup(version, &asked).await {
            parent = document
                .value
                .property_values(PARENT_PROPERTY)
                .into_iter()
                .next()
                .map(|code| Node {
                    code,
                    display: None,
                });
            path.push(Node {
                display: document.value.display.or(node.display),
                code: node.code,
            });
        } else {
            cut = Some(TreeNote::PathUnread { node: node.clone() });
            path.push(node);
        }
    }
    path.reverse();
    (path, cut)
}

/// One page of the direct children of a concept.
struct Level {
    /// The children.
    nodes: Vec<Node>,
    /// How many there are in all, absent when the server did not say and the
    /// page is full.
    total: Option<usize>,
}

impl Level {
    /// What the level leaves out of the children of `node`.
    fn note(&self, node: &Node) -> Option<TreeNote> {
        let shown = self.nodes.len();
        (self.total != Some(shown)).then(|| TreeNote::More {
            node: node.clone(),
            shown,
            total: self.total,
        })
    }
}

/// The direct children of `code`, one level of the tree.
async fn children(
    fhir: &FhirClient,
    version: FhirVersion,
    reading: &Reading<'_>,
    property: &str,
    (code, page): (&str, usize),
) -> Result<Level, FhirError> {
    let count = usize::try_from(LEVEL).unwrap_or(usize::MAX);
    let offset = page.saturating_sub(1).saturating_mul(count);
    let query = ConceptQuery {
        offset: (offset > 0).then(|| u32::try_from(offset).unwrap_or(u32::MAX)),
        includes: vec![children_of(reading.system, reading.version, property, code)],
        display_language: reading.language.map(str::to_owned),
        count: LEVEL,
        ..ConceptQuery::default()
    };
    let expansion = fhir
        .expand_inline(version, query.request())
        .await?
        .expansion();
    let nodes: Vec<Node> = expansion.concepts.iter().map(Node::of).collect();
    let total = match expansion.total {
        Some(total) => usize::try_from(total).ok(),
        None => (nodes.len() < count).then(|| offset.saturating_add(nodes.len())),
    };
    Ok(Level { nodes, total })
}

/// The tree of a walk by filter: the top of `chain`, then at each level the
/// children read for it, the next step of the chain opened in place.
fn filtered_tree(
    chain: &[Node],
    levels: &[Result<Vec<Node>, FhirError>],
    current: &str,
) -> Vec<TreeRow> {
    let mut rows = Vec::new();
    let Some(top) = chain.first() else {
        return rows;
    };
    rows.push(TreeRow {
        node: top.clone(),
        depth: 0,
        open: true,
        current: top.code == current,
    });
    let mut depth = 1;
    let mut step = 0;
    let mut tail: Vec<Vec<TreeRow>> = Vec::new();
    while let Some(Ok(level)) = levels.get(step) {
        let next = chain.get(step.saturating_add(1));
        let mut after = Vec::new();
        let mut passed = false;
        for child in level {
            let on_path = next.is_some_and(|next| next.code == child.code);
            let row = TreeRow {
                node: child.clone(),
                depth,
                open: on_path,
                current: child.code == current,
            };
            if passed {
                after.push(row);
            } else {
                rows.push(row);
            }
            passed = passed || on_path;
        }
        if let Some(next) = next
            && !passed
        {
            rows.push(TreeRow {
                node: next.clone(),
                depth,
                open: true,
                current: next.code == current,
            });
        }
        tail.push(after);
        if next.is_none() {
            break;
        }
        step = step.saturating_add(1);
        depth = depth.saturating_add(1);
    }
    for after in tail.into_iter().rev() {
        rows.extend(after);
    }
    rows
}

/// The tree of a walk by properties: the path, open at each step, the
/// concept, and its children.
fn path_tree(path: &[Node], concept: &ConceptView) -> Vec<TreeRow> {
    let mut rows: Vec<TreeRow> = path
        .iter()
        .enumerate()
        .map(|(depth, node)| TreeRow {
            node: node.clone(),
            depth,
            open: true,
            current: false,
        })
        .collect();
    rows.push(TreeRow {
        node: Node {
            code: concept.code.clone(),
            display: concept.display.clone(),
        },
        depth: path.len(),
        open: !concept.children.is_empty(),
        current: true,
    });
    rows.extend(concept.children.iter().map(|child| TreeRow {
        node: child.clone(),
        depth: path.len().saturating_add(1),
        open: false,
        current: false,
    }));
    rows
}

/// The page.
fn page(systems: Part<Vec<SystemChoice>>, shown: &Shown, read: Option<Shows>) -> Page {
    inertia::render(
        "Concepts/Show",
        props! {
            systems => systems,
            system => &shown.system,
            version => &shown.version,
            code => &shown.code,
            language => &shown.language,
            shows => read,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::{filtered_tree, path_tree};
    use crate::view::concept::{ConceptView, Node};

    fn node(code: &str) -> Node {
        Node {
            code: code.to_owned(),
            display: None,
        }
    }

    fn drawn(rows: &[crate::view::concept::TreeRow]) -> Vec<(usize, &str, bool)> {
        rows.iter()
            .map(|row| (row.depth, row.node.code.as_str(), row.open))
            .collect()
    }

    #[test]
    fn a_filtered_walk_opens_each_step_in_place_among_its_siblings() {
        let chain = [node("root"), node("b"), node("leaf")];
        let levels = vec![
            Ok(vec![node("a"), node("b"), node("c")]),
            Ok(vec![node("leaf"), node("other")]),
            Ok(vec![node("kid")]),
        ];
        let rows = filtered_tree(&chain, &levels, "leaf");
        assert_eq!(
            vec![
                (0, "root", true),
                (1, "a", false),
                (1, "b", true),
                (2, "leaf", true),
                (3, "kid", false),
                (2, "other", false),
                (1, "c", false),
            ],
            drawn(&rows)
        );
        assert!(
            rows.iter()
                .filter(|row| row.current)
                .all(|row| row.node.code == "leaf")
        );
    }

    #[test]
    fn a_level_the_server_refused_ends_the_walk_with_the_path_kept() {
        let chain = [node("root"), node("leaf")];
        let levels = vec![Err(crate::fhir::error::FhirError::Unwritten {
            url: String::new(),
            message: String::new(),
        })];
        let rows = filtered_tree(&chain, &levels, "leaf");
        assert_eq!(vec![(0, "root", true)], drawn(&rows));
    }

    #[test]
    fn a_walk_by_properties_draws_the_path_the_concept_and_its_children() {
        let concept = ConceptView {
            children: vec![node("kid")],
            ..ConceptView::of(
                "https://example.org/cs",
                String::from("Example"),
                "leaf",
                &crate::fhir::concept::Concept::default(),
            )
        };
        let rows = path_tree(&[node("root")], &concept);
        assert_eq!(
            vec![(0, "root", true), (1, "leaf", true), (2, "kid", false)],
            drawn(&rows)
        );
    }
}
