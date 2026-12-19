// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! What the Overview page keeps of the server's usage and audit trail: the
//! calls of the last day grouped by the kind of work, and the latest writes.
//!
//! No specification governs this page: our own design.

use serde::Serialize;

use crate::fhir::sync::audit::{Event, Kind};
use crate::fhir::sync::usage::{HourUsage, Usage};

/// The hours the Overview's usage covers.
pub(crate) const DAY: u16 = 24;

/// The writes the Overview lists.
const CHANGES: usize = 6;

/// The kind of work an operation group does, as the Overview's chart groups
/// the calls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Work {
    /// `$lookup`, `$validate-code` and `$subsumes`.
    Answer,
    /// `$expand`, `$translate` and `$closure`.
    Compute,
    /// Reads, searches, writes and the rest.
    Other,
}

impl Work {
    /// The work of the server's operation group `operation`.
    fn of(operation: &str) -> Self {
        match operation {
            "lookup" | "validate_code" | "subsumes" => Self::Answer,
            "expand" | "translate" | "closure" => Self::Compute,
            _ => Self::Other,
        }
    }
}

/// One hour of calls by the kind of work.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub(crate) struct HourWork {
    /// The start of the hour.
    pub(crate) start: String,
    /// Look-ups, validations and subsumption tests.
    pub(crate) answer: u64,
    /// Expansions, translations and closures.
    pub(crate) compute: u64,
    /// Every other call.
    pub(crate) other: u64,
}

impl HourWork {
    /// The calls of `hour` by the kind of work.
    fn of(hour: &HourUsage) -> Self {
        let mut work = Self {
            start: hour.start.clone(),
            ..Self::default()
        };
        for (operation, requests) in &hour.operations {
            let total = match Work::of(operation) {
                Work::Answer => &mut work.answer,
                Work::Compute => &mut work.compute,
                Work::Other => &mut work.other,
            };
            *total = total.saturating_add(*requests);
        }
        work
    }
}

/// The calls of the last day.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Today {
    /// Every request.
    pub(crate) requests: u64,
    /// The 95th percentile latency, in milliseconds.
    pub(crate) p95_ms: Option<u32>,
    /// The calls per hour by the kind of work.
    pub(crate) hourly: Vec<HourWork>,
}

impl Today {
    /// The day of `usage`.
    pub(crate) fn of(usage: &Usage) -> Self {
        Self {
            requests: usage.totals.requests,
            p95_ms: usage.totals.p95_ms,
            hourly: usage.hourly.iter().map(HourWork::of).collect(),
        }
    }
}

/// The latest writes of `trail`, which the server answers newest first.
pub(crate) fn changes(trail: Vec<Event>) -> Vec<Event> {
    trail
        .into_iter()
        .filter(|event| event.kind == Kind::Write)
        .take(CHANGES)
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::{HourWork, changes};
    use crate::fhir::sync::audit::{Event, Kind};
    use crate::fhir::sync::usage::HourUsage;

    #[test]
    fn an_hour_s_calls_are_grouped_by_the_kind_of_work() {
        let hour = HourUsage {
            start: "2026-12-19T09:00:00Z".to_owned(),
            operations: BTreeMap::from([
                ("lookup".to_owned(), 5),
                ("validate_code".to_owned(), 3),
                ("expand".to_owned(), 2),
                ("search".to_owned(), 4),
                ("write".to_owned(), 1),
            ]),
            ..HourUsage::default()
        };
        let work = HourWork::of(&hour);
        assert_eq!((8, 2, 5), (work.answer, work.compute, work.other));
    }

    #[test]
    fn the_changes_are_the_latest_writes_alone() {
        let event = |kind| Event {
            kind,
            ..Event::default()
        };
        let trail = [vec![event(Kind::Reload)], vec![event(Kind::Write); 8]].concat();
        let kept = changes(trail);
        assert_eq!(6, kept.len());
        assert!(kept.iter().all(|event| event.kind == Kind::Write));
    }
}
