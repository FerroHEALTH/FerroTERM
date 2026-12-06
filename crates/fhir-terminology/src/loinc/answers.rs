// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! LOINC's answer lists: the answers of a list, the `LIST` and
//! `answers-for` filters over them, and the `answer-list` filter, their inverse.

use concept_graph::ordinal::Ordinal;
use concept_store::record;

use super::{ANSWER_LIST_KEY, ANSWERS_KEY, LoincProvider};
use crate::provider::ConceptSet;
use crate::provider::error::ProviderError;
use crate::stored::storage;

impl LoincProvider {
    /// The answer codes of the list `code`, when it is one.
    pub(super) fn answers_of(&self, code: &str) -> Result<Option<Vec<String>>, ProviderError> {
        let Some(ordinal) = self.stored().store.ordinal(code).map_err(storage)? else {
            return Ok(None);
        };
        let Some(key) = self.stored().key_of(ANSWERS_KEY) else {
            return Ok(None);
        };
        let properties = self.stored().store.properties(ordinal).map_err(storage)?;
        Ok(properties
            .into_iter()
            .find(|(k, _)| *k == key)
            .map(|(_, values)| {
                values
                    .into_iter()
                    .filter_map(|v| match v {
                        record::PropertyValueRef::Code(c) => Some(c.to_owned()),
                        _ => None,
                    })
                    .collect()
            }))
    }

    /// The answer codes `value` asks for: the answers of an answer list, or the
    /// answers of the list a term is linked to.
    ///
    /// The ecosystem IG defines the filter: "all the answers (LA) in the answer list
    /// associated with the code, which is either the answer list itself (LL)
    /// or a LOINC term that has an associated answer list"
    /// (<https://hl7.org/fhir/uv/tx-ecosystem/requirements.html>, LOINC).
    pub(super) fn answers_filter(&self, value: &str) -> Result<ConceptSet, ProviderError> {
        let mut set = ConceptSet::new();
        for list in self.answer_lists(value)? {
            for answer in self.answers_of(&list)?.unwrap_or_default() {
                if let Some(ordinal) = self.stored().store.ordinal(&answer).map_err(storage)? {
                    set.insert(ordinal.index());
                }
            }
        }
        Ok(set)
    }

    /// The answer lists the answer `value` is in: every concept whose answers
    /// name it.
    pub(super) fn lists_of_answer(&self, value: &str) -> Result<ConceptSet, ProviderError> {
        let mut set = ConceptSet::new();
        let Some(key) = self.stored().key_of(ANSWERS_KEY) else {
            return Ok(set);
        };
        for index in 0..self.stored().concepts {
            let answers = self
                .stored()
                .store
                .property(Ordinal::new(index), key)
                .map_err(storage)?;
            if answers.iter().any(
                |answer| matches!(answer, record::PropertyValueRef::Code(code) if *code == value),
            ) {
                set.insert(index);
            }
        }
        Ok(set)
    }

    /// The answer lists `value` names: itself when it is one, else the lists
    /// the term is linked to.
    fn answer_lists(&self, value: &str) -> Result<Vec<String>, ProviderError> {
        if self.answers_of(value)?.is_some() {
            return Ok(vec![value.to_owned()]);
        }
        let Some(ordinal) = self.stored().store.ordinal(value).map_err(storage)? else {
            return Ok(Vec::new());
        };
        let Some(key) = self.stored().key_of(ANSWER_LIST_KEY) else {
            return Ok(Vec::new());
        };
        Ok(self
            .stored()
            .store
            .property(ordinal, key)
            .map_err(storage)?
            .into_iter()
            .filter_map(|linked| match linked {
                record::PropertyValueRef::Code(code) => Some(code.to_owned()),
                _ => None,
            })
            .collect())
    }
}
