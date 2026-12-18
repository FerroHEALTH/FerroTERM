// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! What the console's server says to a reader: a message id and its
//! arguments, worded by the browser in the reader's language.
//!
//! The server writes no prose. A refusal, a check of a draft or a sentence
//! about an answer leaves the server as a [`Said`], whose [`Msg`] names an
//! entry of the frontend's message catalog (`resources/js/lang/`), so one
//! catalog holds every word a page shows. No specification governs this:
//! our own design.

use std::collections::BTreeMap;

use serde::Serialize;

/// A message of the frontend's catalog, by its id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Msg {
    /// `Choose two versions above to compare them.`
    ChooseTwoVersionsAboveCompareThem,
    /// `This clause lists codes and filters at once. Split it into two clauses: they union.`
    ClauseListsCodesFiltersOnceSplit,
    /// `This clause lists codes or filters, which name a code system to be read from.`
    ClauseListsCodesFiltersWhichName,
    /// `This clause names neither a value set nor a code system, so it selects nothing.`
    ClauseNamesNeitherValueSetNor,
    /// `A concept map needs a canonical before it can be saved.`
    ConceptMapNeedsCanonicalBeforeCan,
    /// `A concept map needs a publication status.`
    ConceptMapNeedsPublicationStatus,
    /// `Description`
    Description2,
    /// `{more} elements differ.`
    ElementsDiffer,
    /// `Every group carries at least one code, which is what a group is for.`
    EveryGroupCarriesLeastOneCode,
    /// `Every group names the system it maps from and the system it maps to.`
    EveryGroupNamesSystemMapsFrom,
    /// `Experimental`
    Experimental,
    /// `Groups`
    Groups,
    /// `Immutable`
    Immutable,
    /// `Inactive codes selected`
    InactiveCodesSelected,
    /// `Last changed`
    LastChanged,
    /// `Locked to date`
    LockedToDate,
    /// `'{element}' is marked as mapping to nothing and carries a target as well. Untick that mark to see the target, or clear the mark.`
    MarkedMappingNothingCarriesTargetWell,
    /// `1 element differs.`
    N1ElementDiffers,
    /// `Name`
    Name,
    /// `One of these two versions carries no resource, so there is nothing to compare.`
    OneTheseTwoVersionsCarriesNo,
    /// `Publisher`
    Publisher,
    /// `Purpose`
    Purpose,
    /// `This server holds no earlier version of this resource.`
    ServerHoldsNoEarlierVersionResource,
    /// `This server's capability statement declares neither the history interaction nor the version read for this resource type, so it offers no versions to read.`
    ServerSCapabilityStatementDeclaresNeither,
    /// `no sign-in is pending`
    SignInNoPending,
    /// `a sign-in session could not be begun`
    SignInNotBegun,
    /// `the sign-in state does not match this session`
    SignInStateMismatch,
    /// `The source scope '{scope}' names a code system this map maps from. FHIR defines a map's source scope as a value set (ConceptMap.source[x] in R4 and R4B, sourceScope[x] in R5), so name the value set that holds the codes, or leave the scope empty.`
    SourceScopeNamesCodeSystem,
    /// `Status`
    Status,
    /// `{code_a} is subsumed by {code_b}: {code_a} is a descendant of {code_b}.`
    SubsumedDescendant,
    /// `{code_a} subsumes {code_b}: {code_b} is a descendant of {code_a}.`
    SubsumesDescendant,
    /// `The target '{code}' of '{element}' is '{relationship}', and this FHIR version requires a comment on a target that says so.`
    TargetFhirVersionRequiresCommentTarget,
    /// `The target scope '{scope}' names a code system this map maps to. FHIR defines a map's target scope as a value set (ConceptMap.target[x] in R4 and R4B, targetScope[x] in R5), so name the value set that holds the codes, or leave the scope empty.`
    TargetScopeNamesCodeSystem,
    /// `The target '{code}' of '{element}' states no relationship to its source, which every served version makes mandatory.`
    TargetStatesNoRelationshipSourceWhich,
    /// `These two versions state the same elements.`
    TheseTwoVersionsStateSameElements,
    /// `Title`
    Title,
    /// `Translates from`
    TranslatesFrom,
    /// `Translates to`
    TranslatesTo,
    /// `is in the value set named here`
    ValueSetNamedHere,
    /// `Version`
    Version,
}

/// A message and the values it names, as the browser words it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct Said {
    /// `The message.`
    pub(crate) key: Msg,
    /// `The value of each placeholder the message names.`
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) args: BTreeMap<&'static str, String>,
}

impl Said {
    /// The message `key` with no placeholder.
    #[must_use]
    pub(crate) const fn of(key: Msg) -> Self {
        Self {
            key,
            args: BTreeMap::new(),
        }
    }

    /// The message `key` with the value of each of its placeholders.
    #[must_use]
    pub(crate) fn with<const N: usize>(key: Msg, args: [(&'static str, String); N]) -> Self {
        Self {
            key,
            args: args.into_iter().collect(),
        }
    }
}
