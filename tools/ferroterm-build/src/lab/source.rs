// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The forms a list of test names comes in, read into one shape.
//!
//! - **The table:** the worksheet `LOINC mapping` of a LIVD workbook, or an
//!   export of it with the same column names (LIVD Rev 2.0, "Table Format
//!   Recommendation").
//! - **The LIVD Bundle** (`hl7.fhir.uv.livd`): its `ConceptMap` maps the id of
//!   an `ObservationDefinition`, whose `code` holds the code the instrument
//!   sends, so the two are joined.
//! - **A `ConceptMap`** of the laboratory's own, kept as it is written.

#![expect(
    clippy::disallowed_types,
    reason = "a LIVD Bundle holds resources the FHIR model of this workspace leaves out, read by path"
)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use ::classification::sheet::{self, Column, Header, Sheet};
use fhir_types::codec::Json;
use fhir_types::r4::concept_map::ConceptMap;
use serde_json::Value;

use super::options::Lab;
use super::{Error, Given, LOINC, Test, Tests};

/// The worksheet of a LIVD workbook that holds the mapping.
const WORKSHEET: &str = "LOINC mapping";
/// The most problems one refusal names.
const NAMED: usize = 20;

/// A list, read.
#[derive(Debug)]
pub(super) struct List {
    /// Who published it, when the file says.
    pub(super) publisher: Option<String>,
    /// Its version.
    pub(super) version: String,
    /// Its tests.
    pub(super) tests: Tests,
    /// The `ConceptMap` as the laboratory wrote it, when the file is one.
    pub(super) written: Option<Vec<u8>>,
}

/// What reading a file gathers before it is judged whole.
#[derive(Debug, Default)]
struct Reading {
    tests: Tests,
    problems: Vec<String>,
}

impl Reading {
    /// Adds what one place of the file says of the test `code`: its name, its
    /// LOINC code when it has one, and the words a person chooses by.
    fn add(&mut self, place: &str, code: &str, name: &str, loinc: Option<Loinc<'_>>) {
        let test = self.tests.entry(code.to_owned()).or_insert_with(|| Test {
            name: name.to_owned(),
            loinc: Vec::new(),
        });
        let Some(loinc) = loinc else { return };
        if !is_term(loinc.code) {
            self.problems.push(format!(
                "{place}: `{}` is no LOINC code (its form or its check digit is wrong)",
                loinc.code
            ));
            return;
        }
        let place = if loinc.about.is_empty() {
            place.to_owned()
        } else {
            format!("{place}: {}", loinc.about)
        };
        match test.loinc.iter_mut().find(|given| given.code == loinc.code) {
            Some(given) => given.places.push(place),
            None => test.loinc.push(Given {
                code: loinc.code.to_owned(),
                name: loinc.name.map(str::to_owned),
                places: vec![place],
            }),
        }
    }

    /// The tests, or the refusal of `path` with what is wrong with it.
    fn judged(mut self, path: &Path) -> Result<Tests, Error> {
        if self.tests.is_empty() && self.problems.is_empty() {
            self.problems.push(String::from("it holds no test"));
        }
        if self.problems.is_empty() {
            return Ok(self.tests);
        }
        let more = self.problems.len().saturating_sub(NAMED);
        self.problems.truncate(NAMED);
        if more > 0 {
            self.problems.push(format!("and {more} more"));
        }
        Err(Error::Refused {
            path: path.to_path_buf(),
            problems: self.problems,
        })
    }
}

/// Whether `code` is the code of a LOINC term, its check digit included. A
/// part, an answer or an answer list is none.
fn is_term(code: &str) -> bool {
    code.starts_with(|first: char| first.is_ascii_digit()) && ::loinc::id::is_valid(code)
}

/// One LOINC code as a file writes it.
#[derive(Debug, Clone)]
struct Loinc<'a> {
    code: &'a str,
    name: Option<&'a str>,
    /// The specimen, the result and the comment, for a person to choose by.
    about: String,
}

/// Reads the list `bytes` of the file `path`, whose codes are of `system` and
/// whose map is `map`.
pub(super) fn read(
    path: &Path,
    bytes: &[u8],
    lab: &Lab,
    system: &str,
    map: &str,
) -> Result<List, Error> {
    let is_json = path
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("json"));
    let mut list = if is_json {
        let value: Value = serde_json::from_slice(bytes).map_err(|source| Error::Json {
            path: path.to_path_buf(),
            source,
        })?;
        match value.get("resourceType").and_then(Value::as_str) {
            Some("Bundle") => bundle(path, &value, lab)?,
            Some("ConceptMap") => return concept_map(path, bytes, &value, lab, system, map),
            other => {
                return Err(refused(
                    path,
                    format!(
                        "it is a {}, and a list is a LIVD Bundle or a ConceptMap",
                        other.unwrap_or("JSON document without a resourceType")
                    ),
                ));
            }
        }
    } else {
        table(path, lab)?
    };
    choose(path, &mut list.tests, &lab.choose)?;
    Ok(list)
}

