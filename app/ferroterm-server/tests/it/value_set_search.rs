// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The `ValueSet` search by `title`
//! (<https://hl7.org/fhir/R4B/valueset.html#search>) and its pages
//! (<https://hl7.org/fhir/R4/search.html#count>).

use http::StatusCode;
use serde_json::{Value, json};

use crate::fixture::{Server, base_of};

/// The versions every case is pinned on.
const VERSIONS: [&str; 4] = ["r4", "r4b", "r5", "r6"];

/// The value sets a test writes: id and title.
const WRITTEN: [(&str, &str); 4] = [
    ("find-a", "Zebra colours"),
    ("find-b", "zébra stripes"),
    ("find-c", "Plain zebra"),
    ("find-d", "Zebra, striped"),
];

/// A server holding the loaded value sets and [`WRITTEN`], written on
/// `version`.
async fn server_with_titles(version: &str) -> Server {
    let server = Server::start_persisting();
    for (id, title) in WRITTEN {
        write(&server, version, id, title).await;
    }
    server
}

/// Writes the value set `id` under `title`.
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
async fn write(server: &Server, version: &str, id: &str, title: &str) {
    let body = json!({
        "resourceType": "ValueSet",
        "id": id,
        "url": format!("http://ferroterm.test/ValueSet/{id}"),
        "status": "active",
        "name": id,
        "title": title
    });
    let response = server
        .put(&format!("/{version}/ValueSet/{id}"), &body)
        .await;
    assert_eq!(response.status(), StatusCode::CREATED, "{version} {id}");
}

/// The answer to `query` on `version`, after checking its status.
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
async fn search(server: &Server, version: &str, query: &str) -> Value {
    let (status, body) = server.get(&format!("/{version}/ValueSet?{query}")).await;
    assert_eq!(status, StatusCode::OK, "{version} {query}: {body}");
    body
}

/// The ids of the matches, in the order the bundle lists them.
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn ids(bundle: &Value) -> Vec<String> {
    bundle["entry"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|entry| entry.pointer("/search/mode").and_then(Value::as_str) == Some("match"))
        .filter_map(|entry| entry.pointer("/resource/id").and_then(Value::as_str))
        .map(str::to_owned)
        .collect()
}

/// The path and query of the `next` link, when the page has one.
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
fn next(bundle: &Value, version: &str) -> Option<String> {
    let link = bundle["link"]
        .as_array()?
        .iter()
        .find(|link| link["relation"] == "next")?;
    let url = link["url"].as_str().expect("a link has a url");
    let query = url
        .strip_prefix(&format!("{}/ValueSet?", base_of(version)))
        .expect("the next link is absolute, on the base the request named");
    Some(query.to_owned())
}

/// The ids of every match of `query`, following `next` to the last page.
async fn every_page(server: &Server, version: &str, query: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut asked = Some(query.to_owned());
    while let Some(query) = asked {
        let page = search(server, version, &query).await;
        let matched = ids(&page);
        assert!(!matched.is_empty(), "{version} {query}: an empty page");
        found.extend(matched);
        asked = next(&page, version);
    }
    found
}

#[tokio::test]
async fn a_title_matches_from_its_start_without_case_or_accents() {
    for version in VERSIONS {
        let server = server_with_titles(version).await;
        let found = search(&server, version, "title=ZEBRA").await;
        assert_eq!(ids(&found), ["find-a", "find-b", "find-d"], "{version}");
        assert_eq!(found["total"], 3, "{version}");
    }
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the test's fixtures and wire assertions are JSON"
)]
async fn a_value_set_without_a_title_matches_no_title() {
    let server = Server::start_persisting();
    let untitled = json!({
        "resourceType": "ValueSet",
        "id": "untitled",
        "url": "http://ferroterm.test/ValueSet/untitled",
        "status": "active",
        "name": "Zebra"
    });
    let response = server.put("/r4/ValueSet/untitled", &untitled).await;
    assert_eq!(response.status(), StatusCode::CREATED);
    let found = search(&server, "r4", "title:contains=zebra").await;
    assert!(ids(&found).is_empty(), "{found}");
}

#[tokio::test]
async fn a_title_modifier_names_its_match() {
    let server = server_with_titles("r4").await;
    let contains = search(&server, "r4", "title:contains=zebra").await;
    assert_eq!(ids(&contains), ["find-a", "find-b", "find-c", "find-d"]);
    let exact = search(&server, "r4", "title:exact=Plain%20zebra").await;
    assert_eq!(ids(&exact), ["find-c"]);
    let folded = search(&server, "r4", "title:exact=plain%20zebra").await;
    assert!(ids(&folded).is_empty(), "{folded}");
}

#[tokio::test]
async fn a_comma_separates_titles_and_an_escaped_one_belongs_to_the_title() {
    let server = server_with_titles("r4").await;
    let either = search(&server, "r4", "title=plain,zebra%20c").await;
    assert_eq!(ids(&either), ["find-a", "find-c"]);
    let escaped = search(&server, "r4", r"title:exact=Zebra%5C,%20striped").await;
    assert_eq!(ids(&escaped), ["find-d"]);
    let separated = search(&server, "r4", "title:exact=Zebra,%20striped").await;
    assert!(ids(&separated).is_empty(), "{separated}");
}

