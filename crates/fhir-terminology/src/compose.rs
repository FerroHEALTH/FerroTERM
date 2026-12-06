// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The compose layer: `ValueSet.compose` evaluated once, above every provider.
//!
//! Includes union, criteria within an include intersect, excludes subtract,
//! and a concept appears once per system, version, and code
//! (<https://hl7.org/fhir/R4B/valueset.html#compositions>,
//! <https://hl7.org/fhir/R5/valueset.html#union-intersection>). A flat
//! expansion answers in the order the compose selected: the includes in order,
//! each include's named concepts as it named them and each filter's concepts in
//! the provider's concept order, first occurrence winning. No version fixes an
//! expansion order, and `ValueSet.compose.include.concept` says an expansion
//! typically follows the compose, so this is our own design. Includes and
//! excludes are bitmap algebra; only the page asked for is read from the store.

mod contains;
pub mod negotiation;
mod page;

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::language;
use crate::provider::compose::{Compose, Include};
use crate::provider::declaration::ContentMode;
use crate::provider::{CodeSystemProvider, ConceptSet, error::ProviderError};
use crate::registry::{Registry, ResolveError};
use page::{drop_inactive, drop_not_for_ui, paged};

/// The request-time controls of an expansion (`$expand` parameters).
#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag is a boolean parameter the operation declares, named as it names it"
)]
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Options {
    /// `activeOnly`: drop inactive concepts.
    pub active_only: bool,
    /// `excludeNested`: keep the expansion flat even where the compose admits
    /// the system's hierarchy.
    pub exclude_nested: bool,
    /// `excludeNotForUI`: drop the abstract (`notSelectable`) groupers.
    pub exclude_not_for_ui: bool,
    /// `excludePostCoordinated`: drop post-coordinated expressions.
    pub exclude_post_coordinated: bool,
    /// `filter`: a text search every concept must match by a designation.
    pub text: Option<String>,
    /// `displayLanguage`: the language for `display`.
    pub language: Option<String>,
    /// `offset`.
    pub offset: usize,
    /// `count`; `None` is the whole expansion.
    pub count: Option<usize>,
}

/// One expansion entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// The system.
    pub system: String,
    /// The version served.
    pub version: String,
    /// The code.
    pub code: String,
    /// The display.
    pub display: Option<String>,
    /// Whether the concept is inactive.
    pub inactive: bool,
    /// Whether the concept is abstract.
    pub abstract_concept: bool,
    /// The item's depth in a nested expansion; `0` for a root and for every
    /// item of a flat one.
    pub depth: usize,
    /// Whether the item comes from a value set's stored expansion, for a code
    /// system the server does not hold: no provider answers for it, and it
    /// keeps the version the resource gave it.
    pub stored: bool,
}

/// A code system version an expansion used, for `expansion.parameter`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsedVersion {
    /// The system.
    pub url: String,
    /// The version.
    pub version: String,
    /// Whether the default rule chose it.
    pub defaulted: bool,
}

/// A code system version an expansion drew on whose resource carries only
/// "a subset of the code system"
/// (<https://hl7.org/fhir/R4B/codesystem-content-mode.html>, `fragment`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsedFragment {
    /// The system.
    pub url: String,
    /// The version.
    pub version: String,
}

/// An expansion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expansion {
    /// The number of concepts before paging.
    pub total: u64,
    /// The offset of this page.
    pub offset: usize,
    /// The entries of this page, in the order the compose selected them.
    pub items: Vec<Item>,
    /// The system versions used.
    pub versions: Vec<UsedVersion>,
    /// The system versions used whose resource is a `fragment`, in system
    /// order.
    pub fragments: Vec<UsedFragment>,
    /// Whether `items` carry the system's hierarchy in their depths.
    pub nested: bool,
    /// Whether the compose admits codes this expansion does not list, so the
    /// value set carries `valueset-unclosed`
    /// (<https://hl7.org/fhir/R4B/valueset-operation-expand.html>, Notes).
    pub unclosed: bool,
    /// What the systems say about why they left the expansion unclosed, in
    /// system order, for `valueset-unclosed-reason`.
    pub unclosed_reasons: Vec<String>,
}

