// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! Who calls the server: the requests under the FHIR bases per token client
//! and operation, kept in memory by the hour and read on the admin listener
//! as `GET /usage`.
//!
//! No FHIR or SMART specification governs this: our own design. A client is
//! the `client_id` of a credential the gate verified, which happens on the
//! routes that change something; every other request, and every request of a
//! deployment that authenticates no caller, is the one anonymous row. The
//! record keeps the client id, the scopes the credential granted, the
//! operation, the FHIR version, the status class and the latency bucket.
//! It never keeps a token, a subject or anything the request named, and it
//! holds [`RETAINED_HOURS`] hours and [`MAX_CLIENTS`] clients at most.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use axum::extract::{MatchedPath, Request, State};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use ferrohealth_smart::resource::Access;
use http::StatusCode;
use jiff::Timestamp;
use serde::Serialize;

use crate::usage_report::{FhirVersion, group};

/// The hours the record keeps: fourteen days.
pub const RETAINED_HOURS: u16 = 336;

/// The most token clients the record names; a client past the cap is counted
/// under [`Client::Unlisted`] until an hour that named another one ages out.
pub const MAX_CLIENTS: usize = 256;

/// The longest client id kept, in characters.
const MAX_CLIENT_ID: usize = 128;

/// The most scopes kept per client.
const MAX_SCOPES: usize = 32;

/// The upper bounds of the latency buckets, in milliseconds; one more bucket
/// counts every request slower than the last bound.
const LATENCY_BOUNDS_MS: [u32; 22] = [
    1, 2, 3, 5, 7, 10, 15, 20, 30, 50, 75, 100, 150, 200, 300, 500, 750, 1_000, 2_500, 5_000,
    10_000, 60_000,
];

/// The number of latency buckets.
const BUCKETS: usize = LATENCY_BOUNDS_MS.len() + 1;

/// The seconds of one hour.
const HOUR: i64 = 3_600;

/// Who made a request.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Client {
    /// A client the gate verified a credential of, by its `client_id`.
    Token(String),
    /// A request no verified credential came with.
    Anonymous,
    /// A verified client past [`MAX_CLIENTS`].
    Unlisted,
}

impl Client {
    /// The kind the answer names.
    const fn kind(&self) -> &'static str {
        match self {
            Self::Token(_) => "token",
            Self::Anonymous => "anonymous",
            Self::Unlisted => "unlisted",
        }
    }
}

/// The client a gated route admitted, which the guard puts on the response
/// for [`Pending::finish`] to take off: the `client_id` and the granted scopes alone.
#[derive(Clone, PartialEq, Eq)]
pub struct Credited {
    /// The token's `client_id`, cut to [`MAX_CLIENT_ID`] characters.
    client_id: String,
    /// The scopes the credential granted, at most [`MAX_SCOPES`].
    scopes: Vec<String>,
}

impl std::fmt::Debug for Credited {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Credited")
            .field("client_id", &self.client_id)
            .field("scopes", &self.scopes.len())
            .finish()
    }
}

impl Credited {
    /// The client `access` names, when it is a caller whose credential names
    /// one.
    #[must_use]
    pub fn of(access: &Access) -> Option<Self> {
        let Access::Caller(caller) = access else {
            return None;
        };
        let client_id: String = caller.client_id()?.chars().take(MAX_CLIENT_ID).collect();
        let scopes = caller.scope().iter().take(MAX_SCOPES).cloned().collect();
        Some(Self { client_id, scopes })
    }
}

/// The counts of one client's requests to one operation in one hour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Tally {
    /// Every request.
    requests: u64,
    /// The requests answered with a `4xx`.
    refused: u64,
    /// The requests answered with a `5xx`.
    failed: u64,
    /// The requests per latency bucket of [`LATENCY_BOUNDS_MS`].
    latency: [u64; BUCKETS],
}

impl Default for Tally {
    fn default() -> Self {
        Self {
            requests: 0,
            refused: 0,
            failed: 0,
            latency: [0; BUCKETS],
        }
    }
}

impl Tally {
    /// Adds `other` to this tally.
    fn add(&mut self, other: &Self) {
        self.requests = self.requests.saturating_add(other.requests);
        self.refused = self.refused.saturating_add(other.refused);
        self.failed = self.failed.saturating_add(other.failed);
        for (mine, theirs) in self.latency.iter_mut().zip(other.latency) {
            *mine = mine.saturating_add(theirs);
        }
    }

