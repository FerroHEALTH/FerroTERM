// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! `CodeSystem/$lookup` in the terms every served FHIR version shares.
//!
//! The input is the union of the parameters the versions declare
//! (<https://hl7.org/fhir/R4B/codesystem-operation-lookup.html>,
//! <https://hl7.org/fhir/R5/codesystem-operation-lookup.html>), the outcome the
//! provider's own designations and properties; the wire layer of each version
//! maps them into that version's generated contract.

use super::{CodingRef, Invocation, OperationError, locate, resolve};
use crate::language;
use crate::provider::code_system::NOT_SELECTABLE;
use crate::provider::subproperty::Subproperty;
use crate::provider::{
    CodeSystemProvider, Concept, Designation, DesignationUse, Identity, Property, PropertyValue,
};
use crate::registry::Registry;

/// The `$lookup` parameters `property` never repeats: they are output
/// parameters of their own.
const NAMED_ELSEWHERE: [&str; 6] = ["url", "system", "name", "version", "display", "designation"];

/// The `property` value that asks for every property.
const EVERY_PROPERTY: &str = "*";

/// The property that carries a concept's definition.
const DEFINITION: &str = "definition";

/// The property that asks for the concept a `source` Coding names, as a
/// `$lookup` of it answers (tx-ecosystem IG, `icd-11.md`, The Foundation link).
const SOURCE_DETAILS: &str = "source.details";

/// The property whose Coding `source.details` looks up.
const SOURCE: &str = "source";

/// The property codes the `$lookup` `property` parameter names for every code
/// system (<https://hl7.org/fhir/R4B/codesystem-operation-lookup.html>,
/// <https://hl7.org/fhir/R5/codesystem-operation-lookup.html>).
const NAMED_BY_LOOKUP: [&str; 8] = [
    "url",
    "name",
    "version",
    "display",
    "definition",
    "designation",
    "parent",
    "child",
];

/// The concept property codes the specification itself defines, which R5's
/// `property` parameter admits beside a code system's own
/// (<https://hl7.org/fhir/R5/codesystem.html#defined-props>, the
/// `http://hl7.org/fhir/concept-properties` code system).
const DEFINED_BY_SPECIFICATION: [&str; 13] = [
    "status",
    "inactive",
    "effectiveDate",
    "deprecated",
    "deprecationDate",
    "retirementDate",
    "notSelectable",
    "parent",
    "child",
    "partOf",
    "synonym",
    "comment",
    "itemWeight",
];

/// The designation use of the display, from HL7's terminology maintenance
/// vocabulary (<https://terminology.hl7.org/CodeSystem-hl7TermMaintInfra.html>).
pub(crate) const PREFERRED_FOR_LANGUAGE: (&str, &str, &str) = (
    "http://terminology.hl7.org/CodeSystem/hl7TermMaintInfra",
    "preferredForLanguage",
    "Preferred For Language",
);

/// The input of `$lookup`: `code` with `system` (and `version`), or `coding`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LookupInput {
    /// The code.
    pub code: Option<String>,
    /// The code system URI.
    pub system: Option<String>,
    /// The code system version.
    pub version: Option<String>,
    /// The coding, instead of `code` and `system`.
    pub coding: Option<CodingRef>,
    /// The language of the display (a BCP 47 range list).
    pub display_language: Option<String>,
    /// The properties asked for; empty or `*` is every one.
    pub properties: Vec<String>,
    /// The supplements to apply (R5 `useSupplement`), by canonical.
    pub use_supplement: Vec<String>,
    /// `post-coordination-metadata`: every postcoordination axis, valued or
    /// not, with its metadata (the ecosystem IG's ICD-11 page, Properties).
    pub post_coordination_metadata: bool,
}

