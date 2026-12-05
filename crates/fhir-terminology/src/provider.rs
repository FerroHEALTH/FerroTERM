// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The code system provider seam.
//!
//! Every code system reaches the operations through [`CodeSystemProvider`]:
//! an opaque concept handle, the FHIR `CodeSystem` metadata as its capability
//! declaration (<https://hl7.org/fhir/R4B/codesystem.html>), and the reads the
//! operations need. Storage stays behind the provider; the compose layer,
//! paging, and dedup live once above it.

pub mod code_system;
pub mod coding_extension;
pub mod compose;
pub mod concept_map;
pub mod declaration;
pub mod error;
pub mod filter;
pub mod hierarchy;
pub mod source;

use std::fmt;

use roaring::RoaringBitmap;

use concept_graph::subsumption::Outcome;

use compose::{Compose, ImplicitMetadata};
use declaration::Declaration;
use error::ProviderError;
use filter::Filter;
use hierarchy::Hierarchy;

/// An opaque handle to one concept of one code system version.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Concept(u32);

impl Concept {
    /// A handle over a dense index.
    #[must_use]
    pub const fn new(index: u32) -> Self {
        Self(index)
    }

    /// The dense index.
    #[must_use]
    pub const fn index(self) -> u32 {
        self.0
    }
}

/// A set of concept handles, in sorted order.
pub type ConceptSet = RoaringBitmap;

/// Every ordinal below `concepts`, the selection a system's whole content is.
///
/// A range fills roaring's containers whole
/// (<https://docs.rs/roaring/0.11.5/roaring/struct.RoaringBitmap.html#method.insert_range>),
/// which an insert per ordinal does not.
#[must_use]
pub fn every(concepts: u32) -> ConceptSet {
    let mut set = ConceptSet::new();
    set.insert_range(0..concepts);
    set
}

/// Who a code system version is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    /// The canonical system URI (`CodeSystem.url`).
    pub url: String,
    /// The version string (`CodeSystem.version`).
    pub version: String,
    /// The computer-friendly name (`CodeSystem.name`).
    pub name: Option<String>,
    /// A human title (`CodeSystem.title`).
    pub title: Option<String>,
    /// Whether a version is needed to interpret a code (`CodeSystem.versionNeeded`).
    pub version_needed: bool,
}

/// A located code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Located {
    /// The concept.
    pub concept: Concept,
    /// The code as the system spells it, which differs from the input for a
    /// case-insensitive or normalized match.
    pub code: String,
}

/// The standing of a code system as a resource: its publication status and
/// the terminology ecosystem's notes on referencing it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Standing {
    /// `CodeSystem.status` (`draft`, `active`, `retired`, `unknown`).
    pub status: String,
    /// `CodeSystem.experimental`.
    pub experimental: bool,
    /// The `structuredefinition-standards-status` extension's code, when set.
    pub standards_status: Option<String>,
}

impl Default for Standing {
    fn default() -> Self {
        Self {
            status: String::from("active"),
            experimental: false,
            standards_status: None,
        }
    }
}

/// How binding a concept's display is when a client asserts another.
///
/// The terminology ecosystem sets the three readings for the codes of a
/// reserved code space (<https://hl7.org/fhir/uv/tx-ecosystem/requirements.html>,
/// `CodeSystem` supplements).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum DisplayStanding {
    /// The system defines the display: another one is an error.
    #[default]
    Defined,
    /// A supplement that is not global gives the display, "but not the only
    /// correct one": another one is a warning.
    Suggested,
    /// The default display of a reserved code space, "a placeholder: another
    /// display is not an error or a warning".
    Placeholder,
    /// A grammar generates the display (an ICF qualified code): an
    /// extension-codes supplement's display for the code replaces it, "but the
    /// display the grammar generates stays a valid display".
    Generated,
}