    /// The figures of this tally.
    fn figures(&self) -> Figures {
        Figures {
            requests: self.requests,
            refused: self.refused,
            failed: self.failed,
            p95_ms: p95(&self.latency, self.requests),
        }
    }
}

/// The upper bound of the latency bucket the 95th percentile of `latency`
/// falls in, or `None` with no request or past the last bound.
fn p95(latency: &[u64; BUCKETS], requests: u64) -> Option<u32> {
    let rank = requests.saturating_mul(95).div_ceil(100);
    if rank == 0 {
        return None;
    }
    let mut seen = 0_u64;
    for (bucket, count) in latency.iter().enumerate() {
        seen = seen.saturating_add(*count);
        if seen >= rank {
            return LATENCY_BOUNDS_MS.get(bucket).copied();
        }
    }
    None
}

/// The latency bucket of `latency`.
fn bucket_of(latency: Duration) -> usize {
    let millis = latency.as_millis();
    LATENCY_BOUNDS_MS
        .iter()
        .position(|bound| millis <= u128::from(*bound))
        .unwrap_or(LATENCY_BOUNDS_MS.len())
}

/// One hour of requests.
#[derive(Debug)]
struct Hour {
    /// The hour, counted from the Unix epoch.
    index: i64,
    /// The tallies by client and operation.
    tallies: BTreeMap<(Client, &'static str), Tally>,
}

/// What the record knows of one client across the hours it keeps.
#[derive(Debug, Clone)]
struct Seen {
    /// The first request of the client the record still holds an hour of.
    first: Timestamp,
    /// The last request.
    last: Timestamp,
    /// The FHIR versions it called.
    versions: BTreeSet<FhirVersion>,
    /// The scopes its last verified credential granted.
    scopes: Vec<String>,
}

/// The record's state.
#[derive(Debug, Default)]
struct Hours {
    /// The hours with a request, oldest first.
    hours: VecDeque<Hour>,
    /// Every client one of the hours names.
    clients: BTreeMap<Client, Seen>,
}

/// One finished request, as [`ClientUsage::record`] takes it.
#[derive(Debug, Clone, Copy)]
pub struct Call<'a> {
    /// When it finished.
    pub at: Timestamp,
    /// The client the gate admitted, if any.
    pub credited: Option<&'a Credited>,
    /// The operation group of [`group`].
    pub operation: &'static str,
    /// The FHIR version its path named.
    pub version: Option<FhirVersion>,
    /// The status it was answered with.
    pub status: StatusCode,
    /// How long it took.
    pub latency: Duration,
}

/// The in-memory record of the requests per client and operation.
#[derive(Debug, Default)]
pub struct ClientUsage {
    /// The hours and the clients they name.
    inner: Mutex<Hours>,
}

impl ClientUsage {
    /// Counts `call`, and drops the hours older than [`RETAINED_HOURS`].
    pub fn record(&self, call: &Call<'_>) {
        let index = call.at.as_second().div_euclid(HOUR);
        let mut inner = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        let oldest = index.saturating_sub(i64::from(RETAINED_HOURS) - 1);
        inner.forget_before(oldest);
        let client = inner.client_of(call.credited);
        let seen = inner.clients.entry(client.clone()).or_insert_with(|| Seen {
            first: call.at,
            last: call.at,
            versions: BTreeSet::new(),
            scopes: Vec::new(),
        });
        seen.last = seen.last.max(call.at);
        seen.first = seen.first.min(call.at);
        if let Some(version) = call.version {
            seen.versions.insert(version);
        }
        if let Some(credited) = call.credited {
            seen.scopes.clone_from(&credited.scopes);
        }
        let at = inner.hours.partition_point(|hour| hour.index < index);
        if inner.hours.get(at).is_none_or(|hour| hour.index != index) {
            inner.hours.insert(
                at,
                Hour {
                    index,
                    tallies: BTreeMap::new(),
                },
            );
        }
        let Some(hour) = inner.hours.get_mut(at) else {
            return;
        };
        let tally = hour.tallies.entry((client, call.operation)).or_default();
        tally.requests = tally.requests.saturating_add(1);
        if call.status.is_client_error() {
            tally.refused = tally.refused.saturating_add(1);
        } else if call.status.is_server_error() {
            tally.failed = tally.failed.saturating_add(1);
        }
        if let Some(count) = tally.latency.get_mut(bucket_of(call.latency)) {
            *count = count.saturating_add(1);
        }
    }