/// The outcome of `$lookup`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LookupOutcome {
    /// The code as the request sent it (`code`, the ecosystem's output).
    pub code: String,
    /// The code system URI (`system`, the ecosystem's output).
    pub system: String,
    /// Whether the concept is abstract, `notSelectable` (`abstract`, the
    /// ecosystem's output).
    pub abstract_concept: bool,
    /// The code system's name, else its title, else its URI.
    pub name: String,
    /// The version served.
    pub version: Option<String>,
    /// The display in the chosen language.
    pub display: String,
    /// `definition`: the meaning of the concept, when the system states one
    /// and the request asks for it.
    pub definition: Option<String>,
    /// The designations, when asked for, filtered by the `lang.x` properties
    /// asked for; the display is among them with its language.
    pub designations: Vec<Designation>,
    /// The properties asked for, `definition` among them when the concept has one.
    pub properties: Vec<Property>,
    /// The supplements the answer drew on, versioned: the ones the request
    /// named and the global ones of the system (`used-supplement`, the
    /// ecosystem's output).
    pub used_supplements: Vec<String>,
    /// The warnings the system attaches to the answer, such as a
    /// `displayLanguage` it publishes no content in (`warning`, the
    /// ecosystem's output for ICD-11).
    pub warnings: Vec<String>,
}

/// What the `property` parameters ask for.
struct Asked<'a> {
    /// Every property, designations included: nothing named, or `*`.
    all: bool,
    /// The property codes named.
    names: Vec<&'a str>,
    /// The designation languages named through `lang.X`.
    languages: Vec<&'a str>,
}

impl<'a> Asked<'a> {
    fn from(properties: &'a [String]) -> Self {
        let names: Vec<&str> = properties.iter().map(String::as_str).collect();
        Self {
            all: names.is_empty() || names.contains(&EVERY_PROPERTY),
            languages: names
                .iter()
                .filter_map(|p| p.strip_prefix("lang."))
                .collect(),
            names,
        }
    }

    fn property(&self, code: &str) -> bool {
        self.all || self.names.contains(&code)
    }

    /// Whether the request named the property, by its own name or through
    /// `*`, which asks for everything there is.
    ///
    /// A property the provider generates costs more than a read, and a
    /// default the code system leaves unstated adds nothing, so both are
    /// answered only where the request named them. A request naming no
    /// property leaves them out, which is what "the server chooses what to
    /// return" admits.
    fn named(&self, code: &str) -> bool {
        self.names.contains(&code) || self.names.contains(&EVERY_PROPERTY)
    }

    /// Whether the request named the property by its own name.
    fn by_name(&self, code: &str) -> bool {
        self.names.contains(&code)
    }

    // NOTE: the R4B `property` parameter lists `designation` and `lang.X` among
    // the properties a client asks for, so naming other properties only leaves
    // designations out (<https://hl7.org/fhir/R4B/codesystem-operation-lookup.html>).
    fn designations(&self) -> bool {
        self.all || self.names.contains(&"designation") || !self.languages.is_empty()
    }

    fn language(&self, designation: &Designation) -> bool {
        self.languages.is_empty()
            || designation
                .language
                .as_deref()
                .is_some_and(|l| self.languages.iter().any(|w| l.eq_ignore_ascii_case(w)))
    }
}

