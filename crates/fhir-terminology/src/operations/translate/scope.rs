// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The target scope of a translation: R5 `targetScope`, "Limits the scope of
//! the $translate operation to target codes (ConceptMap.group.element.target.code)
//! that are members of this value set"
//! (<https://hl7.org/fhir/R5/conceptmap-operation-translate.html>), and R4B
//! `target`, "the value set in which a translation is sought"
//! (<https://hl7.org/fhir/R4B/conceptmap-operation-translate.html>).

use std::collections::BTreeSet;

use super::{Match, Subject};
use crate::compose::ValueSetResolver;
use crate::operations::{OperationError, sources::Sources};
use crate::provider::concept_map::ConceptMapModel;
use crate::valueset::store::Resolver;

/// A value set the targets of a translation must be members of, with the code
/// systems it draws on.
#[derive(Debug)]
pub(super) struct TargetScope {
    /// The value set, as the request named it.
    url: String,
    /// The code systems its compose includes codes of, through every
    /// `include.valueSet` it reaches.
    systems: BTreeSet<String>,
}

impl TargetScope {
    /// The scope `url` names.
    ///
    /// # Errors
    ///
    /// Returns [`OperationError`] when the value set, or one it includes, is
    /// not known.
    pub(super) fn resolve(sources: &Sources<'_>, url: &str) -> Result<Self, OperationError> {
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
            url: url.to_owned(),
            systems,
        })
    }

    /// The value set, as the request named it.
    pub(super) fn url(&self) -> &str {
        &self.url
    }

    /// Whether `map` has a group from the system of `subject` into a code
    /// system the scope draws on, read in the requested direction.
    pub(super) fn maps_into(
        &self,
        map: &ConceptMapModel,
        subject: &Subject,
        reverse: bool,
    ) -> bool {
        // NOTE: a target-scoped request reads the maps into the code systems the
        // value set draws on, whatever scope each map names (tx-ecosystem
        // `translate-scope-1`); in reverse the subject is itself the target code.
        map.groups.iter().any(|group| {
            let (from, to) = if reverse {
                (group.target.as_deref(), group.target.as_deref())
            } else {
                (group.source.as_deref(), group.target.as_deref())
            };
            from == Some(subject.system.as_str()) && to.is_some_and(|to| self.systems.contains(to))
        })
    }

    /// Whether `code` of `system` is a member of the scope.
    ///
    /// # Errors
    ///
    /// Returns [`OperationError`] when the value set cannot be evaluated.
    pub(super) fn holds(
        &self,
        sources: &Sources<'_>,
        system: &str,
        code: &str,
    ) -> Result<bool, OperationError> {
        Ok(Resolver::new(sources.registry, sources.value_sets)
            .contains(&self.url, system, code)?
            .is_some())
    }

    /// Keeps the matches whose map target is a member of the scope, and
    /// returns the target codes it left out.
    ///
    /// Read forwards, the map target is each match's concept; in reverse it is
    /// the subject, so the subject decides every match.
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
        if reverse {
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
}

/// The message when every target a map gives `subject` lies outside the
/// scope (spec-silent wording, our own).
pub(super) fn left_out_message(subject: &Subject, scope: &TargetScope, codes: &[String]) -> String {
    format!(
        "The code '{}' of '{}' translates only to codes that are not in the value set '{}': {}",
        subject.code,
        subject.system,
        scope.url(),
        codes
            .iter()
            .map(|c| format!("'{c}'"))
            .collect::<Vec<_>>()
            .join(", ")
    )
}

/// The message when no map goes from the system of `subject` into the code
/// systems of the scope; it names the version of the source the server took,
/// since that decides which maps apply (tx-ecosystem `translate-scope-5`).
pub(super) fn no_map_into_message(
    sources: &Sources<'_>,
    subject: &Subject,
    scope: &TargetScope,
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
    format!(
        "No ConceptMap is available to translate from '{source}' to the value set '{}'",
        scope.url()
    )
}