/// Resolves `include.valueSet` references to their complete expansions.
///
/// A resolver holds the request's display language for the whole reference
/// chain, so neither method carries one: a display a referenced value set
/// contributes is in the language the request asked for.
pub trait ValueSetResolver: std::fmt::Debug {
    /// The full expansion of the value set at `url`.
    ///
    /// # Errors
    ///
    /// Returns [`ComposeError`] when the value set is unknown or fails to expand.
    fn expand(&self, url: &str) -> Result<Expansion, ComposeError>;

    /// Whether the value set at `url` contains `code` of `system`, as the item
    /// it would expand to.
    ///
    /// The default expands and searches; a resolver over a store answers from
    /// the compose without enumerating.
    ///
    /// # Errors
    ///
    /// Returns [`ComposeError`] when the value set is unknown or fails.
    fn contains(&self, url: &str, system: &str, code: &str) -> Result<Option<Item>, ComposeError> {
        Ok(self
            .expand(url)?
            .items
            .into_iter()
            .find(|item| item.system == system && item.code == code))
    }
}

/// A failure to expand.
#[derive(Debug, thiserror::Error)]
pub enum ComposeError {
    /// A system or version is not served.
    #[error(transparent)]
    Resolve(#[from] ResolveError),
    /// A provider refused.
    #[error("code system `{system}` failed")]
    Provider {
        /// The system.
        system: String,
        /// The cause.
        #[source]
        source: ProviderError,
    },
    /// An enumerated concept is not in its system.
    #[error("code `{code}` is not in code system `{system}`")]
    UnknownCode {
        /// The system.
        system: String,
        /// The code.
        code: String,
    },
    /// `vsd-1`: an include names neither a system nor a value set.
    #[error("an include names neither a system nor a value set")]
    NoSystemOrValueSet,
    /// `vsd-2`: concepts or filters without a system.
    #[error("an include lists concepts or filters without a system")]
    CriteriaWithoutSystem,
    /// `vsd-3`: both concepts and filters.
    #[error("an include lists both concepts and filters")]
    ConceptsAndFilters,
    /// An include references a value set and no resolver is configured.
    #[error("value set `{0}` cannot be resolved: no resolver")]
    NoResolver(String),
    /// A referenced value set is not known.
    #[error("A definition for the value Set '{0}' could not be found")]
    UnknownValueSet(String),
    /// A version negotiation could not be honoured.
    #[error(transparent)]
    Negotiation(#[from] negotiation::NegotiationError),
    /// A value set references itself through `include.valueSet`.
    #[error("value set `{0}` references itself")]
    Cycle(String),
    /// A referenced value set's stored expansion cannot answer the request.
    #[error(transparent)]
    StoredExpansion(#[from] crate::valueset::stored_expansion::Refusal),
    /// The codes a referenced value set's stored expansion lists for a code
    /// system the server does not hold cannot be served.
    #[error("the stored codes of `{system}` cannot be served")]
    StoredCodes {
        /// The system.
        system: String,
        /// The cause.
        #[source]
        source: crate::fhir_codesystem::provider::BuildError,
    },
}

/// A system URL and the version served.
type SelectionKey = (String, String);

/// One system version's part of an expansion: the concepts selected so far
/// and the displays the compose fixes for enumerated concepts.
struct Selection {
    provider: Arc<dyn CodeSystemProvider>,
    set: ConceptSet,
    /// What each include contributed, in the order the includes ran.
    segments: Vec<Segment>,
    /// Everything the segments already carry, so an overlapping include adds
    /// nothing and the first occurrence keeps its place.
    seen: ConceptSet,
    overrides: BTreeMap<u32, String>,
    /// Whether the criteria that made this selection admit codes it does not
    /// hold, which the provider decides for its own system.
    unclosed: bool,
    /// Why the system says the selection admits codes it does not hold, when
    /// it says.
    unclosed_reason: Option<String>,
    /// Whether the provider holds only the codes of a stored expansion, for a
    /// code system the server does not hold.
    stored: bool,
    /// The compose's spelling of an enumerated code the system spells otherwise
    /// and keeps ([`CodeSystemProvider::keeps_spelling`]).
    // NOTE: no FHIR specification governs which spelling `contains.code` carries when a
    // system admits several; the compose's is kept unless the system's own specification
    // makes it an alternative spelling of a normal form: our own design.
    spellings: BTreeMap<u32, String>,
}

/// What one include contributed to a selection.
enum Segment {
    /// Concepts the include named, in the order it named them.
    Named(Vec<u32>),
    /// Concepts a filter selected, in the provider's concept order.
    Selected(ConceptSet),
}

/// One segment's concepts, without deciding the type at the call site.
enum Concepts<'a> {
    Named(std::iter::Copied<std::slice::Iter<'a, u32>>),
    Selected(roaring::bitmap::Iter<'a>),
}

impl Iterator for Concepts<'_> {
    type Item = u32;

    fn next(&mut self) -> Option<u32> {
        match self {
            Self::Named(iter) => iter.next(),
            Self::Selected(iter) => iter.next(),
        }
    }
}

impl Selection {
    /// The concepts of this selection in the order the includes selected them.
    ///
    /// A compose of one filter is one segment over the bitmap, so a page still
    /// comes off the selection without reading a concept.
    fn ordered(&self) -> impl Iterator<Item = u32> + '_ {
        self.segments
            .iter()
            .flat_map(|segment| match segment {
                Segment::Named(named) => Concepts::Named(named.iter().copied()),
                Segment::Selected(set) => Concepts::Selected(set.iter()),
            })
            .filter(|index| self.set.contains(*index))
    }

    /// Adds what another include selected of the same system version.
    fn absorb(&mut self, part: Self) {
        for segment in part.segments {
            let fresh = match segment {
                Segment::Named(named) => Segment::Named(
                    named
                        .into_iter()
                        .filter(|index| !self.seen.contains(*index))
                        .collect(),
                ),
                Segment::Selected(set) => Segment::Selected(&set - &self.seen),
            };
            match &fresh {
                Segment::Named(named) => self.seen.extend(named.iter().copied()),
                Segment::Selected(set) => self.seen |= set,
            }
            self.segments.push(fresh);
        }
        self.set |= &part.set;
        self.unclosed |= part.unclosed;
        if self.unclosed_reason.is_none() {
            self.unclosed_reason = part.unclosed_reason;
        }
        for (ordinal, display) in part.overrides {
            self.overrides.entry(ordinal).or_insert(display);
        }
        for (ordinal, spelling) in part.spellings {
            self.spellings.entry(ordinal).or_insert(spelling);
        }
    }
}

/// Which side of a compose a criterion sits on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Role {
    /// `compose.include`: the criterion selects codes into the value set.
    Include,
    /// `compose.exclude`: the criterion removes codes from it.
    Exclude,
}

/// The three checks `ValueSet.compose.include` must pass (`vsd-1`, `vsd-2`,
/// `vsd-3`, <https://hl7.org/fhir/R4B/valueset.html>).
///
/// # Errors
///
/// Returns the constraint the include breaks.
fn well_formed(include: &Include) -> Result<(), ComposeError> {
    if include.system.is_none() {
        if include.value_sets.is_empty() {
            return Err(ComposeError::NoSystemOrValueSet);
        }
        if !include.concepts.is_empty() || !include.filters.is_empty() {
            return Err(ComposeError::CriteriaWithoutSystem);
        }
    }
    if !include.concepts.is_empty() && !include.filters.is_empty() {
        return Err(ComposeError::ConceptsAndFilters);
    }
    Ok(())
}

/// What the includes and excludes gathered: the selection per system version,
/// the order the compose first named those versions in, and the versions the
/// evaluation used.
#[derive(Default)]
struct Gathered {
    selections: BTreeMap<SelectionKey, Selection>,
    order: Vec<SelectionKey>,
    versions: Vec<UsedVersion>,
}

/// One page of an expansion.
struct Page {
    items: Vec<Item>,
    /// Whether the items carry the system's hierarchy in their depths.
    nested: bool,
}

/// Removes what the compose and the options refuse: the inactive concepts and
/// the ones no user interface should offer.
///
/// `compose.inactive = false` is a floor `activeOnly` cannot lift, and
/// `activeOnly` removes inactive codes a compose admits
/// (<https://hl7.org/fhir/R4B/valueset-operation-expand.html>, activeOnly).
fn drop_refused(
    selections: &mut BTreeMap<SelectionKey, Selection>,
    compose: &Compose,
    options: &Options,
) -> Result<(), ComposeError> {
    if options.active_only || compose.inactive == Some(false) {
        for ((url, _), selection) in &mut *selections {
            drop_inactive(url, selection)?;
        }
    }
    if options.exclude_not_for_ui {
        for ((url, _), selection) in selections {
            drop_not_for_ui(url, selection)?;
        }
    }
    Ok(())
}

/// Sets at most this large check activity concept by concept; larger ones
/// subtract the provider's inactive set, which a system that cannot
/// enumerate never has to produce.
const STATUS_SCAN_LIMIT: u64 = 1024;

/// Expands composes over a registry.
#[derive(Debug)]
pub struct Expander<'a> {
    registry: &'a Registry,
    resolver: Option<&'a dyn ValueSetResolver>,
}

