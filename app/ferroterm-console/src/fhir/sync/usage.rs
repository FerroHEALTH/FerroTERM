// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! Who calls the server, as its admin listener answers `GET /usage`: the
//! totals, the figures per operation, one row per token client and one entry
//! per hour.
//!
//! Every element is optional here, so an answer a newer server writes still
//! draws. No specification governs this document: it is FerroTERM's own.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::fhir::FhirClient;
use crate::fhir::error::FhirError;
use crate::fhir::exchange::{ADMIN, Method, USAGE};
use crate::fhir::sync::admin_route;

/// Counts, refusals, failures and the 95th percentile latency.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub(crate) struct Figures {
    /// Every request.
    pub(crate) requests: u64,
    /// The requests answered with a `4xx`.
    pub(crate) refused: u64,
    /// The requests answered with a `5xx`.
    pub(crate) failed: u64,
    /// The upper bound of the latency bucket the 95th percentile falls in,
    /// in milliseconds.
    pub(crate) p95_ms: Option<u32>,
}

/// The figures of one operation group.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub(crate) struct OperationFigures {
    /// The operation group, such as `lookup` or `validate_code`.
    pub(crate) operation: String,
    /// Its figures.
    #[serde(flatten)]
    pub(crate) figures: Figures,
}

/// What kind of caller a usage row counts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ClientKind {
    /// A client whose credential the server verified, by its `client_id`.
    Token,
    /// Every request no verified credential came with.
    Anonymous,
    /// The verified clients past the record's cap.
    Unlisted,
    /// A kind this console predates.
    #[default]
    #[serde(other)]
    Other,
}

/// The figures of one client.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub(crate) struct ClientUsage {
    /// What kind of caller it is.
    pub(crate) kind: ClientKind,
    /// The `client_id` of a token client.
    pub(crate) client_id: Option<String>,
    /// Its figures over the window.
    #[serde(flatten)]
    pub(crate) figures: Figures,
    /// The operation group it called most.
    pub(crate) top_operation: Option<String>,
    /// Its first request the record holds.
    pub(crate) first_seen: Option<String>,
    /// Its last request.
    pub(crate) last_call: Option<String>,
    /// The FHIR versions it called, by path segment.
    pub(crate) versions: Vec<String>,
    /// The scopes its last verified credential granted.
    pub(crate) scopes: Vec<String>,
    /// Its figures per operation group, the busiest first.
    pub(crate) operations: Vec<OperationFigures>,
}

/// The requests of one hour.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub(crate) struct HourUsage {
    /// The start of the hour.
    pub(crate) start: String,
    /// Every request.
    pub(crate) requests: u64,
    /// The requests answered with a `4xx`.
    pub(crate) refused: u64,
    /// The requests answered with a `5xx`.
    pub(crate) failed: u64,
    /// The requests per operation group.
    pub(crate) operations: BTreeMap<String, u64>,
}

/// The answer of `GET /usage`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub(crate) struct Usage {
    /// The start of the first hour.
    pub(crate) from: String,
    /// The end of the last hour.
    pub(crate) to: String,
    /// The hours covered.
    pub(crate) hours: u16,
    /// Every request in the window.
    pub(crate) totals: Figures,
    /// The figures per operation group, the busiest first.
    pub(crate) operations: Vec<OperationFigures>,
    /// The figures per client, the busiest first.
    pub(crate) clients: Vec<ClientUsage>,
    /// Every hour of the window, oldest first.
    pub(crate) hourly: Vec<HourUsage>,
}

impl FhirClient {
    /// Who called the server over the last `hours` hours.
    ///
    /// # Errors
    ///
    /// Returns the [`FhirError`] of a listener that could not be reached,
    /// refused (`400` for a window outside 1 to 336 hours), or answered
    /// something that is no usage report.
    pub(crate) async fn usage(&self, hours: u16) -> Result<Usage, FhirError> {
        let url = admin_route(ADMIN, &[USAGE])
            .query("hours", &hours.to_string())
            .render(self.root.as_str());
        Ok(self.admin_json(Method::Get, &url).await?.0)
    }
}