/// Runs `$lookup`, over the instance's system when invoked on one.
///
/// Which versions offer the instance level is the served version's own
/// `OperationDefinition`, which the router reads; R4 and R4B declare `$lookup`
/// at the type level only
/// (<https://hl7.org/fhir/R4B/codesystem-operation-lookup.html>).
///
/// # Errors
///
/// Returns [`OperationError`] for a missing or contradictory system or code,
/// an unknown system, version, or code, or a provider failure.
pub fn lookup(
    registry: &Registry,
    invocation: &Invocation,
    input: &LookupInput,
) -> Result<LookupOutcome, OperationError> {
    language::check(input.display_language.as_deref())?;
    let (system, version, code) = match (&input.coding, input.code.as_deref()) {
        (Some(_), Some(_)) => {
            return Err(OperationError::Invalid(String::from(
                "provide either `system` and `code` or `coding`, not both",
            )));
        }
        (Some(coding), None) => {
            let code = coding.code.as_deref().ok_or_else(|| {
                OperationError::Invalid(String::from("`coding.code` is required"))
            })?;
            (
                coding.system.as_deref(),
                coding.version.as_deref().or(input.version.as_deref()),
                code,
            )
        }
        (None, Some(code)) => (input.system.as_deref(), input.version.as_deref(), code),
        (None, None) => {
            return Err(OperationError::Invalid(String::from(
                "a code is required: `code` with `system`, or `coding`",
            )));
        }
    };
    // NOTE: the R4B definition says "If a code is provided, a system must be
    // provided"; the shared resolver reports the missing system.
    let mut used_supplements = registry.applied_supplements(&input.use_supplement)?;
    let layered = if input.use_supplement.is_empty() {
        None
    } else {
        Some(registry.with_supplements(&input.use_supplement)?)
    };
    let registry = layered.as_ref().unwrap_or(registry);
    let resolved = resolve(registry, invocation, system, version)?;
    let provider = &resolved.provider;
    let located = locate(provider, code).map_err(OperationError::looked_up)?;
    let concept = located.concept;
    let identity = provider.identity();
    let language = language::for_provider(provider.as_ref(), input.display_language.as_deref());
    let display = provider
        .spelled_display(concept, code, language.as_deref())?
        .unwrap_or_else(|| located.code.clone());
    check_properties(provider.as_ref(), &input.properties)?;
    let asked = Asked::from(&input.properties);
    let designations = if asked.designations() {
        designations(
            provider.as_ref(),
            concept,
            &display,
            input.display_language.as_deref(),
            &asked,
        )?
    } else {
        Vec::new()
    };
    report_global_supplements(
        registry,
        identity,
        &located.code,
        &display,
        language.as_deref(),
        &designations,
        &mut used_supplements,
    );
    let mut properties = properties(registry, provider.as_ref(), concept, &asked, input)?;
    if input.display_language.is_some() {
        describe_related(provider.as_ref(), language.as_deref(), &mut properties)?;
    }
    let status = provider.status(concept)?;
    let abstract_concept = status.abstract_concept;
    // NOTE: tx-ecosystem requirements, $lookup: under `property=*` the server SHALL return the standard
    // properties it knows; IG 1.11.0 CHANGELOG, Corrections: a not-selectable code always returns it.
    if (asked.named(NOT_SELECTABLE) || abstract_concept)
        && !properties
            .iter()
            .any(|property| property.code == NOT_SELECTABLE)
    {
        properties.push(Property {
            code: String::from(NOT_SELECTABLE),
            value: Some(PropertyValue::Boolean(abstract_concept)),
            ..Property::default()
        });
    }
    Ok(LookupOutcome {
        // NOTE: every tx-ecosystem `$lookup` case at 9c2bbce echoes the code as sent, as
        // `$validate-code` does (#1418); a system's normal form is its `code` property.
        code: code.to_owned(),
        system: identity.url.clone(),
        abstract_concept,
        name: provider
            .name_in(language.as_deref())
            .or_else(|| identity.name.clone())
            .or_else(|| identity.title.clone())
            .unwrap_or_else(|| identity.url.clone()),
        version: Some(identity.version.clone()).filter(|v| !v.is_empty()),
        display,
        definition: if asked.property(DEFINITION) {
            provider.definition(concept)?
        } else {
            None
        },
        designations,
        properties,
        used_supplements,
        warnings: provider.lookup_warnings(input.display_language.as_deref()),
    })
}