impl<'a> Expander<'a> {
    /// An expander over `registry` without value set references.
    #[must_use]
    pub fn new(registry: &'a Registry) -> Self {
        Self {
            registry,
            resolver: None,
        }
    }

    /// An expander that resolves `include.valueSet` through `resolver`.
    #[must_use]
    pub fn with_resolver(registry: &'a Registry, resolver: &'a dyn ValueSetResolver) -> Self {
        Self {
            registry,
            resolver: Some(resolver),
        }
    }

    /// Expands `compose` under `options`.
    ///
    /// # Errors
    ///
    /// Returns [`ComposeError`] for an invalid compose, an unknown system,
    /// version, or code, or a provider failure.
    pub fn expand(&self, compose: &Compose, options: &Options) -> Result<Expansion, ComposeError> {
        let mut gathered = self.gather(compose, options)?;
        drop_refused(&mut gathered.selections, compose, options)?;
        let total = gathered.selections.values().map(|s| s.set.len()).sum();
        let page = paged(compose, options, &gathered)?;
        gathered
            .versions
            .sort_by(|a, b| (&a.url, &a.version).cmp(&(&b.url, &b.version)));
        gathered
            .versions
            .dedup_by(|a, b| a.url == b.url && a.version == b.version);
        let fragments = gathered
            .selections
            .iter()
            .filter(|(_, selection)| {
                selection.provider.declaration().content == ContentMode::Fragment
            })
            .map(|((url, version), _)| UsedFragment {
                url: url.clone(),
                version: version.clone(),
            })
            .collect();
        Ok(Expansion {
            total,
            offset: options.offset,
            items: page.items,
            versions: gathered.versions,
            fragments,
            nested: page.nested,
            unclosed: gathered.selections.values().any(|s| s.unclosed),
            unclosed_reasons: {
                let mut reasons: Vec<String> = gathered
                    .selections
                    .values()
                    .filter(|selection| selection.unclosed)
                    .filter_map(|selection| selection.unclosed_reason.clone())
                    .collect();
                reasons.dedup();
                reasons
            },
        })
    }

