// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The value sets a server holds, by `url` and `version`, and the resolver
//! that answers `include.valueSet` references over them.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use std::sync::Arc;

use super::model::ValueSetModel;
use super::stored_expansion::{StoredExpansion, split};
use crate::compose::negotiation::Negotiation;
use crate::compose::{
    ComposeError, Expander, Expansion, Item, Options, UsedVersion, ValueSetResolver,
};
use crate::provider::compose::Compose;
use crate::registry::Registry;
use crate::versioned::VersionedStore;

/// The value sets by `url`, then `version`.
pub type ValueSetStore = VersionedStore<ValueSetModel>;

/// Resolves `include.valueSet` references from a store and the providers'
/// implicit value sets, refusing a cycle.
#[derive(Debug)]
pub struct Resolver<'a> {
    registry: &'a Registry,
    store: &'a ValueSetStore,
    negotiation: Option<&'a Negotiation>,
    contained: Option<&'a BTreeMap<String, ValueSetModel>>,
    language: Option<String>,
    active: RefCell<Vec<String>>,
    used: RefCell<Vec<String>>,
    open: RefCell<BTreeSet<String>>,
    /// The includes of versions the server does not hold that could not say
    /// whether they hold a code, as `url|version`.
    undecided: RefCell<Vec<String>>,
    /// The supplements `registry` already layers, as the request named them.
    applied: Vec<String>,
    /// The supplements a referenced value set asked for and the reference
    /// applied, as `url|version`.
    supplied: RefCell<Vec<String>>,
}

impl<'a> Resolver<'a> {
    /// A resolver over `registry` and `store`.
    #[must_use]
    pub fn new(registry: &'a Registry, store: &'a ValueSetStore) -> Self {
        Self {
            registry,
            store,
            negotiation: None,
            contained: None,
            language: None,
            active: RefCell::new(Vec::new()),
            used: RefCell::new(Vec::new()),
            open: RefCell::new(BTreeSet::new()),
            undecided: RefCell::new(Vec::new()),
            applied: Vec::new(),
            supplied: RefCell::new(Vec::new()),
        }
    }

    /// The includes, in the value sets resolved so far, of versions the
    /// server does not hold that could not say whether they hold the code
    /// asked about, as `url|version`.
    #[must_use]
    pub fn undecided_includes(&self) -> Vec<String> {
        self.undecided.borrow().clone()
    }

    /// This resolver over a registry that already layers `applied`, the
    /// supplements the request and its value set ask for.
    #[must_use]
    pub fn with_applied(mut self, applied: &[String]) -> Self {
        self.applied = applied.to_vec();
        self
    }

    /// The supplements the referenced value sets asked for and their
    /// references applied, as `url|version` (`used-supplement`).
    #[must_use]
    pub fn supplied(&self) -> Vec<String> {
        self.supplied.borrow().clone()
    }

    /// The supplements of `asked` this resolver's registry does not layer.
    fn missing(&self, asked: &[String]) -> Vec<String> {
        asked
            .iter()
            .filter(|wanted| !self.applied.contains(wanted))
            .cloned()
            .collect()
    }