    /// The requests of the `hours` hours up to and including the one `now`
    /// falls in.
    #[must_use]
    pub fn report(&self, now: Timestamp, hours: Window) -> Report {
        let last = now.as_second().div_euclid(HOUR);
        let first = last.saturating_sub(i64::from(hours.0) - 1);
        let inner = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        let mut totals = Tally::default();
        let mut operations: BTreeMap<&'static str, Tally> = BTreeMap::new();
        let mut clients: BTreeMap<&Client, BTreeMap<&'static str, Tally>> = BTreeMap::new();
        let mut hourly: BTreeMap<i64, HourReport> = (first..=last)
            .map(|index| (index, HourReport::empty(index)))
            .collect();
        for hour in inner
            .hours
            .iter()
            .filter(|hour| (first..=last).contains(&hour.index))
        {
            let report = hourly
                .entry(hour.index)
                .or_insert_with(|| HourReport::empty(hour.index));
            for ((client, operation), tally) in &hour.tallies {
                totals.add(tally);
                operations.entry(operation).or_default().add(tally);
                clients
                    .entry(client)
                    .or_default()
                    .entry(operation)
                    .or_default()
                    .add(tally);
                report.requests = report.requests.saturating_add(tally.requests);
                report.refused = report.refused.saturating_add(tally.refused);
                report.failed = report.failed.saturating_add(tally.failed);
                let count = report.operations.entry(operation).or_default();
                *count = count.saturating_add(tally.requests);
            }
        }
        let mut clients: Vec<ClientReport> = clients
            .into_iter()
            .map(|(client, operations)| {
                ClientReport::of(client, inner.clients.get(client), &operations)
            })
            .collect();
        clients.sort_by_key(|entry| std::cmp::Reverse(entry.figures.requests));
        Report {
            from: stamp(first),
            to: stamp(last.saturating_add(1)),
            hours: hours.0,
            totals: totals.figures(),
            operations: figures_of(&operations),
            clients,
            hourly: hourly.into_values().collect(),
        }
    }
}

impl Hours {
    /// Drops every hour before `oldest` and every client none of the rest
    /// names.
    fn forget_before(&mut self, oldest: i64) {
        let before = self.hours.len();
        while self.hours.front().is_some_and(|hour| hour.index < oldest) {
            self.hours.pop_front();
        }
        if self.hours.len() == before {
            return;
        }
        let named: BTreeSet<&Client> = self
            .hours
            .iter()
            .flat_map(|hour| hour.tallies.keys().map(|(client, _)| client))
            .collect();
        let gone: Vec<Client> = self
            .clients
            .keys()
            .filter(|client| !named.contains(client))
            .cloned()
            .collect();
        for client in gone {
            self.clients.remove(&client);
        }
    }

    /// The client `credited` names, or the anonymous one, within the cap.
    fn client_of(&self, credited: Option<&Credited>) -> Client {
        let Some(credited) = credited else {
            return Client::Anonymous;
        };
        let client = Client::Token(credited.client_id.clone());
        let named = self
            .clients
            .keys()
            .filter(|client| matches!(client, Client::Token(_)))
            .count();
        if self.clients.contains_key(&client) || named < MAX_CLIENTS {
            client
        } else {
            Client::Unlisted
        }
    }
}

/// The RFC 3339 form of the start of hour `index`.
#[expect(
    clippy::expect_used,
    reason = "every hour index is the floor of a valid timestamp, or one hour past it, inside jiff's range"
)]
fn stamp(index: i64) -> String {
    Timestamp::from_second(index.saturating_mul(HOUR))
        .expect("the start of an hour of a valid timestamp should be valid")
        .to_string()
}

