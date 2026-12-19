// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! Streaming one content item to a file and verifying its digest.
//!
//! The bytes never sit in memory as a whole: a release package runs to
//! hundreds of megabytes. They go to a partial file beside the destination,
//! and the destination appears only once the digest the feed advertised
//! matches what was written.

use std::path::{Path, PathBuf};

use sha2::Digest as _;
use tokio::io::AsyncWriteExt as _;

use crate::model::Checksum;

/// A content item that could not be fetched.
#[derive(Debug, thiserror::Error)]
pub enum DownloadError {
    /// The request itself failed.
    #[error("the download request to {url} failed")]
    Request {
        /// The address the request was sent to.
        url: String,
        /// Why the request failed.
        #[source]
        source: reqwest::Error,
    },
    /// The server answered with a status that is not a success.
    #[error("{url} answered {status}")]
    Status {
        /// The address the request was sent to.
        url: String,
        /// The status the server answered with.
        status: reqwest::StatusCode,
    },
    /// The bytes could not be written, or the partial file could not be moved.
    #[error("{path} could not be written")]
    Write {
        /// The file being written.
        path: PathBuf,
        /// Why the write failed.
        #[source]
        source: std::io::Error,
    },
    /// The content item is larger than the download limit: the length the
    /// server announced, or the bytes that arrived, passed it.
    #[error("{url} is larger than the download limit of {limit} bytes")]
    TooLarge {
        /// The address the bytes came from.
        url: String,
        /// The limit, in bytes.
        limit: u64,
    },
    /// The bytes that arrived do not carry the digest the feed advertised.
    #[error("{url} is {computed}, and the feed advertises {expected}")]
    ChecksumMismatch {
        /// The address the bytes came from.
        url: String,
        /// The digest the feed advertised.
        expected: Checksum,
        /// The digest of the bytes that arrived, in the same algorithm.
        computed: String,
    },
}

/// A content item that arrived, with its digest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fetched {
    /// Where the bytes were written.
    pub path: PathBuf,
    /// How many bytes arrived.
    pub bytes: u64,
    /// The digest that was verified, or computed when none was advertised.
    pub checksum: Checksum,
}

/// Bytes that could not be taken into a [`Sink`].
#[derive(Debug, thiserror::Error)]
pub enum SinkError {
    /// The bytes could not be written, or the partial file could not be moved.
    #[error("{path} could not be written")]
    Write {
        /// The file being written.
        path: PathBuf,
        /// Why the write failed.
        #[source]
        source: std::io::Error,
    },
    /// The bytes passed the limit.
    #[error("the content is larger than the limit of {limit} bytes")]
    TooLarge {
        /// The limit, in bytes.
        limit: u64,
    },
    /// The bytes do not carry the digest that was expected.
    #[error("the content is {computed}, and {expected} was expected")]
    ChecksumMismatch {
        /// The digest that was expected.
        expected: Checksum,
        /// The digest of the bytes, in the same algorithm.
        computed: String,
    },
}

impl SinkError {
    /// The same refusal as a [`DownloadError`] of the content at `url`.
    fn download(self, url: String) -> DownloadError {
        match self {
            Self::Write { path, source } => DownloadError::Write { path, source },
            Self::TooLarge { limit } => DownloadError::TooLarge { url, limit },
            Self::ChecksumMismatch { expected, computed } => DownloadError::ChecksumMismatch {
                url,
                expected,
                computed,
            },
        }
    }
}

/// A file written chunk by chunk, held to a limit and digested as it grows.
///
/// The bytes go to `<destination>.part`. [`Sink::finish`] renames that file
/// onto `destination` only when the digest matches what was expected, or
/// when nothing was; a refused file is removed, so nothing is left behind
/// for a later reader to mistake for content. A download and an upload both
/// arrive through one, so both keep the same rule.
#[derive(Debug)]
pub struct Sink {
    destination: PathBuf,
    partial: PathBuf,
    file: tokio::fs::File,
    digest: Digest,
    expected: Option<Checksum>,
    limit: u64,
    bytes: u64,
}