    /// Runs `run` on the resolver a value set that asks for `asked` is
    /// evaluated with: this one when its registry already layers them,
    /// else one over a registry that also layers them, whose references,
    /// open systems and supplements this one then records.
    ///
    /// A supplement a value set asks for applies to that value set and the
    /// value sets it imports, and not to one that imports it.
    // NOTE: tx-ecosystem IG CHANGELOG at c624672, supplement-scope suite: the supplement applies "to
    // that value set and the value sets it imports, but not to a value set that imports it".
    fn scoped<T>(
        &self,
        asked: &[String],
        run: impl FnOnce(&Resolver<'_>) -> Result<T, ComposeError>,
    ) -> Result<T, ComposeError> {
        let missing = self.missing(asked);
        if missing.is_empty() {
            return run(self);
        }
        let registry = self.registry.with_supplements(&missing)?;
        let mut applied = self.applied.clone();
        applied.extend(missing.iter().cloned());
        let child = Resolver {
            registry: &registry,
            store: self.store,
            negotiation: self.negotiation,
            contained: self.contained,
            language: self.language.clone(),
            active: RefCell::new(self.active.borrow().clone()),
            used: RefCell::new(Vec::new()),
            open: RefCell::new(BTreeSet::new()),
            undecided: RefCell::new(Vec::new()),
            applied,
            supplied: RefCell::new(self.registry.applied_supplements(&missing)?),
        };
        let result = run(&child);
        self.used.borrow_mut().extend(child.used.into_inner());
        self.open.borrow_mut().extend(child.open.into_inner());
        for canonical in child.undecided.into_inner() {
            ValueSetResolver::undecided(self, canonical);
        }
        let mut supplied = self.supplied.borrow_mut();
        for canonical in child.supplied.into_inner() {
            if !supplied.contains(&canonical) {
                supplied.push(canonical);
            }
        }
        result
    }

    /// This resolver applying `negotiation` to every value set it references
    /// and every system those value sets select from.
    #[must_use]
    pub fn with_negotiation(mut self, negotiation: &'a Negotiation) -> Self {
        self.negotiation = Some(negotiation);
        self
    }

    /// This resolver answering a `#id` reference from `contained`, the value
    /// sets the resource under expansion carries inline.
    #[must_use]
    pub fn with_contained(mut self, contained: &'a BTreeMap<String, ValueSetModel>) -> Self {
        self.contained = Some(contained);
        self
    }

    /// This resolver answering every reference in `language`, the request's
    /// `displayLanguage` range list.
    ///
    /// The request carries one display language for the whole answer, so the
    /// resolver holds it for the reference chain: a display a value set
    /// reference contributes is then in the language the request asked for,
    /// which the ecosystem requires of every hop
    /// (<https://build.fhir.org/ig/HL7/fhir-tx-ecosystem-ig/languages.html>).
    #[must_use]
    pub fn with_language(mut self, language: Option<&str>) -> Self {
        self.language = language.map(str::to_owned);
        self
    }

    /// The referenced value sets resolved so far, as `url|version` canonicals
    /// in reference order (the `used-valueset` expansion parameters).
    #[must_use]
    pub fn used_value_sets(&self) -> Vec<String> {
        self.used.borrow().clone()
    }

    /// The systems the value sets resolved so far select from without naming a
    /// version, so a `system-version` rule for one of them is what supplied the
    /// version used.
    #[must_use]
    pub fn open_systems(&self) -> BTreeSet<String> {
        self.open.borrow().clone()
    }

    /// Records the systems `compose` selects from without naming a version.
    pub fn note_open_systems(&self, compose: &Compose) {
        let mut open = self.open.borrow_mut();
        for include in compose.include.iter().chain(&compose.exclude) {
            if let Some(system) = &include.system
                && system.version.is_none()
            {
                open.insert(system.url.clone());
            }
        }
    }

    /// The compose of the value set at `url` (which may carry `|version`):
    /// stored, or implicit, at the negotiated version and with its systems
    /// pinned. A value set with no compose has the codes of the expansion it
    /// carries as its compose.
    ///
    /// # Errors
    ///
    /// Returns [`ComposeError::UnknownValueSet`] when neither knows it,
    /// [`ComposeError::Negotiation`] when a check disagrees, or the provider's
    /// error for a malformed implicit form.
    pub fn compose(&self, url: &str) -> Result<Compose, ComposeError> {
        let found = self.lookup(url)?;
        Ok(self.pinned(found))
    }

    /// The compose of what a reference found, its systems pinned.
    fn pinned(&self, found: Found) -> Compose {
        let compose = match found {
            Found::Model(model) => match defined_by_expansion(&model) {
                Some(stored) => stored.compose(),
                None => model.compose.clone(),
            },
            Found::Implicit(compose) => compose,
        };
        self.note_open_systems(&compose);
        match self.negotiation {
            Some(negotiation) => negotiation.pin_lenient(&compose),
            None => compose,
        }
    }

    /// What `url` names: a contained or stored value set, or an implicit one.
    fn lookup(&self, url: &str) -> Result<Found, ComposeError> {
        // NOTE: a canonical reference to a contained resource is a `#id`
        // fragment of the container, which no registry or store holds
        // (<https://hl7.org/fhir/R4B/references.html#canonical>).
        if let Some(id) = url.strip_prefix('#') {
            return self
                .contained
                .and_then(|contained| contained.get(id))
                .map(|model| Found::Model(Arc::new(model.clone())))
                .ok_or_else(|| ComposeError::UnknownValueSet(url.to_owned()));
        }
        let (url, version) = match self.negotiation {
            Some(negotiation) => negotiation.value_set(url, None)?,
            None => match url.split_once('|') {
                Some((url, version)) => (url.to_owned(), Some(version.to_owned())),
                None => (url.to_owned(), None),
            },
        };
        if let Some(model) = self.store.resolve(&url, version.as_deref()) {
            let canonical = match model.version.as_deref() {
                Some(v) => format!("{url}|{v}"),
                None => url.clone(),
            };
            self.used.borrow_mut().push(canonical);
            return Ok(Found::Model(model));
        }
        match self.registry.implicit_value_set(&url) {
            Some(Ok(compose)) => Ok(Found::Implicit(compose)),
            Some(Err(source)) => Err(ComposeError::Provider {
                system: url,
                source,
            }),
            None => Err(ComposeError::UnknownValueSet(match version {
                Some(v) => format!("{url}|{v}"),
                None => url,
            })),
        }
    }

    /// Expands the value set at `url` under `options`, tracking the reference
    /// chain so a value set that reaches itself is an error.
    ///
    /// # Errors
    ///
    /// Returns [`ComposeError`] when the value set is unknown, cyclic, or fails
    /// to expand.
    pub fn expand_with(&self, url: &str, options: &Options) -> Result<Expansion, ComposeError> {
        let found = self.lookup(url)?;
        if let Found::Model(model) = &found
            && let Some(stored) = defined_by_expansion(model)
        {
            return self.stored_expansion(model, stored);
        }
        let asked = asked_supplements(&found);
        let compose = self.pinned(found);
        self.scoped(&asked, |resolver| {
            resolver.expand_compose(url, &compose, options)
        })
    }

    /// The whole expansion a referenced value set carries, as the request
    /// would see it: refused when it is only part of one or in another display
    /// language than the request's.
    // NOTE: a value set with no compose is defined only by the expansion it carries
    // (<https://hl7.org/fhir/R5/valueset-definitions.html#ValueSet.expansion>); the
    // ecosystem's `stored-expansion-import-refuse-*` cases refuse what it cannot answer.
    fn stored_expansion(
        &self,
        model: &ValueSetModel,
        stored: &StoredExpansion,
    ) -> Result<Expansion, ComposeError> {
        let name = match model.version.as_deref() {
            Some(version) => format!("{}|{version}", model.url),
            None => model.url.clone(),
        };
        stored.check_whole(&name)?;
        stored.check_language(&name, model.language.as_deref(), self.language.as_deref())?;
        let items = stored.items();
        let mut versions: Vec<UsedVersion> = stored
            .values("used-codesystem")
            .filter_map(|used| match split(used) {
                (url, Some(version)) => Some(UsedVersion {
                    url: url.to_owned(),
                    version: version.to_owned(),
                    defaulted: false,
                }),
                (_, None) => None,
            })
            .collect();
        versions.sort_by(|a, b| (&a.url, &a.version).cmp(&(&b.url, &b.version)));
        Ok(Expansion {
            total: u64::try_from(items.len()).unwrap_or(u64::MAX),
            offset: 0,
            items,
            versions,
            fragments: Vec::new(),
            nested: false,
            unclosed: false,
            unclosed_reasons: Vec::new(),
            unknown_codes: Vec::new(),
        })
    }

    /// Expands `compose`, named `url` for cycle detection, under `options`.
    ///
    /// # Errors
    ///
    /// Returns [`ComposeError`] for a cycle or an expansion failure.
    pub fn expand_compose(
        &self,
        url: &str,
        compose: &Compose,
        options: &Options,
    ) -> Result<Expansion, ComposeError> {
        if self
            .active
            .borrow()
            .iter()
            .any(|active| re_enters(active, url))
        {
            return Err(ComposeError::Cycle(url.to_owned()));
        }
        self.active.borrow_mut().push(url.to_owned());
        let result = Expander::with_resolver(self.registry, self).expand(compose, options);
        self.active.borrow_mut().pop();
        result
    }
}

/// What a value set reference names.
enum Found {
    /// A contained or stored value set.
    Model(Arc<ValueSetModel>),
    /// An implicit value set's compose.
    Implicit(Compose),
}

/// The supplements what a reference found asks for; an implicit value set
/// asks for none.
fn asked_supplements(found: &Found) -> Vec<String> {
    match found {
        Found::Model(model) => model.asked_supplements(),
        Found::Implicit(_) => Vec::new(),
    }
}

/// The expansion a value set carries, when nothing else defines it.
fn defined_by_expansion(model: &ValueSetModel) -> Option<&StoredExpansion> {
    if model.compose.include.is_empty() {
        model.expansion.as_ref()
    } else {
        None
    }
}

/// Whether `reference` names the value set an `active` chain entry names.
///
/// A chain entry is spelled the way its caller had it: a root as `url|version`,
/// a reference as whatever the compose wrote. A reference naming no version
/// means the version the server resolves to
/// (<https://hl7.org/fhir/R4B/references.html#canonical>), so it re-enters an
/// entry of the same url whatever version that entry carries, and a reference
/// that does name one re-enters only that version.
fn re_enters(active: &str, reference: &str) -> bool {
    let split = |canonical: &str| match canonical.split_once('|') {
        Some((url, version)) => (url.to_owned(), Some(version.to_owned())),
        None => (canonical.to_owned(), None),
    };
    let (active_url, active_version) = split(active);
    let (reference_url, reference_version) = split(reference);
    active_url == reference_url
        && match (active_version, reference_version) {
            (Some(held), Some(asked)) => held == asked,
            _ => true,
        }
}

impl Resolver<'_> {
    /// Refuses `compose`, named `url`, when it reaches itself through
    /// `include.valueSet` or `exclude.valueSet`.
    ///
    /// Only the value set references are walked, so the answer costs no
    /// expansion. A reference the server does not hold ends that branch: an
    /// unknown import is the operation's own answer, and a cycle is a value
    /// set no operation can evaluate.
    ///
    /// # Errors
    ///
    /// Returns [`ComposeError::Cycle`] naming the value set that re-enters.
    pub fn check_acyclic(&self, url: &str, compose: &Compose) -> Result<(), ComposeError> {
        let mut walked = BTreeSet::new();
        self.walk_references(url, compose, &mut walked)
    }

