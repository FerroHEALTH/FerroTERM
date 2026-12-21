// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! A release an operator imports through the admin listener.
//!
//! `POST /releases` takes the archive as the request body, with the lane,
//! the publisher's sha256 and what to do once it is built in the query. The
//! service streams the body to disk, checks the digest before anything else
//! reads it, and then puts the file through the lane a feed entry of its kind
//! takes: an RF2 archive is built by the offline build, a FHIR resource is
//! read and written as a staged file. The run record carries the import and
//! the step it has reached, so an operator follows the build at
//! `GET /runs/{id}` and cancels it at `POST /runs/{id}/cancel`.
//!
//! No FHIR or SNOMED CT specification governs this: our own design.

#![expect(
    clippy::disallowed_types,
    reason = "an imported FHIR resource is JSON, read for its identity alone"
)]

/// The lane an imported file goes through.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ImportLane {
    /// A SNOMED CT RF2 release archive, built by the offline build.
    Rf2,
    /// One FHIR `CodeSystem`, `ValueSet` or `ConceptMap` as JSON.
    Fhir,
}

/// What happens to an import once it is built.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum When {
    /// It waits in staging for `POST /activate`.
    Stage,
    /// It is put in front of the server at once.
    Serve,
}

/// One step of an import, in the order an import takes them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Step {
    /// The archive arrives.
    Upload,
    /// Its digest is checked against the publisher's.
    Verify,
    /// The offline build turns an RF2 archive into a release.
    Build,
    /// A FHIR resource is read for its identity.
    Read,
    /// The result waits in staging.
    Stage,
    /// The result is put in front of the server, which reloads.
    Serve,
}

/// A stage of the offline build, as its account names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum BuildStage {
    /// The release files are taken from the archive.
    Files,
    /// The rows are read and numbered.
    Read,
    /// The store, the hierarchy and the designation index are written.
    Index,
    /// The manifest naming the edition is written.
    Manifest,
    /// The build ended with its artifact written.
    Done,
}

/// How far the offline build of an import is, as its account says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub struct BuildProgress {
    /// The stage it is in.
    pub stage: BuildStage,
    /// The place of that stage, counted from 1.
    pub index: u8,
    /// How many stages the build takes.
    pub of: u8,
    /// The share of the build done, in percent: work done, never time.
    pub percent: u8,
}

/// A release file the offline build read.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub struct FileRead {
    /// Its path in the archive.
    pub path: String,
    /// Its rows after the header line.
    pub rows: u64,
    /// The bytes it holds.
    pub bytes: u64,
    /// The SHA-256 of those bytes, lowercase.
    pub sha256: String,
}

/// The query of `POST /releases`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImportRequest {
    /// The lane the file goes through.
    pub lane: ImportLane,
    /// What happens once it is built.
    pub when: When,
    /// The SHA-256 the publisher gives for the file, 64 hexadecimal digits.
    pub sha256: String,
    /// The file's own name, which the run record carries.
    pub file: String,
}

impl ImportRequest {
    /// Why the request cannot be taken, when it cannot.
    ///
    /// # Errors
    ///
    /// Returns the reason, in one sentence, when the digest is not 64
    /// hexadecimal digits or the file name is empty, longer than 255 bytes,
    /// or carries a path separator or a control character.
    pub fn check(&self) -> Result<(), &'static str> {
        if self.sha256.len() != 64 || !self.sha256.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err("sha256 is the file's SHA-256 digest as 64 hexadecimal digits");
        }
        if self.file.is_empty()
            || self.file.len() > 255
            || self
                .file
                .chars()
                .any(|character| matches!(character, '/' | '\\') || character.is_control())
        {
            return Err("file is the archive's own name, with no path and no control character");
        }
        Ok(())
    }
}

/// An import as its run record carries it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub struct ImportReport {
    /// The file's own name.
    pub file: String,
    /// The lane it went through.
    pub lane: ImportLane,
    /// What happens once it is built.
    pub when: When,
    /// The SHA-256 the publisher gave, lowercase.
    pub sha256: String,
    /// How many bytes arrived.
    pub bytes: u64,
    /// The steps this import takes, in order.
    pub steps: Vec<Step>,
    /// The step it has reached: the one running, the one that failed or was
    /// cancelled, or the last one once it succeeded.
    pub step: Step,
    /// The name the release or resource file is served under, once known.
    pub release: Option<String>,
    /// The canonical identifier of what was imported, once known.
    pub canonical: Option<String>,
    /// Its version identifier, once known.
    pub version: Option<String>,
    /// The release files the offline build read, sorted by path; empty
    /// until the build has read one, and for the FHIR lane.
    #[serde(default)]
    pub files: Vec<FileRead>,
    /// How far the offline build is, once it has said.
    #[serde(default)]
    pub build: Option<BuildProgress>,
}