impl Sink {
    /// A sink writing to `destination`, taking at most `limit` bytes and
    /// verifying `expected` when it is given; without it the SHA-256 of what
    /// arrived is computed.
    ///
    /// # Errors
    ///
    /// Returns [`SinkError::Write`] when the partial file cannot be created.
    pub async fn create(
        destination: &Path,
        expected: Option<&Checksum>,
        limit: u64,
    ) -> Result<Self, SinkError> {
        let partial = partial_path(destination);
        let file = tokio::fs::File::create(&partial)
            .await
            .map_err(|source| SinkError::Write {
                path: partial.clone(),
                source,
            })?;
        Ok(Self {
            destination: destination.to_path_buf(),
            partial,
            file,
            digest: expected
                .map_or_else(|| Digest::Sha256(sha2::Sha256::new()), Digest::for_checksum),
            expected: expected.cloned(),
            limit,
            bytes: 0,
        })
    }

    /// How many bytes the sink has taken.
    #[must_use]
    pub const fn bytes(&self) -> u64 {
        self.bytes
    }

    /// Takes one chunk.
    ///
    /// After an error the sink holds a partial file: hand it to
    /// [`Sink::discard`].
    ///
    /// # Errors
    ///
    /// Returns [`SinkError::TooLarge`] when the chunk takes the sink past its
    /// limit, before it is written, and [`SinkError::Write`] when it cannot be
    /// written.
    pub async fn write(&mut self, chunk: &[u8]) -> Result<(), SinkError> {
        let bytes = self
            .bytes
            .saturating_add(u64::try_from(chunk.len()).unwrap_or(u64::MAX));
        if bytes > self.limit {
            return Err(SinkError::TooLarge { limit: self.limit });
        }
        self.bytes = bytes;
        self.digest.update(chunk);
        self.file
            .write_all(chunk)
            .await
            .map_err(|source| SinkError::Write {
                path: self.partial.clone(),
                source,
            })
    }

    /// Checks the digest and puts the file at its destination.
    ///
    /// # Errors
    ///
    /// Returns [`SinkError::ChecksumMismatch`] when the bytes do not carry the
    /// expected digest and [`SinkError::Write`] when the file cannot be
    /// flushed or moved; the partial file is removed either way.
    pub async fn finish(mut self) -> Result<Fetched, SinkError> {
        if let Err(source) = self.file.flush().await {
            let path = self.partial.clone();
            self.discard().await;
            return Err(SinkError::Write { path, source });
        }
        let Self {
            destination,
            partial,
            file,
            digest,
            expected,
            bytes,
            ..
        } = self;
        drop(file);
        let computed = digest.finish();
        let checksum = match expected {
            Some(expected) if !expected.matches(&computed) => {
                discard(&partial).await;
                return Err(SinkError::ChecksumMismatch { expected, computed });
            }
            Some(expected) => expected,
            None => Checksum::Sha256(computed),
        };
        if let Err(source) = tokio::fs::rename(&partial, &destination).await {
            discard(&partial).await;
            return Err(SinkError::Write {
                path: destination,
                source,
            });
        }
        Ok(Fetched {
            path: destination,
            bytes,
            checksum,
        })
    }

    /// Removes the partial file.
    pub async fn discard(self) {
        let Self { partial, file, .. } = self;
        drop(file);
        discard(&partial).await;
    }
}

