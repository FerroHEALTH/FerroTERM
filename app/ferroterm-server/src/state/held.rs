// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The resources a deployment loads beside its terminology and serves from
//! their record: the `Provenance` of a map and the `NamingSystem` of an
//! identifier or code system namespace.
//!
//! The terminology engine holds no model of either, so each one is kept as the
//! package wrote it and read and searched through the reading version's codec.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use fhir_types::codec::{Object, Value};

use super::LoadError;
use crate::persistence::ResourceType;

/// The resource types a package directory contributes as held records.
pub const HELD: [ResourceType; 2] = [ResourceType::Provenance, ResourceType::NamingSystem];

/// One loaded resource, as written, with the FHIR version it was read in.
#[derive(Debug, Clone)]
pub struct Held {
    /// The FHIR version of the package it came from (`4.0.1`, `5.0.0`, ...).
    pub fhir_version: &'static str,
    /// The resource as the package carries it.
    pub object: Object,
}

/// Every held resource the deployment loaded, by type and id.
pub type HeldResources = BTreeMap<(ResourceType, String), Held>;

/// A resource of a [`HELD`] type that a package carried and the load
/// refused, so it is not served.
///
/// It names the resource and the rule it broke, never the resource's content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused {
    /// The resource type.
    pub resource_type: &'static str,
    /// The `id` the resource states, when it states one.
    pub id: Option<String>,
    /// The package directory it came from.
    pub package: PathBuf,
    /// The file that carries it.
    pub file: PathBuf,
    /// The rule it broke, with the element path the codec names.
    pub rule: String,
}

/// Reads every resource of a [`HELD`] type in the package directory `path`,
/// written in `fhir_version`, into `held`, and every one the load refuses
/// into `refused`.
///
/// Each one is decoded with the generated model of its version. One that does
/// not decode, or states no `id`, is refused alone and logged, and the rest
/// of the package still loads.
///
/// # Errors
///
/// A file that cannot be read, and two of one type with one `id`.
pub(super) fn load(
    path: &Path,
    fhir_version: &'static str,
    held: &mut HeldResources,
    refused: &mut Vec<Refused>,
) -> Result<(), LoadError> {
    let unreadable = |path: &Path, source| LoadError::PackageDir {
        path: path.to_path_buf(),
        source,
    };
    let entries = std::fs::read_dir(path).map_err(|source| unreadable(path, source))?;
    let mut files: Vec<PathBuf> = Vec::new();
    for entry in entries {
        let file = entry.map_err(|source| unreadable(path, source))?.path();
        if file
            .extension()
            .is_some_and(|extension| extension == "json")
        {
            files.push(file);
        }
    }
    files.sort();
    for file in files {
        let text = std::fs::read(&file).map_err(|source| unreadable(&file, source))?;
        // NOTE: a package directory holds JSON of every kind (its manifest, an
        // index); a file that is no object of a held type is another loader's.
        let Ok(Value::Object(object)) = serde_json::from_slice::<Value>(&text) else {
            continue;
        };
        let Some(resource_type) = object
            .get("resourceType")
            .and_then(Value::as_str)
            .and_then(ResourceType::parse)
            .filter(|parsed| HELD.contains(parsed))
        else {
            continue;
        };
        let id = object.get("id").and_then(Value::as_str).map(str::to_owned);
        // NOTE: no FHIR specification governs loading a package (checked: packages.html,
        // NamingSystem, Provenance), so one invalid resource is refused alone: our own design.
        let id = match (crate::served::decode(fhir_version, &object), id) {
            (Ok(()), Some(id)) => id,
            (decoded, id) => {
                let rule = decoded
                    .err()
                    .unwrap_or_else(|| String::from("it states no `id`"));
                tracing::warn!(
                    resource_type = resource_type.name(),
                    id = id.as_deref(),
                    package = %path.display(),
                    file = %file.display(),
                    rule = %rule,
                    "a package resource is refused and not served"
                );
                refused.push(Refused {
                    resource_type: resource_type.name(),
                    id,
                    package: path.to_path_buf(),
                    file,
                    rule,
                });
                continue;
            }
        };
        let key = (resource_type, id);
        if held.contains_key(&key) {
            return Err(LoadError::Held {
                resource_type: resource_type.name(),
                path: file.clone(),
                reason: format!(
                    "another loaded {} has the id `{}`",
                    resource_type.name(),
                    key.1
                ),
            });
        }
        held.insert(
            key,
            Held {
                fhir_version,
                object,
            },
        );
    }
    Ok(())
}
