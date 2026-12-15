// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! `ConceptMap/$translate` in the terms every served FHIR version shares.
//!
//! The operation pages: <https://hl7.org/fhir/R4B/conceptmap-operation-translate.html>
//! and <https://hl7.org/fhir/R5/conceptmap-operation-translate.html>.
//!
//! The map is inline, named by `url`, or chosen: every stored map whose
//! groups map the code's system (to `targetsystem` when given, between the
//! code systems of `source` and `target` when given). A `source` or `target`
//! value set holds every match to its members at that end. One of `code` with `system`, `coding`, or
//! `codeableConcept` is the input; `reverse` reads the groups the other way.
//! A map applies only to a code its source scope holds. An element
//! without a target, or an `unmapped` rule, still yields a match, so a client
//! sees why nothing translated. `result` is true when a match has
//! a relationship other than `unmatched` or `disjoint`. When a map the
//! request names gives no translation, `issues` says why.

mod candidates;
mod groups;
mod reasons;
mod scope;

use std::sync::Arc;

use super::sources::Sources;
use super::{CodeableConceptRef, CodingRef, Issue, OperationError};
use crate::compose::ValueSetResolver;
use crate::provider::CodeSystemProvider;
use crate::provider::concept_map::{ConceptMapModel, ModelError, Relationship};
use crate::provider::declaration::ContentMode;
use crate::valueset::store::Resolver;
use crate::versioned::Versioned;
use candidates::{Candidate, Candidates, candidate_maps, maps_for};
use scope::Scope;

/// What the ecosystem reports beside each R4B `match`: the map the match
/// came from, the source concept, its comment, and whether the element is
/// explicitly unmapped.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MatchOrigin {
    /// The canonical of the map (`url|version`).
    pub origin_map: String,
    /// The source concept the match is for.
    pub source_concept: Option<CodingRef>,
    /// The element's comment.
    pub source_comment: Option<String>,
    /// The target's comment.
    pub target_comment: Option<String>,
    /// `noMap`: the element is explicitly not mapped.
    pub no_map: bool,
    /// `note`: the target's code system is not known, so its code was not
    /// checked.
    pub note: Option<String>,
    /// `normalized-concept`: the target in its code system's normal form, when
    /// the map states it otherwise.
    pub normalized_concept: Option<CodingRef>,
}

/// The outcome of a translation: the R4B response and, per match, its origin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Translation {
    /// Whether some match answers the request.
    pub result: bool,
    /// Why nothing translated, when nothing did.
    pub message: Option<String>,
    /// The matches, in the order the maps and groups were read.
    pub matches: Vec<Match>,
    /// `used-conceptmap`: the maps an `other-map` rule chained to, beyond
    /// the ones the matches name, and each implicit map a match came from.
    pub used_concept_maps: Vec<String>,
    /// `used-system`: the code system version, as `url|version`, of each
    /// implicit map the translation consulted.
    pub used_systems: Vec<String>,
    /// One `error` per returned target code its code system does not hold.
    pub errors: Vec<String>,
    /// `issues`: why the map the request names gives no translation, one
    /// `error` issue per reason.
    pub issues: Vec<Issue>,
}

/// One match of the translation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Match {
    /// The relationship between the source and the target.
    pub relationship: Relationship,
    /// The target concept, absent for an element without a target.
    pub concept: Option<CodingRef>,
    /// The other elements the match depends on (`product`).
    pub products: Vec<Product>,
    /// The canonical of the map the match came from (`source`).
    pub source: Option<String>,
    /// Where the match came from, beyond what every version declares.
    pub origin: MatchOrigin,
}

/// One `product` of a match: an attribute and the concept it depends on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Product {
    /// The attribute (`element`).
    pub element: String,
    /// The concept.
    pub concept: CodingRef,
}

