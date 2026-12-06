// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The message ids the terminology ecosystem attaches to an issue, and the
//! extension that carries one.

/// The extension that names an issue's message
/// (<https://hl7.org/fhir/extensions/StructureDefinition-operationoutcome-message-id.html>).
pub const MESSAGE_ID_URL: &str =
    "http://hl7.org/fhir/StructureDefinition/operationoutcome-message-id";

/// The message the terminology ecosystem attaches to an issue: the reference
/// server's message key, which its test cases fix (spec-silent, #189).
///
/// The wire key is [`MessageId::key`]; the wording of `issue.details.text`
/// never decides the key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum MessageId {
    /// An unknown code in a code system labeled as a fragment.
    UnknownCodeInFragment,
    /// An unknown code in a versioned code system.
    UnknownCodeInVersion,
    /// An unknown code in a code system without a version.
    UnknownCodeIn,
    /// No coding of a `CodeableConcept` is in the value set.
    TxGeneralCcErrorMessage,
    /// The code is not in the value set.
    NoneOfTheProvidedCodesAreInTheValueSetOne,
    /// No display for the requested language; the given display fits the default one.
    NoValidDisplayFoundNoneForLangOk,
    /// No display for the requested language and the given display fits none.
    NoValidDisplayFoundNoneForLangErr,
    /// The display differs in its whitespace only.
    DisplayNameWsForShouldBeOneOfInsteadOf,
    /// The display is wrong.
    DisplayNameForShouldBeOneOfInsteadOf,
    /// The display is wrong, and the concept has no display to name, only
    /// designations that are not displays.
    NoKnownDisplay,
    /// A supplement the value set requires is not loaded.
    ValueSetSupplementMissing,
    /// The value set cannot be resolved.
    UnableToResolveValueSet,
    /// A code system version an expansion needs is unknown.
    UnknownCodeSystemVersionExp,
    /// A code system version is unknown.
    UnknownCodeSystemVersion,
    /// A code system version is unknown, and so is every version of the system.
    UnknownCodeSystemVersionNone,
    /// A code system is unknown.
    UnknownCodeSystem,
    /// A code system one coding of a `CodeableConcept` names is unknown, and
    /// another coding decided the answer, so that coding was not checked.
    UnknownCodeSystemCodingNotChecked,
    /// The versionless include's default version differs from the coding's.
    ValueSetValueMismatchDefault,
    /// The include's version, once resolved, differs from the coding's.
    ValueSetValueMismatchChanged,
    /// The include's version differs from the coding's.
    ValueSetValueMismatch,
    /// A `check-system-version` or `check-valueset-version` failed.
    ValueSetVersionCheck,
    /// An abstract code where `abstract = false`.
    AbstractCodeNotAllowed,
    /// The code differs from the system's spelling by case.
    CodeCaseDifference,
    /// The code is valid and inactive.
    StatusCodeWarningCode,
    /// The value set marks the concept deprecated.
    ConceptDeprecatedInValueSet,
    /// The code system marks the concept deprecated.
    DeprecatedConceptFound,
    /// The concept is inactive.
    InactiveConceptFound,
    /// The display matches a retired designation.
    InactiveDisplayFound,
    /// A reference to a draft resource.
    MsgDraft,
    /// A reference to a deprecated resource.
    MsgDeprecated,
    /// A reference to a withdrawn resource.
    MsgWithdrawn,
    /// A reference to an experimental resource.
    MsgExperimental,
    /// The code system cannot be inferred from the code.
    UnableToInferCodeSystem,
    /// More than one system of the value set holds the code, so no one system
    /// can be inferred from it.
    UnableToResolveSystemValueSetHasMultipleMatches,
    /// A supplement was named as the code system.
    CodeSystemCsNoSupplement,
    /// A supplement has the url of the code system it supplements.
    CodeSystemCsSuppSameUrl,
    /// The coding names a value set as its system.
    TerminologyTxSystemValueSet2,
    /// The coding's system is a relative reference.
    TerminologyTxSystemRelative,
    /// The coding has no system.
    CodingHasNoSystemCannotValidate,
    /// The coding has neither a system nor a code.
    CodingHasNoSystemOrCodeCannotValidate,
    /// The code system cannot be enumerated.
    CodeSystemNotEnumerable,
    /// The expansion is too costly.
    ValueSetTooCostly,
    /// Any other failure.
    TxGeneralError,
    /// The code is valid and is not in its system's normal form.
    CodeNotInNormalForm,
    /// The code system says `versionNeeded`, and the code states no version.
    CodeSystemVersionNeeded,
    /// A rule of the code system's own, under the message id the system
    /// declares for it (an ICD-11 extension check, for one).
    Declared(&'static str),
}

