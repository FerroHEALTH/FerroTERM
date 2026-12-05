// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The `classificationCode` extension on an ICD-11 `Coding`.
//!
//! The contract is the HL7 terminology ecosystem IG's ICD-11 page
//! (`HL7/fhir-tx-ecosystem-ig` at `9c2bbce`, `input/pagecontent/icd-11.md`,
//! "The classificationCode extension"): the extension carries the short
//! classification code beside an entity id, or the short-code form of an
//! expression written in entity ids, and is only defined for an MMS or ICF
//! `Coding`. When present it is validated, and a value that is not the code's
//! classification code, the extension on a code that has none, on a code
//! already given as its classification code, or on a `Coding` of any other
//! system is an error that makes the `Coding` invalid.

use ::icd11::Linearization;
use ::icd11::expression::Expression;

use crate::provider::coding_extension::{Scope, Verdict};
use crate::provider::{Concept, Located};

use super::Icd11Provider;

/// The extension's URL (provisional, as the page gives it).
pub const CLASSIFICATION_CODE: &str = "http://id.who.int/icd/schema/extension/classificationCode";

/// The codings the extension is defined for.
pub(super) const SCOPE: Scope = Scope {
    name: "classificationCode",
    codings: "ICD-11 MMS and ICF",
    message: "ICD11_CLASSIFICATION_CODE_SYSTEM",
};

impl Icd11Provider {
    /// Whether `sent` writes every code of the expression as an entity id.
    pub(super) fn in_id_form(&self, sent: &str) -> bool {
        let Some(expression) = Expression::parse(
            sent.trim(),
            self.system().linearization == Linearization::Icf,
        ) else {
            return false;
        };
        std::iter::once(&expression.root)
            .chain(&expression.members)
            .flat_map(|group| std::iter::once(&group.code).chain(&group.qualifiers))
            .all(|code| self.ordinal_of_id(code).is_some())
    }

    /// The classification code of a located concept: the short code of an
    /// entity, the short-code form of an expression.
    fn classification_code_of(&self, concept: Concept) -> Option<String> {
        if concept.index() < self.stored().concepts {
            return self.classification_code(concept.index());
        }
        self.cluster_of(concept)
            .and_then(|cluster| self.cluster_classification_code(&cluster))
    }

    /// The verdict on the `classificationCode` extension with `value` on a
    /// `Coding` that `sent` the code located as `located`; the Foundation
    /// defines no rule for it, so its `Coding` falls under [`SCOPE`].
    // NOTE: the texts are the ecosystem's messages for the `cs-validate-coding-cc-*`
    // cases at 9c2bbce (`tests/messages-tx.fhir.org.json`); the page fixes the rules only.
    pub(super) fn classification_code_extension(
        &self,
        sent: &str,
        located: &Located,
        value: Option<&str>,
    ) -> Verdict {
        let given = value.unwrap_or_default();
        if !self.in_id_form(sent) {
            return Verdict::Invalid {
                message: "ICD11_CLASSIFICATION_CODE_NOT_ID",
                text: format!(
                    "The classificationCode extension is only used when the code is an entity id, and '{sent}' is not one (the entity id is '{}')",
                    located.code
                ),
            };
        }
        match self.classification_code_of(located.concept) {
            None => Verdict::Invalid {
                message: "ICD11_CLASSIFICATION_CODE_NONE",
                text: format!(
                    "The classificationCode extension says '{given}', but '{}' has no classification code",
                    located.code
                ),
            },
            Some(code) if code == given => Verdict::Valid,
            Some(code) => Verdict::Invalid {
                message: "ICD11_CLASSIFICATION_CODE_WRONG",
                text: format!(
                    "The classificationCode extension says '{given}', but the classification code of '{}' is '{code}'",
                    located.code
                ),
            },
        }
    }
}