/// The input of `$translate`: the union of the parameters the served versions
/// declare.
#[derive(Debug, Default)]
pub struct TranslateInput {
    /// The concept map URL (`url`).
    pub url: Option<String>,
    /// The concept map version (`conceptMapVersion`).
    pub concept_map_version: Option<String>,
    /// The inline `conceptMap`, converted by the wire layer of its version.
    pub inline_concept_map: Option<Result<ConceptMapModel, ModelError>>,
    /// The code.
    pub code: Option<String>,
    /// The code system URI (`system`).
    pub system: Option<String>,
    /// The code system version.
    pub version: Option<String>,
    /// The coding, instead of `code`.
    pub coding: Option<CodingRef>,
    /// The `codeableConcept`, instead of `code`.
    pub codeable_concept: Option<CodeableConceptRef>,
    /// The source value set (`source`, R4B) or scope (`sourceScope`, R5).
    pub source: Option<String>,
    /// The target value set (`target`, R4B) or scope (`targetScope`, R5).
    pub target: Option<String>,
    /// The target code system (`targetsystem`, R4B; `targetSystem`, R5).
    pub target_system: Option<String>,
    /// Whether the groups are read the other way.
    pub reverse: Option<bool>,
    /// Whether `dependency` was given; not supported.
    pub dependency: bool,
    /// Whether each match is reported as the map states it, source to target:
    /// the R5 `target*` inputs, and an R4 `reverse`.
    pub target_input: bool,
}

/// The code under translation.
#[derive(Debug, Clone)]
struct Subject {
    system: String,
    version: Option<String>,
    code: String,
    /// The code in its code system's normal form, when it is written in
    /// another form and the server holds the system.
    normal: Option<String>,
}

impl Subject {
    /// The Coding that is translated, as the request named it, which each
    /// match reports as `sourceConcept` (tx-ecosystem IG, requirements,
    /// `$translate`, The result).
    fn coding(&self) -> CodingRef {
        CodingRef {
            system: Some(self.system.clone()),
            version: self.version.clone(),
            code: Some(self.code.clone()),
            display: None,
        }
    }
}

/// Runs `$translate`.
///
/// # Errors
///
/// Returns [`OperationError`] when the translation cannot be performed: no
/// or several code inputs, a code without a system, both `url` and
/// `conceptMap`, an unknown or invalid map, or `dependency`.
pub fn translate(
    sources: &Sources<'_>,
    input: &TranslateInput,
) -> Result<Translation, OperationError> {
    if input.dependency {
        return Err(OperationError::NotSupported(String::from(
            "`dependency` is not supported",
        )));
    }
    let candidates = candidate_maps(sources, input)?;
    let reverse = input.reverse.unwrap_or(false);
    let target_system = input.target_system.as_deref();
    let subjects = subjects(input)?;
    let scopes = Scope::of_request(sources, input.source.as_deref(), input.target.as_deref())?;
    let mut used = Vec::new();
    let (mut matches, consulted) =
        match translated(sources, &candidates, input, &subjects, &scopes, &mut used) {
            Err(OperationError::UnknownConceptMap(name)) if names_the_request(input, &name) => {
                return Ok(unknown_map(&name, subjects.first()));
            }
            other => other?,
        };
    if matches.is_empty() && input.url.is_none() {
        matches = successors(sources, &subjects, target_system)?;
    }
    let mut left_out = None;
    for scope in &scopes {
        let codes = scope.retain(sources, &subjects, reverse, &mut matches)?;
        if left_out.is_none() && !codes.is_empty() {
            left_out = Some((scope, codes));
        }
    }
    if input.target_input {
        report_source_to_target(&mut matches);
    }
    let errors = check_targets(sources, &consulted.implicit, &mut matches)?;
    // NOTE: R4B and R5 `$translate` `result`: true only if a returned match has
    // an equivalence other than unmatched or disjoint (R5: `not-related-to`),
    // <https://hl7.org/fhir/R4B/conceptmap-operation-translate.html>.
    let result = matches.iter().any(translates);
    let message = if !matches.is_empty() {
        None
    } else if let Some(subject) = subjects.first()
        && !consulted.out_of_scope.is_empty()
    {
        Some(out_of_scope_message(subject, &consulted.out_of_scope))
    } else if let (Some(subject), Some((scope, codes))) = (subjects.first(), &left_out) {
        Some(scope.left_out_message(subject, codes, reverse))
    } else if let (Some(subject), Some(scope)) = (subjects.first(), scopes.last())
        && !consulted.mapped
    {
        Some(scope.no_map_message(sources, subject, reverse))
    } else if let Some(reason) = untranslated(&consulted.implicit, subjects.first())? {
        Some(reason)
    } else if consulted.mapped {
        Some(no_translation_message(
            subjects.first(),
            target_system,
            reverse,
        ))
    } else {
        Some(no_map_message(subjects.first(), target_system, reverse))
    };
    let mut used_systems: Vec<String> = Vec::new();
    for implicit in &consulted.implicit {
        let identity = implicit.provider.identity();
        let system = format!("{}|{}", identity.url, identity.version);
        if !used_systems.contains(&system) {
            used_systems.push(system);
        }
        if implicit.matched && !used.contains(&implicit.url) {
            used.push(implicit.url.clone());
        }
    }
    let issues = if result {
        Vec::new()
    } else {
        reasons_for(input, &subjects, &consulted, left_out.as_ref())
    };
    Ok(Translation {
        result,
        message,
        matches,
        used_concept_maps: used,
        used_systems,
        errors,
        issues,
    })
}