/// The status of a concept, for `inactive` and `abstract` on the wire.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[expect(
    clippy::struct_field_names,
    reason = "`standards_status` is the name of the FHIR extension it carries"
)]
pub struct Status {
    /// The concept's `structuredefinition-standards-status` code, when set
    /// (`deprecated`, `withdrawn`, ...): a note beside an active concept.
    pub standards_status: Option<String>,
    /// Whether the concept is active.
    pub active: bool,
    /// Why it is inactive, as the system states it.
    pub inactive_reason: Option<String>,
    /// A status the system states for an active concept that warrants a
    /// warning and leaves it active (LOINC's `TRIAL` and `DISCOURAGED`), which
    /// `$validate-code` reports as its `status` output.
    pub noted_status: Option<String>,
    /// Whether the concept is abstract (`notSelectable`).
    pub abstract_concept: bool,
}

/// The `use` of a designation (`ValueSet.expansion.contains.designation.use`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesignationUse {
    /// The system of the use code.
    pub system: String,
    /// The use code.
    pub code: String,
    /// The display of the use code.
    pub display: Option<String>,
}

/// One designation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Designation {
    /// The BCP 47 language.
    pub language: Option<String>,
    /// The use.
    pub use_: Option<DesignationUse>,
    /// The text.
    pub value: String,
    /// The designation's `structuredefinition-standards-status` code, when
    /// set: a `withdrawn` or `deprecated` designation is no longer a correct
    /// display.
    pub standards_status: Option<String>,
}

/// A typed property value (`Parameters.parameter.part.value[x]` of `$lookup`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PropertyValue {
    /// A `code`.
    Code(String),
    /// A `uri`.
    Uri(String),
    /// A `Coding`.
    Coding {
        /// The system.
        system: String,
        /// The code.
        code: String,
        /// The display.
        display: Option<String>,
    },
    /// A `string`.
    String(String),
    /// An `integer`.
    Integer(i64),
    /// A `boolean`.
    Boolean(bool),
    /// A `dateTime`, in its lexical form.
    DateTime(String),
    /// A `decimal`, in its lexical form.
    Decimal(String),
}

impl PropertyValue {
    /// The value as text, the form filters compare against.
    #[must_use]
    pub fn as_text(&self) -> String {
        match self {
            Self::Code(text)
            | Self::Uri(text)
            | Self::String(text)
            | Self::DateTime(text)
            | Self::Decimal(text) => text.clone(),
            Self::Coding { code, .. } => code.clone(),
            Self::Integer(value) => value.to_string(),
            Self::Boolean(value) => value.to_string(),
        }
    }
}

/// One property of a concept.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Property {
    /// The property code.
    pub code: String,
    /// The value; none for a property whose content is its subproperties (`0..1`).
    pub value: Option<PropertyValue>,
    /// A human description of the value (`$lookup` `property.description`).
    pub description: Option<String>,
    /// The parts of a structured value (`$lookup` `property.subproperty`).
    pub subproperties: Vec<Subproperty>,
    /// The designations the value carries (the ecosystem's `property.designation`).
    pub designations: Vec<Designation>,
}

/// One part of a structured property value (`property.subproperty`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subproperty {
    /// The part's code.
    pub code: String,
    /// The part's value.
    pub value: PropertyValue,
    /// A human description of the part.
    pub description: Option<String>,
    /// The part's own parts, one level down: an ICD-11 `/` member's own
    /// `postcoordination` under its `value` (ecosystem IG, `icd-11.md`, Properties).
    pub subproperties: Vec<NestedSubproperty>,
}

/// A part of a [`Subproperty`] (`property.subproperty.subproperty`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NestedSubproperty {
    /// The part's code.
    pub code: String,
    /// The part's value; none for a part whose content is its own parts.
    pub value: Option<PropertyValue>,
    /// A human description of the part.
    pub description: Option<String>,
    /// The part's own parts.
    pub subproperties: Vec<LeafSubproperty>,
}