    /// `check_acyclic` with `url` on the reference chain.
    fn walk_references(
        &self,
        url: &str,
        compose: &Compose,
        walked: &mut BTreeSet<String>,
    ) -> Result<(), ComposeError> {
        self.active.borrow_mut().push(url.to_owned());
        let result = self.references(compose, walked);
        self.active.borrow_mut().pop();
        result
    }

    /// Every value set `compose` references, each walked once.
    fn references(
        &self,
        compose: &Compose,
        walked: &mut BTreeSet<String>,
    ) -> Result<(), ComposeError> {
        for criterion in compose.include.iter().chain(&compose.exclude) {
            for referenced in &criterion.value_sets {
                if self
                    .active
                    .borrow()
                    .iter()
                    .any(|active| re_enters(active, referenced))
                {
                    return Err(ComposeError::Cycle(referenced.clone()));
                }
                if !walked.insert(referenced.clone()) {
                    continue;
                }
                // NOTE: a reference the server does not hold is legitimately absent
                // here; the operation reports it, and only a cycle is this walk's answer.
                let Ok(compose) = self.compose(referenced) else {
                    continue;
                };
                self.walk_references(referenced, &compose, walked)?;
            }
        }
        Ok(())
    }

    /// Whether `compose`, named `url` for cycle detection, contains `code` of
    /// `system`.
    ///
    /// # Errors
    ///
    /// Returns [`ComposeError`] for a cycle or a failure to evaluate.
    pub fn contains_compose(
        &self,
        url: &str,
        compose: &Compose,
        system: &str,
        version: Option<&str>,
        code: &str,
        language: Option<&str>,
    ) -> Result<Option<Item>, ComposeError> {
        if self
            .active
            .borrow()
            .iter()
            .any(|active| re_enters(active, url))
        {
            return Err(ComposeError::Cycle(url.to_owned()));
        }
        self.active.borrow_mut().push(url.to_owned());
        let result = Expander::with_resolver(self.registry, self)
            .contains(compose, system, version, code, language);
        self.active.borrow_mut().pop();
        result
    }
}

