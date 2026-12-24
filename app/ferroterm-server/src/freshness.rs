// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! How long an answer to a `GET` stays valid, as `Cache-Control` and `ETag`
//! state it.
//!
//! An answer that says nothing leaves the time to whoever keeps it: a cache
//! may choose one for a `200` (RFC 9111 §3 and §4.2.2). So every answer to a
//! `GET` under a FHIR base says something. No FHIR specification says how long
//! a terminology answer stays valid: our own design.
//!
//! An operation's answer holds for `terminology.answer_max_age`, with an
//! `ETag` that changes with the set the server answers from. Every other read
//! is checked before each use, and a refusal is never kept.

use std::time::Duration;

use axum::response::{IntoResponse, Response};
use http::header::{
    ACCEPT, ACCEPT_LANGUAGE, AUTHORIZATION, CACHE_CONTROL, ETAG, IF_NONE_MATCH, VARY,
};
use http::{HeaderMap, HeaderValue, StatusCode, Uri};
use sha2::{Digest, Sha256};

use crate::scope::CACHE_ID_HEADER;
use crate::state::AppState;

/// What an answer of an operation depends on beside its address.
const VARIES: &str = "Accept, Accept-Language, X-Cache-Id";

/// Marks the response of an operation that says no: a translation with no
/// match, a code that is not valid. A new release can turn it round, so it is
/// checked before each use.
#[derive(Debug, Clone, Copy)]
pub struct SaysNo;

/// The `Cache-Control` of an answer that holds for the configured time.
#[derive(Debug, Clone)]
pub struct Holds {
    /// Of a request that carries no credential.
    open: HeaderValue,
    /// Of a request that carries one.
    private: HeaderValue,
}

impl Holds {
    /// The two values for `max_age`, checked before each use when it is zero.
    #[must_use]
    pub fn of(max_age: Duration) -> Self {
        let seconds = max_age.as_secs();
        if seconds == 0 {
            return Self::CHECKED;
        }
        // NOTE: RFC 9111 §4.2.4: without `must-revalidate` a cache that cannot reach the server may
        // serve an answer past its time, and the bound the operator set would not hold.
        let open = HeaderValue::try_from(format!("max-age={seconds}, must-revalidate"));
        // NOTE: RFC 9111 §3.5: `must-revalidate` lets a shared cache keep the answer to a request
        // that carries `Authorization`, unless it is `private`.
        let private = HeaderValue::try_from(format!("private, max-age={seconds}, must-revalidate"));
        match (open, private) {
            (Ok(open), Ok(private)) => Self { open, private },
            _ => Self::CHECKED,
        }
    }

    /// Of an answer that is checked before each use.
    pub const CHECKED: Self = Self {
        open: HeaderValue::from_static("no-cache"),
        private: HeaderValue::from_static("private, no-cache"),
    };
}

/// The `Cache-Control` of an answer of `status` whose handler says nothing of
/// how long it holds: a refusal is never kept, and any other answer is checked
/// before each use.
#[must_use]
pub fn unstated(status: StatusCode) -> HeaderValue {
    HeaderValue::from_static(if status.is_success() {
        "no-cache"
    } else {
        "no-store"
    })
}

/// A `GET` of an operation, with what decides how long its answer holds.
#[derive(Debug)]
pub struct Asked<'a> {
    holds: &'a Holds,
    /// The tag of the answer; none over a `$cache-control` cache, whose
    /// resources are the client's own and change under it.
    tag: Option<Tag>,
    held: Held,
    /// Whether the request carries a credential.
    private: bool,
}

impl<'a> Asked<'a> {
    /// The request for `uri` with `headers`, on the surface of `fhir_version`.
    ///
    /// The tag is taken before the answer: a write meanwhile answers under the
    /// older tag, which no longer matches when the client asks again.
    #[must_use]
    pub fn of(state: &'a AppState, fhir_version: &str, uri: &Uri, headers: &HeaderMap) -> Self {
        let tag = (!headers.contains_key(CACHE_ID_HEADER))
            .then(|| Tag::of(state, fhir_version, uri, headers));
        Self {
            holds: state.holds(),
            held: tag.as_ref().map_or(Held::Nothing, |tag| tag.held(headers)),
            tag,
            private: headers.contains_key(AUTHORIZATION),
        }
    }