    /// The includes united and the excludes subtracted, with the order the
    /// compose named the system versions in and the versions it used.
    fn gather(&self, compose: &Compose, options: &Options) -> Result<Gathered, ComposeError> {
        let mut gathered = Gathered::default();
        for include in &compose.include {
            for (key, part) in self.evaluate(include, options, &mut gathered.versions)? {
                if let Some(existing) = gathered.selections.get_mut(&key) {
                    existing.absorb(part);
                } else {
                    gathered.order.push(key.clone());
                    gathered.selections.insert(key, part);
                }
            }
        }
        for exclude in &compose.exclude {
            for (key, part) in self.evaluate(exclude, options, &mut gathered.versions)? {
                if let Some(existing) = gathered.selections.get_mut(&key) {
                    existing.set -= &part.set;
                }
            }
        }
        Ok(gathered)
    }

    /// The selections one include (or exclude) makes, by system version.
    fn evaluate(
        &self,
        include: &Include,
        options: &Options,
        versions: &mut Vec<UsedVersion>,
    ) -> Result<BTreeMap<SelectionKey, Selection>, ComposeError> {
        well_formed(include)?;
        let mut parts: Option<BTreeMap<SelectionKey, Selection>> = None;
        if let Some(system) = &include.system {
            // NOTE: an include that pins a version of a system the server does not
            // hold names that version, so the operator sees which release to load
            // (draft EEHRxF act Art 6(5): a value set names the version of each system).
            let resolved = self
                .registry
                .resolve(&system.url, system.version.as_deref())
                .map_err(|error| match (error, &system.version) {
                    (ResolveError::UnknownSystem(url), Some(version)) => {
                        ResolveError::UnknownVersion {
                            url,
                            version: version.clone(),
                            available: Vec::new(),
                        }
                    }
                    (error, _) => error,
                })?;
            let provider = &resolved.provider;
            let identity = provider.identity();
            versions.push(UsedVersion {
                url: identity.url.clone(),
                version: identity.version.clone(),
                defaulted: resolved.defaulted,
            });
            let Selected {
                set,
                stated,
                unclosed,
                unclosed_reason,
                overrides,
                spellings,
            } = Self::select(provider, include, options)?;
            // An include either names its concepts or states a filter, so one
            // include is one segment.
            let segment = match stated {
                Some(named) => Segment::Named(named),
                None => Segment::Selected(set.clone()),
            };
            let seen = set.clone();
            let mut selected = BTreeMap::new();
            selected.insert(
                (identity.url.clone(), identity.version.clone()),
                Selection {
                    provider: Arc::clone(provider),
                    set,
                    segments: vec![segment],
                    seen,
                    unclosed,
                    unclosed_reason,
                    overrides,
                    spellings,
                    stored: false,
                },
            );
            parts = Some(selected);
        }
        // NOTE: several value sets in one include intersect, "in all the referenced
        // value sets" (<https://hl7.org/fhir/R4B/valueset.html#compositions>,
        // <https://hl7.org/fhir/R5/valueset.html#union-intersection>).
        for url in &include.value_sets {
            let resolver = self
                .resolver
                .ok_or_else(|| ComposeError::NoResolver(url.clone()))?;
            let expansion = resolver.expand(url)?;
            // NOTE: a code system a referenced value set drew on is one this
            // expansion used, so it belongs in `used-codesystem`
            // (<https://hl7.org/fhir/R4B/valueset.html#compositions>).
            versions.extend(expansion.versions.iter().cloned());
            let mut referenced = self.selections_of(&expansion)?;
            // NOTE: `filter` restricts "the codes that are returned"
            // (<https://hl7.org/fhir/R5/valueset-operation-expand.html>), the imported
            // ones included (the ecosystem's `stored-expansion-import-filter` case).
            if let Some(text) = options.text.as_deref().filter(|t| !t.trim().is_empty()) {
                for ((url, _), selection) in &mut referenced {
                    let asked = language::for_provider(
                        selection.provider.as_ref(),
                        options.language.as_deref(),
                    );
                    selection.set &=
                        selection
                            .provider
                            .search(text, asked.as_deref())
                            .map_err(|source| ComposeError::Provider {
                                system: url.clone(),
                                source,
                            })?;
                }
            }
            parts = Some(match parts {
                None => referenced,
                Some(current) => current
                    .into_iter()
                    .filter_map(|(key, mut selection)| {
                        let other = referenced.get(&key)?;
                        selection.set &= &other.set;
                        selection.unclosed |= other.unclosed;
                        Some((key, selection))
                    })
                    .collect(),
            });
        }
        Ok(parts.unwrap_or_default())
    }

