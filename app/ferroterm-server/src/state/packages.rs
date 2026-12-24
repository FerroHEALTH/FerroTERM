// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The FHIR package directories the configured paths name.

use std::path::{Path, PathBuf};

use fhir_terminology::artifact;

use super::LoadError;

/// The directories to read `terminology.code_systems` resources from.
///
/// A path that holds a `package.json` is one package, and a path that is no
/// directory is kept, so it still refuses the start. Any other directory is
/// read for the resources in it, and then each child directory that holds a
/// `package.json`, in the order their names sort, so one path names a set of
/// packages.
///
/// A laboratory's list of test names is served from a root of `index` too,
/// where the offline build writes it beside the artifacts. One that `paths`
/// names as well is read once. Any other package under a root waits to be
/// named, since it may need a code system the deployment does not hold.
///
/// No FHIR specification governs a directory of packages: our own design.
///
/// # Errors
///
/// Returns [`LoadError::PackageDir`] when a directory does not list.
pub(super) fn package_directories(
    paths: &[PathBuf],
    index: &[PathBuf],
) -> Result<Vec<PathBuf>, LoadError> {
    let mut out = Vec::new();
    for path in paths {
        out.push(path.clone());
        if path.is_dir() && !is_package(path) {
            out.extend(packages_under(path)?);
        }
    }
    let named: Vec<PathBuf> = out.iter().map(|path| resolved(path)).collect();
    for root in index {
        if root.is_dir() && !artifact::is_artifact(root) {
            out.extend(
                lists_under(root)?
                    .into_iter()
                    .filter(|package| !named.contains(&resolved(package))),
            );
        }
    }
    Ok(out)
}

/// `path` with its links followed, to tell whether two paths are one directory.
fn resolved(path: &Path) -> PathBuf {
    // NOTE: a path that does not resolve is compared as it is written, and reading it
    // refuses the start.
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}

/// Whether `path` holds a package manifest
/// (<https://hl7.org/fhir/packages.html>).
fn is_package(path: &Path) -> bool {
    path.join("package.json").is_file()
}

/// The child directories of `root` that hold a manifest, sorted by path. A
/// name that begins with a dot is a directory still being written.
fn packages_under(root: &Path) -> Result<Vec<PathBuf>, LoadError> {
    let unreadable = |source| LoadError::PackageDir {
        path: root.to_path_buf(),
        source,
    };
    let mut out = Vec::new();
    for entry in std::fs::read_dir(root).map_err(unreadable)? {
        let child = entry.map_err(unreadable)?.path();
        let hidden = child
            .file_name()
            .is_some_and(|name| name.as_encoded_bytes().starts_with(b"."));
        if !hidden && is_package(&child) {
            out.push(child);
        }
    }
    out.sort();
    Ok(out)
}

/// The package name the offline build gives a laboratory's list of test names
/// (`ferroterm-build --lab-tests`).
const LAB_TESTS: &str = "eu.ferroterm.lab-tests";

/// The packages under `root` that are a laboratory's list of test names.
pub(super) fn lists_under(root: &Path) -> Result<Vec<PathBuf>, LoadError> {
    #[derive(serde::Deserialize)]
    struct Named {
        name: Option<String>,
    }
    let mut lists = packages_under(root)?;
    lists.retain(|package| {
        // NOTE: a manifest that does not read names no list, and its package waits to be
        // named in `terminology.code_systems`, whose loader reports it.
        std::fs::read(package.join("package.json"))
            .ok()
            .and_then(|manifest| serde_json::from_slice::<Named>(&manifest).ok())
            .is_some_and(|manifest| manifest.name.as_deref() == Some(LAB_TESTS))
    });
    Ok(lists)
}