/// The figures per operation of `tallies`, the busiest first.
fn figures_of(tallies: &BTreeMap<&'static str, Tally>) -> Vec<OperationFigures> {
    let mut figures: Vec<OperationFigures> = tallies
        .iter()
        .map(|(operation, tally)| OperationFigures {
            operation,
            figures: tally.figures(),
        })
        .collect();
    figures.sort_by_key(|entry| std::cmp::Reverse(entry.figures.requests));
    figures
}

/// The number of hours a read covers: 1 to [`RETAINED_HOURS`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Window(u16);

impl Default for Window {
    fn default() -> Self {
        Self(24)
    }
}

impl Window {
    /// The window of `hours`, or `None` outside 1 to [`RETAINED_HOURS`].
    #[must_use]
    pub fn new(hours: u16) -> Option<Self> {
        (1..=RETAINED_HOURS).contains(&hours).then_some(Self(hours))
    }
}

/// Counts, refusals, failures and the 95th percentile latency.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Figures {
    /// Every request.
    pub requests: u64,
    /// The requests answered with a `4xx`.
    pub refused: u64,
    /// The requests answered with a `5xx`.
    pub failed: u64,
    /// The upper bound of the latency bucket the 95th percentile falls in, in
    /// milliseconds; `null` with no request or past 60 seconds.
    pub p95_ms: Option<u32>,
}

/// The figures of one operation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OperationFigures {
    /// The operation group: `lookup`, `validate_code`, `expand`, `subsumes`,
    /// `translate`, `closure`, `metadata`, `read`, `search`, `write` or
    /// `other`.
    pub operation: &'static str,
    /// Its figures.
    #[serde(flatten)]
    pub figures: Figures,
}

/// The figures of one client.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ClientReport {
    /// `token`, `anonymous` or `unlisted`.
    pub kind: &'static str,
    /// The `client_id` of a token client.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client_id: Option<String>,
    /// Its figures over the window.
    #[serde(flatten)]
    pub figures: Figures,
    /// The operation it called most.
    pub top_operation: Option<&'static str>,
    /// Its first request the record holds.
    pub first_seen: Option<String>,
    /// Its last request.
    pub last_call: Option<String>,
    /// The FHIR versions it called, by path segment.
    pub versions: Vec<&'static str>,
    /// The scopes its last verified credential granted.
    pub scopes: Vec<String>,
    /// Its figures per operation, the busiest first.
    pub operations: Vec<OperationFigures>,
}

impl ClientReport {
    /// The report of `client` over `operations`.
    fn of(
        client: &Client,
        seen: Option<&Seen>,
        operations: &BTreeMap<&'static str, Tally>,
    ) -> Self {
        let mut total = Tally::default();
        for tally in operations.values() {
            total.add(tally);
        }
        let operations = figures_of(operations);
        Self {
            kind: client.kind(),
            client_id: match client {
                Client::Token(id) => Some(id.clone()),
                Client::Anonymous | Client::Unlisted => None,
            },
            figures: total.figures(),
            top_operation: operations.first().map(|figures| figures.operation),
            first_seen: seen.map(|seen| seen.first.to_string()),
            last_call: seen.map(|seen| seen.last.to_string()),
            versions: seen.map_or_else(Vec::new, |seen| {
                seen.versions
                    .iter()
                    .map(|version| version.segment())
                    .collect()
            }),
            scopes: seen.map_or_else(Vec::new, |seen| seen.scopes.clone()),
            operations,
        }
    }
}

/// The requests of one hour.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HourReport {
    /// The start of the hour.
    pub start: String,
    /// Every request.
    pub requests: u64,
    /// The requests answered with a `4xx`.
    pub refused: u64,
    /// The requests answered with a `5xx`.
    pub failed: u64,
    /// The requests per operation group.
    pub operations: BTreeMap<&'static str, u64>,
}

impl HourReport {
    /// Hour `index` with no request.
    fn empty(index: i64) -> Self {
        Self {
            start: stamp(index),
            requests: 0,
            refused: 0,
            failed: 0,
            operations: BTreeMap::new(),
        }
    }
}

/// The answer of `GET /usage`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Report {
    /// The start of the first hour.
    pub from: String,
    /// The end of the last hour.
    pub to: String,
    /// The hours covered.
    pub hours: u16,
    /// Every request in the window.
    pub totals: Figures,
    /// The figures per operation, the busiest first.
    pub operations: Vec<OperationFigures>,
    /// The figures per client, the busiest first.
    pub clients: Vec<ClientReport>,
    /// Every hour of the window, oldest first.
    pub hourly: Vec<HourReport>,
}

