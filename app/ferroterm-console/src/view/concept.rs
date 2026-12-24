// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The concept search, a concept's page and the concept sheet, as their
//! props.
//!
//! Every row is an `$expand` or a `$lookup` answer rendered, and every
//! choice the search offers is read from the root's
//! `TerminologyCapabilities`, so no page names a code system
//! (<https://hl7.org/fhir/R5/valueset-operation-expand.html>,
//! <https://hl7.org/fhir/R5/codesystem-operation-lookup.html>).

use serde::{Deserialize, Serialize};

use crate::fhir::concept::{Concept, takes_expressions};
use crate::fhir::expansion::{ConceptRow, DesignationRow};
use crate::fhir::named::Listed;
use crate::fhir::terminology::SystemCard;
use crate::fhir::translate::{NamedValue, TranslationMatch};
use crate::view::listing::comma_list;
use crate::view::{Failure, Part};

/// How the reader searches: by words, by code or by expression.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Mode {
    /// Every word must appear in a designation.
    #[default]
    Words,
    /// The code itself, looked up in each system picked.
    Code,
    /// An expression constraint, on the systems that declare its filter.
    Ecl,
}

/// The statuses the search narrows to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Status {
    /// Active concepts only, `activeOnly=true`.
    Active,
}

/// The search's own filters: `?mode=&system=&status=&language=&preview=`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub(crate) struct FindFilters {
    /// How the search reads `q`.
    pub(crate) mode: Mode,
    /// The canonicals of the systems searched; none searches every system.
    #[serde(deserialize_with = "comma_list")]
    pub(crate) system: Vec<String>,
    /// The statuses kept; none keeps every concept.
    #[serde(deserialize_with = "comma_list")]
    pub(crate) status: Vec<Status>,
    /// The BCP 47 tag displays are wanted in.
    pub(crate) language: Option<String>,
    /// The concept the sheet shows, as a token `system|code`
    /// (<https://hl7.org/fhir/R5/search.html#token>).
    pub(crate) preview: Option<String>,
}

impl FindFilters {
    /// Whether only active concepts are asked for.
    pub(crate) fn active_only(&self) -> bool {
        self.status.contains(&Status::Active)
    }

    /// The display language, when the reader picked one.
    pub(crate) fn language(&self) -> Option<&str> {
        self.language.as_deref().filter(|tag| !tag.is_empty())
    }

    /// The system and code the sheet shows.
    pub(crate) fn previewed(&self) -> Option<(&str, &str)> {
        self.preview
            .as_deref()
            .and_then(|token| token.split_once('|'))
            .filter(|(system, code)| !system.is_empty() && !code.is_empty())
    }
}

/// One code system the search can read, as its choices show it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SystemChoice {
    /// The canonical.
    pub(crate) url: String,
    /// The name a reader reads: the published title or name, else the
    /// canonical.
    pub(crate) name: String,
    /// Whether its default version declares the expression filter.
    pub(crate) expressions: bool,
    /// The designation languages its default version holds.
    pub(crate) languages: Vec<String>,
    /// The served versions, the default one marked.
    pub(crate) versions: Vec<VersionChoice>,
}

/// One served version a reader can pick.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct VersionChoice {
    /// The version identifier.
    pub(crate) code: String,
    /// Whether an unversioned request resolves to it.
    pub(crate) is_default: bool,
}

impl SystemChoice {
    /// The choices of `cards`, named from the published `listed`, in the
    /// order of their names.
    pub(crate) fn of(cards: &[SystemCard], listed: &[Listed]) -> Vec<Self> {
        let mut choices: Vec<Self> = cards
            .iter()
            .map(|card| {
                let default = card
                    .versions
                    .iter()
                    .find(|version| version.is_default)
                    .or_else(|| card.versions.first());
                Self {
                    url: card.url.clone(),
                    name: listed
                        .iter()
                        .find(|resource| resource.url == card.url)
                        .map_or_else(|| card.url.clone(), |found| found.label.clone()),
                    expressions: default.is_some_and(takes_expressions),
                    languages: default.map_or_else(Vec::new, |version| version.languages.clone()),
                    versions: card
                        .versions
                        .iter()
                        .filter_map(|version| {
                            Some(VersionChoice {
                                code: version.code.clone()?,
                                is_default: version.is_default,
                            })
                        })
                        .collect(),
                }
            })
            .collect();
        choices.sort_by_key(|choice| choice.name.to_lowercase());
        choices
    }
}

