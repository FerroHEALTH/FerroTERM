// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The `ValueSet` search: `url`, `version` and `title`
//! (<https://hl7.org/fhir/R4B/valueset.html#search>), in the pages `_count`
//! asks for (<https://hl7.org/fhir/R4/search.html#count>).

use std::sync::Arc;

use fhir_search::string::StringMatch;
use fhir_terminology::valueset::model::ValueSetModel;
use http::StatusCode;

use crate::outcome::Failure;
use crate::persistence::{Record, ResourceType};
use crate::state::AppState;
use crate::version::store::naming_system::{strings, text, unsupported_modifier};

/// The parameter that names how many matches a page holds.
pub(crate) const COUNT: &str = "_count";

/// The parameter a `next` link carries: the id of the last match of the page
/// before.
///
/// A server provides its own parameters in the page links
/// (<https://hl7.org/fhir/R4/search.html#count>). An id keeps its place when
/// a value set is written or deleted between two pages, where an offset would
/// repeat a match or skip one.
const AFTER: &str = "page-after";

/// The parameters this search answers, for the refusal of any other.
const ANSWERED: &str = "`url`, `version`, `title`, `_count`, `_elements` or `_summary`";

/// What a `ValueSet` search asks: every named parameter must match.
#[derive(Debug, Default)]
pub(crate) struct Search {
    /// `url`, matched as written.
    url: Option<String>,
    /// `version`, matched as written.
    version: Option<String>,
    /// One entry per `title`: the match its modifier names and the
    /// alternatives of its `OR`, of which one must match
    /// (<https://hl7.org/fhir/R4/search.html#combining>).
    titles: Vec<(StringMatch, Vec<String>)>,
    /// `_count`, the most matches a page holds.
    count: Option<usize>,
    /// The id the page starts after.
    after: Option<String>,
}

/// One page of the matches of a search.
#[derive(Debug)]
pub(crate) struct Page<T> {
    /// The matches of the page, in the order of their ids.
    pub(crate) matches: Vec<T>,
    /// The id the next page starts after, while more matches remain.
    pub(crate) next: Option<String>,
}

impl Search {
    /// Reads the search parameters of `query`.
    ///
    /// # Errors
    ///
    /// A parameter or modifier this server does not answer is a 400
    /// `not-supported`, a `title` the search grammar refuses and a `_count`
    /// that is no whole number are a 400 `value`, and a paging parameter
    /// given twice is a 400 `invalid`.
    pub(crate) fn parse(query: &[(String, String)]) -> Result<Self, Failure> {
        let mut search = Self::default();
        for (name, value) in query {
            match name.as_str() {
                "url" => search.url = Some(value.clone()),
                "version" => search.version = Some(value.clone()),
                COUNT => once(name, &mut search.count, whole_number(value)?)?,
                AFTER => once(name, &mut search.after, value.clone())?,
                "_format" | crate::elements::PARAMETER | crate::elements::SUMMARY => {}
                other => {
                    let (parameter, modifier) = match other.split_once(':') {
                        Some((parameter, modifier)) => (parameter, Some(modifier)),
                        None => (other, None),
                    };
                    if parameter != "title" {
                        return Err(Failure::new(
                            StatusCode::BAD_REQUEST,
                            "not-supported",
                            format!("search parameter `{other}` is not supported; use {ANSWERED}"),
                        ));
                    }
                    let matching = StringMatch::from_modifier(modifier)
                        .ok_or_else(|| unsupported_modifier(name))?;
                    search.titles.push((matching, strings(name, value)?));
                }
            }
        }
        Ok(search)
    }

    /// The loaded value sets the search matches, each with its id; the
    /// persisted ones are left out because a search lists those from their
    /// records.
    pub(crate) fn loaded(&self, state: &AppState) -> Vec<(String, Arc<ValueSetModel>)> {
        state
            .value_set_instances()
            .into_iter()
            .filter(|(id, url, version)| {
                self.names(Some(url), version.as_deref())
                    && state.persisted_record(ResourceType::ValueSet, id).is_none()
            })
            .filter_map(|(id, ..)| Some((state.value_set_instance(&id)?, id)))
            .filter(|(model, _)| self.titled(model.title.as_deref()))
            .map(|(model, id)| (id, model))
            .collect()
    }

    /// Whether the search matches a persisted value set.
    pub(crate) fn matches(&self, record: &Record) -> bool {
        self.names(record.url.as_deref(), record.version.as_deref())
            && self.titled(text(&record.resource, "title"))
    }

    /// Whether `url` and `version` are the ones the search names.
    fn names(&self, url: Option<&str>, version: Option<&str>) -> bool {
        self.url.as_deref().is_none_or(|asked| url == Some(asked))
            && self
                .version
                .as_deref()
                .is_none_or(|asked| version == Some(asked))
    }

    /// Whether `title` matches every `title` of the search.
    fn titled(&self, title: Option<&str>) -> bool {
        self.titles.iter().all(|(matching, values)| {
            title.is_some_and(|title| values.iter().any(|value| matching.matches(title, value)))
        })
    }

    /// Whether the search asks for the count of its matches alone: "if
    /// `_count` has the value 0, this shall be treated the same as
    /// `_summary=count`" (<https://hl7.org/fhir/R4/search.html#count>).
    pub(crate) fn is_count(&self) -> bool {
        self.count == Some(0)
    }

    /// The page of `found` the search asks for, every match with its id.
    pub(crate) fn page<T>(&self, mut found: Vec<(String, T)>) -> Page<T> {
        found.sort_by(|(left, _), (right, _)| left.cmp(right));
        if let Some(after) = &self.after {
            found.retain(|(id, _)| id > after);
        }
        let mut next = None;
        if let Some(count) = self.count.filter(|count| *count < found.len()) {
            found.truncate(count);
            next = found.last().map(|(id, _)| id.clone());
        }
        Page {
            matches: found.into_iter().map(|(_, matched)| matched).collect(),
            next,
        }
    }
}

/// The query of the page after `after`: the one the client sent, its `_count`
/// among it, with the page it starts at.
///
/// A resource id holds letters, digits, `-` and `.` alone
/// (<https://hl7.org/fhir/R4/datatypes.html#id>), so it is written as it is.
pub(crate) fn next_query(query: Option<&str>, after: &str) -> String {
    let mut kept: Vec<&str> = query
        .unwrap_or_default()
        .split('&')
        .filter(|part| !part.is_empty() && part.split('=').next() != Some(AFTER))
        .collect();
    let start = format!("{AFTER}={after}");
    kept.push(&start);
    kept.join("&")
}

/// Sets `held` to `value`, unless `name` was given before.
fn once<T>(name: &str, held: &mut Option<T>, value: T) -> Result<(), Failure> {
    if held.replace(value).is_some() {
        return Err(Failure::new(
            StatusCode::BAD_REQUEST,
            "invalid",
            format!("`{name}` is given more than once"),
        ));
    }
    Ok(())
}

/// The whole number `_count` names.
fn whole_number(value: &str) -> Result<usize, Failure> {
    let Ok(count) = value.parse() else {
        return Err(Failure::new(
            StatusCode::BAD_REQUEST,
            "value",
            format!("the value of `{COUNT}` is not a whole number"),
        ));
    };
    Ok(count)
}
