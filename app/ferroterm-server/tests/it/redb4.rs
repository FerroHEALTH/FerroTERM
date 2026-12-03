// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! A resource store written by redb 4 opens, reads and takes writes under
//! redb 5.
//!
//! `tests/fixtures/redb-4/resources.redb` was written with redb 4.6.0 by
//! [`ResourceStore::put_by`] of the `ValueSet` `colours` at versions 1 and 2 and
//! of `pets` at version 1, then [`ResourceStore::delete`] of `pets`, each record
//! the one [`record`] builds. redb 5.0 keeps file format version 3 and changes
//! only the encoding of `Option<&str>`, `Option<String>`, `Option<bool>` and
//! `Option<char>`, which no table of the store holds (redb `CHANGELOG.md`,
//! 5.0.0, Breaking changes), so a deployment keeps its resources across the
//! move.

use std::path::Path;

use ferroterm_server::persistence::{Method, Record, ResourceStore, ResourceType};
use fhir_types::codec::Value;

fn record(id: &str, version_id: u32) -> Record {
    Record {
        resource_type: String::from("ValueSet"),
        id: id.to_owned(),
        url: Some(format!("http://example.org/{id}")),
        version: Some(String::from("1.0")),
        fhir_version: String::from("4.3.0"),
        version_id,
        last_modified: String::from("2026-09-04T00:00:00Z"),
        resource: [
            (
                String::from("resourceType"),
                Value::String(String::from("ValueSet")),
            ),
            (String::from("id"), Value::String(String::from(id))),
        ]
        .into_iter()
        .collect(),
    }
}

#[test]
fn a_store_written_by_redb_4_reads_and_takes_writes() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("resources.redb");
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/redb-4/resources.redb"),
        &path,
    )
    .expect("copies the fixture");
    {
        let store = ResourceStore::open(&path).expect("the redb 4 store opens");
        assert_eq!(store.all().expect("reads"), vec![record("colours", 2)]);
        assert_eq!(
            store
                .version(ResourceType::ValueSet, "colours", 1)
                .expect("reads"),
            Some(record("colours", 1))
        );
        assert_eq!(
            store
                .latest_version(ResourceType::ValueSet, "pets")
                .expect("reads"),
            Some(2),
            "the delete counted a version"
        );
        assert!(
            store
                .is_delete(ResourceType::ValueSet, "pets", 2)
                .expect("reads")
        );
        let history: Vec<_> = store
            .history(ResourceType::ValueSet, None)
            .expect("reads")
            .into_iter()
            .map(|entry| (entry.id, entry.version_id, entry.method))
            .collect();
        assert_eq!(
            history,
            [
                (String::from("colours"), 1, Method::Put),
                (String::from("colours"), 2, Method::Put),
                (String::from("pets"), 1, Method::Put),
                (String::from("pets"), 2, Method::Delete),
            ]
        );
        store
            .put_by(&record("colours", 3), Method::Put)
            .expect("writes under redb 5");
    }
    let store = ResourceStore::open(&path).expect("reopens");
    assert_eq!(
        store.get(ResourceType::ValueSet, "colours").expect("reads"),
        Some(record("colours", 3))
    );
}