/// The refusal of `path` for the one `problem`.
fn refused(path: &Path, problem: String) -> Error {
    Error::Refused {
        path: path.to_path_buf(),
        problems: vec![problem],
    }
}

/// Leaves each test of `choices` (`CODE=LOINC`) the one LOINC code chosen,
/// which has to be one the list gives it.
fn choose(path: &Path, tests: &mut Tests, choices: &[String]) -> Result<(), Error> {
    let mut problems = Vec::new();
    for choice in choices {
        // NOTE: an instrument's code may hold `=`, a LOINC code never does.
        let Some((code, loinc)) = choice.rsplit_once('=') else {
            problems.push(format!("`--lab-choose {choice}` is not `CODE=LOINC`"));
            continue;
        };
        match tests.get_mut(code) {
            Some(test) if test.loinc.iter().any(|given| given.code == loinc) => {
                test.loinc.retain(|given| given.code == loinc);
            }
            Some(_) => problems.push(format!("the list does not give {code} the code {loinc}")),
            None => problems.push(format!("the list has no test {code}")),
        }
    }
    if problems.is_empty() {
        return Ok(());
    }
    Err(Error::Refused {
        path: path.to_path_buf(),
        problems,
    })
}

/// The version of a list: the one the person names, else the one the file
/// states.
fn version(lab: &Lab, stated: &BTreeSet<&str>) -> Result<String, Error> {
    if let Some(version) = &lab.version {
        return Ok(version.clone());
    }
    let mut stated = stated.iter();
    match (stated.next(), stated.next()) {
        (Some(version), None) => Ok((*version).to_owned()),
        _ => Err(Error::NoVersion),
    }
}

/// Whether a list of `models` goes on with `chosen`, one of them or none for
/// the only one.
fn settle(models: &BTreeSet<String>, chosen: Option<&str>) -> Result<(), Error> {
    match chosen {
        None if models.len() < 2 => Ok(()),
        Some(chosen) if models.contains(chosen) => Ok(()),
        _ => Err(Error::Models(models.iter().cloned().collect())),
    }
}

/// `parts` that say something, with commas between them.
fn about<'a>(parts: impl IntoIterator<Item = Option<&'a str>>) -> String {
    parts
        .into_iter()
        .flatten()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(", ")
}

// The columns of the mapping table, by their place in `COLUMNS`.
const CODE: usize = 0;
const NAME: usize = 1;
const TERM: usize = 2;
const LONG_NAME: usize = 3;
const MANUFACTURER: usize = 4;
const MODEL: usize = 5;
const SPECIMEN: usize = 6;
const RESULT: usize = 7;
const COMMENT: usize = 8;
const PUBLICATION: usize = 9;

/// The columns read, by the header LIVD Rev 2.0 gives them.
// NOTE: LIVD Rev 2.0 names the column `LOINC term`, and Rev 1 of 2017 `LOINC Code`; makers
// publish in both revisions.
const COLUMNS: [Column; 10] = [
    column("Vendor Analyte Code", &["vendor analyte code"], true),
    column("Vendor Analyte Name", &["vendor analyte name"], true),
    column("LOINC term", &["loinc term", "loinc code"], true),
    column("LOINC Long Name", &["loinc long name"], false),
    column("Manufacturer", &["manufacturer"], false),
    column("Model", &["model"], false),
    column(
        "Vendor Specimen Description",
        &["vendor specimen description"],
        false,
    ),
    column(
        "Vendor Result Description",
        &["vendor result description"],
        false,
    ),
    column("Vendor Comment", &["vendor comment"], false),
    column("Publication Version ID", &["publication version id"], false),
];