/// A request under a FHIR base on its way through the router, as
/// [`Pending::of`] read it before the handler ran.
#[derive(Debug, Clone, Copy)]
pub struct Pending {
    /// The operation group of [`group`].
    operation: &'static str,
    /// The FHIR version its path named.
    version: Option<FhirVersion>,
    /// When it began.
    started: Instant,
}

impl Pending {
    /// The request `request` begins, or `None` outside every FHIR base.
    #[must_use]
    pub fn of(request: &Request) -> Option<Self> {
        let version = FhirVersion::of_path(request.uri().path());
        let operation = match request.extensions().get::<MatchedPath>() {
            Some(matched) => group(request.method(), Some(matched.as_str()))?,
            // NOTE: no specification governs this: our own design. A path under a
            // FHIR base that no route matched is `other`, as the usage report counts it.
            None => version.map(|_| "other")?,
        };
        Some(Self {
            operation,
            version,
            started: Instant::now(),
        })
    }

    /// Records the request in `usage` with the status of `response` and the
    /// client [`credit`] put on it, which it takes off.
    pub fn finish(self, usage: &ClientUsage, response: &mut Response) {
        let credited = response.extensions_mut().remove::<Credited>();
        usage.record(&Call {
            at: Timestamp::now(),
            credited: credited.as_ref(),
            operation: self.operation,
            version: self.version,
            status: response.status(),
            latency: self.started.elapsed(),
        });
    }
}

/// Puts the client the gate admitted on the response, for [`Pending::finish`],
/// and who it admitted to a write, for [`crate::request_fields::record`].
pub async fn credit(request: Request, next: Next) -> Response {
    let credited = request.extensions().get::<Access>().and_then(Credited::of);
    let admitted = crate::audit::Admitted::of(&request);
    let mut response = next.run(request).await;
    if let Some(credited) = credited {
        response.extensions_mut().insert(credited);
    }
    if let Some(admitted) = admitted {
        response.extensions_mut().insert(admitted);
    }
    response
}

/// `GET /usage?hours=N`: the requests per client and operation over the last
/// `N` hours, 24 when the query names none.
pub async fn read(State(usage): State<Arc<ClientUsage>>, uri: http::Uri) -> Response {
    let mut window = Window::default();
    for pair in uri
        .query()
        .unwrap_or("")
        .split('&')
        .filter(|pair| !pair.is_empty())
    {
        let parsed = match pair.split_once('=') {
            Some(("hours", value)) => value.parse().ok().and_then(Window::new),
            _ => None,
        };
        let Some(parsed) = parsed else {
            return ferroterm_problem::refused(StatusCode::BAD_REQUEST, BAD_QUERY, None);
        };
        window = parsed;
    }
    (
        StatusCode::OK,
        axum::Json(usage.report(Timestamp::now(), window)),
    )
        .into_response()
}

