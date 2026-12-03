// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! An artifact written by redb 4 opens and answers under redb 5.
//!
//! `tests/fixtures/redb-4/` holds the synthetic artifact of
//! [`crate::artifact::build`], written by that function with redb 4.6.0. redb
//! 5.0 keeps file format version 3 and changes only the encoding of
//! `Option<&str>`, `Option<String>`, `Option<bool>` and `Option<char>`, which no
//! table of the store uses (redb `CHANGELOG.md`, 5.0.0, Breaking changes), so
//! an artifact built before the move reads as it was written, with no rebuild.

use std::path::{Path, PathBuf};

use concept_graph::ordinal::Ordinal;
use concept_store::column::Column;
use concept_store::store::{Store, Vocabulary};
use concept_store::tables;

const STEM: &str = "synthetic";

/// The fixture, copied to `dir` so the test reads a file it owns.
fn fixture(dir: &Path) -> PathBuf {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/redb-4")
        .join(format!("{STEM}.redb"));
    let target = dir.join(format!("{STEM}.redb"));
    std::fs::copy(&source, &target).expect("copies the store");
    for name in tables::COLUMNS {
        std::fs::copy(Column::file(&source, name), Column::file(&target, name))
            .expect("copies a column");
    }
    target
}

#[test]
fn a_redb_4_artifact_answers_every_read_as_a_fresh_build_does() {
    let old_dir = tempfile::tempdir().expect("tempdir");
    let old = Store::open(&fixture(old_dir.path())).expect("the redb 4 artifact opens");
    let new_dir = tempfile::tempdir().expect("tempdir");
    let new = crate::artifact::build(&new_dir.path().join(format!("{STEM}.redb")));

    for key in [
        tables::META_LAYOUT,
        tables::META_SYSTEM,
        tables::META_VERSION,
        tables::META_CONCEPTS,
        tables::META_PREFERRED,
    ] {
        assert_eq!(
            old.meta(key).expect("meta"),
            new.meta(key).expect("meta"),
            "meta {key}"
        );
    }
    assert_eq!(
        old.meta(tables::META_LAYOUT).expect("meta").as_deref(),
        Some(tables::LAYOUT_VERSION),
        "the fixture carries the current layout"
    );
    for code in ["1000", "1001", "9999"] {
        assert_eq!(
            old.ordinal(code).expect("ordinal"),
            new.ordinal(code).expect("ordinal"),
            "code {code}"
        );
    }
    for at in 0..3 {
        let ordinal = Ordinal::new(at);
        assert_eq!(
            old.concept(ordinal).expect("concept"),
            new.concept(ordinal).expect("concept")
        );
        assert_eq!(
            old.designations(ordinal).expect("designations"),
            new.designations(ordinal).expect("designations")
        );
        assert_eq!(
            old.properties(ordinal).expect("properties"),
            new.properties(ordinal).expect("properties")
        );
        for language in 0..2 {
            for designation in 0..3 {
                assert_eq!(
                    old.acceptability(ordinal, designation, language)
                        .expect("acceptability"),
                    new.acceptability(ordinal, designation, language)
                        .expect("acceptability")
                );
            }
        }
    }
    for kind in [
        Vocabulary::PropertyKeys,
        Vocabulary::DesignationUses,
        Vocabulary::LanguageRefsets,
        Vocabulary::Acceptabilities,
    ] {
        for ordinal in 0..3 {
            assert_eq!(
                old.vocabulary(kind, ordinal).expect("vocabulary"),
                new.vocabulary(kind, ordinal).expect("vocabulary"),
                "{kind:?} {ordinal}"
            );
        }
    }
}