/// Whether `name`, a map the server does not know, is the one the request
/// names, as `url` or `url|version`.
fn names_the_request(input: &TranslateInput, name: &str) -> bool {
    input.url.as_deref().is_some_and(|url| {
        name == url
            || input
                .concept_map_version
                .as_deref()
                .is_some_and(|version| name == format!("{url}|{version}"))
    })
}

/// The answer when the map the request names is not known: `result` false
/// and a `not-found` issue.
// NOTE: tx-ecosystem IG requirements.md at c624672, `$translate`: "A map the server does not
// know is therefore *not* a 4xx"; the reason is a `not-found` issue (`translate-map-unknown`).
fn unknown_map(name: &str, subject: Option<&Subject>) -> Translation {
    let issue = reasons::unknown(name, subject);
    Translation {
        result: false,
        message: Some(issue.text.clone()),
        matches: Vec::new(),
        used_concept_maps: Vec::new(),
        used_systems: Vec::new(),
        errors: Vec::new(),
        issues: vec![issue],
    }
}

/// Why the stored maps gave no translation, one issue per subject and map.
///
/// For a map the request names, every reason the ecosystem lists: the source
/// scope leaves the code out, no group reads from the code's system to the
/// target, the requested scope leaves every target out, or the groups that
/// apply have no mapping. A request that names no map gets the first reason
/// and the last for each map that has a group to the target, the last only
/// when no requested scope left a match out. The source-scope reasons come
/// first, as `translate-cc-no-coding` orders them.
// NOTE: tx-ecosystem IG requirements.md at c624672, `$translate`: with no map named a
// server MAY report the same issues per candidate map (`translate-ciel2b` expects one).
fn reasons_for(
    input: &TranslateInput,
    subjects: &[Subject],
    consulted: &Consulted,
    left_out: Option<&(&Scope, Vec<String>)>,
) -> Vec<Issue> {
    let target = input.target_system.as_deref();
    let reverse = input.reverse.unwrap_or(false);
    let named = input.url.is_some();
    let mut scoped = Vec::new();
    let mut issues = Vec::new();
    for read in &consulted.stored {
        let Some(subject) = subjects.get(read.subject) else {
            continue;
        };
        let grouped = groups_to(&read.map, subject, target, reverse);
        let issue = match (&read.fate, left_out) {
            (Fate::OutsideSourceScope(scope), _) if named || grouped => {
                scoped.push(reasons::out_of_scope(&read.map, scope, subject));
                None
            }
            (Fate::OutsideRequestScope, _) if named => {
                Some(reasons::no_group(&read.map, subject, target))
            }
            (Fate::Translated | Fate::Untranslated, _) if named && !grouped => {
                Some(reasons::no_group(&read.map, subject, target))
            }
            (Fate::Translated | Fate::Untranslated, Some((scope, codes))) if named => {
                Some(reasons::left_out(&read.map, scope.url(), subject, codes))
            }
            (Fate::Untranslated, None) if named || grouped => {
                Some(reasons::no_mapping(&read.map, subject))
            }
            _ => None,
        };
        issues.extend(issue);
    }
    scoped.extend(issues);
    scoped
}

/// Whether `map` has a group read from the system of `subject`, to `target`
/// when the request names one.
fn groups_to(
    map: &ConceptMapModel,
    subject: &Subject,
    target: Option<&str>,
    reverse: bool,
) -> bool {
    map.groups.iter().any(|group| {
        let (from, to) = if reverse {
            (group.target.as_deref(), group.source.as_deref())
        } else {
            (group.source.as_deref(), group.target.as_deref())
        };
        from == Some(subject.system.as_str()) && target.is_none_or(|target| to == Some(target))
    })
}

