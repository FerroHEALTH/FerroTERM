// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The version-neutral `ConceptMap` (<https://hl7.org/fhir/R4B/conceptmap.html>,
//! <https://hl7.org/fhir/R5/conceptmap.html>).

/// How a target relates to its source concept.
///
/// The variants are R4's `equivalence` codes; R5's `relationship` codes map
/// onto them (`source-is-narrower-than-target` is R4's `wider`,
/// `source-is-broader-than-target` is `narrower`, `not-related-to` is
/// `disjoint`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Relationship {
    /// `relatedto` / `related-to`.
    RelatedTo,
    /// `equivalent`.
    Equivalent,
    /// `equal`.
    Equal,
    /// `wider` / `source-is-narrower-than-target`.
    Wider,
    /// `subsumes`.
    Subsumes,
    /// `narrower` / `source-is-broader-than-target`.
    Narrower,
    /// `specializes`.
    Specializes,
    /// `inexact`.
    Inexact,
    /// `unmatched`.
    Unmatched,
    /// `disjoint` / `not-related-to`.
    Disjoint,
}

impl Relationship {
    /// From an R4 `equivalence` code
    /// (<https://hl7.org/fhir/R4B/valueset-concept-map-equivalence.html>).
    #[must_use]
    pub fn from_equivalence(code: &str) -> Option<Self> {
        Some(match code {
            "relatedto" => Self::RelatedTo,
            "equivalent" => Self::Equivalent,
            "equal" => Self::Equal,
            "wider" => Self::Wider,
            "subsumes" => Self::Subsumes,
            "narrower" => Self::Narrower,
            "specializes" => Self::Specializes,
            "inexact" => Self::Inexact,
            "unmatched" => Self::Unmatched,
            "disjoint" => Self::Disjoint,
            _ => return None,
        })
    }

    /// From an R5 `relationship` code
    /// (<https://hl7.org/fhir/R5/valueset-concept-map-relationship.html>).
    #[must_use]
    pub fn from_relationship(code: &str) -> Option<Self> {
        Some(match code {
            "related-to" => Self::RelatedTo,
            "equivalent" => Self::Equivalent,
            "source-is-narrower-than-target" => Self::Wider,
            "source-is-broader-than-target" => Self::Narrower,
            "not-related-to" => Self::Disjoint,
            _ => return None,
        })
    }

    /// The R4 `equivalence` code.
    #[must_use]
    pub const fn equivalence(self) -> &'static str {
        match self {
            Self::RelatedTo => "relatedto",
            Self::Equivalent => "equivalent",
            Self::Equal => "equal",
            Self::Wider => "wider",
            Self::Subsumes => "subsumes",
            Self::Narrower => "narrower",
            Self::Specializes => "specializes",
            Self::Inexact => "inexact",
            Self::Unmatched => "unmatched",
            Self::Disjoint => "disjoint",
        }
    }

    /// The R5 `relationship` code.
    #[must_use]
    pub const fn relationship(self) -> &'static str {
        match self {
            Self::RelatedTo | Self::Inexact => "related-to",
            Self::Equivalent | Self::Equal => "equivalent",
            Self::Wider | Self::Subsumes => "source-is-narrower-than-target",
            Self::Narrower | Self::Specializes => "source-is-broader-than-target",
            Self::Unmatched | Self::Disjoint => "not-related-to",
        }
    }

    /// Whether a match with this relationship translates the source
    /// (`unmatched` and `disjoint` do not).
    #[must_use]
    pub const fn translates(self) -> bool {
        !matches!(self, Self::Unmatched | Self::Disjoint)
    }

    /// The relationship read the other way round, for `reverse`.
    #[must_use]
    pub const fn inverse(self) -> Self {
        match self {
            Self::Wider => Self::Narrower,
            Self::Narrower => Self::Wider,
            Self::Subsumes => Self::Specializes,
            Self::Specializes => Self::Subsumes,
            other => other,
        }
    }
}