/// A part of a [`NestedSubproperty`], the deepest level `$lookup` carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeafSubproperty {
    /// The part's code.
    pub code: String,
    /// The part's value.
    pub value: PropertyValue,
    /// A human description of the part.
    pub description: Option<String>,
}

/// One code system version behind the seam.
pub trait CodeSystemProvider: fmt::Debug + Send + Sync {
    /// Who this version is.
    fn identity(&self) -> &Identity;

    /// What it declares.
    fn declaration(&self) -> &Declaration;

    /// The `CodeSystem` resource this provider was built from, when it was
    /// built from one; `None` for a system the server holds behind an index.
    ///
    /// A read of the instance renders this when it is `Some`, so a system
    /// whose `content` says its concepts are in the resource answers with
    /// them (<https://hl7.org/fhir/R4B/codesystem-content-mode.html>).
    fn code_system(&self) -> Option<&code_system::CodeSystemModel> {
        None
    }

    /// Finds a code; `Ok(None)` when the system has no such code.
    ///
    /// # Errors
    ///
    /// Returns [`ProviderError::Storage`] when the substrate fails; a code that
    /// is absent is never an error.
    fn locate(&self, code: &str) -> Result<Option<Located>, ProviderError>;

    /// The code of a concept.
    ///
    /// # Errors
    ///
    /// Returns [`ProviderError::Storage`] when the substrate fails.
    fn code(&self, concept: Concept) -> Result<Option<String>, ProviderError>;

    /// The display in `language`, or the system's default display.
    ///
    /// # Errors
    ///
    /// Returns [`ProviderError::Storage`] when the substrate fails.
    fn display(
        &self,
        concept: Concept,
        language: Option<&str>,
    ) -> Result<Option<String>, ProviderError>;

    /// The display of `concept` as the request spelled it, `spelling`: a
    /// system whose display follows the spelling (an ICD-11 expression,
    /// rendered as written) answers from it, every other one as
    /// [`CodeSystemProvider::display`].
    ///
    /// # Errors
    ///
    /// Returns [`ProviderError::Storage`] when the substrate fails.
    fn spelled_display(
        &self,
        concept: Concept,
        _spelling: &str,
        language: Option<&str>,
    ) -> Result<Option<String>, ProviderError> {
        self.display(concept, language)
    }

    /// The formal definition, if the system has one.
    ///
    /// # Errors
    ///
    /// Returns [`ProviderError::Storage`] when the substrate fails.
    fn definition(&self, _concept: Concept) -> Result<Option<String>, ProviderError> {
        Ok(None)
    }

    /// Whether `code` is written in the code system's compositional grammar.
    ///
    /// A provider that declares [`Compositional::Defined`](declaration::Compositional::Defined) recognises the shape
    /// of an expression it does not evaluate, so an operation refuses the code
    /// as a grammar this server does not serve rather than as a concept the
    /// code system does not have. Every other provider answers `false`: one
    /// that declares [`Compositional::Supported`](declaration::Compositional::Supported) locates such a code instead.
    fn is_expression(&self, _code: &str) -> bool {
        false
    }

    /// Why `code` is not a code of this system, when the system can say more
    /// than "absent".
    ///
    /// A system whose compositional grammar this server evaluates knows
    /// whether a code it refused was malformed and where, or well formed and
    /// naming a concept the version does not define. The `$validate-code`
    /// message carries the answer instead of "unknown code" alone.
    fn rejection(&self, _code: &str) -> Option<String> {
        None
    }

    /// What the system makes of the extension `url` with `value` on a
    /// `Coding` that `sent` the code located as `located`; a system that
    /// defines no coding extensions answers [`coding_extension::Verdict::Undefined`].
    ///
    /// # Errors
    ///
    /// Returns [`ProviderError`] when the substrate fails.
    fn coding_extension(
        &self,
        _url: &str,
        _sent: &str,
        _located: &Located,
        _value: Option<&str>,
    ) -> Result<coding_extension::Verdict, ProviderError> {
        Ok(coding_extension::Verdict::Undefined)
    }