#[tokio::test]
async fn a_title_finds_a_loaded_value_set() {
    let server = Server::start_with_resources();
    for version in VERSIONS {
        let all = search(&server, version, "").await;
        let (id, title) = all["entry"]
            .as_array()
            .expect("entries")
            .iter()
            .find_map(|entry| {
                let resource = &entry["resource"];
                Some((resource["id"].as_str()?, resource["title"].as_str()?))
            })
            .expect("a loaded value set carries a title");
        let word = title.split([' ', ',']).next().expect("a first word");
        let found = search(&server, version, &format!("title={}", word.to_uppercase())).await;
        assert!(ids(&found).iter().any(|found| found == id), "{version}");
    }
}

#[tokio::test]
async fn the_pages_hold_every_match_once_in_one_order() {
    for version in VERSIONS {
        let server = server_with_titles(version).await;
        let whole = search(&server, version, "").await;
        let mut expected = ids(&whole);
        expected.sort();
        assert!(expected.len() > WRITTEN.len(), "loaded value sets too");
        assert_eq!(ids(&whole), expected, "{version}: in the order of the ids");
        assert_eq!(next(&whole, version), None, "{version}");
        assert_eq!(every_page(&server, version, "_count=2").await, expected);

        let first = search(&server, version, "title=zebra&_count=2").await;
        assert_eq!(ids(&first), ["find-a", "find-b"], "{version}");
        assert_eq!(first["total"], 3, "{version}: the total of the search");
        let query = next(&first, version).expect("a match remains");
        let last = search(&server, version, &query).await;
        assert_eq!(ids(&last), ["find-d"], "{version}");
        assert_eq!(last["total"], 3, "{version}: the same total on every page");
        assert_eq!(next(&last, version), None, "{version}");
    }
}

#[tokio::test]
async fn a_page_that_holds_the_last_match_has_no_next_link() {
    let server = server_with_titles("r4").await;
    let page = search(&server, "r4", "title=zebra&_count=3").await;
    assert_eq!(ids(&page).len(), 3);
    assert_eq!(next(&page, "r4"), None);
}

#[tokio::test]
async fn a_value_set_written_between_two_pages_repeats_and_hides_no_other() {
    let server = server_with_titles("r4").await;
    let first = search(&server, "r4", "title=zebra&_count=2").await;
    let query = next(&first, "r4").expect("a match remains");
    write(&server, "r4", "find-0", "Zebra first").await;
    let last = search(&server, "r4", &query).await;
    assert_eq!(ids(&last), ["find-d"]);
}

#[tokio::test]
async fn a_count_of_zero_answers_the_total_alone() {
    for version in VERSIONS {
        let server = server_with_titles(version).await;
        let body = search(&server, version, "title=zebra&_count=0").await;
        assert_eq!(body["total"], 3, "{version}");
        assert_eq!(body.get("entry"), None, "{version}: {body}");
        assert_eq!(next(&body, version), None, "{version}");
    }
}

#[tokio::test]
async fn a_page_carries_the_elements_the_search_asks_for() {
    let server = server_with_titles("r4").await;
    let first = search(&server, "r4", "title=zebra&_count=1&_elements=title").await;
    assert_eq!(first["entry"][0]["resource"]["title"], "Zebra colours");
    assert_eq!(first["entry"][0]["resource"].get("url"), None, "{first}");
    let query = next(&first, "r4").expect("a match remains");
    let second = search(&server, "r4", &query).await;
    assert_eq!(second["entry"][0]["resource"].get("url"), None, "{second}");
}

#[tokio::test]
async fn a_search_this_server_does_not_answer_is_refused() {
    let server = server_with_titles("r4").await;
    for (query, code) in [
        ("name=zebra", "not-supported"),
        ("title:missing=true", "not-supported"),
        (r"title=zebra%5C", "value"),
        ("_count=-1", "value"),
        ("_count=many", "value"),
        ("_count=2&_count=3", "invalid"),
        ("page-after=find-a&page-after=find-b", "invalid"),
    ] {
        let (status, body) = server.get(&format!("/r4/ValueSet?{query}")).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{query}: {body}");
        assert_eq!(body["issue"][0]["code"], code, "{query}: {body}");
    }
    for resource_type in ["CodeSystem", "ConceptMap"] {
        for query in ["title=zebra", "_count=2"] {
            let (status, body) = server.get(&format!("/r4/{resource_type}?{query}")).await;
            assert_eq!(status, StatusCode::BAD_REQUEST, "{resource_type} {query}");
            assert_eq!(body["issue"][0]["code"], "not-supported", "{body}");
        }
    }
}

#[tokio::test]
async fn the_capability_statement_declares_title_and_count_for_value_sets() {
    let server = Server::start_with_resources();
    for version in VERSIONS {
        let definition = if version.starts_with("r4") {
            "http://hl7.org/fhir/SearchParameter/conformance-title"
        } else {
            "http://hl7.org/fhir/SearchParameter/CanonicalResource-title"
        };
        let (status, body) = server.get(&format!("/{version}/metadata")).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        for resource in body["rest"][0]["resource"].as_array().expect("resources") {
            let declared = |name: &str| {
                resource["searchParam"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .find(|param| param["name"] == name)
            };
            let is_value_set = resource["type"] == "ValueSet";
            let title = declared("title");
            assert_eq!(title.is_some(), is_value_set, "{version} {resource}");
            assert_eq!(declared("_count").is_some(), is_value_set, "{version}");
            if let Some(title) = title {
                assert_eq!(title["type"], "string", "{version}");
                assert_eq!(title["definition"], definition, "{version}");
            }
        }
    }
}