/// The detail of a refused `GET /usage` query.
const BAD_QUERY: &str = "the usage read takes one parameter, hours, a whole number from 1 to 336";

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use http::StatusCode;
    use jiff::Timestamp;

    use super::{Call, ClientUsage, Credited, MAX_CLIENTS, RETAINED_HOURS, Window, bucket_of, p95};
    use crate::usage_report::FhirVersion;

    fn at(second: i64) -> Timestamp {
        Timestamp::from_second(second).expect("a timestamp")
    }

    fn credited(id: &str) -> Credited {
        Credited {
            client_id: id.to_owned(),
            scopes: vec!["system/*.rs".to_owned()],
        }
    }

    fn call<'a>(
        second: i64,
        credited: Option<&'a Credited>,
        operation: &'static str,
        status: StatusCode,
        millis: u64,
    ) -> Call<'a> {
        Call {
            at: at(second),
            credited,
            operation,
            version: Some(FhirVersion::R4b),
            status,
            latency: Duration::from_millis(millis),
        }
    }

    #[test]
    fn a_read_counts_per_client_and_operation_in_its_window() {
        let usage = ClientUsage::default();
        let acme = credited("acme-ehr");
        let base = 1_800_000_000;
        usage.record(&call(base, Some(&acme), "lookup", StatusCode::OK, 4));
        usage.record(&call(
            base + 1,
            Some(&acme),
            "lookup",
            StatusCode::NOT_FOUND,
            4,
        ));
        usage.record(&call(base + 2, Some(&acme), "expand", StatusCode::OK, 40));
        usage.record(&call(
            base + 3,
            None,
            "lookup",
            StatusCode::INTERNAL_SERVER_ERROR,
            1,
        ));
        let report = usage.report(at(base + 10), Window::default());
        assert_eq!(report.totals.requests, 4);
        assert_eq!(report.totals.refused, 1);
        assert_eq!(report.totals.failed, 1);
        assert_eq!(report.hourly.len(), 24);
        let first = report.clients.first().expect("a client");
        assert_eq!(first.client_id.as_deref(), Some("acme-ehr"));
        assert_eq!(first.figures.requests, 3);
        assert_eq!(first.top_operation, Some("lookup"));
        assert_eq!(first.versions, ["r4b"]);
        assert_eq!(first.scopes, ["system/*.rs"]);
        let anonymous = report.clients.get(1).expect("the anonymous row");
        assert_eq!(anonymous.kind, "anonymous");
        assert_eq!(anonymous.client_id, None);
        assert_eq!(
            report.operations.first().map(|figures| figures.operation),
            Some("lookup")
        );
    }

    #[test]
    fn an_hour_past_the_window_is_left_out_and_one_past_retention_forgotten() {
        let usage = ClientUsage::default();
        let old = credited("old-client");
        let base = 1_800_000_000;
        usage.record(&call(base, Some(&old), "lookup", StatusCode::OK, 1));
        let later = base + 3_600 * 30;
        usage.record(&call(later, None, "lookup", StatusCode::OK, 1));
        let day = usage.report(at(later), Window::default());
        assert_eq!(day.totals.requests, 1, "the old hour lies outside 24 hours");
        let all = usage.report(at(later), Window::new(RETAINED_HOURS).expect("a window"));
        assert_eq!(all.totals.requests, 2);
        let gone = base + 3_600 * i64::from(RETAINED_HOURS) + 3_600;
        usage.record(&call(gone, None, "lookup", StatusCode::OK, 1));
        let all = usage.report(at(gone), Window::new(RETAINED_HOURS).expect("a window"));
        assert_eq!(all.totals.requests, 2, "the first hour aged out");
        assert!(all.clients.iter().all(|client| client.client_id.is_none()));
    }

    #[test]
    fn a_client_past_the_cap_is_unlisted() {
        let usage = ClientUsage::default();
        let base = 1_800_000_000;
        for n in 0..MAX_CLIENTS {
            let client = credited(&format!("client-{n}"));
            usage.record(&call(base, Some(&client), "read", StatusCode::OK, 1));
        }
        let extra = credited("one-too-many");
        usage.record(&call(base, Some(&extra), "read", StatusCode::OK, 1));
        let report = usage.report(at(base), Window::default());
        assert_eq!(report.clients.len(), MAX_CLIENTS + 1);
        assert!(
            report
                .clients
                .iter()
                .any(|client| client.kind == "unlisted")
        );
        assert!(
            report
                .clients
                .iter()
                .all(|client| client.client_id.as_deref() != Some("one-too-many"))
        );
    }

    #[test]
    fn the_p95_is_the_bound_of_its_bucket() {
        let mut latency = [0_u64; super::BUCKETS];
        assert_eq!(p95(&latency, 0), None);
        *latency
            .get_mut(bucket_of(Duration::from_millis(4)))
            .expect("a bucket") = 95;
        *latency
            .get_mut(bucket_of(Duration::from_millis(400)))
            .expect("a bucket") = 5;
        assert_eq!(p95(&latency, 100), Some(5));
        assert_eq!(bucket_of(Duration::from_secs(120)), super::BUCKETS - 1);
    }

    #[test]
    fn a_window_outside_retention_is_refused() {
        assert_eq!(Window::new(0), None);
        assert_eq!(Window::new(RETAINED_HOURS + 1), None);
        assert!(Window::new(1).is_some());
    }
}