    /// The codings the extension `url` is defined for, when this system's
    /// family defines it; a system that defines none answers `None`.
    fn coding_extension_scope(&self, _url: &str) -> Option<coding_extension::Scope> {
        None
    }

    /// What a code the system accepts breaks of its recommendations, each a
    /// warning `$validate-code` reports beside a `true` result; a system with
    /// no such rules has none.
    ///
    /// # Errors
    ///
    /// Returns [`ProviderError`] when the substrate fails.
    fn advisories(&self, _concept: Concept) -> Result<Vec<String>, ProviderError> {
        Ok(Vec::new())
    }

    /// Whether an include with `filters` admits post-coordinated expressions
    /// into its selection.
    ///
    /// A value set states post-coordination with a filter its code system
    /// defines, so the system reads its own; the compose layer only asks.
    fn admits_post_coordination(&self, _filters: &[Filter]) -> bool {
        false
    }

    /// The system's name in `language`, when it names itself in more than one
    /// language; `None` leaves the name to its identity.
    fn name_in(&self, _language: Option<&str>) -> Option<String> {
        None
    }

    /// The warnings a `$lookup` that asks for the display in `requested` (a
    /// `displayLanguage`) carries; a system with no such rule has none.
    fn lookup_warnings(&self, _requested: Option<&str>) -> Vec<String> {
        Vec::new()
    }

    /// The language of the system's own displays (`CodeSystem.language`),
    /// when the system states one.
    fn language(&self) -> Option<&str> {
        None
    }

    /// The built index this version was read from, when the server read one.
    ///
    /// A system posted as a `CodeSystem` resource and a registry the binary
    /// carries answer `None`, so the capability statement declares nothing for
    /// them rather than an invented artifact.
    fn artifact(&self) -> Option<&source::Source> {
        None
    }

    /// The system's standing as a resource; active and unremarkable unless the
    /// system states otherwise.
    fn standing(&self) -> Standing {
        Standing::default()
    }

    /// Active or inactive, abstract or not.
    ///
    /// # Errors
    ///
    /// Returns [`ProviderError::Storage`] when the substrate fails.
    fn status(&self, concept: Concept) -> Result<Status, ProviderError>;

    /// Every inactive concept, for `activeOnly` and `compose.inactive = false`
    /// over a large selection.
    ///
    /// The default scans every concept's status; a provider with a cheaper
    /// answer overrides.
    ///
    /// # Errors
    ///
    /// Returns [`ProviderError::NotEnumerable`] when the system cannot
    /// enumerate, and [`ProviderError::Storage`] when the substrate fails.
    fn inactive(&self) -> Result<ConceptSet, ProviderError> {
        filter::inactive_by_status(self)
    }

    /// The concepts an expansion for use outside a user interface leaves out:
    /// the abstract (`notSelectable`) groupers, for `excludeNotForUI`
    /// (<https://hl7.org/fhir/R4B/valueset-operation-expand.html>).
    ///
    /// The default scans every concept's status; a provider with a cheaper
    /// answer overrides.
    ///
    /// # Errors
    ///
    /// Returns [`ProviderError::NotEnumerable`] when the system cannot
    /// enumerate, and [`ProviderError::Storage`] when the substrate fails.
    fn not_for_ui(&self) -> Result<ConceptSet, ProviderError> {
        let mut abstract_concepts = ConceptSet::new();
        for index in self.all()? {
            if self.status(Concept::new(index))?.abstract_concept {
                abstract_concepts.insert(index);
            }
        }
        Ok(abstract_concepts)
    }

    /// Whether `concept` is a post-coordinated expression the system composed
    /// on request, for `excludePostCoordinated`; a system without a grammar
    /// has none.
    fn is_postcoordinated(&self, _concept: Concept) -> bool {
        false
    }

