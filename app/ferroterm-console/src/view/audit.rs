// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! What the audit trail page keeps of the events the server and the sync
//! service record: the reader's search and filters, and both trails merged.

use std::cmp::Ordering;

use serde::Deserialize;

use crate::fhir::sync::audit::{Event, Kind, Outcome, Service};
use crate::view::listing::Ask;

/// The filters of the trail: `?outcome=&service=&kind=`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub(crate) struct AuditFilters {
    /// The outcomes a row may have; none keeps every row.
    #[serde(deserialize_with = "crate::view::listing::comma_list")]
    pub(crate) outcome: Vec<Outcome>,
    /// The services a row may come from; none keeps every row.
    #[serde(deserialize_with = "crate::view::listing::comma_list")]
    pub(crate) service: Vec<Service>,
    /// The kinds a row may have; none keeps every row.
    #[serde(deserialize_with = "crate::view::listing::comma_list")]
    pub(crate) kind: Vec<Kind>,
}

impl Event {
    /// Whether the event holds every word `ask` searches for and passes
    /// `filters`.
    pub(crate) fn kept(&self, ask: &Ask, filters: &AuditFilters) -> bool {
        let texts = [
            self.actor.subject.as_deref(),
            self.actor.client_id.as_deref(),
            self.target.resource_type.as_deref(),
            self.target.id.as_deref(),
            self.target.run.as_deref(),
            self.request_id.as_deref(),
            self.description.as_deref(),
        ];
        let texts: Vec<&str> = texts.into_iter().flatten().collect();
        ask.matches(&texts)
            && (filters.outcome.is_empty() || filters.outcome.contains(&self.outcome))
            && (filters.service.is_empty() || filters.service.contains(&self.service))
            && (filters.kind.is_empty() || filters.kind.contains(&self.kind))
    }

    /// The order of two events on `column`, or `None` for a column the list
    /// does not sort.
    pub(crate) fn order(column: &str, left: &Self, right: &Self) -> Option<Ordering> {
        (column == "recorded").then(|| left.recorded.cmp(&right.recorded))
    }
}

/// The events of both trails, newest first: each service answers its own
/// newest first, and the time it recorded orders the two together.
pub(crate) fn merged(trails: Vec<Vec<Event>>) -> Vec<Event> {
    let mut events: Vec<Event> = trails.into_iter().flatten().collect();
    events.sort_by(|left, right| right.recorded.cmp(&left.recorded));
    events
}

#[cfg(test)]
mod tests {
    use super::{AuditFilters, merged};
    use crate::fhir::sync::audit::{Event, Outcome, Service};
    use crate::view::listing::Ask;

    fn event(json: &str) -> Event {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn the_trails_of_both_services_merge_newest_first() {
        let server = [event(
            r#"{"id": "a", "recorded": "2026-12-19T08:00:00Z", "service": "ferroterm",
                "kind": "write", "action": "update", "outcome": "refused", "status": 412,
                "actor": {"subject": "lea", "client_id": "ferroterm-console"}, "source": "fhir",
                "target": {"resource_type": "CodeSystem", "id": "ward"},
                "delivery": {"state": "sent", "at": "2026-12-19T08:00:01Z"}}"#,
        )];
        let sync = [event(
            r#"{"id": "b", "recorded": "2026-12-19T09:00:00Z", "service": "ferroterm-sync",
                "kind": "sync_run", "action": "execute", "outcome": "success",
                "actor": {}, "source": "schedule", "target": {"run": "r1"},
                "delivery": {"state": "not_configured"}}"#,
        )];
        let rows = merged(vec![server.to_vec(), sync.to_vec()]);
        assert_eq!(rows[0].id, "b");
        assert_eq!(rows[0].service, Service::Sync);
        assert_eq!(rows[1].target.id.as_deref(), Some("ward"));
    }

    #[test]
    fn a_value_the_console_predates_still_draws_the_event() {
        let row = event(
            r#"{"id": "c", "recorded": "2026-12-19T09:00:00Z", "service": "ferroterm",
                "kind": "purge", "action": "erase", "outcome": "partial", "actor": {},
                "source": "cron", "target": {}, "delivery": {"state": "lost"}}"#,
        );
        assert_eq!(row.outcome, Outcome::Other);
    }

    #[test]
    fn the_search_and_the_filters_keep_the_rows_they_name() {
        let row = event(
            r#"{"id": "a", "recorded": "2026-12-19T08:00:00Z", "service": "ferroterm",
                "kind": "write", "action": "update", "outcome": "refused",
                "actor": {"client_id": "ward-app"}, "source": "fhir", "target": {},
                "delivery": {"state": "queued"}}"#,
        );
        let ask = |q: &str| Ask {
            q: q.to_owned(),
            ..Ask::default()
        };
        let none = AuditFilters::default();
        assert!(row.kept(&ask("WARD"), &none));
        assert!(!row.kept(&ask("other"), &none));
        let failed = AuditFilters {
            outcome: vec![Outcome::Failed],
            ..AuditFilters::default()
        };
        assert!(!row.kept(&ask(""), &failed));
        let server = AuditFilters {
            service: vec![Service::Server],
            ..AuditFilters::default()
        };
        assert!(row.kept(&ask(""), &server));
    }
}
