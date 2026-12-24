// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The package directory of a list: its manifest, its `ConceptMap` and the
//! `Provenance` that says where it came from.
//!
//! The directory is written whole beside the one it replaces and then takes
//! its name, so a server that reloads reads the old list or the new one.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use fhir_types::codec::{Json, Value};
use fhir_types::r4::codeable_concept::CodeableConcept;
use fhir_types::r4::concept_map::{
    ConceptMap, ConceptMapGroup, ConceptMapGroupElement, ConceptMapGroupElementTarget,
};
use fhir_types::r4::identifier::Identifier;
use fhir_types::r4::provenance::{Provenance, ProvenanceAgent, ProvenanceEntity};
use fhir_types::r4::reference::Reference;

use super::source::List;
use super::{Error, LOINC, PACKAGE, Test, Tests, child};

/// The FHIR version of the package.
const FHIR_VERSION: &str = "4.0.1";

/// The addresses a list is served under.
#[derive(Debug, Clone, Copy)]
pub(super) struct Address<'a> {
    /// The system of the instrument's codes.
    pub(super) system: &'a str,
    /// The canonical of the map.
    pub(super) map: &'a str,
}

/// The file a list came from.
#[derive(Debug, Clone, Copy)]
pub(super) struct Origin<'a> {
    /// Its name.
    pub(super) file: &'a str,
    /// Its sha256, in lower-case hex.
    pub(super) sha256: &'a str,
}

/// The manifest of the package.
#[derive(Debug, serde::Serialize)]
struct Manifest<'a> {
    name: &'a str,
    version: &'a str,
    canonical: &'a str,
    #[serde(rename = "fhirVersions")]
    fhir_versions: [&'a str; 1],
}

/// Writes `list` as the package directory `dir`, in place of an earlier list;
/// whether one stood there.
///
/// # Errors
///
/// Returns [`Error::Occupied`] when `dir` holds something else, and
/// [`Error::Write`] when a file cannot be written.
pub(super) fn package(
    list: &List,
    address: &Address<'_>,
    origin: &Origin<'_>,
    dir: &Path,
) -> Result<bool, Error> {
    let replaces = dir.exists();
    if replaces && !is_list(dir) {
        return Err(Error::Occupied(dir.to_path_buf()));
    }
    let id = child(address.map);
    let fresh = beside(dir, "new");
    let old = beside(dir, "old");
    for left in [&fresh, &old] {
        // NOTE: a load that was cut off leaves its directory; the server passes over a
        // name that begins with a dot.
        if left.exists() {
            fs::remove_dir_all(left).map_err(at(left))?;
        }
    }
    fs::create_dir_all(&fresh).map_err(at(&fresh))?;
    let map = match &list.written {
        Some(written) => written.clone(),
        None => encoded(&concept_map(list, address, &id))?,
    };
    file(&fresh.join(format!("ConceptMap-{id}.json")), &map)?;
    file(
        &fresh.join(format!("Provenance-{id}.json")),
        &encoded(&provenance(list, address, origin, &id))?,
    )?;
    let manifest = serde_json::to_vec_pretty(&Manifest {
        name: PACKAGE,
        version: &list.version,
        canonical: address.map,
        fhir_versions: [FHIR_VERSION],
    })
    .map_err(|error| at(&fresh)(io::Error::other(error)))?;
    file(&fresh.join("package.json"), &manifest)?;
    if replaces {
        fs::rename(dir, &old).map_err(at(dir))?;
    }
    fs::rename(&fresh, dir).map_err(at(dir))?;
    if replaces {
        fs::remove_dir_all(&old).map_err(at(&old))?;
    }
    Ok(replaces)
}

/// The error of the path `path`.
fn at(path: &Path) -> impl Fn(io::Error) -> Error {
    let path = path.to_path_buf();
    move |source| Error::Write {
        path: path.clone(),
        source,
    }
}

/// The hidden sibling of `dir` for the state `state`.
fn beside(dir: &Path, state: &str) -> PathBuf {
    let name = dir
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    dir.with_file_name(format!(".{name}.{state}"))
}