/// What a match was found on: the concept's display, or one of its
/// designations.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub(crate) enum Matched {
    /// The display holds every word.
    Display,
    /// A designation holds every word.
    Designation {
        /// What the term is for, as the server's display or its code.
        usage: Option<String>,
        /// Its BCP 47 tag.
        language: Option<String>,
    },
}

impl Matched {
    /// What `row` was found on for the words of `typed`: the display when it
    /// holds every word, else the first designation that does, case-folded.
    /// None when neither holds them, as when the server matched on a form
    /// it does not send.
    pub(crate) fn of(row: &ConceptRow, typed: &str) -> Option<Self> {
        let words: Vec<String> = typed.split_whitespace().map(str::to_lowercase).collect();
        let holds = |text: &str| {
            let text = text.to_lowercase();
            words.iter().all(|word| text.contains(word.as_str()))
        };
        if words.is_empty() {
            return None;
        }
        if row.display.as_deref().is_some_and(holds) {
            return Some(Self::Display);
        }
        row.designations
            .iter()
            .find(|designation| holds(&designation.value))
            .map(|designation| Self::Designation {
                usage: designation.usage.clone(),
                language: designation.language.clone(),
            })
    }
}

/// One concept the search found.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FindRow {
    /// The row's key, the token `system|code`.
    pub(crate) key: String,
    /// The system canonical.
    pub(crate) system: String,
    /// The system's name.
    pub(crate) system_name: String,
    /// The code.
    pub(crate) code: String,
    /// The display the server sent.
    pub(crate) display: Option<String>,
    /// What the words matched.
    pub(crate) matched: Option<Matched>,
    /// Whether the concept is inactive.
    pub(crate) inactive: bool,
}

impl FindRow {
    /// The row of `row`, named from `choices`, matched against `typed`.
    pub(crate) fn of(row: &ConceptRow, choices: &[SystemChoice], typed: &str) -> Self {
        Self {
            key: format!("{}|{}", row.system, row.code),
            system_name: name_of(choices, &row.system),
            system: row.system.clone(),
            code: row.code.clone(),
            display: row.display.clone(),
            matched: Matched::of(row, typed),
            inactive: row.inactive,
        }
    }

    /// The row of a code `concept` read in `system`.
    pub(crate) fn looked_up(
        system: &str,
        code: &str,
        concept: &Concept,
        choices: &[SystemChoice],
    ) -> Self {
        Self {
            key: format!("{system}|{code}"),
            system: system.to_owned(),
            system_name: name_of(choices, system),
            code: code.to_owned(),
            display: concept.display.clone(),
            matched: None,
            inactive: concept.inactive().unwrap_or_default(),
        }
    }
}

/// The name `choices` give `system`, else the canonical.
pub(crate) fn name_of(choices: &[SystemChoice], system: &str) -> String {
    choices
        .iter()
        .find(|choice| choice.url == system)
        .map_or_else(|| system.to_owned(), |choice| choice.name.clone())
}

/// One concept named by its code and display.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct Node {
    /// The code.
    pub(crate) code: String,
    /// The display, when the server sent one.
    pub(crate) display: Option<String>,
}

impl Node {
    /// The node of an expansion `row`.
    pub(crate) fn of(row: &ConceptRow) -> Self {
        Self {
            code: row.code.clone(),
            display: row.display.clone(),
        }
    }
}

/// One designation of a concept.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct Name {
    /// Its BCP 47 tag.
    pub(crate) language: Option<String>,
    /// What the term is for.
    pub(crate) usage: Option<String>,
    /// The term.
    pub(crate) value: String,
}

impl From<&DesignationRow> for Name {
    fn from(row: &DesignationRow) -> Self {
        Self {
            language: row.language.clone(),
            usage: row.usage.clone(),
            value: row.value.clone(),
        }
    }
}

/// One property `$lookup` answered.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct PropertyLine {
    /// The property code.
    pub(crate) code: String,
    /// The value, as one line.
    pub(crate) value: Option<String>,
    /// What the property means, when the server said.
    pub(crate) description: Option<String>,
}

/// What a match says beside its target: what it depends on, what it also
/// produces and what was written about it.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Terms {
    /// The values the match holds under; it holds without condition when
    /// there is none.
    pub(crate) depends_on: Vec<NamedValue>,
    /// The values the translation also yields.
    pub(crate) products: Vec<NamedValue>,
    /// The map's own properties of the match.
    pub(crate) properties: Vec<NamedValue>,
    /// The map's comments, on the source and on the target.
    pub(crate) comments: Vec<String>,
    /// The server's note on the match.
    pub(crate) note: Option<String>,
}

