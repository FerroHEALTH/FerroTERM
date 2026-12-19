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
use crate::fhir::translate::TranslationMatch;
use crate::view::Part;
use crate::view::listing::comma_list;

/// The content mode of a system whose codes no expansion lists.
const NOT_PRESENT: &str = "not-present";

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
    /// Whether an expansion can list its codes: its published `CodeSystem`
    /// states no `content` of `not-present`
    /// (<https://hl7.org/fhir/R4B/valueset-codesystem-content-mode.html>).
    pub(crate) enumerable: bool,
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
                let published = listed.iter().find(|resource| resource.url == card.url);
                let default = card
                    .versions
                    .iter()
                    .find(|version| version.is_default)
                    .or_else(|| card.versions.first());
                Self {
                    url: card.url.clone(),
                    name: published.map_or_else(|| card.url.clone(), |found| found.label.clone()),
                    enumerable: published
                        .and_then(|resource| resource.content.as_deref())
                        .is_none_or(|content| content != NOT_PRESENT),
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
}

impl From<TranslationMatch> for Mapping {
    fn from(found: TranslationMatch) -> Self {
        let target = found.target.unwrap_or_default();
        Self {
            system: target.system,
            code: target.code,
            display: target.display,
            relationship: found.relationship.or(found.equivalence),
            no_map: found.no_map,
            map: found.origin_map,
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
    /// The direct children, when they were read.
    pub(crate) children: Vec<Node>,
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
    pub(crate) mappings: Part<Vec<Mapping>>,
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
    use crate::fhir::named::Listed;
    use crate::fhir::terminology::SystemCard;

    use super::{FindFilters, Matched, Mode, Status, SystemChoice};

    #[test]
    fn a_system_whose_published_content_is_not_present_is_not_listable() {
        let cards: Vec<SystemCard> = [
            "https://example.org/grammar",
            "https://example.org/listed",
            "https://example.org/unpublished",
        ]
        .iter()
        .map(|url| SystemCard {
            url: (*url).to_owned(),
            ..SystemCard::default()
        })
        .collect();
        let listed = [
            Listed {
                url: String::from("https://example.org/grammar"),
                label: String::from("Grammar"),
                content: Some(String::from("not-present")),
                ..Listed::default()
            },
            Listed {
                url: String::from("https://example.org/listed"),
                label: String::from("Listed"),
                content: Some(String::from("complete")),
                ..Listed::default()
            },
        ];
        let choices = SystemChoice::of(&cards, &listed);
        let listable: Vec<(&str, bool)> = choices
            .iter()
            .map(|choice| (choice.url.as_str(), choice.enumerable))
            .collect();
        assert_eq!(
            vec![
                ("https://example.org/grammar", false),
                ("https://example.org/unpublished", true),
                ("https://example.org/listed", true),
            ],
            listable,
            "only a published not-present content keeps a system out"
        );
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