    /// A referenced value set's expansion as selections, its items located
    /// in their systems, its displays kept as overrides.
    fn selections_of(
        &self,
        expansion: &Expansion,
    ) -> Result<BTreeMap<SelectionKey, Selection>, ComposeError> {
        let mut selections: BTreeMap<SelectionKey, Selection> = BTreeMap::new();
        // A reference to an unclosed value set leaves this expansion missing
        // the members the referenced one could not list.
        let unclosed = expansion.unclosed;
        for item in &expansion.items {
            let key = (item.system.clone(), item.version.clone());
            if !selections.contains_key(&key) {
                let (provider, stored) = match self
                    .registry
                    .resolve(&item.system, Some(&item.version))
                {
                    Ok(resolved) => (Arc::clone(&resolved.provider), false),
                    // NOTE: a stored expansion's codes of a system the server does not
                    // hold are still the value set's members (the ecosystem's
                    // `stored-expansion-import` case), so they are served as listed.
                    Err(_) if item.stored => {
                        let listed: Vec<&Item> = expansion
                            .items
                            .iter()
                            .filter(|other| {
                                other.system == item.system && other.version == item.version
                            })
                            .collect();
                        let provider = crate::valueset::stored_expansion::provider(
                            &item.system,
                            &item.version,
                            &listed,
                        )
                        .map_err(|source| ComposeError::StoredCodes {
                            system: item.system.clone(),
                            source,
                        })?;
                        (provider, true)
                    }
                    Err(error) => return Err(error.into()),
                };
                selections.insert(
                    key.clone(),
                    Selection {
                        provider,
                        set: ConceptSet::new(),
                        segments: vec![Segment::Named(Vec::new())],
                        seen: ConceptSet::new(),
                        unclosed,
                        unclosed_reason: None,
                        overrides: BTreeMap::new(),
                        spellings: BTreeMap::new(),
                        stored,
                    },
                );
            }
            let Some(selection) = selections.get_mut(&key) else {
                continue;
            };
            // NOTE: an enumerated code the system does not define leaves the
            // expansion instead of failing it (the ecosystem's `expand-enum-bad`
            // cases; the FHIR specification is silent on the case).
            let Some(located) =
                selection
                    .provider
                    .locate(&item.code)
                    .map_err(|source| ComposeError::Provider {
                        system: item.system.clone(),
                        source,
                    })?
            else {
                continue;
            };
            // The referenced expansion states an order; it carries into this one.
            if selection.set.insert(located.concept.index()) {
                selection.seen.insert(located.concept.index());
                if let Some(Segment::Named(named)) = selection.segments.first_mut() {
                    named.push(located.concept.index());
                }
            }
            if located.code != item.code && selection.provider.keeps_spelling(&item.code, &located)
            {
                selection
                    .spellings
                    .insert(located.concept.index(), item.code.clone());
            }
            if let Some(display) = &item.display {
                selection
                    .overrides
                    .insert(located.concept.index(), display.clone());
            }
        }
        Ok(selections)
    }