/// `group.element.target.dependsOn` and `.product`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DependsOn {
    /// `property` (R4) or `attribute` (R5).
    pub attribute: String,
    /// `additionalAttribute.uri` (R5) of the attribute `attribute` names, which
    /// identifies the data element.
    pub attribute_uri: Option<String>,
    /// `system`, when the value is a code of one.
    pub system: Option<String>,
    /// `value` as text; the canonical of `value_set` when that is stated.
    pub value: String,
    /// `valueSet` (R5): the value is a code from it.
    pub value_set: Option<String>,
    /// `display`.
    pub display: Option<String>,
}

impl DependsOn {
    /// The data element: the URI the map gives the attribute, else the
    /// attribute as the rule names it.
    #[must_use]
    pub fn element(&self) -> &str {
        self.attribute_uri.as_deref().unwrap_or(&self.attribute)
    }
}

/// A quantity as the text a rule and a request are compared by: its value,
/// and its unit code or unit after a space.
#[must_use]
pub fn quantity_text(value: Option<&str>, unit: Option<&str>) -> Option<String> {
    value.map(|value| match unit {
        Some(unit) => format!("{value} {unit}"),
        None => value.to_owned(),
    })
}

/// One `group.element.target`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    /// `code`.
    pub code: Option<String>,
    /// `valueSet` (R5): every code in it is a target of this rule.
    pub value_set: Option<String>,
    /// `display`.
    pub display: Option<String>,
    /// `equivalence` / `relationship`.
    pub relationship: Relationship,
    /// `comment`.
    pub comment: Option<String>,
    /// `dependsOn`.
    pub depends_on: Vec<DependsOn>,
    /// `product`.
    pub product: Vec<DependsOn>,
}

/// One `group.element`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Element {
    /// `code`.
    pub code: Option<String>,
    /// `valueSet` (R5): every code in it is a source of this rule.
    pub value_set: Option<String>,
    /// `display`.
    pub display: Option<String>,
    /// `noMap` (R5), or an R4 element without targets.
    pub no_map: bool,
    /// A comment on the element (R6's `comment`, carried as an extension in R5).
    pub comment: Option<String>,
    /// `target`.
    pub targets: Vec<Target>,
}

/// `group.unmapped.mode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnmappedMode {
    /// `use-source-code` (R5) / `provided` (R4): the source code itself.
    Provided,
    /// `fixed`: one code for every unmapped source.
    Fixed,
    /// `other-map`: consult another map.
    OtherMap,
}

impl UnmappedMode {
    /// From an R4 or R5 mode code.
    #[must_use]
    pub fn parse(code: &str) -> Option<Self> {
        Some(match code {
            "provided" | "use-source-code" => Self::Provided,
            "fixed" => Self::Fixed,
            "other-map" => Self::OtherMap,
            _ => return None,
        })
    }
}

/// `group.unmapped`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unmapped {
    /// `mode`.
    pub mode: UnmappedMode,
    /// `code`, for `fixed`.
    pub code: Option<String>,
    /// `valueSet` (R5), for `fixed`: every code in it is a target.
    pub value_set: Option<String>,
    /// `display`, for `fixed`.
    pub display: Option<String>,
    /// `relationship` (R5), for `fixed` and `provided`.
    pub relationship: Option<Relationship>,
    /// `url` (R4) / `otherMap` (R5), for `other-map`.
    pub other_map: Option<String>,
}

/// One `group`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    /// `source`, the source code system.
    pub source: Option<String>,
    /// `sourceVersion`, or the version of an R5 `source` canonical.
    pub source_version: Option<String>,
    /// `target`, the target code system.
    pub target: Option<String>,
    /// `targetVersion`, or the version of an R5 `target` canonical.
    pub target_version: Option<String>,
    /// `element`.
    pub elements: Vec<Element>,
    /// `unmapped`.
    pub unmapped: Option<Unmapped>,
}