/// Answers `source.details`: `source` carrying what a `$lookup` of the
/// concept its Coding names returns, `definition` and every `parent` as
/// subproperties and that concept's designations as `designation` parts.
///
/// "A request for the property `source.details` returns `source` with what a
/// `$lookup` of that Foundation entity would return, as subproperties:
/// `definition` (string), where it has one, and `parent` (code, a Foundation
/// entity uri; repeats …); and the entity's designations, as `designation`
/// parts" (tx-ecosystem IG, `icd-11.md`, The Foundation link). The named system
/// is looked up at the version this code system serves; a request that does
/// not name `source.details`, or a concept with no `source` Coding, gains
/// nothing.
///
/// # Errors
///
/// Returns [`OperationError::UnknownSystem`] or
/// [`OperationError::UnknownVersion`] when the registry holds no release of
/// the named system at that version, the unknown-code error when that release
/// lacks the concept, or a provider failure.
fn source_details(
    registry: &Registry,
    provider: &dyn CodeSystemProvider,
    concept: Concept,
    asked: &Asked<'_>,
    properties: &mut Vec<Property>,
) -> Result<(), OperationError> {
    if !asked.by_name(SOURCE_DETAILS) {
        return Ok(());
    }
    let Some(PropertyValue::Coding {
        system,
        code,
        display,
    }) = provider
        .properties(concept)?
        .into_iter()
        .find(|property| property.code == SOURCE)
        .and_then(|property| property.value)
    else {
        return Ok(());
    };
    // NOTE: no FHIR or tx-ecosystem text says what to answer when the linked release is not loaded;
    // our own design fails loud, `not-found` naming the system and version, never a bare `source`.
    let version = provider.identity().version.clone();
    let linked = registry.resolve(&system, Some(version.as_str()))?.provider;
    let entity = locate(&linked, &code)
        .map_err(OperationError::looked_up)?
        .concept;
    let mut subproperties = Vec::new();
    if let Some(definition) = linked.definition(entity)? {
        subproperties.push(Subproperty {
            code: String::from(DEFINITION),
            value: PropertyValue::String(definition),
            description: None,
            subproperties: Vec::new(),
        });
    }
    for parent in linked.properties(entity)? {
        if parent.code == "parent"
            && let Some(value) = parent.value
        {
            subproperties.push(Subproperty {
                code: parent.code,
                value,
                description: None,
                subproperties: Vec::new(),
            });
        }
    }
    let mut designations = linked.designations(entity, None)?;
    if let Some(title) = linked.spelled_display(entity, &code, None)?
        && !designations.iter().any(|d| d.value == title)
    {
        designations.push(display_designation(linked.as_ref(), None, &title));
    }
    properties.retain(|property| property.code != SOURCE);
    properties.push(Property {
        code: String::from(SOURCE),
        value: Some(PropertyValue::Coding {
            system,
            code,
            display,
        }),
        description: None,
        subproperties,
        designations,
    });
    Ok(())
}

/// Refuses a requested `property` the code system defines and this server
/// does not generate.
///
/// The input is "A property that the client wishes to be returned in the
/// output. If no properties are specified, the server chooses what to
/// return", and R5 and R6 add that the codes defined by the specification or
/// by the `CodeSystem` "are allowed, and these are returned in the out
/// parameter `property`"
/// (<https://hl7.org/fhir/R5/codesystem-operation-lookup.html>). A code
/// neither defines names nothing the server could return, so it is left out
/// with no issue, as the ecosystem's `simple-lookup-unknown-property` case
/// asks. A property the code system defines and this server does not
/// generate is content it has and cannot give, so that one is `not-supported`
/// and never dropped silently.
///
/// # Errors
///
/// Returns [`OperationError::NotSupported`] for a property the code system
/// defines and this server does not generate.
fn check_properties(
    provider: &dyn CodeSystemProvider,
    properties: &[String],
) -> Result<(), OperationError> {
    let declared = &provider.declaration().properties;
    for property in properties {
        let name = property.as_str();
        if name == EVERY_PROPERTY
            || name.starts_with("lang.")
            || NAMED_BY_LOOKUP.contains(&name)
            || DEFINED_BY_SPECIFICATION.contains(&name)
            || declared.iter().any(|d| d.code == name)
        {
            continue;
        }
        if provider.unserved_properties().contains(&name) {
            return Err(OperationError::NotSupported(format!(
                "property `{name}` of code system `{}` is not generated by this server",
                provider.identity().url
            )));
        }
    }
    Ok(())
}

/// Adds to `used` each global supplement of the looked-up system that gave
/// `code` its display or one of its designations.
///
/// "A server SHALL report a global language pack as a `used-supplement` in
/// `$lookup` and `$expand` when it contributes a display or a designation"
/// (<https://hl7.org/fhir/uv/tx-ecosystem/requirements.html>, `CodeSystem` supplements).
fn report_global_supplements(
    registry: &Registry,
    identity: &Identity,
    code: &str,
    display: &str,
    language: Option<&str>,
    designations: &[Designation],
    used: &mut Vec<String>,
) {
    for global in registry.global_supplements(&identity.url, &identity.version) {
        let canonical = global.canonical();
        if !used.contains(&canonical)
            && global.contributes(code, Some(display), language, designations)
        {
            used.push(canonical);
        }
    }
}