const fn column(name: &'static str, aliases: &'static [&'static str], required: bool) -> Column {
    Column {
        name,
        aliases,
        required,
    }
}

/// The list of a mapping table.
fn table(path: &Path, lab: &Lab) -> Result<List, Error> {
    let sheet = sheet::read_worksheet(path, WORKSHEET)?;
    let header = header(path, &sheet)?;
    let rows: Vec<(usize, &[String])> = sheet
        .data(&header)
        .enumerate()
        .map(|(index, row)| (header.row + index + 2, row))
        .filter(|(_, row)| row.iter().any(|cell| !cell.is_empty()))
        .collect();
    let model = |row: &[String]| about([header.cell(row, MANUFACTURER), header.cell(row, MODEL)]);
    let chosen = |row: &[String]| {
        lab.model
            .as_deref()
            .is_none_or(|wanted| model(row) == wanted)
    };
    let models: BTreeSet<String> = rows
        .iter()
        .map(|(_, row)| model(row))
        .filter(|model| !model.is_empty())
        .collect();
    settle(&models, lab.model.as_deref())?;
    let mut reading = Reading::default();
    let mut versions = BTreeSet::new();
    let mut publishers = BTreeSet::new();
    for (number, row) in rows.iter().filter(|(_, row)| chosen(row)) {
        versions.extend(header.cell(row, PUBLICATION));
        publishers.extend(header.cell(row, MANUFACTURER));
        let place = format!("row {number}");
        let (Some(code), Some(name)) = (header.cell(row, CODE), header.cell(row, NAME)) else {
            reading.problems.push(format!(
                "{place}: a test needs its `Vendor Analyte Code` and its `Vendor Analyte Name`"
            ));
            continue;
        };
        let loinc = header.cell(row, TERM).map(|code| Loinc {
            code,
            name: header.cell(row, LONG_NAME),
            about: about([SPECIMEN, RESULT, COMMENT].map(|at| header.cell(row, at))),
        });
        reading.add(&place, code, name, loinc);
    }
    let tests = reading.judged(path)?;
    Ok(List {
        publisher: one(&publishers),
        version: version(lab, &versions)?,
        tests,
        written: None,
    })
}

/// The one of `stated`, `None` for none or several.
fn one(stated: &BTreeSet<&str>) -> Option<String> {
    let mut stated = stated.iter();
    match (stated.next(), stated.next()) {
        (Some(only), None) => Some((*only).to_owned()),
        _ => None,
    }
}

/// The header row of `sheet`, refused when a column stands in it twice.
fn header(path: &Path, sheet: &Sheet) -> Result<Header, Error> {
    let header = sheet.header(path, &COLUMNS)?;
    let cells = sheet.rows.get(header.row).map_or(&[][..], Vec::as_slice);
    let twice: Vec<String> = COLUMNS
        .iter()
        .filter(|column| {
            cells
                .iter()
                .filter(|cell| column.aliases.contains(&cell.to_lowercase().as_str()))
                .count()
                > 1
        })
        .map(|column| format!("the column `{}` stands in it twice", column.name))
        .collect();
    if twice.is_empty() {
        return Ok(header);
    }
    Err(Error::Refused {
        path: path.to_path_buf(),
        problems: twice,
    })
}

/// The text at `pointer` in `value`.
fn text<'a>(value: &'a Value, pointer: &str) -> Option<&'a str> {
    value.pointer(pointer)?.as_str()
}

/// The members of the array at `pointer` in `value`.
fn each<'a>(value: &'a Value, pointer: &str) -> impl Iterator<Item = &'a Value> {
    value
        .pointer(pointer)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
}

/// The id a reference ends in (`DeviceDefinition/x`, `urn:uuid:x`).
fn referred(reference: &str) -> &str {
    reference.rsplit(['/', ':']).next().unwrap_or(reference)
}

/// The profile extension that names the device of a test.
const DEVICE: &str = "http://hl7.org/fhir/uv/livd/StructureDefinition/ext-device";