/// What the code system behind a consulted implicit map says about why the
/// first subject has no translation.
///
/// # Errors
///
/// Returns [`OperationError`] when a provider cannot be read.
fn untranslated(
    implicit: &[ImplicitUse],
    subject: Option<&Subject>,
) -> Result<Option<String>, OperationError> {
    let Some(subject) = subject else {
        return Ok(None);
    };
    for used in implicit {
        if let Some(reason) = used.provider.untranslated(&used.url, &subject.code)? {
            return Ok(Some(reason));
        }
    }
    Ok(None)
}

/// Checks the target concept of every match against its code system, noting
/// a match whose system is not known and returning one error per target code
/// the system does not hold.
///
/// The ecosystem's `$translate` result: an unknown target system puts a
/// `note` on the match, an invalid target code keeps its match and adds an
/// `error`, and a code system whose content is a fragment cannot say a code is
/// not in it (<https://hl7.org/fhir/uv/tx-ecosystem/requirements.html>).
///
/// # Errors
///
/// Returns [`OperationError`] when a provider cannot be read.
fn check_targets(
    sources: &Sources<'_>,
    implicit: &[ImplicitUse],
    matches: &mut [Match],
) -> Result<Vec<String>, OperationError> {
    let mut errors: Vec<String> = Vec::new();
    for found in matches {
        let Some(CodingRef {
            system: Some(system),
            version,
            code: Some(code),
            ..
        }) = &found.concept
        else {
            continue;
        };
        // NOTE: an implicit map's target in its own code system is a concept the
        // system took from its own content, so building it checked it (tx-ecosystem
        // IG, requirements, `$translate`); no specification governs this: our own design.
        if implicit.iter().any(|used| {
            used.url == found.origin.origin_map && used.provider.identity().url == *system
        }) {
            continue;
        }
        let Ok(resolved) = sources.registry.resolve(system, version.as_deref()) else {
            found.origin.note = Some(format!(
                "The code system '{system}' is not known, so the code '{code}' has not been validated"
            ));
            continue;
        };
        // NOTE: tx-ecosystem IG `requirements.md` at 9c2bbce, $translate: "A code system whose content is
        // a fragment cannot say a code is not in it"; one served whole (`complete`, `not-present`) can.
        if !matches!(
            resolved.provider.declaration().content,
            ContentMode::Complete | ContentMode::NotPresent
        ) {
            continue;
        }
        let Some(located) = resolved.provider.locate(code)? else {
            let error = format!("The code '{code}' is not valid in the code system '{system}'");
            if !errors.contains(&error) {
                errors.push(error);
            }
            continue;
        };
        // NOTE: a target not in its code system's normal form is also returned
        // as `normalized-concept`, `concept` keeping the map's form
        // (<https://hl7.org/fhir/uv/tx-ecosystem/requirements.html>, `$translate`).
        if located.code != *code {
            found.origin.normalized_concept = Some(CodingRef {
                system: Some(system.clone()),
                version: version.clone(),
                code: Some(located.code),
                display: None,
            });
        }
    }
    Ok(errors)
}

/// Whether a match translates the concept: a target an element names, with
/// a relationship that relates the two.
fn translates(found: &Match) -> bool {
    !found.origin.no_map
        && !matches!(
            found.relationship,
            Relationship::Unmatched | Relationship::Disjoint
        )
}

/// Which maps a translation consulted.
#[derive(Debug, Default)]
struct Consulted {
    /// Whether any map applied to a subject at all.
    mapped: bool,
    /// The canonicals of the maps whose source scope left a subject out.
    out_of_scope: Vec<String>,
    /// The implicit maps consulted, each once.
    implicit: Vec<ImplicitUse>,
    /// Each stored map read for each subject, and what became of it.
    stored: Vec<StoredRead>,
}

/// One stored map read for one subject.
#[derive(Debug)]
struct StoredRead {
    /// The index of the subject.
    subject: usize,
    /// The map.
    map: Arc<ConceptMapModel>,
    /// What the map gave the subject.
    fate: Fate,
}

/// What a stored map gave one subject.
#[derive(Debug)]
enum Fate {
    /// No group reads into the scopes the request names.
    OutsideRequestScope,
    /// The map's source scope, named here, leaves the code out.
    OutsideSourceScope(String),
    /// The map applied and a match translates the code.
    Translated,
    /// The map applied and no match translates the code.
    Untranslated,
}

