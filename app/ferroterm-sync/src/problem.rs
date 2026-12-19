// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The problem types of the sync service's admin listener, beside the access
//! refusals every service shares (`ferroterm_problem::Access`).
//!
//! Each is defined once, under `ferroterm_problem::BASE`, the book page that
//! documents it (RFC 9457 §4).

use std::sync::LazyLock;

use axum::http::StatusCode;
use ferroterm_problem::Registry;

/// A problem type of the sync service.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// `404`: the service holds no such run.
    RunNotFound,
    /// `500`: the run records could not be read.
    RecordsUnreadable,
    /// `409`: another run or import holds the service.
    RunInProgress,
    /// `400`: the query of an import is missing or malformed.
    ImportInvalid,
    /// `413`: the archive passes `download_limit`.
    ImportTooLarge,
    /// `400`: the request body ended before the archive arrived.
    ImportInterrupted,
    /// `422`: the archive does not carry the sha256 the request gave.
    DigestMismatch,
    /// `422`: the FHIR lane was given no terminology resource with a url and a version.
    NotAResource,
    /// `500`: the archive could not be written to staging.
    UploadUnwritable,
    /// `409`: the run has ended, so there is nothing to cancel.
    RunNotRunning,
    /// `404`: the run built nothing, so it wrote no build log.
    BuildLogNotFound,
    /// `404`: no release of that name is under the index root.
    ReleaseNotFound,
    /// `409`: stopping the release would leave its code system unserved.
    LastServedRelease,
    /// `500`: the index root could not be listed.
    ReleasesUnreadable,
    /// `409`: the deployment's configuration sets the setting.
    SettingFixed,
    /// `422`: the settings a change leaves do not read.
    SettingsInvalid,
    /// `400`: the body is no merge patch of the settings.
    SettingsMalformed,
    /// `415`: a settings change is not sent as a JSON Merge Patch.
    SettingsMediaType,
    /// `413`: a settings change passes the 64 KiB a change is read under.
    SettingsTooLarge,
    /// `500`: the settings file could not be written.
    SettingsUnwritable,
}

/// The registry of [`Kind`].
static REGISTRY: LazyLock<Registry<Kind>> = LazyLock::new(Registry::new);

impl ferroterm_problem::Kind for Kind {
    const ALL: &[Self] = &[
        Self::RunNotFound,
        Self::RecordsUnreadable,
        Self::RunInProgress,
        Self::ImportInvalid,
        Self::ImportTooLarge,
        Self::ImportInterrupted,
        Self::DigestMismatch,
        Self::NotAResource,
        Self::UploadUnwritable,
        Self::RunNotRunning,
        Self::BuildLogNotFound,
        Self::ReleaseNotFound,
        Self::LastServedRelease,
        Self::ReleasesUnreadable,
        Self::SettingFixed,
        Self::SettingsInvalid,
        Self::SettingsMalformed,
        Self::SettingsMediaType,
        Self::SettingsTooLarge,
        Self::SettingsUnwritable,
    ];

    #[expect(
        clippy::too_many_lines,
        reason = "one arm per problem type, the registry as one table"
    )]
    fn definition(self) -> (&'static str, &'static str, StatusCode) {
        match self {
            Self::RunNotFound => (
                "run-not-found",
                "The sync service holds no such run",
                StatusCode::NOT_FOUND,
            ),
            Self::RecordsUnreadable => (
                "records-unreadable",
                "The sync service could not read its run records",
                StatusCode::INTERNAL_SERVER_ERROR,
            ),
            Self::RunInProgress => (
                "run-in-progress",
                "Another run or import is in progress",
                StatusCode::CONFLICT,
            ),
            Self::ImportInvalid => (
                "import-invalid",
                "The import request is not one the service takes",
                StatusCode::BAD_REQUEST,
            ),
            Self::ImportTooLarge => (
                "import-too-large",
                "The archive is larger than the service takes",
                StatusCode::PAYLOAD_TOO_LARGE,
            ),
            Self::ImportInterrupted => (
                "import-interrupted",
                "The archive did not arrive whole",
                StatusCode::BAD_REQUEST,
            ),
            Self::DigestMismatch => (
                "digest-mismatch",
                "The archive does not carry the given sha256",
                StatusCode::UNPROCESSABLE_ENTITY,
            ),
            Self::NotAResource => (
                "not-a-resource",
                "The file is not a resource the FHIR lane takes",
                StatusCode::UNPROCESSABLE_ENTITY,
            ),
            Self::UploadUnwritable => (
                "upload-unwritable",
                "The sync service could not write the archive",
                StatusCode::INTERNAL_SERVER_ERROR,
            ),
            Self::RunNotRunning => (
                "run-not-running",
                "The run is not in progress",
                StatusCode::CONFLICT,
            ),
            Self::BuildLogNotFound => (
                "build-log-not-found",
                "The run has no build log",
                StatusCode::NOT_FOUND,
            ),
            Self::ReleaseNotFound => (
                "release-not-found",
                "The server reads no such release",
                StatusCode::NOT_FOUND,
            ),
            Self::LastServedRelease => (
                "last-served-release",
                "The release is the last of its code system",
                StatusCode::CONFLICT,
            ),
            Self::ReleasesUnreadable => (
                "releases-unreadable",
                "The sync service could not read the index root",
                StatusCode::INTERNAL_SERVER_ERROR,
            ),
            Self::SettingFixed => (
                "setting-fixed",
                "The deployment's configuration sets the setting",
                StatusCode::CONFLICT,
            ),
            Self::SettingsInvalid => (
                "settings-invalid",
                "The change leaves settings the service cannot run under",
                StatusCode::UNPROCESSABLE_ENTITY,
            ),
            Self::SettingsMalformed => (
                "settings-malformed",
                "The body is no merge patch of the settings",
                StatusCode::BAD_REQUEST,
            ),
            Self::SettingsMediaType => (
                "settings-media-type",
                "A settings change is a JSON Merge Patch",
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
            ),
            Self::SettingsTooLarge => (
                "settings-too-large",
                "A settings change is larger than the service reads",
                StatusCode::PAYLOAD_TOO_LARGE,
            ),
            Self::SettingsUnwritable => (
                "settings-unwritable",
                "The sync service could not write its settings",
                StatusCode::INTERNAL_SERVER_ERROR,
            ),
        }
    }

    fn registry() -> &'static Registry<Self> {
        &REGISTRY
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use ferroterm_problem::{BASE, Kind as _};

    use super::Kind;

    #[test]
    fn every_kind_is_defined_once_under_the_book_page() {
        let mut slugs = BTreeSet::new();
        for &kind in Kind::ALL {
            let defined = kind.problem_type();
            let (slug, title, status) = kind.definition();
            assert_eq!(format!("{BASE}{slug}"), defined.uri());
            assert_eq!(Some(title), defined.title());
            assert_eq!(status, defined.status());
            assert!(slugs.insert(slug), "{slug} is defined twice");
        }
        assert_eq!(Kind::ALL.len(), Kind::registry().types().iter().count());
    }

    #[test]
    fn every_type_is_documented_on_the_book_page_with_its_title_and_status() {
        let page = include_str!("../../../website/book/src/operate/problems.md");
        for &kind in Kind::ALL {
            let (slug, title, status) = kind.definition();
            let row = format!("| [`{slug}`](#{slug}) | `{}` |", status.as_u16());
            assert!(page.contains(&row), "the table lists {slug}: {row}");
            assert!(
                page.contains(&format!("## `{slug}`")),
                "a section for {slug}"
            );
            assert!(page.contains(title), "the page names the title of {slug}");
        }
    }
}