/// Streams `request` to `destination`, verifying `expected` when the source
/// advertises a digest and computing the SHA-256 of what arrived when it does
/// not (a FHIR API that serves a resource by its identifier).
///
/// The request is sent again after each of `delays` while it cannot reach
/// the service or meets a `5xx` ([`crate::retry`]).
///
/// At most `limit` bytes are taken: a response whose `Content-Length` passes
/// it is refused before anything is written, and a body that passes it while
/// it streams is cut off there. The bytes arrive through a [`Sink`].
///
/// # Errors
///
/// Returns [`DownloadError::Request`] when the request fails,
/// [`DownloadError::Status`] when the server answers with a status that is not
/// a success, [`DownloadError::TooLarge`] when the item passes `limit`,
/// [`DownloadError::Write`] when the file cannot be written or moved, and
/// [`DownloadError::ChecksumMismatch`] when the bytes that arrived do not
/// carry the expected digest.
pub async fn to_file(
    request: reqwest::RequestBuilder,
    delays: &[std::time::Duration],
    destination: &Path,
    expected: Option<&Checksum>,
    limit: u64,
) -> Result<Fetched, DownloadError> {
    let url = request_url(&request);
    let mut response = crate::retry::send(request, delays)
        .await
        .map_err(|source| DownloadError::Request {
            url: url.clone(),
            source,
        })?;
    let status = response.status();
    if !status.is_success() {
        return Err(DownloadError::Status { url, status });
    }
    if response
        .content_length()
        .is_some_and(|length| length > limit)
    {
        return Err(DownloadError::TooLarge { url, limit });
    }
    let mut sink = Sink::create(destination, expected, limit)
        .await
        .map_err(|error| error.download(url.clone()))?;
    if let Err(error) = stream(&mut response, &mut sink, &url).await {
        sink.discard().await;
        return Err(error);
    }
    sink.finish().await.map_err(|error| error.download(url))
}

/// Writes the body of `response` into `sink`.
async fn stream(
    response: &mut reqwest::Response,
    sink: &mut Sink,
    url: &str,
) -> Result<(), DownloadError> {
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|source| DownloadError::Request {
            url: url.to_owned(),
            source,
        })?
    {
        sink.write(&chunk)
            .await
            .map_err(|error| error.download(url.to_owned()))?;
    }
    Ok(())
}

/// Removes a partial file, reporting a removal that failed through `tracing`.
async fn discard(partial: &Path) {
    if let Err(error) = tokio::fs::remove_file(partial).await {
        tracing::warn!(
            path = %partial.display(),
            %error,
            "the partial download could not be removed"
        );
    }
}

fn partial_path(destination: &Path) -> PathBuf {
    let mut name = destination.as_os_str().to_os_string();
    name.push(".part");
    PathBuf::from(name)
}

fn request_url(request: &reqwest::RequestBuilder) -> String {
    request
        .try_clone()
        .and_then(|clone| clone.build().ok())
        .map_or_else(
            || String::from("the content item"),
            |built| built.url().to_string(),
        )
}

/// The running digest of the bytes as they arrive.
#[derive(Debug)]
enum Digest {
    Sha256(sha2::Sha256),
    Md5(md5::Md5),
}

impl Digest {
    fn for_checksum(checksum: &Checksum) -> Self {
        match checksum {
            Checksum::Sha256(_) => Self::Sha256(sha2::Sha256::new()),
            Checksum::Md5(_) => Self::Md5(md5::Md5::new()),
        }
    }

    fn update(&mut self, chunk: &[u8]) {
        match self {
            Self::Sha256(hasher) => hasher.update(chunk),
            Self::Md5(hasher) => hasher.update(chunk),
        }
    }

    fn finish(self) -> String {
        match self {
            Self::Sha256(hasher) => hex(&hasher.finalize()),
            Self::Md5(hasher) => hex(&hasher.finalize()),
        }
    }
}

/// The lowercase hexadecimal form of a digest.
fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().saturating_mul(2));
    for byte in bytes {
        out.push(nibble(byte >> 4));
        out.push(nibble(byte & 0x0f));
    }
    out
}

/// The hexadecimal digit of one nibble, which is always below 16.
fn nibble(value: u8) -> char {
    if value < 10 {
        char::from(b'0' + value)
    } else {
        char::from(b'a' + value - 10)
    }
}