/// An implicit map a translation consulted.
#[derive(Debug)]
struct ImplicitUse {
    /// The map's URL, which names it bare: an implicit map is defined by its
    /// code system rather than published with a version of its own.
    url: String,
    /// The code system version that defines it.
    provider: Arc<dyn CodeSystemProvider>,
    /// Whether a match came from it.
    matched: bool,
}

/// The matches every candidate map holds for every subject, each target
/// reported once, and which maps were consulted.
fn translated(
    sources: &Sources<'_>,
    candidates: &Candidates,
    input: &TranslateInput,
    subjects: &[Subject],
    scopes: &[Scope],
    used: &mut Vec<String>,
) -> Result<(Vec<Match>, Consulted), OperationError> {
    let target_system = input.target_system.as_deref();
    let reverse = input.reverse.unwrap_or(false);
    let mut matches: Vec<Match> = Vec::new();
    let mut consulted = Consulted::default();
    for (index, subject) in subjects.iter().enumerate() {
        let subject = &with_normal_form(sources, subject)?;
        let mut maps = maps_for(sources, candidates, input, subject, reverse)?;
        maps.retain(|candidate| {
            let kept = scopes
                .iter()
                .all(|scope| scope.maps_into(&candidate.map, subject, reverse));
            if !kept && candidate.implicit.is_none() {
                consulted.stored.push(StoredRead {
                    subject: index,
                    map: Arc::clone(&candidate.map),
                    fate: Fate::OutsideRequestScope,
                });
            }
            kept
        });
        // The source scope limits the source codes, so a reverse read, whose
        // subject is a target code, is not held to it.
        if !reverse {
            let mut applicable = Vec::with_capacity(maps.len());
            for candidate in maps {
                if in_source_scope(sources, &candidate.map, subject)? {
                    applicable.push(candidate);
                } else {
                    consulted.out_of_scope.push(candidate.map.canonical());
                    if candidate.implicit.is_none() {
                        consulted.stored.push(StoredRead {
                            subject: index,
                            map: Arc::clone(&candidate.map),
                            fate: Fate::OutsideSourceScope(
                                candidate.map.source_scope.clone().unwrap_or_default(),
                            ),
                        });
                    }
                }
            }
            maps = applicable;
        }
        consulted.mapped |= !maps.is_empty();
        for Candidate { map, implicit } in &maps {
            let mut answered = false;
            let mut translated = false;
            for mut found in
                groups::matches_in(sources, map, subject, target_system, reverse, 0, used)?
            {
                translated |= translates(&found);
                // NOTE: the ecosystem's cases name an implicit map in `originMap` by its
                // bare URL, and its `$translate` section says "where they disagree, the
                // tests are right" (tx-ecosystem IG, requirements, `$translate`).
                if implicit.is_some() {
                    found.source = Some(map.url.clone());
                    found.origin.origin_map.clone_from(&map.url);
                }
                // NOTE: the same target reached through two maps is one match, the
                // ecosystem's shape (<https://hl7.org/fhir/uv/tx-ecosystem/>).
                if !already_matched(&matches, &found) {
                    matches.push(found);
                    answered = true;
                }
            }
            match implicit {
                Some(provider) => {
                    note_implicit(&mut consulted.implicit, &map.url, provider, answered);
                }
                None => consulted.stored.push(StoredRead {
                    subject: index,
                    map: Arc::clone(map),
                    fate: if translated {
                        Fate::Translated
                    } else {
                        Fate::Untranslated
                    },
                }),
            }
        }
    }
    Ok((matches, consulted))
}

/// `subject` with its code's normal form, which a map element may be written
/// in (`requirements.md` at 9c2bbce, $translate: the server "SHALL look for map
/// elements with the code as given and then with its normal form").
///
/// # Errors
///
/// Returns [`OperationError`] when the code system's provider cannot be read.
fn with_normal_form(sources: &Sources<'_>, subject: &Subject) -> Result<Subject, OperationError> {
    // NOTE: a system the server does not hold has no normal form to look for, so an
    // unresolved system leaves the code as given; a provider failure still propagates.
    let Ok(resolved) = sources
        .registry
        .resolve(&subject.system, subject.version.as_deref())
    else {
        return Ok(subject.clone());
    };
    let normal = resolved
        .provider
        .locate(&subject.code)?
        .map(|located| located.code)
        .filter(|code| *code != subject.code);
    Ok(Subject {
        normal,
        ..subject.clone()
    })
}