impl From<&TranslationMatch> for Terms {
    fn from(found: &TranslationMatch) -> Self {
        Self {
            depends_on: found.depends_on.clone(),
            products: found.products.clone(),
            properties: found.properties.clone(),
            comments: [&found.source_comment, &found.target_comment]
                .into_iter()
                .flatten()
                .cloned()
                .collect(),
            note: found.note.clone(),
        }
    }
}

/// What the concept maps say of one code.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Mappings {
    /// Every match, in the server's order.
    pub(crate) matches: Vec<Mapping>,
    /// What the server found wrong with the targets, in its own words.
    pub(crate) errors: Vec<String>,
}

/// One translation of a concept, from a concept map the server holds.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Mapping {
    /// The target system.
    pub(crate) system: Option<String>,
    /// The target code.
    pub(crate) code: Option<String>,
    /// The target display.
    pub(crate) display: Option<String>,
    /// The equivalence (R4, R4B) or relationship (R5, R6) the map states.
    pub(crate) relationship: Option<String>,
    /// Whether the map states the code maps to nothing.
    pub(crate) no_map: bool,
    /// The concept map the match came from.
    pub(crate) map: Option<String>,
    /// What the match depends on and what stands beside it.
    pub(crate) terms: Terms,
}

impl From<TranslationMatch> for Mapping {
    fn from(found: TranslationMatch) -> Self {
        let terms = Terms::from(&found);
        let target = found.target.unwrap_or_default();
        Self {
            system: target.system,
            code: target.code,
            display: target.display,
            relationship: found.relationship.or(found.equivalence),
            no_map: found.no_map,
            map: found.origin_map,
            terms,
        }
    }
}

/// One concept as its page and its sheet draw it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ConceptView {
    /// The system canonical.
    pub(crate) system: String,
    /// The system's name.
    pub(crate) system_name: String,
    /// The system version the answer came from.
    pub(crate) system_version: Option<String>,
    /// The code.
    pub(crate) code: String,
    /// The display the server chose.
    pub(crate) display: Option<String>,
    /// Whether the concept is inactive, when the server said.
    pub(crate) inactive: Option<bool>,
    /// Every designation.
    pub(crate) designations: Vec<Name>,
    /// Every property `$lookup` answered.
    pub(crate) properties: Vec<PropertyLine>,
    /// The direct parents.
    pub(crate) parents: Vec<Node>,
    /// One page of the direct children, when they were read.
    pub(crate) children: Vec<Node>,
    /// How many direct children it has, absent when the server said only
    /// that there are more than the page holds.
    pub(crate) children_total: Option<usize>,
    /// Which page of them it is, from 1.
    pub(crate) children_page: usize,
    /// Why they could not be read, when they could not.
    pub(crate) children_failure: Option<Failure>,
}

/// What the hierarchy leaves out, which the page says beside it.
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(crate) enum TreeNote {
    /// A level lists a part of the children of `node`.
    More {
        /// The concept whose children they are.
        node: Node,
        /// How many the level lists.
        shown: usize,
        /// How many there are, when the server said.
        total: Option<usize>,
    },
    /// The children of `node` could not be read.
    Unread {
        /// The concept whose children they are.
        node: Node,
    },
    /// What is above `node` could not be read.
    PathUnread {
        /// The topmost concept the path shows.
        node: Node,
    },
    /// The path goes on above `node` further than the page walks.
    PathLonger {
        /// The topmost concept the path shows.
        node: Node,
    },
}

impl ConceptView {
    /// The view of `concept`, read as `code` of `system`.
    pub(crate) fn of(system: &str, system_name: String, code: &str, concept: &Concept) -> Self {
        Self {
            system: system.to_owned(),
            system_name,
            system_version: concept.version.clone(),
            code: code.to_owned(),
            display: concept.display.clone(),
            inactive: concept.inactive(),
            designations: concept.designations.iter().map(Name::from).collect(),
            properties: concept
                .properties
                .iter()
                .map(|property| PropertyLine {
                    code: property.code.clone(),
                    value: property.value.clone(),
                    description: property.description.clone(),
                })
                .collect(),
            parents: Vec::new(),
            children: Vec::new(),
            children_total: Some(0),
            children_page: 1,
            children_failure: None,
        }
    }
}