    /// The answer of `run` with how long it holds, or `304` when the client
    /// holds it, in which case the operation does not run.
    pub fn answered(&self, run: impl FnOnce() -> Response) -> Response {
        let Some(tag) = &self.tag else {
            let mut response = run();
            response
                .headers_mut()
                .insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
            return response;
        };
        if let Held::Answer { no } = self.held {
            return self.stamped(StatusCode::NOT_MODIFIED.into_response(), tag, no);
        }
        let response = run();
        if response.status() != StatusCode::OK {
            return response;
        }
        let no = response.extensions().get::<SaysNo>().is_some();
        if self.held == Held::Any {
            return self.stamped(StatusCode::NOT_MODIFIED.into_response(), tag, no);
        }
        self.stamped(response, tag, no)
    }

    /// `response` with the headers that say how long the answer of `tag` holds;
    /// `no` when that answer says no.
    fn stamped(&self, mut response: Response, tag: &Tag, no: bool) -> Response {
        let holds = if no { &Holds::CHECKED } else { self.holds };
        let control = if self.private {
            &holds.private
        } else {
            &holds.open
        };
        let headers = response.headers_mut();
        headers.insert(CACHE_CONTROL, control.clone());
        headers.insert(ETAG, tag.value(no));
        headers.append(VARY, HeaderValue::from_static(VARIES));
        response
    }
}

/// What a request's `If-None-Match` says of the answer it asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Held {
    /// The client does not hold it.
    Nothing,
    /// `*`: the client holds some answer.
    Any,
    /// The client holds it, and it says no when `no`.
    Answer { no: bool },
}

/// The hexadecimal digits of a tag.
const DIGITS: usize = 32;

/// The end of the tag of an answer that says no.
const NO_MARK: &str = "-n";

/// The entity tag of an answer: the set it comes from and what was asked, as
/// lower-case hexadecimal digits.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Tag([u8; DIGITS]);

impl Tag {
    /// The tag of the answer the set served now gives to a request.
    fn of(state: &AppState, fhir_version: &str, uri: &Uri, headers: &HeaderMap) -> Self {
        let layer = state.served_layer(fhir_version);
        let mut digest = Sha256::new();
        digest.update(layer.stamp().as_bytes());
        digest.update(fhir_version.as_bytes());
        digest.update(uri.path().as_bytes());
        digest.update(b"?");
        digest.update(uri.query().unwrap_or_default().as_bytes());
        for name in [ACCEPT, ACCEPT_LANGUAGE] {
            // A byte no address and no header value holds tells one from the next.
            digest.update([0]);
            for value in headers.get_all(name) {
                digest.update(value.as_bytes());
                digest.update([0]);
            }
        }
        let mut digits = [0; DIGITS];
        for (pair, byte) in digits
            .as_chunks_mut::<2>()
            .0
            .iter_mut()
            .zip(digest.finalize())
        {
            *pair = [digit(byte >> 4), digit(byte & 0x0f)];
        }
        Self(digits)
    }

    /// The tag as the header writes it. It is weak, since an expansion names
    /// the moment it was made (RFC 9110 §8.8.1), and an answer that says no
    /// carries a mark, so a `304` can say again how long it holds.
    fn value(&self, no: bool) -> HeaderValue {
        let mut text = Vec::with_capacity(DIGITS + 6);
        text.extend_from_slice(b"W/\"");
        text.extend_from_slice(&self.0);
        if no {
            text.extend_from_slice(NO_MARK.as_bytes());
        }
        text.push(b'"');
        HeaderValue::from_maybe_shared(axum::body::Bytes::from(text))
            .unwrap_or_else(|_| HeaderValue::from_static("W/\"\""))
    }

    /// Whether `headers` say that the client holds the answer of this tag.
    fn held(&self, headers: &HeaderMap) -> Held {
        let listed = headers
            .get_all(IF_NONE_MATCH)
            .iter()
            .filter_map(|value| value.to_str().ok())
            .flat_map(|value| value.split(','))
            .map(str::trim);
        let mut held = Held::Nothing;
        for tag in listed {
            if tag == "*" {
                held = Held::Any;
                continue;
            }
            // NOTE: RFC 9110 §13.1.2: the comparison is the weak one.
            let opaque = tag.strip_prefix("W/").unwrap_or(tag).trim_matches('"');
            let (digits, no) = opaque
                .strip_suffix(NO_MARK)
                .map_or((opaque, false), |digits| (digits, true));
            if digits.as_bytes() == self.0 {
                return Held::Answer { no };
            }
        }
        held
    }
}

/// The hexadecimal digit of `nibble`, which is under 16.
const fn digit(nibble: u8) -> u8 {
    if nibble < 10 {
        b'0' + nibble
    } else {
        b'a' + nibble - 10
    }
}