/// Records the implicit map `url` as consulted, and as matched when a match
/// came from it.
fn note_implicit(
    implicit: &mut Vec<ImplicitUse>,
    url: &str,
    provider: &Arc<dyn CodeSystemProvider>,
    matched: bool,
) {
    match implicit.iter_mut().find(|used| used.url == url) {
        Some(used) => used.matched |= matched,
        None => implicit.push(ImplicitUse {
            url: url.to_owned(),
            provider: Arc::clone(provider),
            matched,
        }),
    }
}

/// Whether `subject` is a member of the source scope of `map`, or `map`
/// states none: R5 `ConceptMap.sourceScope[x]`
/// (<https://hl7.org/fhir/R5/conceptmap-definitions.html#ConceptMap.sourceScope_x_>)
/// and R4 and R4B `ConceptMap.source[x]`
/// (<https://hl7.org/fhir/R4B/conceptmap-definitions.html#ConceptMap.source_x_>).
///
/// # Errors
///
/// Returns [`OperationError`] when the scope cannot be resolved or evaluated,
/// naming the value set.
fn in_source_scope(
    sources: &Sources<'_>,
    map: &ConceptMapModel,
    subject: &Subject,
) -> Result<bool, OperationError> {
    let Some(scope) = map.source_scope.as_deref() else {
        return Ok(true);
    };
    // NOTE: R5 `sourceScope[x]` "Limits the scope of the map to source codes ...
    // that are members of this value set", the `unmapped` rule included (R5
    // conceptmap-definitions.html#ConceptMap.sourceScope_x_).
    let found = Resolver::new(sources.registry, sources.value_sets).contains(
        scope,
        &subject.system,
        &subject.code,
    )?;
    Ok(found.is_some())
}

/// The message when every map that could translate `subject` leaves it out
/// of its source scope (spec-silent wording, our own).
fn out_of_scope_message(subject: &Subject, maps: &[String]) -> String {
    format!(
        "The code '{}' of '{}' is not in the source scope of the ConceptMaps {}",
        subject.code,
        subject.system,
        maps.iter()
            .map(|m| format!("'{m}'"))
            .collect::<Vec<_>>()
            .join(", ")
    )
}

/// Whether `found` names a target `matches` already reports.
fn already_matched(matches: &[Match], found: &Match) -> bool {
    found.concept.is_some()
        && matches
            .iter()
            .any(|m| m.concept == found.concept && m.relationship == found.relationship)
}

/// Reports each match source to target, the map's own direction.
fn report_source_to_target(matches: &mut [Match]) {
    // NOTE: a `target*` request reports the source concept as `sourceConcept`
    // and the target as `concept`
    // (<https://hl7.org/fhir/R5/conceptmap-operation-translate.html>).
    for found in matches {
        std::mem::swap(&mut found.concept, &mut found.origin.source_concept);
        found.relationship = found.relationship.inverse();
    }
}

/// The matches an inactive concept's own historical associations give, when no
/// concept map translated it and the request named none.
///
/// A request that names no map leaves the server to find the maps that fit
/// (<https://hl7.org/fhir/uv/tx-ecosystem/requirements.html>, "Choosing the
/// `ConceptMap`"), and the `SAME AS` and `REPLACED BY` reference sets are
/// implicit concept maps (<https://terminology.hl7.org/SNOMEDCT.html>, "SNOMED
/// CT Implicit Concept Maps"). Reading only those two, and only when no stored
/// map matched, is our own design.
fn successors(
    sources: &Sources<'_>,
    subjects: &[Subject],
    target_system: Option<&str>,
) -> Result<Vec<Match>, OperationError> {
    let mut matches = Vec::new();
    for subject in subjects {
        let Ok(resolved) = sources
            .registry
            .resolve(&subject.system, subject.version.as_deref())
        else {
            continue;
        };
        let Some(located) = resolved.provider.locate(&subject.code)? else {
            continue;
        };
        if resolved.provider.status(located.concept)?.active {
            continue;
        }
        for successor in resolved.provider.successors(located.concept)? {
            if target_system.is_some_and(|wanted| wanted != subject.system) {
                continue;
            }
            matches.push(Match {
                relationship: successor.relationship,
                concept: Some(CodingRef {
                    system: Some(subject.system.clone()),
                    version: None,
                    code: Some(successor.code),
                    display: successor.display,
                }),
                products: Vec::new(),
                source: Some(successor.map.clone()),
                origin: MatchOrigin {
                    origin_map: successor.map,
                    source_concept: Some(subject.coding()),
                    ..MatchOrigin::default()
                },
            });
        }
    }
    Ok(matches)
}