    /// The concepts `include` selects from `provider`, with the compose's display
    /// overrides and spellings of its enumerated codes, each located once.
    fn select(
        provider: &Arc<dyn CodeSystemProvider>,
        include: &Include,
        options: &Options,
    ) -> Result<Selected, ComposeError> {
        let system = provider.identity().url.clone();
        let failed = |source: ProviderError| ComposeError::Provider {
            system: system.clone(),
            source,
        };
        let mut selected = if include.concepts.is_empty() {
            let unclosed = provider.unclosed(&include.filters);
            // A filter that searches the displays searches the request's language.
            let mut in_language = Vec::new();
            let mut searched = Vec::new();
            for (at, filter) in include.filters.iter().enumerate() {
                if let Some(selected) =
                    provider.filter_in_language(filter, options.language.as_deref())
                {
                    in_language.push(selected.map_err(failed)?);
                    searched.push(at);
                }
            }
            let stated = if in_language.is_empty() {
                provider.filter_ordered(&include.filters).map_err(failed)?
            } else {
                None
            };
            let mut set: ConceptSet = match &stated {
                Some(order) => order.iter().copied().collect(),
                None if searched.is_empty() => {
                    provider.filter_all(&include.filters).map_err(failed)?
                }
                None => {
                    let rest: Vec<_> = include
                        .filters
                        .iter()
                        .enumerate()
                        .filter(|(at, _)| !searched.contains(at))
                        .map(|(_, filter)| filter.clone())
                        .collect();
                    provider.filter_all(&rest).map_err(failed)?
                }
            };
            for selected in in_language {
                set &= selected;
            }
            Selected {
                set,
                stated,
                unclosed,
                unclosed_reason: unclosed.then(|| provider.unclosed_reason()).flatten(),
                overrides: BTreeMap::new(),
                spellings: BTreeMap::new(),
            }
        } else {
            Self::enumerated(provider, include, options)?
        };
        if let Some(text) = options
            .text
            .as_deref()
            .filter(|text| !text.trim().is_empty())
        {
            selected.set &= provider
                .search(
                    text,
                    language::for_provider(provider.as_ref(), options.language.as_deref())
                        .as_deref(),
                )
                .map_err(failed)?;
        }
        if let Some(stated) = selected.stated.as_mut() {
            stated.retain(|index| selected.set.contains(*index));
        }
        Ok(selected)
    }