    /// How binding the display of `concept` is; the default is a display
    /// the system defines.
    ///
    /// # Errors
    ///
    /// Returns [`ProviderError::Storage`] when the substrate fails.
    fn display_standing(&self, _concept: Concept) -> Result<DisplayStanding, ProviderError> {
        Ok(DisplayStanding::Defined)
    }

    /// Every designation, optionally only those in `language`.
    ///
    /// # Errors
    ///
    /// Returns [`ProviderError::Storage`] when the substrate fails.
    fn designations(
        &self,
        concept: Concept,
        language: Option<&str>,
    ) -> Result<Vec<Designation>, ProviderError>;

    /// Every property.
    ///
    /// # Errors
    ///
    /// Returns [`ProviderError::Storage`] when the substrate fails.
    fn properties(&self, concept: Concept) -> Result<Vec<Property>, ProviderError>;

    /// The hierarchy, for a system that declares subsumption.
    fn hierarchy(&self) -> Option<&dyn Hierarchy> {
        None
    }

    /// Every concept, for a system that can enumerate.
    ///
    /// # Errors
    ///
    /// Returns [`ProviderError::NotEnumerable`] for a grammar-defined system.
    fn all(&self) -> Result<ConceptSet, ProviderError>;

    /// The concepts with a designation whose words start with the words of `text`.
    ///
    /// # Errors
    ///
    /// Returns [`ProviderError::Storage`] when the substrate fails.
    fn search(&self, text: &str, language: Option<&str>) -> Result<ConceptSet, ProviderError>;

    /// The compose an implicit value set URI of this system denotes, when the
    /// system defines implicit value sets and `url` is one of them.
    ///
    /// `None` when the URI is not an implicit value set of this system; the
    /// error when it is malformed. The default declares none.
    fn implicit_value_set(&self, _url: &str) -> Option<Result<Compose, ProviderError>> {
        None
    }

    /// The metadata of the implicit value set `url` denotes: the fields the
    /// returned `ValueSet` carries beside its compose. The default carries
    /// none; a system whose implicit sets have a version or a name of their
    /// own says so.
    fn implicit_metadata(&self, _url: &str) -> ImplicitMetadata {
        ImplicitMetadata::default()
    }

    /// Whether this version answers to `version` beside the one
    /// `identity().version` states: an alias the code system's own version
    /// scheme defines. The default declares none, so only the stated version
    /// and the ecosystem's `x` patterns resolve.
    fn answers_version(&self, _version: &str) -> bool {
        false
    }

    /// The property codes answered only where a request names them or asks
    /// for `*`: "If no properties are specified, the server chooses what to
    /// return" (`OperationDefinition/CodeSystem-lookup`). The default is none.
    fn requested_properties(&self) -> &[&'static str] {
        &[]
    }

    /// The property codes this provider generates on request.
    ///
    /// Each is answered by [`CodeSystemProvider::generated_property`] and only
    /// where the request named it. The default generates none.
    fn generated_properties(&self) -> &[&'static str] {
        &[]
    }

    /// The property `name` of `concept`, generated rather than read.
    ///
    /// A property a request has to ask for by name, because generating it
    /// costs more than reading one. `$lookup` names what it wants, and "if no
    /// properties are specified, the server chooses what to return"
    /// (<https://hl7.org/fhir/R5/codesystem-operation-lookup.html>, the
    /// `property` parameter), so a request that names none is answered without
    /// paying for these. The default generates none.
    ///
    /// # Errors
    ///
    /// Returns [`ProviderError::Storage`] when the substrate fails.
    fn generated_property(
        &self,
        _concept: Concept,
        _name: &str,
    ) -> Result<Option<Property>, ProviderError> {
        Ok(None)
    }