/// The message when a map applied and gave no translation; a reverse read
/// names both systems, as the ecosystem's `translate-reverse-r4-a` asks.
fn no_translation_message(
    subject: Option<&Subject>,
    target_system: Option<&str>,
    reverse: bool,
) -> String {
    match (reverse, subject, target_system) {
        (true, Some(subject), Some(target)) => format!(
            "No translations found for '{}' from '{}' in reverse to '{target}'",
            subject.code, subject.system
        ),
        _ => String::from("No translations found"),
    }
}

/// The ecosystem's message when no concept map fits the request.
fn no_map_message(subject: Option<&Subject>, target_system: Option<&str>, reverse: bool) -> String {
    let subject_system = subject.map(|s| s.system.as_str());
    let (from, to) = if reverse {
        (target_system, subject_system)
    } else {
        (subject_system, target_system)
    };
    match (from, to) {
        (Some(from), Some(to)) => {
            format!("No ConceptMap is available to translate from '{from}' to '{to}'")
        }
        (Some(from), None) => format!("No ConceptMap is available to translate from '{from}'"),
        (None, Some(to)) => format!("No ConceptMap is available to translate to '{to}'"),
        (None, None) => String::from("No ConceptMap is available"),
    }
}

/// The codes to translate: the one `code`/`system`, the `coding`, or every
/// `codeableConcept.coding` with a system.
fn subjects(input: &TranslateInput) -> Result<Vec<Subject>, OperationError> {
    let inputs = usize::from(input.code.is_some())
        + usize::from(input.coding.is_some())
        + usize::from(input.codeable_concept.is_some());
    if inputs != 1 {
        return Err(OperationError::Invalid(String::from(
            "provide one and only one of `code`, `coding`, or `codeableConcept`",
        )));
    }
    if let Some(code) = input.code.as_deref() {
        let system = input.system.as_deref().ok_or_else(|| {
            OperationError::Invalid(String::from("`system` is required with `code`"))
        })?;
        return Ok(vec![Subject {
            system: system.to_owned(),
            version: input.version.clone(),
            code: code.to_owned(),
            normal: None,
        }]);
    }
    let codings: Vec<&CodingRef> = match (&input.coding, &input.codeable_concept) {
        (Some(coding), _) => vec![coding],
        (None, Some(concept)) => concept.coding.iter().collect(),
        (None, None) => Vec::new(),
    };
    let mut subjects = Vec::new();
    for coding in codings {
        let (Some(system), Some(code)) = (coding.system.as_deref(), coding.code.as_deref()) else {
            return Err(OperationError::Invalid(String::from(
                "a coding to translate needs `system` and `code`",
            )));
        };
        subjects.push(Subject {
            system: system.to_owned(),
            version: coding.version.clone(),
            code: code.to_owned(),
            normal: None,
        });
    }
    if subjects.is_empty() {
        return Err(OperationError::Invalid(String::from(
            "`codeableConcept` carries no coding with `system` and `code`",
        )));
    }
    Ok(subjects)
}

#[cfg(test)]
mod tests {
    use super::{Match, MatchOrigin, Relationship, translates};

    fn found(relationship: Relationship, no_map: bool) -> Match {
        Match {
            relationship,
            concept: None,
            products: Vec::new(),
            source: None,
            origin: MatchOrigin {
                no_map,
                ..MatchOrigin::default()
            },
        }
    }

    /// R4B `$translate` `result`: only a match whose equivalence is neither
    /// unmatched nor disjoint translates.
    #[test]
    fn only_a_relating_match_translates() {
        assert!(translates(&found(Relationship::Equivalent, false)));
        assert!(translates(&found(Relationship::RelatedTo, false)));
        assert!(!translates(&found(Relationship::Disjoint, false)));
        assert!(!translates(&found(Relationship::Unmatched, false)));
        assert!(!translates(&found(Relationship::RelatedTo, true)));
    }
}
