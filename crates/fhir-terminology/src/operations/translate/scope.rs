// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The scopes of a translation. R5 `sourceScope` "Limits the scope of the
//! $translate operation to source codes (ConceptMap.group.element.code) that
//! are members of this value set", and `targetScope` the same for target codes
//! (<https://hl7.org/fhir/R5/conceptmap-operation-translate.html>); R4B
//! `source` is "the value set used when the concept (system/code pair) was
//! chosen", and `target` "the value set in which a translation is sought"
//! (<https://hl7.org/fhir/R4B/conceptmap-operation-translate.html>).

use std::collections::BTreeSet;

use super::{Match, Subject};
use crate::compose::ValueSetResolver;
use crate::operations::{OperationError, sources::Sources};
use crate::provider::concept_map::{ConceptMapModel, Group};
use crate::valueset::store::Resolver;

/// Which end of a map a scope limits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Side {
    /// The source codes (`sourceScope`, `source`).
    Source,
    /// The target codes (`targetScope`, `target`).
    Target,
}

/// A value set the codes at one end of every match must be members of, with
/// the code systems it draws on.
#[derive(Debug)]
pub(super) struct Scope {
    /// The end of the map it limits.
    side: Side,
    /// The value set, as the request named it.
    url: String,
    /// The code systems its compose includes codes of, through every
    /// `include.valueSet` it reaches.
    systems: BTreeSet<String>,
}

impl Scope {
    /// The scope `url` names, limiting `side`.
    ///
    /// # Errors
    ///
    /// Returns [`OperationError`] when the value set, or one it includes, is
    /// not known.
    fn resolve(sources: &Sources<'_>, side: Side, url: &str) -> Result<Self, OperationError> {
        let resolver = Resolver::new(sources.registry, sources.value_sets);
        let mut systems = BTreeSet::new();
        let mut visited = BTreeSet::new();
        let mut pending = vec![url.to_owned()];
        while let Some(next) = pending.pop() {
            if !visited.insert(next.clone()) {
                continue;
            }
            let compose = resolver.compose(&next)?;
            for include in &compose.include {
                if let Some(system) = &include.system {
                    systems.insert(system.url.clone());
                }
                pending.extend(include.value_sets.iter().cloned());
            }
        }
        Ok(Self {
            side,
            url: url.to_owned(),
            systems,
        })
    }

    /// The scopes a request names: its source scope, then its target scope.
    ///
    /// # Errors
    ///
    /// Returns [`OperationError`] when a value set is not known.
    pub(super) fn of_request(
        sources: &Sources<'_>,
        source: Option<&str>,
        target: Option<&str>,
    ) -> Result<Vec<Self>, OperationError> {
        [(Side::Source, source), (Side::Target, target)]
            .into_iter()
            .filter_map(|(side, url)| url.map(|url| Self::resolve(sources, side, url)))
            .collect()
    }

    /// The value set, as the request named it.
    pub(super) fn url(&self) -> &str {
        &self.url
    }

    /// The code system of the end of `group` this scope limits.
    fn scoped_end<'a>(&self, group: &'a Group) -> Option<&'a str> {
        match self.side {
            Side::Source => group.source.as_deref(),
            Side::Target => group.target.as_deref(),
        }
    }

    /// Whether `map` has a group read from the system of `subject` whose
    /// scoped end is a code system the scope draws on.
    pub(super) fn maps_into(
        &self,
        map: &ConceptMapModel,
        subject: &Subject,
        reverse: bool,
    ) -> bool {
        // NOTE: a scoped request reads the maps between the code systems its value sets
        // draw on, whatever scope each map names (tx-ecosystem `translate-scope-1`).
        map.groups.iter().any(|group| {
            let from = if reverse {
                group.target.as_deref()
            } else {
                group.source.as_deref()
            };
            from == Some(subject.system.as_str())
                && self
                    .scoped_end(group)
                    .is_some_and(|end| self.systems.contains(end))
        })
    }

    /// Whether `code` of `system` is a member of the scope.
    ///
    /// # Errors
    ///
    /// Returns [`OperationError`] when the value set cannot be evaluated.
    fn holds(
        &self,
        sources: &Sources<'_>,
        system: &str,
        code: &str,
    ) -> Result<bool, OperationError> {
        Ok(Resolver::new(sources.registry, sources.value_sets)
            .contains(&self.url, system, code)?
            .is_some())
    }

    /// Whether each match is held to the scope on its own: its concept is the
    /// scoped end when a target scope is read forwards or a source scope in
    /// reverse; otherwise the subject is the scoped end and decides them all.
    fn per_match(&self, reverse: bool) -> bool {
        (self.side == Side::Target) != reverse
    }

    /// Keeps the matches whose scoped end is a member of the scope, and
    /// returns the codes at that end it left out.
    ///
    /// # Errors
    ///
    /// Returns [`OperationError`] when the value set cannot be evaluated.
    pub(super) fn retain(
        &self,
        sources: &Sources<'_>,
        subjects: &[Subject],
        reverse: bool,
        matches: &mut Vec<Match>,
    ) -> Result<Vec<String>, OperationError> {
        let mut left_out = Vec::new();
        if !self.per_match(reverse) {
            for subject in subjects {
                if !self.holds(sources, &subject.system, &subject.code)? {
                    left_out.push(subject.code.clone());
                }
            }
            if !left_out.is_empty() {
                matches.clear();
            }
            return Ok(left_out);
        }
        let mut kept = Vec::with_capacity(matches.len());
        for found in matches.drain(..) {
            let member = match &found.concept {
                Some(concept) => match (concept.system.as_deref(), concept.code.as_deref()) {
                    (Some(system), Some(code)) => {
                        let member = self.holds(sources, system, code)?;
                        if !member && !left_out.iter().any(|c| c == code) {
                            left_out.push(code.to_owned());
                        }
                        member
                    }
                    _ => false,
                },
                None => false,
            };
            if member {
                kept.push(found);
            }
        }
        *matches = kept;
        Ok(left_out)
    }

    /// The message when the scope left out `codes` for `subject` (spec-silent
    /// wording, our own).
    pub(super) fn left_out_message(
        &self,
        subject: &Subject,
        codes: &[String],
        reverse: bool,
    ) -> String {
        if !self.per_match(reverse) {
            return format!(
                "The code '{}' of '{}' is not in the value set '{}'",
                subject.code, subject.system, self.url
            );
        }
        format!(
            "The code '{}' of '{}' translates only to codes that are not in the value set '{}': {}",
            subject.code,
            subject.system,
            self.url,
            codes
                .iter()
                .map(|c| format!("'{c}'"))
                .collect::<Vec<_>>()
                .join(", ")
        )
    }

    /// The message when no map goes from the system of `subject` through the
    /// scope; it names the version of the source the server took, since that
    /// decides which maps apply (tx-ecosystem `translate-scope-5`).
    pub(super) fn no_map_message(
        &self,
        sources: &Sources<'_>,
        subject: &Subject,
        reverse: bool,
    ) -> String {
        // NOTE: a source system the server does not hold has no version to name, so
        // the message names the system as the request gave it.
        let version = subject.version.clone().or_else(|| {
            sources
                .registry
                .resolve(&subject.system, None)
                .ok()
                .map(|resolved| resolved.provider.identity().version.clone())
        });
        let source = match version {
            Some(version) => format!("{}|{version}", subject.system),
            None => subject.system.clone(),
        };
        let relation = if self.per_match(reverse) {
            "to"
        } else {
            "within"
        };
        format!(
            "No ConceptMap is available to translate from '{source}' {relation} the value set '{}'",
            self.url
        )
    }
}
