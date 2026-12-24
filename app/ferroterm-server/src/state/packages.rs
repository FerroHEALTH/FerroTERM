// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The FHIR package directories the configured paths name.

use std::path::{Path, PathBuf};

use super::LoadError;

/// The directories to read `terminology.code_systems` resources from.
///
/// A path that holds a `package.json` is one package, and a path that is no
/// directory is kept, so it still refuses the start. Any other directory is
/// read for the resources in it, and then each child directory that holds a
/// `package.json`, in the order their names sort, so one path names a set of
/// packages.
///
/// No FHIR specification governs a directory of packages: our own design.
///
/// # Errors
///
/// Returns [`LoadError::PackageDir`] when a directory does not list.
pub(super) fn package_directories(paths: &[PathBuf]) -> Result<Vec<PathBuf>, LoadError> {
    let mut out = Vec::new();
    for path in paths {
        out.push(path.clone());
        if path.is_dir() && !is_package(path) {
            out.extend(packages_under(path)?);
        }
    }
    Ok(out)
}

/// Whether `path` holds a package manifest
/// (<https://hl7.org/fhir/packages.html>).
fn is_package(path: &Path) -> bool {
    path.join("package.json").is_file()
}

/// The child directories of `root` that hold a manifest, sorted by path.
fn packages_under(root: &Path) -> Result<Vec<PathBuf>, LoadError> {
    let unreadable = |source| LoadError::PackageDir {
        path: root.to_path_buf(),
        source,
    };
    let mut out = Vec::new();
    for entry in std::fs::read_dir(root).map_err(unreadable)? {
        let child = entry.map_err(unreadable)?.path();
        if is_package(&child) {
            out.push(child);
        }
    }
    out.sort();
    Ok(out)
}
