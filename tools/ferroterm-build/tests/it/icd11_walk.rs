// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The ICD-API walker's entity fetch, against a stub deployment that answers
//! synthetic entity JSON and records each request line.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::mpsc;

use icd11::Linearization;
use icd11::api::{Client, entity_file};

/// A synthetic MMS entity; WHO returns `diagnosticCriteria` only when asked.
const ENTITY: &str = r#"{"@id":"http://id.who.int/icd/release/11/2026-01/mms/900000001","title":{"@language":"en","@value":"Invented disorder"},"diagnosticCriteria":{"@language":"en","@value":"Invented criteria"}}"#;

/// Starts a stub that answers every request with [`ENTITY`], sending each
/// request target back on the channel.
fn stub() -> (String, mpsc::Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("binds");
    let base = format!("http://{}", listener.local_addr().expect("address"));
    let (send, receive) = mpsc::channel();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.expect("accepts");
            let mut reader = BufReader::new(stream.try_clone().expect("clones"));
            let mut request_line = String::new();
            reader.read_line(&mut request_line).expect("reads");
            loop {
                let mut header = String::new();
                reader.read_line(&mut header).expect("reads");
                if header.trim().is_empty() {
                    break;
                }
            }
            let target = request_line
                .split(' ')
                .nth(1)
                .unwrap_or_default()
                .to_owned();
            if send.send(target).is_err() {
                return;
            }
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{ENTITY}",
                ENTITY.len()
            )
            .expect("answers");
        }
    });
    (base, receive)
}

#[test]
fn every_entity_is_fetched_with_its_diagnostic_criteria() {
    // The root document first, then each entity.
    let (base, targets) = stub();
    let cache = tempfile::tempdir().expect("tempdir");
    let client = Client::new(&base, "2026-01").expect("the client builds");
    let ids = [String::from("900000001"), String::from("900000002/other")];
    let downloaded = client
        .download(
            cache.path(),
            Linearization::Mms,
            &ids,
            &[String::from("en")],
            1,
        )
        .expect("downloads");
    assert_eq!(2, downloaded.fetched);
    let mut seen: Vec<String> = targets.try_iter().collect();
    seen.sort();
    assert_eq!(
        vec![
            String::from("/icd/release/11/2026-01/mms"),
            String::from("/icd/release/11/2026-01/mms/900000001?include=diagnosticCriteria"),
            String::from("/icd/release/11/2026-01/mms/900000002/other?include=diagnosticCriteria"),
        ],
        seen
    );
    let cached = std::fs::read_to_string(entity_file(
        cache.path(),
        Linearization::Mms,
        "en",
        "900000001",
    ))
    .expect("the entity is cached");
    assert!(cached.contains("diagnosticCriteria"));
}