    /// The `postcoordination` properties of `concept` with every axis it
    /// declares, valued or not, each carrying `required`,
    /// `allowMultipleValues` and `valueSet` beside `axis` and its values: the
    /// `$lookup` answer to `post-coordination-metadata=true` (the ecosystem
    /// IG's ICD-11 page, Properties). `None` for a system with no
    /// postcoordination axes, the default.
    ///
    /// # Errors
    ///
    /// Returns [`ProviderError`] when the substrate fails.
    fn postcoordination_metadata(
        &self,
        _concept: Concept,
    ) -> Result<Option<Vec<Property>>, ProviderError> {
        Ok(None)
    }

    /// The property codes this code system's specification defines that this
    /// server does not compute.
    ///
    /// `$lookup` refuses a `property` naming one of these with
    /// `not-supported`, so a client can tell a property this server will not
    /// compute from a concept that has nothing to say
    /// (<https://hl7.org/fhir/R5/codesystem-operation-lookup.html>, the
    /// `property` parameter). The default declares none.
    fn unserved_properties(&self) -> &[&'static str] {
        &[]
    }

    /// The concepts this system names in place of an inactive one, from its
    /// own historical associations. The default declares none.
    ///
    /// # Errors
    ///
    /// Returns [`ProviderError::Storage`] when the substrate fails.
    fn successors(&self, _concept: Concept) -> Result<Vec<concept_map::Successor>, ProviderError> {
        Ok(Vec::new())
    }

    /// The `ConceptMap` an implicit concept map URI of this system denotes,
    /// carrying the elements `selection` asks for.
    ///
    /// `None` when the URI is not an implicit concept map of this system; the
    /// error when it is malformed or names a map the system does not hold.
    /// A narrowed `selection` returns the whole map with the mappings it
    /// excludes left out and every other field unchanged, so a caller reads
    /// the same answer either way. The default declares none.
    fn implicit_concept_map(
        &self,
        _url: &str,
        _selection: concept_map::MapSelection<'_>,
    ) -> Option<Result<concept_map::ConceptMapModel, ProviderError>> {
        None
    }

    /// The URIs of the implicit concept maps this system defines from codes of
    /// `source` to codes of `target`, each a code system URI, `target` with an
    /// optional `|version`; a `$translate` that names no map finds them by the
    /// systems it names. The default declares none.
    ///
    /// # Errors
    ///
    /// Returns [`ProviderError`] when the substrate fails.
    fn implicit_concept_maps(
        &self,
        _source: &str,
        _target: &str,
    ) -> Result<Vec<String>, ProviderError> {
        Ok(Vec::new())
    }

    /// Why the implicit concept map `url` translates `code` to nothing, if known.
    ///
    /// # Errors
    ///
    /// Returns [`ProviderError`] when the substrate fails.
    fn untranslated(&self, _url: &str, _code: &str) -> Result<Option<String>, ProviderError> {
        Ok(None)
    }

    /// The concepts a filter selects.
    ///
    /// The default answers the generic operators on `concept` and `code`, the
    /// hierarchy operators when the system declares subsumption, and `=`,
    /// `in`, `not-in`, `regex`, `exists` over declared properties by scanning
    /// every concept; a provider overrides for its own filters and indexes.
    ///
    /// # Errors
    ///
    /// Returns [`ProviderError::UnsupportedFilter`] for an operator or property
    /// the system does not answer, and the value errors of the operators.
    fn filter(&self, filter: &Filter) -> Result<ConceptSet, ProviderError> {
        filter::evaluate(self, filter)
    }

    /// The concepts `filter` selects when what it selects depends on the
    /// display language of the request (`requested`, its `displayLanguage`);
    /// `None` for a filter that does not, which [`Self::filter`] answers.
    ///
    /// # Errors
    ///
    /// Returns the errors of [`Self::filter`].
    fn filter_in_language(
        &self,
        _filter: &Filter,
        _requested: Option<&str>,
    ) -> Option<Result<ConceptSet, ProviderError>> {
        None
    }