/// The list of a LIVD Bundle.
fn bundle(path: &Path, bundle: &Value, lab: &Lab) -> Result<List, Error> {
    let of = |kind: &'static str| {
        each(bundle, "/entry")
            .filter_map(|entry| entry.get("resource"))
            .filter(move |resource| text(resource, "/resourceType") == Some(kind))
    };
    let devices: BTreeMap<&str, String> = of("DeviceDefinition")
        .filter_map(|device| {
            Some((
                text(device, "/id")?,
                about([
                    text(device, "/manufacturerString"),
                    text(device, "/modelNumber"),
                ]),
            ))
        })
        .collect();
    let models: BTreeSet<String> = devices.values().cloned().collect();
    settle(&models, lab.model.as_deref())?;
    let observations: BTreeMap<&str, &Value> = of("ObservationDefinition")
        .filter_map(|test| Some((text(test, "/id")?, test)))
        .collect();
    let mut reading = Reading::default();
    for element in of("ConceptMap")
        .flat_map(|map| each(map, "/group"))
        .filter(|group| text(group, "/target") == Some(LOINC))
        .flat_map(|group| each(group, "/element"))
    {
        let id = text(element, "/code").unwrap_or_default();
        let place = format!("ObservationDefinition/{id}");
        let Some(test) = observations.get(id) else {
            reading.problems.push(format!(
                "{place}: the map names it and the file does not hold it"
            ));
            continue;
        };
        if let Some(wanted) = &lab.model {
            let mut on = each(test, "/extension")
                .filter(|extension| text(extension, "/url") == Some(DEVICE))
                .filter_map(|extension| text(extension, "/valueReference/reference"))
                .filter_map(|reference| devices.get(referred(reference)));
            if !on.any(|model| model == wanted) {
                continue;
            }
        }
        let mut codings = each(test, "/code/coding");
        let (Some(coding), None) = (codings.next(), codings.next()) else {
            reading
                .problems
                .push(format!("{place}: its `code` needs one coding"));
            continue;
        };
        let (Some(code), Some(name)) = (text(coding, "/code"), text(coding, "/display")) else {
            reading.problems.push(format!(
                "{place}: its coding needs the code the instrument sends and its name"
            ));
            continue;
        };
        let targets: Vec<&Value> = each(element, "/target")
            .filter(|target| {
                !matches!(text(target, "/equivalence"), Some("unmatched" | "disjoint"))
            })
            .collect();
        if targets.is_empty() {
            reading.add(&place, code, name, None);
        }
        for target in targets {
            let depends = each(target, "/dependsOn").map(|rule| text(rule, "/value"));
            reading.add(
                &place,
                code,
                name,
                Some(Loinc {
                    code: text(target, "/code").unwrap_or_default(),
                    name: text(target, "/display"),
                    about: about(depends.chain([text(target, "/comment")])),
                }),
            );
        }
    }
    let tests = reading.judged(path)?;
    let publication = of("Composition").next();
    let stated = |pointer| publication.and_then(|publication| text(publication, pointer));
    Ok(List {
        publisher: stated("/author/0/display").map(str::to_owned),
        version: version(lab, &stated("/identifier/value").into_iter().collect())?,
        tests,
        written: None,
    })
}

/// A `ConceptMap` of the laboratory's own, which has to state the addresses
/// the person who loads it names.
fn concept_map(
    path: &Path,
    bytes: &[u8],
    value: &Value,
    lab: &Lab,
    system: &str,
    map: &str,
) -> Result<List, Error> {
    let object = serde_json::from_slice(bytes).map_err(|source| Error::Json {
        path: path.to_path_buf(),
        source,
    })?;
    ConceptMap::from_json(&object, &mut fhir_types::codec::Path::root("ConceptMap")).map_err(
        |source| Error::Decode {
            path: path.to_path_buf(),
            source,
        },
    )?;
    let mut reading = Reading::default();
    for (option, given) in [
        ("--lab-version", lab.version.is_some()),
        ("--lab-model", lab.model.is_some()),
        ("--lab-choose", !lab.choose.is_empty()),
    ] {
        if given {
            reading.problems.push(format!(
                "`{option}` changes a LIVD file; a ConceptMap is loaded as it is written"
            ));
        }
    }
    if text(value, "/url") != Some(map) {
        reading.problems.push(format!(
            "its `url` is `{}`, and `--lab-map` names {map}",
            text(value, "/url").unwrap_or_default()
        ));
    }
    for group in each(value, "/group") {
        let (source, target) = (text(group, "/source"), text(group, "/target"));
        if source != Some(system) || target != Some(LOINC) {
            reading.problems.push(format!(
                "a group maps `{}` to `{}`, and the list maps {system} to {LOINC}",
                source.unwrap_or_default(),
                target.unwrap_or_default()
            ));
            continue;
        }
        for (index, element) in each(group, "/element").enumerate() {
            let place = format!("element {}", index + 1);
            let Some(code) = text(element, "/code") else {
                reading.problems.push(format!("{place}: it states no code"));
                continue;
            };
            let name = text(element, "/display").unwrap_or(code);
            let mut mapped = false;
            for target in each(element, "/target") {
                // NOTE: a target under a condition is decided by the request (`dependsOn`), so
                // it leaves nothing for the laboratory to choose.
                let conditional = each(target, "/dependsOn").next().is_some();
                let Some(loinc) = text(target, "/code") else {
                    continue;
                };
                mapped = true;
                if conditional && is_term(loinc) {
                    reading.add(&place, code, name, None);
                    continue;
                }
                reading.add(
                    &place,
                    code,
                    name,
                    Some(Loinc {
                        code: loinc,
                        name: text(target, "/display"),
                        about: about([text(target, "/comment")]),
                    }),
                );
            }
            if !mapped {
                reading.add(&place, code, name, None);
            }
        }
    }
    let version = text(value, "/version").map(str::to_owned);
    if version.is_none() {
        reading
            .problems
            .push(String::from("it states no `version`"));
    }
    let tests = reading.judged(path)?;
    Ok(List {
        publisher: text(value, "/publisher").map(str::to_owned),
        version: version.unwrap_or_default(),
        tests,
        written: Some(bytes.to_vec()),
    })
}