/// What `$translate` needs of a `ConceptMap`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConceptMapModel {
    /// `id`: the logical id the resource was authored with, when it carries
    /// one (<https://hl7.org/fhir/R4B/resource.html#id>). The server reads the
    /// resource at it.
    pub id: Option<String>,
    /// `url`.
    pub url: String,
    /// `version`.
    pub version: Option<String>,
    /// `name`.
    pub name: Option<String>,
    /// `title`.
    pub title: Option<String>,
    /// `status`.
    pub status: String,
    /// `versionAlgorithm[x]`, when it is a coded algorithm (R5 and R6, and the
    /// cross-version extension in R4 and R4B).
    pub version_algorithm: Option<crate::version_algorithm::VersionAlgorithm>,
    /// `experimental`, when stated.
    pub experimental: Option<bool>,
    /// `date`: when the resource last changed.
    pub date: Option<String>,
    /// `publisher`.
    pub publisher: Option<String>,
    /// `description`, as the Markdown it was written in.
    pub description: Option<String>,
    /// `source[x]` (R4) / `sourceScope[x]` (R5): the source value set.
    pub source_scope: Option<String>,
    /// `target[x]` (R4) / `targetScope[x]` (R5): the target value set.
    pub target_scope: Option<String>,
    /// `group`.
    pub groups: Vec<Group>,
}

impl ConceptMapModel {
    /// An active map a code system builds from its own content: `url` at
    /// `version`, named `name`, with one `group`.
    #[must_use]
    pub fn implicit(url: &str, version: &str, name: String, group: Group) -> Self {
        Self {
            id: None,
            url: url.to_owned(),
            version: Some(version.to_owned()),
            name: Some(name),
            title: None,
            status: String::from("active"),
            version_algorithm: None,
            experimental: None,
            date: None,
            publisher: None,
            description: None,
            source_scope: None,
            target_scope: None,
            groups: vec![group],
        }
    }
}

/// A `ConceptMap` the model cannot represent.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ModelError {
    /// The resource has no `url`.
    #[error("the ConceptMap has no url")]
    NoUrl,
    /// A target names a relationship the specification does not define.
    #[error("target `{target}` of `{element}` has unknown relationship `{code}`")]
    Relationship {
        /// The element code.
        element: String,
        /// The target code.
        target: String,
        /// The code given.
        code: String,
    },
    /// `unmapped.mode` is not defined.
    #[error("unknown unmapped mode `{0}`")]
    UnmappedMode(String),
}

/// One concept a system names in place of an inactive one.
///
/// SNOMED CT states these in its historical association reference sets, so a
/// translation of a retired concept answers with its successor
/// (<https://hl7.org/fhir/R4B/snomedct.html>).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Successor {
    /// The code that stands in for the inactive one.
    pub code: String,
    /// Its display.
    pub display: Option<String>,
    /// The relationship the association asserts.
    pub relationship: Relationship,
    /// The canonical of the implicit concept map the association forms.
    pub map: String,
}

/// Which of an implicit concept map's mappings a caller needs.
///
/// Reading the `ConceptMap` resource needs every one; `$translate` needs the
/// mappings from one code, and a reverse translation the mappings to one
/// (<https://hl7.org/fhir/R4B/conceptmap-operation-translate.html>). An
/// implicit map is built on demand out of a system's own content, so the
/// selection is what keeps a translation costing the size of its answer
/// rather than the size of the map. No specification governs it: our own
/// design.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapSelection<'a> {
    /// Every mapping the map states.
    Whole,
    /// The mappings from this code, as the elements that carry them.
    Source(&'a str),
    /// The mappings to this code, as the elements that carry them.
    ///
    /// An element that also targets other codes keeps only the targets that
    /// carry this one, which is what a reverse translation reads.
    Target(&'a str),
}
