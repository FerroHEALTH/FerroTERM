// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! Reading `ConceptMap` resources from a directory, beside the `CodeSystem`s.

use std::path::Path;

use fhir_types::codec::{Json, Path as ElementPath, expect_object};

use super::convert;
use crate::fhir_codesystem::load::{Entry, FhirVersion, LoadError, scan_json};
use crate::provider::concept_map::ConceptMapModel;

/// Loads every `ConceptMap` resource in a directory.
///
/// Files whose `resourceType` is not `ConceptMap` are skipped; the result is
/// sorted by file name so it is deterministic.
///
/// # Errors
///
/// Returns [`LoadError`] when the directory or a `ConceptMap` file fails.
pub fn load_dir(dir: &Path, version: FhirVersion) -> Result<Vec<ConceptMapModel>, LoadError> {
    load_each(dir, version)?
        .into_iter()
        .map(|entry| entry.model)
        .collect()
}

/// Reads every `ConceptMap` resource in a directory on its own, so a caller
/// can refuse one and keep the rest; sorted by file name.
///
/// # Errors
///
/// Returns [`LoadError::Io`] when the directory or a file does not read.
pub fn load_each(
    dir: &Path,
    version: FhirVersion,
) -> Result<Vec<Entry<ConceptMapModel>>, LoadError> {
    Ok(scan_json(dir, "ConceptMap")?
        .into_iter()
        .map(|(path, value)| Entry::of(path, &value, |path| model_at(path, &value, version)))
        .collect())
}

/// The model of the `ConceptMap` resource `value`, read from `path`.
fn model_at(
    path: &Path,
    value: &fhir_types::codec::Value,
    version: FhirVersion,
) -> Result<ConceptMapModel, LoadError> {
    let mut element = ElementPath::root("ConceptMap");
    let decode = |source| LoadError::Decode {
        path: path.to_path_buf(),
        version,
        resource_type: "ConceptMap",
        source,
    };
    let object = expect_object(value, &element).map_err(decode)?;
    let model = match version {
        FhirVersion::R4 => convert::r4::convert(
            &fhir_types::r4::concept_map::ConceptMap::from_json(object, &mut element)
                .map_err(decode)?,
        ),
        FhirVersion::R4B => convert::r4b::convert(
            &fhir_types::r4b::concept_map::ConceptMap::from_json(object, &mut element)
                .map_err(decode)?,
        ),
        FhirVersion::R5 => convert::r5::convert(
            &fhir_types::r5::concept_map::ConceptMap::from_json(object, &mut element)
                .map_err(decode)?,
        ),
        FhirVersion::R6 => convert::r6::convert(
            &fhir_types::r6::concept_map::ConceptMap::from_json(object, &mut element)
                .map_err(decode)?,
        ),
    };
    model.map_err(|source| LoadError::Model {
        path: path.to_path_buf(),
        resource_type: "ConceptMap",
        source: Box::new(source),
    })
}