/// The sheet over the search: one concept, its parents and its mappings.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ConceptSheet {
    /// The concept.
    pub(crate) concept: ConceptView,
    /// Its translations, or why the server could not translate it.
    pub(crate) mappings: Part<Mappings>,
}

/// One line of the hierarchy, drawn as an indented list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TreeRow {
    /// The concept.
    #[serde(flatten)]
    pub(crate) node: Node,
    /// How deep it sits, zero at the top of the path.
    pub(crate) depth: usize,
    /// Whether its children are drawn below it.
    pub(crate) open: bool,
    /// Whether it is the concept the page shows.
    pub(crate) current: bool,
}

/// How the hierarchy was read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub(crate) enum Walk {
    /// With the direct-child filter the version declares, so each level on
    /// the path shows every child.
    Filter {
        /// The filter property.
        property: String,
    },
    /// From the standard `parent` and `child` properties `$lookup`
    /// answers, so the tree is the path and the concept's own children.
    Properties,
}

#[cfg(test)]
mod tests {
    use crate::fhir::expansion::{ConceptRow, DesignationRow};

    use super::{FindFilters, Mapping, Matched, Mode, Status, Terms};
    use crate::fhir::translate::{NamedValue, TranslationMatch};

    #[test]
    fn a_mapping_keeps_everything_its_match_says_beside_the_target() {
        let rule = |name: &str| NamedValue {
            name: name.to_owned(),
            value: Some(String::from("left")),
        };
        let mapping = Mapping::from(TranslationMatch {
            relationship: Some(String::from("equivalent")),
            source_comment: Some(String::from("on the source")),
            target_comment: Some(String::from("on the target")),
            products: vec![rule("product")],
            depends_on: vec![rule("side")],
            properties: vec![rule("property")],
            note: Some(String::from("a note")),
            ..TranslationMatch::default()
        });
        let Terms {
            depends_on,
            products,
            properties,
            comments,
            note,
        } = mapping.terms;
        assert_eq!(vec![rule("side")], depends_on);
        assert_eq!(vec![rule("product")], products);
        assert_eq!(vec![rule("property")], properties);
        assert_eq!(vec!["on the source", "on the target"], comments);
        assert_eq!(Some("a note"), note.as_deref());
    }

    fn row(display: &str, designations: &[(&str, &str)]) -> ConceptRow {
        ConceptRow {
            system: String::from("https://example.org/cs"),
            code: String::from("c1"),
            display: Some(display.to_owned()),
            designations: designations
                .iter()
                .map(|(usage, value)| DesignationRow {
                    language: Some(String::from("en")),
                    usage: Some((*usage).to_owned()),
                    value: (*value).to_owned(),
                })
                .collect(),
            ..ConceptRow::default()
        }
    }

    #[test]
    fn a_match_on_the_display_says_so() {
        assert_eq!(
            Some(Matched::Display),
            Matched::of(&row("First branch", &[]), "BRANCH first")
        );
    }

    #[test]
    fn a_match_on_a_designation_names_its_use_and_language() {
        let found = row("Ward", &[("Synonym", "Inpatient unit")]);
        assert_eq!(
            Some(Matched::Designation {
                usage: Some(String::from("Synonym")),
                language: Some(String::from("en")),
            }),
            Matched::of(&found, "unit inpatient")
        );
        assert_eq!(
            None,
            Matched::of(&found, "theatre"),
            "a form the server did not send is no claim"
        );
    }

    #[test]
    #[expect(
        clippy::disallowed_types,
        reason = "the filters read a query string, written here as JSON"
    )]
    fn the_filters_read_the_mode_the_systems_and_the_previewed_token() {
        let read: FindFilters = serde_json::from_value(serde_json::json!({
            "mode": "ecl",
            "system": "https://a.example,https://b.example",
            "status": "active",
            "preview": "https://a.example|x|y",
        }))
        .expect("reads");
        assert_eq!(Mode::Ecl, read.mode);
        assert_eq!(2, read.system.len());
        assert_eq!(vec![Status::Active], read.status);
        assert!(read.active_only());
        assert_eq!(Some(("https://a.example", "x|y")), read.previewed());
        assert!(
            serde_json::from_value::<FindFilters>(serde_json::json!({ "mode": "regex" })).is_err(),
            "a mode the search does not offer is refused"
        );
    }
}