    /// The concepts `include` names, in the order it names them, with its
    /// display overrides and the spellings it used.
    fn enumerated(
        provider: &Arc<dyn CodeSystemProvider>,
        include: &Include,
        options: &Options,
    ) -> Result<Selected, ComposeError> {
        let system = provider.identity().url.clone();
        let failed = |source: ProviderError| ComposeError::Provider {
            system: system.clone(),
            source,
        };
        let mut overrides = BTreeMap::new();
        let mut spellings = BTreeMap::new();
        let mut stated: Vec<u32> = Vec::new();
        let mut set = ConceptSet::new();
        for concept in &include.concepts {
            let Some(located) = provider.locate(&concept.code).map_err(failed)? else {
                continue;
            };
            if options.exclude_post_coordinated && provider.is_postcoordinated(located.concept) {
                continue;
            }
            if set.insert(located.concept.index()) {
                stated.push(located.concept.index());
            }
            if let Some(display) = &concept.display {
                overrides.insert(located.concept.index(), display.clone());
            }
            // NOTE: an expression in normal form locates under the spelling it was
            // sent in, which still differs from the code its handle reads back.
            if (located.code != concept.code || provider.is_postcoordinated(located.concept))
                && provider.keeps_spelling(&concept.code, &located)
            {
                spellings.insert(located.concept.index(), concept.code.clone());
            }
        }
        // An include that names its concepts is closed: the codes it lists are
        // the members, whatever else the system admits.
        Ok(Selected {
            set,
            stated: Some(stated),
            unclosed: false,
            unclosed_reason: None,
            overrides,
            spellings,
        })
    }
}

/// What one include selects: the concept set with the compose's display
/// overrides and spellings, by ordinal.
struct Selected {
    set: ConceptSet,
    /// The enumerated concepts in the order the include named them, or `None`
    /// when the include stated a filter and named no concept.
    stated: Option<Vec<u32>>,
    /// Whether the criteria admit codes the set does not hold.
    unclosed: bool,
    /// Why the system says so, when it says.
    unclosed_reason: Option<String>,
    overrides: BTreeMap<u32, String>,
    spellings: BTreeMap<u32, String>,
}
