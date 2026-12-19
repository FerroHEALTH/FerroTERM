// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! What the Overview page keeps of the server's usage, its audit trail and
//! the sync service's releases: the calls of the last day by operation, the
//! latest changes with repeated writes folded into one, and the releases
//! served and waiting.
//!
//! No specification governs this page: our own design.

use serde::Serialize;

use crate::fhir::sync::audit::{Event, Kind};
use crate::fhir::sync::record::{Releases, Waiting};
use crate::fhir::sync::usage::{OperationFigures, Usage};

/// The hours the Overview's usage covers.
pub(crate) const DAY: u16 = 24;

/// The changes the Overview lists.
const CHANGES: usize = 6;

/// The calls of one operation group by how they were answered.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub(crate) struct OperationCalls {
    /// The operation group, such as `lookup` or `validate_code`.
    pub(crate) operation: String,
    /// The calls answered with a success.
    pub(crate) answered: u64,
    /// The calls answered with a `4xx`.
    pub(crate) refused: u64,
    /// The calls answered with a `5xx`.
    pub(crate) failed: u64,
}

impl OperationCalls {
    /// The calls of `group` by how they were answered.
    fn of(group: &OperationFigures) -> Self {
        let figures = group.figures;
        Self {
            operation: group.operation.clone(),
            answered: figures
                .requests
                .saturating_sub(figures.refused)
                .saturating_sub(figures.failed),
            refused: figures.refused,
            failed: figures.failed,
        }
    }
}

/// The calls of the last day.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Today {
    /// Every request.
    pub(crate) requests: u64,
    /// The requests answered with a `4xx`.
    pub(crate) refused: u64,
    /// The requests answered with a `5xx`.
    pub(crate) failed: u64,
    /// The 95th percentile latency, in milliseconds.
    pub(crate) p95_ms: Option<u32>,
    /// The calls per operation group, the busiest first.
    pub(crate) operations: Vec<OperationCalls>,
}

impl Today {
    /// The day of `usage`.
    pub(crate) fn of(usage: &Usage) -> Self {
        Self {
            requests: usage.totals.requests,
            refused: usage.totals.refused,
            failed: usage.totals.failed,
            p95_ms: usage.totals.p95_ms,
            operations: usage.operations.iter().map(OperationCalls::of).collect(),
        }
    }
}

/// One change to a stored resource: the newest write of a run of writes
/// that one caller made to one resource, and how many writes the run holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct Change {
    /// The newest write of the run.
    #[serde(flatten)]
    pub(crate) event: Event,
    /// The writes in the run.
    pub(crate) count: usize,
}

impl Change {
    /// Whether `event` continues this run: the same action on the same
    /// resource by the same caller.
    fn continues(&self, event: &Event) -> bool {
        self.event.action == event.action
            && self.event.target == event.target
            && self.event.actor == event.actor
    }
}

/// The latest changes of `trail`, which the server answers newest first:
/// its writes, each run of writes one caller made to one resource folded
/// into one change.
pub(crate) fn changes(trail: Vec<Event>) -> Vec<Change> {
    let mut kept: Vec<Change> = Vec::with_capacity(CHANGES);
    for event in trail.into_iter().filter(|event| event.kind == Kind::Write) {
        if let Some(last) = kept.last_mut()
            && last.continues(&event)
        {
            last.count = last.count.saturating_add(1);
            continue;
        }
        if kept.len() == CHANGES {
            break;
        }
        kept.push(Change { event, count: 1 });
    }
    kept
}

/// The sync service's releases as the Overview shows them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct ReleaseState {
    /// The releases the server reads.
    pub(crate) served: usize,
    /// The items staged and waiting for an activation.
    pub(crate) staged: Vec<Waiting>,
}

impl From<Releases> for ReleaseState {
    fn from(releases: Releases) -> Self {
        Self {
            served: releases.served.len(),
            staged: releases.staged,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{OperationCalls, changes};
    use crate::fhir::sync::audit::{Action, Actor, Event, Kind, Target};
    use crate::fhir::sync::usage::{Figures, OperationFigures};

    /// A write of `action` to the code system `id` by the client `client`.
    fn write(action: Action, id: &str, client: &str) -> Event {
        Event {
            kind: Kind::Write,
            action,
            actor: Actor {
                client_id: Some(client.to_owned()),
                ..Actor::default()
            },
            target: Target {
                resource_type: Some("CodeSystem".to_owned()),
                id: Some(id.to_owned()),
                run: None,
            },
            ..Event::default()
        }
    }

    #[test]
    fn an_operation_s_calls_split_into_answered_refused_and_failed() {
        let group = OperationFigures {
            operation: "lookup".to_owned(),
            figures: Figures {
                requests: 40,
                refused: 3,
                failed: 1,
                p95_ms: Some(7),
            },
        };
        let calls = OperationCalls::of(&group);
        assert_eq!((36, 3, 1), (calls.answered, calls.refused, calls.failed));
    }

    #[test]
    fn the_changes_are_the_latest_writes_alone() {
        let reload = Event {
            kind: Kind::Reload,
            ..Event::default()
        };
        let trail = (0..8)
            .map(|n| write(Action::Update, &format!("cs-{n}"), "editor"))
            .chain([reload])
            .collect();
        let kept = changes(trail);
        assert_eq!(6, kept.len());
        assert!(kept.iter().all(|change| change.event.kind == Kind::Write));
        assert!(kept.iter().all(|change| change.count == 1));
    }

    #[test]
    fn a_run_of_one_caller_s_writes_to_one_resource_is_one_change_with_its_count() {
        let trail = vec![
            write(Action::Update, "editable", "editor"),
            write(Action::Update, "editable", "editor"),
            write(Action::Update, "editable", "editor"),
            write(Action::Update, "map", "editor"),
            write(Action::Update, "map", "editor"),
        ];
        let counts: Vec<_> = changes(trail)
            .iter()
            .map(|change| (change.event.target.id.clone(), change.count))
            .collect();
        assert_eq!(
            vec![
                (Some("editable".to_owned()), 3),
                (Some("map".to_owned()), 2)
            ],
            counts
        );
    }

    #[test]
    fn another_caller_another_action_or_an_interleaved_write_starts_a_new_change() {
        let trail = vec![
            write(Action::Update, "editable", "editor"),
            write(Action::Update, "editable", "importer"),
            write(Action::Create, "editable", "importer"),
            write(Action::Update, "map", "importer"),
            write(Action::Create, "editable", "importer"),
        ];
        assert_eq!(5, changes(trail).len());
    }
}
