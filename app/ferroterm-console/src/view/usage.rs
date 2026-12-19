// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! What the API usage page and a client's page draw of the server's
//! `GET /usage` answer.

use serde::{Deserialize, Serialize};

use crate::fhir::sync::usage::{ClientKind, ClientUsage, Figures, OperationFigures, Usage};
use crate::view::listing::{Ask, Window};

/// The windows a reader picks from, in hours: a day, seven days and the
/// fourteen days the server keeps.
pub(crate) const WINDOWS: [u16; 3] = [24, 168, 336];

/// `?hours=`: the window a page reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub(crate) struct Hours {
    /// The hours, one of [`WINDOWS`].
    pub(crate) hours: u16,
}

impl Default for Hours {
    fn default() -> Self {
        Self { hours: 168 }
    }
}

impl Hours {
    /// The window asked for, or seven days for one the page does not offer.
    pub(crate) fn window(self) -> u16 {
        if WINDOWS.contains(&self.hours) {
            self.hours
        } else {
            Self::default().hours
        }
    }
}

/// The figures of a client, an operation or the whole window.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FigureCells {
    /// Every request.
    pub(crate) requests: u64,
    /// The requests answered with a `4xx`.
    pub(crate) refused: u64,
    /// The requests answered with a `5xx`.
    pub(crate) failed: u64,
    /// The 95th percentile latency bound, in milliseconds.
    pub(crate) p95_ms: Option<u32>,
}

impl From<Figures> for FigureCells {
    fn from(figures: Figures) -> Self {
        Self {
            requests: figures.requests,
            refused: figures.refused,
            failed: figures.failed,
            p95_ms: figures.p95_ms,
        }
    }
}

/// One operation group's row.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OperationRow {
    /// The operation group.
    pub(crate) operation: String,
    /// Its figures.
    #[serde(flatten)]
    pub(crate) figures: FigureCells,
}

impl OperationRow {
    /// The row of `figures`.
    fn of(figures: &OperationFigures) -> Self {
        Self {
            operation: figures.operation.clone(),
            figures: figures.figures.into(),
        }
    }
}

/// How a page names a client: its `client_id`, or the kind of the row that
/// counts the callers no credential named.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub(crate) struct ClientKey {
    /// The `client_id` of a token client.
    pub(crate) id: Option<String>,
    /// The kind of the row.
    pub(crate) kind: Kind,
}

/// The kinds of usage row a page names.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Kind {
    /// A client whose credential the server verified.
    #[default]
    Token,
    /// The callers with no verified credential.
    Anonymous,
    /// The verified clients past the record's cap.
    Unlisted,
}

impl ClientKey {
    /// The key of `client`, or `None` for a kind this console predates.
    fn of(client: &ClientUsage) -> Option<Self> {
        let kind = match client.kind {
            ClientKind::Token => Kind::Token,
            ClientKind::Anonymous => Kind::Anonymous,
            ClientKind::Unlisted => Kind::Unlisted,
            ClientKind::Other => return None,
        };
        let id = (kind == Kind::Token)
            .then(|| client.client_id.clone())
            .flatten();
        Some(Self { id, kind })
    }
}

/// One client's row.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ClientRow {
    /// How the page names it.
    pub(crate) key: ClientKey,
    /// Its figures.
    #[serde(flatten)]
    pub(crate) figures: FigureCells,
    /// The scopes its last credential granted.
    pub(crate) scopes: Vec<String>,
    /// The operation group it called most.
    pub(crate) top_operation: Option<String>,
    /// Its first request the record holds.
    pub(crate) first_seen: Option<String>,
    /// Its last request.
    pub(crate) last_call: Option<String>,
    /// The FHIR versions it called, by path segment.
    pub(crate) versions: Vec<String>,
}

impl ClientRow {
    /// Whether the row holds every word `ask` searches for in its client id,
    /// its scopes or its top operation.
    fn kept(&self, ask: &Ask) -> bool {
        let mut texts: Vec<&str> = self.scopes.iter().map(String::as_str).collect();
        texts.extend(self.key.id.as_deref());
        texts.extend(self.top_operation.as_deref());
        ask.matches(&texts)
    }

    /// The row of `client`, or `None` for a kind this console predates.
    fn of(client: &ClientUsage) -> Option<Self> {
        Some(Self {
            key: ClientKey::of(client)?,
            figures: client.figures.into(),
            scopes: client.scopes.clone(),
            top_operation: client.top_operation.clone(),
            first_seen: client.first_seen.clone(),
            last_call: client.last_call.clone(),
            versions: client.versions.clone(),
        })
    }
}

/// One hour of the chart.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct HourPoint {
    /// The start of the hour.
    pub(crate) start: String,
    /// The requests answered with neither a `4xx` nor a `5xx`.
    pub(crate) answered: u64,
    /// The requests answered with a `4xx`.
    pub(crate) refused: u64,
    /// The requests answered with a `5xx`.
    pub(crate) failed: u64,
}

/// The API usage page.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct UsageView {
    /// The hours covered.
    pub(crate) hours: u16,
    /// Every request in the window.
    pub(crate) totals: FigureCells,
    /// The clients the reader's search keeps, the busiest first.
    pub(crate) clients: Window<ClientRow>,
    /// How many clients the window holds, the search aside.
    pub(crate) seen: usize,
    /// How many of them are token clients.
    pub(crate) tokens: usize,
    /// One point per hour, oldest first.
    pub(crate) hourly: Vec<HourPoint>,
}