impl ImportReport {
    /// The report of `request` as it starts to upload.
    #[must_use]
    pub fn new(request: &ImportRequest) -> Self {
        let middle = match request.lane {
            ImportLane::Rf2 => Step::Build,
            ImportLane::Fhir => Step::Read,
        };
        let mut steps = vec![Step::Upload, Step::Verify, middle, Step::Stage];
        if request.when == When::Serve {
            steps.push(Step::Serve);
        }
        Self {
            file: request.file.clone(),
            lane: request.lane,
            when: request.when,
            sha256: request.sha256.to_ascii_lowercase(),
            bytes: 0,
            steps,
            step: Step::Upload,
            release: None,
            canonical: None,
            version: None,
            files: Vec::new(),
            build: None,
        }
    }
}

/// A file the FHIR lane cannot take.
#[derive(Debug, thiserror::Error)]
pub enum ResourceError {
    /// The file is not JSON.
    #[error("the file is not JSON")]
    Json(#[source] serde_json::Error),
    /// The file is no `CodeSystem`, `ValueSet` or `ConceptMap` with a `url`
    /// and a `version`.
    #[error("the file is no CodeSystem, ValueSet or ConceptMap carrying a url and a version")]
    NotAResource,
}

/// The canonical and version identifier of the FHIR resource `bytes` holds.
///
/// # Errors
///
/// Returns [`ResourceError::Json`] when the bytes are not JSON and
/// [`ResourceError::NotAResource`] when they hold no terminology resource
/// with both identifiers.
pub fn identify(bytes: &[u8]) -> Result<(String, String), ResourceError> {
    let value: serde_json::Value = serde_json::from_slice(bytes).map_err(ResourceError::Json)?;
    let field = |name: &str| value.get(name).and_then(serde_json::Value::as_str);
    if !matches!(
        field("resourceType"),
        Some("CodeSystem" | "ValueSet" | "ConceptMap")
    ) {
        return Err(ResourceError::NotAResource);
    }
    match (field("url"), field("version")) {
        (Some(url), Some(version)) if !url.is_empty() && !version.is_empty() => {
            Ok((url.to_owned(), version.to_owned()))
        }
        _ => Err(ResourceError::NotAResource),
    }
}

#[cfg(test)]
mod tests {
    use super::{ImportLane, ImportReport, ImportRequest, Step, When, identify};

    fn request(sha256: &str, file: &str) -> ImportRequest {
        ImportRequest {
            lane: ImportLane::Rf2,
            when: When::Serve,
            sha256: sha256.to_owned(),
            file: file.to_owned(),
        }
    }

    #[test]
    fn a_digest_is_64_hexadecimal_digits() {
        assert!(request(&"a".repeat(64), "release.zip").check().is_ok());
        assert!(request(&"a".repeat(63), "release.zip").check().is_err());
        assert!(request(&"g".repeat(64), "release.zip").check().is_err());
    }

    #[test]
    fn a_file_name_carries_no_path() {
        assert!(request(&"a".repeat(64), "../release.zip").check().is_err());
        assert!(request(&"a".repeat(64), "").check().is_err());
    }

    #[test]
    fn serving_adds_the_last_step() {
        let report = ImportReport::new(&request(&"A".repeat(64), "release.zip"));
        assert_eq!(
            report.steps,
            [
                Step::Upload,
                Step::Verify,
                Step::Build,
                Step::Stage,
                Step::Serve
            ]
        );
        assert_eq!(
            report.sha256,
            "a".repeat(64),
            "the digest is kept lowercase"
        );
    }

    #[test]
    fn a_resource_is_identified_by_its_url_and_version() {
        let found = identify(
            br#"{"resourceType":"ValueSet","url":"https://example.invalid/vs","version":"1"}"#,
        );
        assert_eq!(
            found.ok(),
            Some((
                String::from("https://example.invalid/vs"),
                String::from("1")
            ))
        );
        assert!(identify(br#"{"resourceType":"Patient"}"#).is_err());
        assert!(identify(b"not json").is_err());
    }
}
