// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The releases the server reads: every directory under the index root that
//! carries a manifest.
//!
//! A release belongs to the code system edition its manifest names, or to
//! its code system when it names no edition, and the releases of one are
//! ordered by their recorded release date, then their version identifier.
//! [`crate::retention`] keeps the newest of each, `GET /releases` lists them,
//! and stopping a release refuses the last one of its code system.
//!
//! No FHIR or SNOMED CT specification governs this: our own design.

#![expect(
    clippy::disallowed_types,
    reason = "a release manifest is the JSON the offline build writes"
)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::holdings::MANIFEST_FILE;

/// An index root that does not list.
#[derive(Debug, thiserror::Error)]
#[error("cannot list the index root at {path}")]
pub struct ReleasesError {
    /// The directory that did not list.
    pub path: PathBuf,
    /// Why it did not list.
    #[source]
    pub source: std::io::Error,
}

/// The fields of a release manifest the service reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    /// The code system the release serves.
    pub system: String,
    /// The edition of the code system, when the release names one.
    pub edition: Option<String>,
    /// The version identifier of the release.
    pub version: Option<String>,
    /// The release date the build recorded.
    pub release_date: Option<String>,
}

impl Manifest {
    /// Reads the manifest of the release directory `dir`, answering `None`
    /// when it carries none that reads.
    #[must_use]
    pub fn of(dir: &Path) -> Option<Self> {
        let text = std::fs::read_to_string(dir.join(MANIFEST_FILE)).ok()?;
        let value: serde_json::Value = serde_json::from_str(&text).ok()?;
        let field = |name: &str| {
            value
                .get(name)
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned)
        };
        Some(Self {
            system: field("system")?,
            edition: field("edition"),
            version: field("version"),
            release_date: field("releaseDate"),
        })
    }

    /// The code system the release is counted under: its edition, or its
    /// code system when it names no edition.
    #[must_use]
    pub fn counted_under(&self) -> &str {
        self.edition.as_deref().unwrap_or(&self.system)
    }
}

/// One release the server reads.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Served {
    /// The name of its directory under the index root.
    pub name: String,
    /// The code system it is counted under: its edition, or its code system.
    pub system: String,
    /// The version identifier of the release.
    pub version: Option<String>,
    /// The release date the build recorded.
    pub release_date: Option<String>,
    /// How many bytes it holds.
    pub bytes: u64,
    /// Where it sits.
    #[serde(skip)]
    pub path: PathBuf,
}

impl Served {
    /// What decides which of two releases of one code system is newer.
    fn order(&self) -> (&str, &str) {
        (
            self.release_date.as_deref().unwrap_or_default(),
            self.version.as_deref().unwrap_or_default(),
        )
    }
}

/// Every release under `root`, by the code system it is counted under,
/// newest first.
///
/// A directory with no manifest is passed over: it is a build still being
/// written, or not a release at all.
///
/// # Errors
///
/// Returns [`ReleasesError`] when the index root does not list; a missing
/// index root holds no release.
pub fn served(root: &Path) -> Result<BTreeMap<String, Vec<Served>>, ReleasesError> {
    let failed = |source| ReleasesError {
        path: root.to_path_buf(),
        source,
    };
    let entries = match std::fs::read_dir(root) {
        Ok(entries) => entries,
        Err(source) if source.kind() == std::io::ErrorKind::NotFound => return Ok(BTreeMap::new()),
        Err(source) => return Err(failed(source)),
    };
    let mut out: BTreeMap<String, Vec<Served>> = BTreeMap::new();
    for entry in entries {
        let path = entry.map_err(failed)?.path();
        let Some(manifest) = Manifest::of(&path) else {
            continue;
        };
        let Some(name) = path.file_name().and_then(std::ffi::OsStr::to_str) else {
            continue;
        };
        let system = manifest.counted_under().to_owned();
        out.entry(system.clone()).or_default().push(Served {
            name: name.to_owned(),
            system,
            version: manifest.version,
            release_date: manifest.release_date,
            bytes: crate::retention::directory_bytes(&path),
            path,
        });
    }
    for releases in out.values_mut() {
        releases.sort_by(|left, right| right.order().cmp(&left.order()));
    }
    Ok(out)
}

/// Whether `name` can name a release directory: letters, digits, dots,
/// hyphens and underscores, not starting with a dot.
///
/// A request names a release, so the check keeps a path out of the name.
#[must_use]
pub fn is_release_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 255
        && !name.starts_with('.')
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
}

#[cfg(test)]
#[expect(clippy::panic_in_result_fn, reason = "test assertions")]
mod tests {
    use super::{is_release_name, served};

    #[test]
    fn the_releases_of_one_system_are_listed_newest_first()
    -> Result<(), Box<dyn core::error::Error>> {
        let dir = tempfile::tempdir()?;
        for (name, date) in [
            ("snomed-1-20260301", "2026-03-01"),
            ("snomed-1-20260930", "2026-09-30"),
        ] {
            let release = dir.path().join(name);
            std::fs::create_dir_all(&release)?;
            std::fs::write(
                release.join("manifest.json"),
                format!(
                    r#"{{"system":"http://snomed.info/sct","edition":"http://snomed.info/sct/1","version":"{name}","releaseDate":"{date}"}}"#
                ),
            )?;
        }
        std::fs::create_dir_all(dir.path().join("half-written"))?;
        let releases = served(dir.path())?;
        let names: Vec<&str> = releases
            .get("http://snomed.info/sct/1")
            .map_or_else(Vec::new, |list| {
                list.iter().map(|one| one.name.as_str()).collect()
            });
        assert_eq!(
            names,
            ["snomed-1-20260930", "snomed-1-20260301"],
            "newest first"
        );
        assert_eq!(
            releases.len(),
            1,
            "a directory with no manifest is no release"
        );
        Ok(())
    }

    #[test]
    fn a_path_is_no_release_name() {
        assert!(!is_release_name("../state"), "a path is refused");
        assert!(!is_release_name(".hidden"), "a hidden name is refused");
        assert!(
            is_release_name("snomed-11000146104-20260930"),
            "a release name passes"
        );
    }
}
