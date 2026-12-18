// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! No page names a code system: every page renders what
//! `TerminologyCapabilities` declares, so a system the server has never
//! served before draws with no change to the console.

use std::fs;
use std::path::{Path, PathBuf};

/// Text that would mean a page knows one code system from another.
const CANONICAL_FRAGMENTS: [&str; 8] = [
    "snomed.info",
    "loinc.org",
    "nlm.nih.gov",
    "unitsofmeasure.org",
    "who.int",
    "hl7.org/fhir/sid",
    "urn:ietf:bcp",
    "urn:iso:std:iso",
];

/// The directories holding the pages, their handlers and view models, and
/// the editors' logic, each with the extensions its sources carry.
///
/// The reading layer under `src/fhir` is out of scope, because its tests
/// quote real canonicals to prove the reader handles them.
const PAGE_DIRECTORIES: [(&str, &[&str]); 3] = [
    ("resources/js", &["ts", "tsx"]),
    ("src/http", &["rs"]),
    ("src/authoring", &["rs"]),
];

/// Every file under `directory` with one of `extensions`, in a stable order.
fn sources(directory: &Path, extensions: &[&str]) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in fs::read_dir(directory).expect("the directory is in the crate") {
        let path = entry.expect("the directory entry reads").path();
        if path.is_dir() {
            found.extend(sources(&path, extensions));
        } else if path
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| extensions.contains(&extension))
        {
            found.push(path);
        }
    }
    found.sort();
    found
}

#[test]
fn no_page_names_a_code_system() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut offences = Vec::new();
    for (directory, extensions) in PAGE_DIRECTORIES {
        for path in sources(&root.join(directory), extensions) {
            let text = fs::read_to_string(&path).expect("the source file reads");
            for fragment in CANONICAL_FRAGMENTS {
                if text.contains(fragment) {
                    offences.push(format!("{} names {fragment}", path.display()));
                }
            }
        }
    }
    assert!(
        offences.is_empty(),
        "a page renders the capability statement and names no system: {offences:?}"
    );
}

#[test]
fn the_guard_reads_the_pages_it_claims_to_read() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    for (directory, extensions) in PAGE_DIRECTORIES {
        assert!(
            !sources(&root.join(directory), extensions).is_empty(),
            "{directory} holds pages, so a passing guard means something"
        );
    }
}