impl UsageView {
    /// The page of `usage`, with the window of clients `ask` names.
    pub(crate) fn of(usage: &Usage, ask: &Ask) -> Self {
        let rows: Vec<ClientRow> = usage.clients.iter().filter_map(ClientRow::of).collect();
        let seen = rows.len();
        let tokens = rows
            .iter()
            .filter(|row| row.key.kind == Kind::Token)
            .count();
        let clients = rows.into_iter().filter(|row| row.kept(ask)).collect();
        Self {
            hours: usage.hours,
            totals: usage.totals.into(),
            clients: Window::of(clients, ask, |_column, _left, _right| None),
            seen,
            tokens,
            hourly: usage
                .hourly
                .iter()
                .map(|hour| HourPoint {
                    start: hour.start.clone(),
                    answered: hour
                        .requests
                        .saturating_sub(hour.refused)
                        .saturating_sub(hour.failed),
                    refused: hour.refused,
                    failed: hour.failed,
                })
                .collect(),
        }
    }
}

/// One client's page.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ClientView {
    /// The client's row.
    pub(crate) client: ClientRow,
    /// Its figures per operation group, the busiest first.
    pub(crate) operations: Vec<OperationRow>,
    /// The hours covered.
    pub(crate) hours: u16,
}

impl ClientView {
    /// The page of the client `key` names in `usage`, or `None` when the
    /// window holds no request of it.
    pub(crate) fn of(usage: &Usage, key: &ClientKey) -> Option<Self> {
        let client = usage
            .clients
            .iter()
            .find(|client| ClientKey::of(client).as_ref() == Some(key))?;
        Some(Self {
            operations: client.operations.iter().map(OperationRow::of).collect(),
            client: ClientRow::of(client)?,
            hours: usage.hours,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{ClientKey, ClientView, Hours, Kind, UsageView};
    use crate::fhir::sync::usage::Usage;
    use crate::view::listing::Ask;

    const ANSWER: &str = r#"{
        "from": "2026-12-12T10:00:00Z", "to": "2026-12-19T10:00:00Z", "hours": 168,
        "totals": {"requests": 40, "refused": 3, "failed": 1, "p95_ms": 7},
        "operations": [{"operation": "lookup", "requests": 40, "refused": 3, "failed": 1, "p95_ms": 7}],
        "clients": [
            {"kind": "token", "client_id": "ward-app", "requests": 30, "refused": 3, "failed": 0,
             "p95_ms": 5, "top_operation": "lookup", "first_seen": "2026-12-12T10:04:00Z",
             "last_call": "2026-12-19T09:58:00Z", "versions": ["r4"], "scopes": ["system/*.rs"],
             "operations": [{"operation": "lookup", "requests": 30, "refused": 3, "failed": 0, "p95_ms": 5}]},
            {"kind": "anonymous", "requests": 10, "refused": 0, "failed": 1, "p95_ms": 7,
             "top_operation": "lookup", "versions": [], "scopes": [], "operations": []},
            {"kind": "robot", "requests": 1}
        ],
        "hourly": [{"start": "2026-12-19T09:00:00Z", "requests": 40, "refused": 3, "failed": 1,
                    "operations": {"lookup": 40}}]
    }"#;

    #[test]
    fn the_page_keeps_the_clients_it_knows_and_splits_each_hour_by_status() {
        let usage: Usage = serde_json::from_str(ANSWER).unwrap();
        let view = UsageView::of(&usage, &Ask::default());
        let clients = &view.clients.rows;
        assert_eq!(clients.len(), 2, "a kind the console predates is no row");
        assert_eq!(clients[0].key.id.as_deref(), Some("ward-app"));
        assert_eq!(clients[1].key.kind, Kind::Anonymous);
        assert_eq!(clients[1].key.id, None);
        let hour = &view.hourly[0];
        assert_eq!((hour.answered, hour.refused, hour.failed), (36, 3, 1));
    }

    #[test]
    fn the_search_keeps_the_clients_whose_id_or_scopes_hold_it() {
        let usage: Usage = serde_json::from_str(ANSWER).unwrap();
        let ask = Ask {
            q: "system/".to_owned(),
            ..Ask::default()
        };
        let view = UsageView::of(&usage, &ask);
        assert_eq!(view.clients.page.total, 1);
        assert_eq!(view.clients.rows[0].key.id.as_deref(), Some("ward-app"));
    }

    #[test]
    fn a_client_page_finds_its_row_by_id_or_kind() {
        let usage: Usage = serde_json::from_str(ANSWER).unwrap();
        let ward = ClientKey {
            id: Some("ward-app".to_owned()),
            kind: Kind::Token,
        };
        let page = ClientView::of(&usage, &ward).unwrap();
        assert_eq!(page.client.figures.requests, 30);
        assert_eq!(page.operations[0].operation, "lookup");
        let anonymous = ClientKey {
            id: None,
            kind: Kind::Anonymous,
        };
        assert!(ClientView::of(&usage, &anonymous).is_some());
        let gone = ClientKey {
            id: Some("gone".to_owned()),
            kind: Kind::Token,
        };
        assert!(ClientView::of(&usage, &gone).is_none());
    }

    #[test]
    fn a_window_the_page_does_not_offer_reads_seven_days() {
        assert_eq!(Hours { hours: 24 }.window(), 24);
        assert_eq!(Hours { hours: 5 }.window(), 168);
    }
}