    /// The concepts every filter of one include selects, all of them.
    ///
    /// The default intersects [`CodeSystemProvider::filter`] per filter; a
    /// system whose filters only make sense together (a registry flag that
    /// bounds an otherwise unbounded grammar) overrides.
    ///
    /// # Errors
    ///
    /// Returns the errors of [`CodeSystemProvider::filter`], and
    /// [`ProviderError::NotEnumerable`] when the filters do not bound the set.
    fn filter_all(&self, filters: &[Filter]) -> Result<ConceptSet, ProviderError> {
        let Some((first, rest)) = filters.split_first() else {
            return self.all();
        };
        let mut set = self.filter(first)?;
        for filter in rest {
            set &= self.filter(filter)?;
        }
        Ok(set)
    }

    /// Whether an expansion of this system may nest a concept's children
    /// inside it (`ValueSet.expansion.contains.contains`).
    ///
    /// The default nests a system held as a resource and keeps one the server
    /// enumerates flat, since a polyhierarchy repeats a concept in every tree
    /// that holds it; a provider whose hierarchy is a strict tree says so.
    fn nests(&self) -> bool {
        self.declaration().content != declaration::ContentMode::NotPresent
    }

    /// Whether the codes `filters` admit go beyond the concepts
    /// [`CodeSystemProvider::filter_all`] returns for them.
    ///
    /// A selection over a system that builds unboundedly many codes on a finite
    /// base enumerates the base and not the forms built on it, so its expansion
    /// is incomplete and `$expand` marks it: "if the value set itself is
    /// unbounded due to the inclusion of post-coordinated value sets (e.g.
    /// SNOMED CT, UCUM), then the extension
    /// `http://hl7.org/fhir/StructureDefinition/valueset-unclosed` can be used
    /// to indicate that the expansion is incomplete"
    /// (<https://hl7.org/fhir/R4B/valueset-operation-expand.html>, Notes). The
    /// default is a complete selection, and each provider decides for itself;
    /// an include that names its concepts never asks, because the codes it
    /// lists are the members.
    fn unclosed(&self, _filters: &[Filter]) -> bool {
        false
    }

    /// Why a selection this system leaves unclosed is unclosed, for
    /// `valueset-unclosed-reason` beside the mark.
    ///
    /// The default states no reason, and `$expand` then carries the mark
    /// alone.
    fn unclosed_reason(&self) -> Option<String> {
        None
    }

    /// The order this system states for what `filters` select.
    ///
    /// `None` leaves the selection in concept order, which is what a system
    /// whose ordinals already sort by code wants. A system that interns a code
    /// as it meets it has no such order, so it states one here and the
    /// expansion pages it that way.
    ///
    /// # Errors
    ///
    /// Returns the errors of [`CodeSystemProvider::filter_all`].
    fn filter_ordered(&self, _filters: &[Filter]) -> Result<Option<Vec<u32>>, ProviderError> {
        Ok(None)
    }

    /// Whether `concept` satisfies `filter`, without enumerating the set.
    ///
    /// The default evaluates the filter and tests membership; a grammar system
    /// answers from the concept alone.
    ///
    /// # Errors
    ///
    /// Returns the errors of [`CodeSystemProvider::filter`].
    fn filter_matches(&self, concept: Concept, filter: &Filter) -> Result<bool, ProviderError> {
        filter::selected_by(self, concept, filter)
    }

    /// The subsumption of `a` over `b` when the system decides it without a
    /// materialized hierarchy (a grammar whose parameters narrow a code).
    ///
    /// `None` leaves the answer to [`CodeSystemProvider::hierarchy`].
    ///
    /// # Errors
    ///
    /// Returns [`ProviderError::CannotDetermine`] when the system cannot say.
    fn subsumes(&self, _a: Concept, _b: Concept) -> Result<Option<Outcome>, ProviderError> {
        Ok(None)
    }
}