impl MessageId {
    /// The `operationoutcome-message-id` value on the wire.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::UnknownCodeInFragment => "UNKNOWN_CODE_IN_FRAGMENT",
            Self::UnknownCodeInVersion => "Unknown_Code_in_Version",
            Self::UnknownCodeIn => "Unknown_Code_in",
            Self::TxGeneralCcErrorMessage => "TX_GENERAL_CC_ERROR_MESSAGE",
            Self::NoneOfTheProvidedCodesAreInTheValueSetOne => {
                "None_of_the_provided_codes_are_in_the_value_set_one"
            }
            Self::NoValidDisplayFoundNoneForLangOk => "NO_VALID_DISPLAY_FOUND_NONE_FOR_LANG_OK",
            Self::NoValidDisplayFoundNoneForLangErr => "NO_VALID_DISPLAY_FOUND_NONE_FOR_LANG_ERR",
            Self::DisplayNameWsForShouldBeOneOfInsteadOf => {
                "Display_Name_WS_for__should_be_one_of__instead_of"
            }
            Self::DisplayNameForShouldBeOneOfInsteadOf => {
                "Display_Name_for__should_be_one_of__instead_of"
            }
            Self::NoKnownDisplay => "NO_KNOWN_DISPLAY",
            Self::ValueSetSupplementMissing => "VALUESET_SUPPLEMENT_MISSING",
            Self::UnableToResolveValueSet => "Unable_to_resolve_value_Set_",
            Self::UnknownCodeSystemVersionExp => "UNKNOWN_CODESYSTEM_VERSION_EXP",
            Self::UnknownCodeSystemVersion => "UNKNOWN_CODESYSTEM_VERSION",
            Self::UnknownCodeSystemVersionNone => "UNKNOWN_CODESYSTEM_VERSION_NONE",
            Self::UnknownCodeSystem => "UNKNOWN_CODESYSTEM",
            Self::UnknownCodeSystemCodingNotChecked => "UNKNOWN_CODESYSTEM_CODING_NOT_CHECKED",
            Self::ValueSetValueMismatchDefault => "VALUESET_VALUE_MISMATCH_DEFAULT",
            Self::ValueSetValueMismatchChanged => "VALUESET_VALUE_MISMATCH_CHANGED",
            Self::ValueSetValueMismatch => "VALUESET_VALUE_MISMATCH",
            Self::ValueSetVersionCheck => "VALUESET_VERSION_CHECK",
            Self::AbstractCodeNotAllowed => "ABSTRACT_CODE_NOT_ALLOWED",
            Self::CodeCaseDifference => "CODE_CASE_DIFFERENCE",
            Self::CodeNotInNormalForm => "CODE_NOT_IN_NORMAL_FORM",
            Self::CodeSystemVersionNeeded => "CODESYSTEM_VERSION_NEEDED",
            Self::StatusCodeWarningCode => "STATUS_CODE_WARNING_CODE",
            Self::ConceptDeprecatedInValueSet => "CONCEPT_DEPRECATED_IN_VALUESET",
            Self::DeprecatedConceptFound => "DEPRECATED_CONCEPT_FOUND",
            Self::InactiveConceptFound => "INACTIVE_CONCEPT_FOUND",
            Self::InactiveDisplayFound => "INACTIVE_DISPLAY_FOUND",
            Self::MsgDraft => "MSG_DRAFT_SRC_STATUS",
            Self::MsgDeprecated => "MSG_DEPRECATED",
            Self::MsgWithdrawn => "MSG_WITHDRAWN",
            Self::MsgExperimental => "MSG_EXPERIMENTAL",
            Self::UnableToInferCodeSystem => "UNABLE_TO_INFER_CODESYSTEM",
            Self::UnableToResolveSystemValueSetHasMultipleMatches => {
                "Unable_to_resolve_system__value_set_has_multiple_matches"
            }
            Self::CodeSystemCsNoSupplement => "CODESYSTEM_CS_NO_SUPPLEMENT",
            Self::CodeSystemCsSuppSameUrl => "CODESYSTEM_CS_SUPP_SAME_URL",
            Self::TerminologyTxSystemValueSet2 => "Terminology_TX_System_ValueSet2",
            Self::TerminologyTxSystemRelative => "Terminology_TX_System_Relative",
            Self::CodingHasNoSystemCannotValidate => "Coding_has_no_system__cannot_validate",
            Self::CodingHasNoSystemOrCodeCannotValidate => {
                "Coding_has_no_system_or_code__cannot_validate"
            }
            Self::CodeSystemNotEnumerable => "CODESYSTEM_NOT_ENUMERABLE",
            Self::ValueSetTooCostly => "VALUESET_TOO_COSTLY",
            Self::TxGeneralError => "TX_GENERAL_ERROR",
            Self::Declared(key) => key,
        }
    }
}