/// The designations of `concept` the `lang.X` properties asked for, with the
/// code system's own display and the display answered among them.
fn designations(
    provider: &dyn CodeSystemProvider,
    concept: Concept,
    display: &str,
    requested: Option<&str>,
    asked: &Asked<'_>,
) -> Result<Vec<Designation>, OperationError> {
    let mut designations = provider.designations(concept, None)?;
    // NOTE: test cases 1.12.0 (`lookup-supplements-hierarchy-child-de`) list the code
    // system's own display, in its own language, beside a supplement's display.
    if let Some(own) = provider.display(concept, None)?
        && !designations.iter().any(|d| d.value == own)
    {
        designations.push(display_designation(provider, None, &own));
    }
    if !designations.iter().any(|d| d.value == display) {
        designations.push(display_designation(provider, requested, display));
    }
    designations.retain(|d| asked.language(d));
    Ok(designations)
}

/// Describes each `parent` and `child` the provider describes by the display
/// of the code it names in `language`, the supplements in use included.
///
/// R4 `CodeSystem-lookup` makes `property.description` the "Human Readable
/// representation of the property value (e.g. display for a code)"
/// (<https://hl7.org/fhir/R4/codesystem-operation-lookup.html>), and test cases
/// 1.12.0 read it as the display in the language asked for, however it is
/// asked for (`language-lookup-en-multi-child-de-param`,
/// `lookup-supplements-hierarchy-grandchild-nolang-fr`). A property the
/// provider leaves undescribed stays so.
fn describe_related(
    provider: &dyn CodeSystemProvider,
    language: Option<&str>,
    properties: &mut [Property],
) -> Result<(), OperationError> {
    for property in properties {
        if property.description.is_some()
            && (property.code == "parent" || property.code == "child")
            && let Some(PropertyValue::Code(code)) = &property.value
            && let Some(located) = provider.locate(code)?
            && let Some(display) = provider.display(located.concept, language)?
        {
            property.description = Some(display);
        }
    }
    Ok(())
}

/// The display as a designation: in the language the system answered in,
/// marked preferred for that language.
pub(super) fn display_designation(
    provider: &dyn CodeSystemProvider,
    requested: Option<&str>,
    display: &str,
) -> Designation {
    let (system, code, use_display) = PREFERRED_FOR_LANGUAGE;
    Designation {
        standards_status: None,
        language: language::answered(provider, requested),
        use_: Some(DesignationUse {
            system: String::from(system),
            code: String::from(code),
            display: Some(String::from(use_display)),
        }),
        value: display.to_owned(),
    }
}

/// The property code of a postcoordination axis (`icd-11.md`, Properties).
const POSTCOORDINATION: &str = "postcoordination";

/// The properties asked for: `definition` first when the concept has one,
/// then every provider property that is not an output parameter of its own.
fn properties(
    registry: &Registry,
    provider: &dyn CodeSystemProvider,
    concept: Concept,
    asked: &Asked<'_>,
    input: &LookupInput,
) -> Result<Vec<Property>, OperationError> {
    let mut properties = Vec::new();
    if asked.property(DEFINITION)
        && let Some(definition) = provider.definition(concept)?
    {
        properties.push(Property {
            code: String::from(DEFINITION),
            value: Some(PropertyValue::String(definition)),
            ..Property::default()
        });
    }
    let requested = provider.requested_properties();
    // NOTE: with `post-coordination-metadata=true` "every axis the code declares is listed -
    // valued or not" with its metadata (tx-ecosystem IG, `icd-11.md`, Properties).
    let axes = if input.post_coordination_metadata {
        provider.postcoordination_metadata(concept)?
    } else {
        None
    };
    let replaced = axes.is_some();
    let listed = provider
        .properties(concept)?
        .into_iter()
        .filter(|property| !replaced || property.code != POSTCOORDINATION)
        .chain(axes.into_iter().flatten());
    for property in listed {
        let code = property.code.as_str();
        let wanted = if requested.contains(&code) {
            asked.named(code)
        } else {
            asked.property(code)
        };
        if NAMED_ELSEWHERE.contains(&code) || !wanted {
            continue;
        }
        properties.push(property);
    }
    // NOTE: the tx-ecosystem IG (requirements, SNOMED CT) returns the normal forms
    // "only when they are asked for by name": not by default, and not for `*`.
    for name in provider.generated_properties() {
        if !asked.by_name(name) {
            continue;
        }
        if let Some(property) = provider.generated_property(concept, name)? {
            properties.push(property);
        }
    }
    source_details(registry, provider, concept, asked, &mut properties)?;
    Ok(properties)
}
