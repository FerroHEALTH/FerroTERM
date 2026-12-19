// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! One HTTP exchange with the terminology server.
//!
//! Every request the console makes is written as an [`Exchange`] by
//! `crate::fhir`, and the console's own client of the FHIR API sends it
//! (`crate::upstream::Upstream`), adding the signed-in reader's access
//! token, so no token ever reaches the browser. The answer comes back as an
//! [`Answer`] holding the status, the three headers a write reads, and the
//! body as text, which `crate::fhir` reads into its own types. No
//! specification governs this: our own design.

use serde::{Deserialize, Serialize};

/// The sync service's run list, served by its admin listener.
pub const RUNS: &str = "runs";

/// The sync service's manual run, on its admin listener.
pub const RUN: &str = "run";

/// The sync service's activation of what is staged, on its admin listener.
pub const ACTIVATE: &str = "activate";

/// The sync service's releases: the served and staged ones, an import of
/// one and the stop of one, on its admin listener.
pub const RELEASES: &str = "releases";

/// The terminology server's reload of its served set, on its admin listener.
pub const RELOAD: &str = "reload";

/// The sync service's runtime settings, on its admin listener.
pub const SETTINGS: &str = "settings";

/// The terminology server's API usage per client, on its admin listener.
pub const USAGE: &str = "usage";

/// The audit trail, on either admin listener.
pub const AUDIT: &str = "audit";

/// The console's first path segment for the sync service's admin listener.
pub const SYNC: &str = "sync";

/// The console's first path segment for the server's admin listener.
pub const ADMIN: &str = "admin";

/// The HTTP method of an exchange.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Method {
    /// `GET`, a read.
    Get,
    /// `POST`, an operation or a create.
    Post,
    /// `PUT`, an update.
    Put,
    /// `DELETE`, a delete.
    Delete,
    /// `PATCH`, a partial change.
    Patch,
}

impl Method {
    /// The method as the request line writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Post => "POST",
            Self::Put => "PUT",
            Self::Delete => "DELETE",
            Self::Patch => "PATCH",
        }
    }
}

/// One request to the terminology server.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Exchange {
    /// The method.
    pub method: Method,
    /// The path and query below the server's root, starting with `/`.
    pub path: String,
    /// The media type the request asks for.
    pub accept: String,
    /// The media type of the body, when there is one.
    pub content_type: Option<String>,
    /// The version a write replaces, as `If-Match` carries it.
    pub if_match: Option<String>,
    /// The body, when there is one.
    pub body: Option<String>,
}

impl Exchange {
    /// A request of `method` to `path` asking for `accept`, with no body.
    #[must_use]
    pub fn new(method: Method, path: String, accept: &str) -> Self {
        Self {
            method,
            path,
            accept: accept.to_owned(),
            content_type: None,
            if_match: None,
            body: None,
        }
    }

    /// The same request carrying `body` of the media type `content_type`.
    #[must_use]
    pub fn with_body(self, content_type: &str, body: String) -> Self {
        Self {
            content_type: Some(content_type.to_owned()),
            body: Some(body),
            ..self
        }
    }

    /// The same request saying its body is of the media type `content_type`,
    /// for a body sent from a file.
    #[must_use]
    pub fn with_content_type(self, content_type: &str) -> Self {
        Self {
            content_type: Some(content_type.to_owned()),
            ..self
        }
    }

    /// The same request replacing the version `if_match` names.
    #[must_use]
    pub fn with_if_match(self, if_match: Option<String>) -> Self {
        Self { if_match, ..self }
    }
}

/// What the terminology server answered.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Answer {
    /// The HTTP status.
    pub status: u16,
    /// The `ETag` header, when the server sent one.
    pub etag: Option<String>,
    /// The `Location` header, else `Content-Location`, when it sent one.
    pub location: Option<String>,
    /// The body, as text.
    pub body: String,
}

/// Why an exchange produced no answer.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error, Serialize, Deserialize)]
pub enum ExchangeError {
    /// The path is not one the console forwards: it names none of the
    /// server's FHIR roots, its health route, or a route of either admin
    /// listener.
    #[error("the console forwards no request to this path")]
    Forbidden,
    /// The console has no sync service configured to forward its admin routes
    /// to.
    #[error("the console reaches no sync service")]
    NoSync,
    /// The console has no admin listener of the server configured to forward
    /// its admin routes to.
    #[error("the console reaches no admin listener of the server")]
    NoAdmin,
    /// The server could not be reached, or its answer could not be read.
    #[error("the terminology server could not be reached: {message}")]
    Unreachable {
        /// What the HTTP client reported.
        message: String,
    },
    /// The console could not serve the request: the client has no way to
    /// the server.
    #[error("the console could not serve this request")]
    Unavailable,
}