/// Whether `dir` is a package directory this source wrote.
fn is_list(dir: &Path) -> bool {
    #[derive(serde::Deserialize)]
    struct Named {
        name: String,
    }
    // NOTE: a directory whose manifest does not read is not this source's, and the
    // caller refuses to replace it.
    fs::read(dir.join("package.json"))
        .ok()
        .and_then(|manifest| serde_json::from_slice::<Named>(&manifest).ok())
        .is_some_and(|manifest| manifest.name == PACKAGE)
}

/// Writes `bytes` to `path`.
fn file(path: &Path, bytes: &[u8]) -> Result<(), Error> {
    fs::write(path, bytes).map_err(at(path))
}

/// `resource` as indented JSON.
fn encoded(resource: &impl Json) -> Result<Vec<u8>, Error> {
    let failed = |error: String| Error::Write {
        path: PathBuf::from(PACKAGE),
        source: io::Error::other(error),
    };
    let object = resource
        .to_json()
        .map_err(|error| failed(error.to_string()))?;
    serde_json::to_vec_pretty(&Value::Object(object)).map_err(|error| failed(error.to_string()))
}

/// The map from the codes of `address` to LOINC.
fn concept_map(list: &List, address: &Address<'_>, id: &str) -> ConceptMap {
    ConceptMap {
        id: Some(id.to_owned()),
        url: Some(address.map.into()),
        version: Some(list.version.as_str().into()),
        name: Some("LaboratoryTestNames".into()),
        title: Some("Test names of an instrument over LOINC".into()),
        status: "active".into(),
        publisher: list.publisher.as_deref().map(Into::into),
        group: vec![ConceptMapGroup {
            source: Some(address.system.into()),
            target: Some(LOINC.into()),
            element: elements(&list.tests),
            ..Default::default()
        }],
        ..Default::default()
    }
}

/// One element for each test, in the order of their codes.
fn elements(tests: &Tests) -> Vec<ConceptMapGroupElement> {
    tests
        .iter()
        .map(|(code, test)| ConceptMapGroupElement {
            code: Some(code.as_str().into()),
            display: Some(test.name.as_str().into()),
            target: targets(test),
            ..Default::default()
        })
        .collect()
}

/// The LOINC codes of `test`, or the target R4 writes for a code with no map:
/// `unmatched` without a code
/// (<https://hl7.org/fhir/R4/conceptmap.html#unmapped>).
fn targets(test: &Test) -> Vec<ConceptMapGroupElementTarget> {
    if test.loinc.is_empty() {
        return vec![ConceptMapGroupElementTarget {
            equivalence: "unmatched".into(),
            comment: Some("The list gives this test no LOINC code.".into()),
            ..Default::default()
        }];
    }
    test.loinc
        .iter()
        .map(|given| ConceptMapGroupElementTarget {
            code: Some(given.code.as_str().into()),
            display: given.name.as_deref().map(Into::into),
            equivalence: "equivalent".into(),
            comment: Some(given.places.join("; ").as_str().into()),
            ..Default::default()
        })
        .collect()
}

/// The record of the load: the map it made, when, by which program and from
/// which file (<https://hl7.org/fhir/R4/provenance.html>).
fn provenance(list: &List, address: &Address<'_>, origin: &Origin<'_>, id: &str) -> Provenance {
    let now = jiff::Timestamp::now().to_string();
    let program = concat!("ferroterm-build ", env!("CARGO_PKG_VERSION"));
    Provenance {
        id: Some(id.to_owned()),
        target: vec![Reference {
            reference: Some(format!("{}|{}", address.map, list.version).as_str().into()),
            ..Default::default()
        }],
        recorded: now.as_str().into(),
        agent: vec![ProvenanceAgent {
            who: Box::new(Reference {
                display: Some(program.into()),
                ..Default::default()
            }),
            ..Default::default()
        }],
        entity: vec![ProvenanceEntity {
            role: "source".into(),
            what: Box::new(Reference {
                identifier: Some(Box::new(Identifier {
                    r#type: Some(Box::new(CodeableConcept {
                        text: Some("sha256".into()),
                        ..Default::default()
                    })),
                    value: Some(origin.sha256.into()),
                    ..Default::default()
                })),
                display: Some(origin.file.into()),
                ..Default::default()
            }),
            ..Default::default()
        }],
        ..Default::default()
    }
}