impl ValueSetResolver for Resolver<'_> {
    fn expand(&self, url: &str) -> Result<Expansion, ComposeError> {
        // A referenced value set is expanded whole, so only the display
        // language of the request carries into it.
        let options = Options {
            language: self.language.clone(),
            ..Options::default()
        };
        self.expand_with(url, &options)
    }

    fn contains(&self, url: &str, system: &str, code: &str) -> Result<Option<Item>, ComposeError> {
        let found = self.lookup(url)?;
        let asked = asked_supplements(&found);
        let missing = self.missing(&asked);
        let compose = self.pinned(found);
        let item = self.scoped(&asked, |resolver| {
            resolver.contains_compose(
                url,
                &compose,
                system,
                None,
                code,
                resolver.language.as_deref(),
            )
        })?;
        // NOTE: the validation judges the display of an item a reference admitted
        // with the supplements that value set asked for (`supplement-scope-validate-parent-child-supp`).
        Ok(item.map(|mut item| {
            for supplement in missing {
                if !item.supplements.contains(&supplement) {
                    item.supplements.push(supplement);
                }
            }
            item
        }))
    }

    fn undecided(&self, canonical: String) {
        let mut undecided = self.undecided.borrow_mut();
        if !undecided.contains(&canonical) {
            undecided.push(canonical);
        }
    }
}
