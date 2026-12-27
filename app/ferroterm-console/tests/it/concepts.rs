// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The concept search, a concept in its hierarchy and the code system
//! editor, over a terminology server that answers the recorded R4B
//! `TerminologyCapabilities` and invented concepts.

use axum::body::Body;
use ferrohealth_session::config::oidc::OidcSection;
use http::header::{CONTENT_TYPE, COOKIE, IF_MATCH, REFERER};
use http::{Request, StatusCode};
use serde_json::{Value, json};
use wiremock::matchers::{
    body_partial_json, body_string_contains, header, method, path, query_param,
};
use wiremock::{Mock, MockServer, ResponseTemplate};

use crate::provider::{Provider, console, get, location, page_props, send};
use crate::sign_in::signed_in;

/// The recorded R4B `TerminologyCapabilities`.
const R4B: &str = include_str!("../../fixtures/terminology-capabilities-r4b.json");

/// The canonical of the invented system.
const ANIMALS: &str = "http://example.org/fhir/CodeSystem/animals";

/// The canonical, percent-encoded for a query string.
const ANIMALS_QUERY: &str = "http%3A%2F%2Fexample.org%2Ffhir%2FCodeSystem%2Fanimals";

/// The invented system as the server stores it.
#[expect(
    clippy::disallowed_types,
    reason = "the server's answers are JSON on the wire"
)]
fn stored(version_id: &str) -> Value {
    json!({
        "resourceType": "CodeSystem",
        "id": "animals",
        "url": ANIMALS,
        "title": "Animals",
        "name": "Animals",
        "status": "active",
        "content": "complete",
        "property": [{ "code": "legs", "type": "integer" }],
        "concept": [
            { "code": "mammal", "display": "Mammal" },
            {
                "code": "cat",
                "display": "Cat",
                "designation": [{ "language": "nl", "value": "Kat" }]
            }
        ],
        "meta": { "versionId": version_id }
    })
}

/// A `searchset` holding `resource`.
#[expect(
    clippy::disallowed_types,
    reason = "the server's answers are JSON on the wire"
)]
fn bundle(resource: &Value) -> Value {
    json!({
        "resourceType": "Bundle",
        "type": "searchset",
        "total": 1,
        "entry": [{ "resource": resource }]
    })
}

/// The expansion of a search for "kat": the cat, matched on its Dutch name.
#[expect(
    clippy::disallowed_types,
    reason = "the server's answers are JSON on the wire"
)]
fn expansion() -> Value {
    json!({
        "resourceType": "ValueSet",
        "status": "active",
        "expansion": {
            "timestamp": "2026-12-01T10:00:00Z",
            "total": 1,
            "offset": 0,
            "contains": [{
                "system": ANIMALS,
                "code": "cat",
                "display": "Cat",
                "designation": [{ "language": "nl", "value": "Kat" }]
            }]
        }
    })
}

/// The `$lookup` answer for `code`, naming `parent` when it has one.
#[expect(
    clippy::disallowed_types,
    reason = "the server's answers are JSON on the wire"
)]
fn looked_up(display: &str, parent: Option<&str>, child: Option<&str>) -> Value {
    let mut parameter = vec![
        json!({ "name": "name", "valueString": "Animals" }),
        json!({ "name": "display", "valueString": display }),
    ];
    if let Some(parent) = parent {
        parameter.push(json!({ "name": "property", "part": [
            { "name": "code", "valueCode": "parent" },
            { "name": "value", "valueCode": parent }
        ]}));
    }
    if let Some(child) = child {
        parameter.push(json!({ "name": "property", "part": [
            { "name": "code", "valueCode": "child" },
            { "name": "value", "valueCode": child }
        ]}));
    }
    json!({ "resourceType": "Parameters", "parameter": parameter })
}

/// A refusal carrying an `OperationOutcome`.
#[expect(
    clippy::disallowed_types,
    reason = "the server's answers are JSON on the wire"
)]
pub(crate) fn outcome(code: &str) -> Value {
    json!({
        "resourceType": "OperationOutcome",
        "issue": [{ "severity": "error", "code": code, "diagnostics": "refused" }]
    })
}

/// A terminology server answering the capabilities, the stored system and
/// the lookups of the invented concepts.
#[expect(
    clippy::disallowed_types,
    reason = "the server's answers and the page props are JSON on the wire"
)]
async fn server() -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/r4b/metadata"))
        .and(query_param("mode", "terminology"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(R4B, "application/fhir+json"))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/r4b/CodeSystem"))
        .respond_with(ResponseTemplate::new(200).set_body_json(bundle(&stored("2"))))
        .mount(&server)
        .await;
    for (code, display, parent, child) in [
        ("cat", "Cat", Some("mammal"), None),
        ("mammal", "Mammal", None, Some("cat")),
    ] {
        Mock::given(method("GET"))
            .and(path("/r4b/CodeSystem/$lookup"))
            .and(query_param("code", code))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(looked_up(display, parent, child)),
            )
            .mount(&server)
            .await;
    }
    Mock::given(method("GET"))
        .and(path("/r4b/CodeSystem/$lookup"))
        .respond_with(ResponseTemplate::new(404).set_body_json(outcome("not-found")))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/r4b/ConceptMap/$translate"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "resourceType": "Parameters",
            "parameter": [{ "name": "result", "valueBoolean": false }]
        })))
        .mount(&server)
        .await;
    server
}

/// The console reading `server`, for a visitor.
async fn reading(server: &MockServer) -> app::state::ConsoleState {
    console(None, &server_section(server)).await
}

/// The settings that point the console at `server`.
pub(crate) fn server_section(server: &MockServer) -> String {
    format!("[ferroterm.server]\nurl = \"{}/\"\n", server.uri())
}

#[tokio::test]
async fn the_search_with_nothing_typed_offers_the_systems_and_finds_nothing() {
    let server = server().await;
    let state = reading(&server).await;
    let props = page_props(&state, "/concepts", &[]).await;
    assert_eq!(json!("ready"), props["systems"]["state"], "{props}");
    assert!(
        props["systems"]["value"]
            .as_array()
            .is_some_and(|systems| systems.iter().any(|system| system["url"] == json!(ANIMALS))),
        "every declared system is offered"
    );
    assert_eq!(Value::Null, props["results"], "no search ran");
    assert_eq!(json!("words"), props["mode"]);
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the server's answers and the page props are JSON on the wire"
)]
async fn a_search_by_words_expands_the_picked_system_and_names_what_matched() {
    let server = server().await;
    Mock::given(method("POST"))
        .and(path("/r4b/ValueSet/$expand"))
        .and(body_string_contains("kat"))
        .and(body_string_contains(ANIMALS))
        .respond_with(ResponseTemplate::new(200).set_body_json(expansion()))
        .expect(1)
        .mount(&server)
        .await;
    let state = reading(&server).await;
    let props = page_props(
        &state,
        &format!("/concepts?q=kat&system={ANIMALS_QUERY}&status=active"),
        &[],
    )
    .await;
    let window = &props["results"]["value"];
    assert_eq!(json!("ready"), props["results"]["state"], "{props}");
    assert_eq!(json!(1), window["page"]["total"]);
    let row = &window["rows"][0];
    assert_eq!(json!("cat"), row["code"]);
    assert_eq!(json!("Animals"), row["systemName"]);
    assert_eq!(
        json!({ "kind": "designation", "usage": null, "language": "nl" }),
        row["matched"],
        "the match was the Dutch name, not the display"
    );
    assert_eq!(json!(["active"]), props["status"]);
}

#[tokio::test]
async fn a_refused_expansion_is_the_search_s_failure_never_an_empty_list() {
    let server = server().await;
    Mock::given(method("POST"))
        .and(path("/r4b/ValueSet/$expand"))
        .respond_with(ResponseTemplate::new(422).set_body_json(outcome("too-costly")))
        .mount(&server)
        .await;
    let state = reading(&server).await;
    let props = page_props(
        &state,
        &format!("/concepts?q=kat&system={ANIMALS_QUERY}"),
        &[],
    )
    .await;
    assert_eq!(json!("failed"), props["results"]["state"], "{props}");
    assert_eq!(json!(422), props["results"]["failure"]["status"]);
}

#[tokio::test]
async fn a_search_by_code_looks_the_code_up_in_each_picked_system() {
    let server = server().await;
    let state = reading(&server).await;
    let props = page_props(
        &state,
        &format!("/concepts?q=cat&mode=code&system={ANIMALS_QUERY}"),
        &[],
    )
    .await;
    let window = &props["results"]["value"];
    assert_eq!(json!(1), window["page"]["total"], "{props}");
    assert_eq!(json!("Cat"), window["rows"][0]["display"]);
    let props = page_props(
        &state,
        &format!("/concepts?q=none&mode=code&system={ANIMALS_QUERY}"),
        &[],
    )
    .await;
    assert_eq!(
        json!(0),
        props["results"]["value"]["page"]["total"],
        "a code the system does not hold is no match"
    );
}

#[tokio::test]
async fn a_search_mode_the_page_does_not_offer_is_refused() {
    let server = server().await;
    let state = reading(&server).await;
    let answer = send(&state, get("/concepts?q=x&mode=regex", &[])).await;
    assert_eq!(StatusCode::BAD_REQUEST, answer.status());
}

#[tokio::test]
async fn the_preview_opens_the_concept_in_a_sheet_beside_its_mappings() {
    let server = server().await;
    Mock::given(method("POST"))
        .and(path("/r4b/ValueSet/$expand"))
        .respond_with(ResponseTemplate::new(200).set_body_json(expansion()))
        .mount(&server)
        .await;
    let state = reading(&server).await;
    let props = page_props(
        &state,
        &format!("/concepts?q=kat&preview={ANIMALS_QUERY}%7Ccat"),
        &[],
    )
    .await;
    let sheet = &props["preview"]["value"];
    assert_eq!(json!("ready"), props["preview"]["state"], "{props}");
    assert_eq!(json!("Cat"), sheet["concept"]["display"]);
    assert_eq!(json!("mammal"), sheet["concept"]["parents"][0]["code"]);
    assert_eq!(json!("ready"), sheet["mappings"]["state"]);
    assert_eq!(json!([]), sheet["mappings"]["value"]["matches"]);
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the server's answers and the page props are JSON on the wire"
)]
async fn a_concept_s_page_draws_its_path_from_the_top_and_its_children() {
    let server = server().await;
    Mock::given(method("POST"))
        .and(path("/r4b/ValueSet/$expand"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "resourceType": "ValueSet",
            "status": "active",
            "expansion": {
                "timestamp": "2026-12-01T10:00:00Z",
                "contains": [{ "system": ANIMALS, "code": "mammal", "display": "Mammal" }]
            }
        })))
        .mount(&server)
        .await;
    let state = reading(&server).await;
    let props = page_props(
        &state,
        &format!("/hierarchy?system={ANIMALS_QUERY}&code=cat"),
        &[],
    )
    .await;
    let shows = &props["shows"];
    assert_eq!(json!("ready"), shows["concept"]["state"], "{props}");
    assert_eq!(json!("Cat"), shows["concept"]["value"]["display"]);
    assert_eq!(json!({ "kind": "properties" }), shows["walk"]);
    let tree: Vec<(Value, Value, Value)> = shows["tree"]
        .as_array()
        .expect("a tree")
        .iter()
        .map(|row| {
            (
                row["code"].clone(),
                row["depth"].clone(),
                row["current"].clone(),
            )
        })
        .collect();
    assert_eq!(
        vec![
            (json!("mammal"), json!(0), json!(false)),
            (json!("cat"), json!(1), json!(true)),
        ],
        tree,
        "the parent opens above the concept"
    );
}

#[tokio::test]
async fn a_code_the_system_does_not_hold_is_the_page_s_failure() {
    let server = server().await;
    let state = reading(&server).await;
    let props = page_props(
        &state,
        &format!("/hierarchy?system={ANIMALS_QUERY}&code=none"),
        &[],
    )
    .await;
    assert_eq!(
        json!("failed"),
        props["shows"]["concept"]["state"],
        "{props}"
    );
    assert_eq!(json!(404), props["shows"]["concept"]["failure"]["status"]);
}

#[tokio::test]
async fn the_hierarchy_of_a_system_the_root_does_not_declare_is_not_found() {
    let server = server().await;
    let state = reading(&server).await;
    let answer = send(
        &state,
        get(
            "/hierarchy?system=https%3A%2F%2Fexample.org%2Fnone&code=x",
            &[],
        ),
    )
    .await;
    assert_eq!(StatusCode::NOT_FOUND, answer.status());
}

/// The console reading `server`, signed in at `provider` with `scopes`.
pub(crate) async fn signed_in_with_scopes(
    server: &MockServer,
    provider: &Provider,
    scopes: &[&str],
) -> (app::state::ConsoleState, String) {
    let oidc = OidcSection {
        scopes: scopes.iter().map(|scope| (*scope).to_owned()).collect(),
        ..provider.oidc()
    };
    let state = console(Some(oidc), &server_section(server)).await;
    let session = signed_in(&state, provider).await;
    (state, session)
}

/// The save the editor's page sends: the draft with one display changed.
#[expect(
    clippy::disallowed_types,
    reason = "the bodies the page sends are JSON on the wire"
)]
fn saved() -> Value {
    json!({
        "id": "animals",
        "versionId": "2",
        "url": ANIMALS,
        "version": "",
        "title": "Animals",
        "name": "Animals",
        "status": "active",
        "content": "complete",
        "caseSensitive": true,
        "properties": [{ "code": "legs", "type": "integer" }],
        "concepts": [
            { "code": "mammal", "display": "Mammal", "definition": "", "lifecycle": "active" },
            { "code": "cat", "display": "House cat", "definition": "", "lifecycle": "active" }
        ]
    })
}

/// The `PUT` the editor's page sends as an Inertia visit, from the editor.
#[expect(
    clippy::disallowed_types,
    reason = "the bodies the page sends are JSON on the wire"
)]
fn put_save(body: &Value, cookies: &[String]) -> Request<Body> {
    Request::put("/code-system")
        .header(CONTENT_TYPE, "application/json")
        .header("sec-fetch-site", "same-origin")
        .header("x-inertia", "true")
        .header(
            REFERER,
            format!("https://console.example.org/code-system/edit?url={ANIMALS_QUERY}"),
        )
        .header(COOKIE, cookies.join("; "))
        .body(Body::from(body.to_string()))
        .expect("a request")
}

/// The server's vread of the version the draft was opened on.
async fn opened_version(server: &MockServer) {
    Mock::given(method("GET"))
        .and(path("/r4b/CodeSystem/animals/_history/2"))
        .respond_with(ResponseTemplate::new(200).set_body_json(stored("2")))
        .mount(server)
        .await;
}

#[tokio::test]
async fn a_visitor_is_sent_to_sign_in_before_the_editor() {
    let server = server().await;
    let state = reading(&server).await;
    let answer = send(
        &state,
        get(&format!("/code-system/edit?url={ANIMALS_QUERY}"), &[]),
    )
    .await;
    assert!(
        answer.status().is_redirection() || answer.status() == StatusCode::UNAUTHORIZED,
        "{}",
        answer.status()
    );
}

#[tokio::test]
async fn a_reader_whose_token_cannot_change_a_code_system_may_not_open_the_editor() {
    let server = server().await;
    let provider = Provider::start().await;
    let (state, session) = signed_in_with_scopes(&server, &provider, &["openid"]).await;
    let answer = send(
        &state,
        get(
            &format!("/code-system/edit?url={ANIMALS_QUERY}"),
            &[session],
        ),
    )
    .await;
    assert_eq!(StatusCode::FORBIDDEN, answer.status());
}

#[tokio::test]
async fn the_editor_opens_the_stored_system_on_its_version() {
    let server = server().await;
    let provider = Provider::start().await;
    let (state, session) =
        signed_in_with_scopes(&server, &provider, &["openid", "user/CodeSystem.cu"]).await;
    let props = page_props(
        &state,
        &format!("/code-system/edit?url={ANIMALS_QUERY}"),
        &[session],
    )
    .await;
    let draft = &props["draft"]["value"];
    assert_eq!(json!("ready"), props["draft"]["state"], "{props}");
    assert_eq!(json!("2"), draft["versionId"]);
    assert_eq!(json!("cat"), draft["concepts"][1]["code"]);
    assert_eq!(json!("active"), draft["concepts"][1]["lifecycle"]);
}

#[tokio::test]
async fn a_save_writes_over_the_opened_version_and_keeps_what_the_form_does_not_draw() {
    let server = server().await;
    opened_version(&server).await;
    Mock::given(method("PUT"))
        .and(path("/r4b/CodeSystem/animals"))
        .and(header(IF_MATCH, "W/\"2\""))
        .and(body_string_contains("House cat"))
        .and(body_string_contains("Kat"))
        .respond_with(ResponseTemplate::new(200).set_body_json(stored("3")))
        .expect(1)
        .mount(&server)
        .await;
    let provider = Provider::start().await;
    let (state, session) =
        signed_in_with_scopes(&server, &provider, &["openid", "user/CodeSystem.cu"]).await;
    let answer = send(&state, put_save(&saved(), &[session])).await;
    assert!(answer.status().is_redirection(), "{}", answer.status());
    assert!(
        location(&answer).starts_with("/code-system?url="),
        "the save returns to the code system's page: {}",
        location(&answer)
    );
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the server's answers and the page props are JSON on the wire"
)]
async fn a_save_someone_overtook_goes_back_to_the_editor_naming_the_newer_version() {
    let server = server().await;
    opened_version(&server).await;
    Mock::given(method("PUT"))
        .and(path("/r4b/CodeSystem/animals"))
        .respond_with(ResponseTemplate::new(412).set_body_json(outcome("conflict")))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/r4b/CodeSystem/animals"))
        .respond_with(ResponseTemplate::new(200).set_body_json(stored("3")))
        .mount(&server)
        .await;
    let provider = Provider::start().await;
    let (state, session) =
        signed_in_with_scopes(&server, &provider, &["openid", "user/CodeSystem.cu"]).await;
    let answer = send(&state, put_save(&saved(), std::slice::from_ref(&session))).await;
    assert!(answer.status().is_redirection(), "{}", answer.status());
    let back = location(&answer);
    assert!(
        back.contains("/code-system/edit"),
        "back to the editor: {back}"
    );
    answer.assert_session_where("errors", |errors: Value| {
        errors == json!({ "default": { "conflict": ["3"] } })
    });
}

/// The `$lookup` answer of "Mammal" naming `count` children, `a0` and on.
#[expect(
    clippy::disallowed_types,
    reason = "the server's answers are JSON on the wire"
)]
fn parent_of(count: usize) -> Value {
    let mut answer = looked_up("Mammal", None, None);
    let parameter = answer
        .pointer_mut("/parameter")
        .and_then(Value::as_array_mut)
        .expect("parameters");
    parameter.extend((0..count).map(|at| {
        json!({ "name": "property", "part": [
            { "name": "code", "valueCode": "child" },
            { "name": "value", "valueCode": format!("a{at}") }
        ]})
    }));
    answer
}

/// An expansion of the codes `from` to `to`, of `total` in all.
#[expect(
    clippy::disallowed_types,
    reason = "the server's answers are JSON on the wire"
)]
fn expanded(from: usize, to: usize, total: Option<usize>) -> Value {
    let contains: Vec<Value> = (from..to)
        .map(|at| json!({ "system": ANIMALS, "code": format!("a{at}"), "display": format!("Animal {at}") }))
        .collect();
    let expansion = match total {
        Some(total) => {
            json!({ "timestamp": "2026-12-01T10:00:00Z", "total": total, "contains": contains })
        }
        None => json!({ "timestamp": "2026-12-01T10:00:00Z", "contains": contains }),
    };
    json!({ "resourceType": "ValueSet", "status": "active", "expansion": expansion })
}

/// A server that answers `lookup` for "mammal", before the answers every
/// test shares.
#[expect(
    clippy::disallowed_types,
    reason = "the server's answers are JSON on the wire"
)]
async fn server_with_mammal(lookup: Value) -> MockServer {
    let server = server().await;
    Mock::given(method("GET"))
        .and(path("/r4b/CodeSystem/$lookup"))
        .and(query_param("code", "mammal"))
        .respond_with(ResponseTemplate::new(200).set_body_json(lookup))
        .with_priority(1)
        .mount(&server)
        .await;
    server
}

/// Makes `server` declare the direct-child filter for the invented system.
#[expect(
    clippy::disallowed_types,
    reason = "the server's answers are JSON on the wire"
)]
async fn declares_children(server: &MockServer) {
    let mut capabilities: Value = serde_json::from_str(R4B).expect("the fixture is JSON");
    let systems = capabilities
        .pointer_mut("/codeSystem")
        .and_then(Value::as_array_mut)
        .expect("systems");
    let animals = systems
        .iter_mut()
        .find(|system| system["uri"] == json!(ANIMALS))
        .expect("the invented system");
    *animals
        .pointer_mut("/version/0/filter")
        .expect("its filters") = json!([{ "code": "concept", "op": ["child-of"] }]);
    Mock::given(method("GET"))
        .and(path("/r4b/metadata"))
        .and(query_param("mode", "terminology"))
        .respond_with(ResponseTemplate::new(200).set_body_json(capabilities))
        .with_priority(1)
        .mount(server)
        .await;
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the console's props are JSON on the wire"
)]
async fn a_concept_with_more_children_than_a_page_gives_their_number_and_the_next_page() {
    let server = server_with_mammal(parent_of(101)).await;
    Mock::given(method("POST"))
        .and(path("/r4b/ValueSet/$expand"))
        .respond_with(ResponseTemplate::new(200).set_body_json(expanded(0, 101, None)))
        .mount(&server)
        .await;
    let state = reading(&server).await;
    let at = format!("/hierarchy?system={ANIMALS_QUERY}&code=mammal");
    let props = page_props(&state, &at, &[]).await;
    let concept = &props["shows"]["concept"]["value"];
    assert_eq!(json!(101), concept["childrenTotal"], "{props}");
    assert_eq!(Some(100), concept["children"].as_array().map(Vec::len));
    assert_eq!(
        json!([{ "kind": "more", "node": { "code": "mammal", "display": "Mammal" }, "shown": 100, "total": 101 }]),
        props["shows"]["notes"]
    );
    let props = page_props(&state, &format!("{at}&children=2"), &[]).await;
    let concept = &props["shows"]["concept"]["value"];
    assert_eq!(json!(2), concept["childrenPage"], "{props}");
    assert_eq!(
        json!([{ "code": "a100", "display": "Animal 100" }]),
        concept["children"]
    );
}

#[tokio::test]
async fn the_child_filter_counts_what_the_server_counted() {
    let server = server_with_mammal(looked_up("Mammal", None, None)).await;
    declares_children(&server).await;
    Mock::given(method("POST"))
        .and(path("/r4b/ValueSet/$expand"))
        .respond_with(ResponseTemplate::new(200).set_body_json(expanded(0, 100, Some(240))))
        .mount(&server)
        .await;
    let state = reading(&server).await;
    let props = page_props(
        &state,
        &format!("/hierarchy?system={ANIMALS_QUERY}&code=mammal"),
        &[],
    )
    .await;
    assert_eq!(json!("filter"), props["shows"]["walk"]["kind"], "{props}");
    assert_eq!(
        json!(240),
        props["shows"]["concept"]["value"]["childrenTotal"]
    );
    assert_eq!(json!(240), props["shows"]["notes"][0]["total"]);
}

#[tokio::test]
async fn children_the_server_refuses_to_list_are_a_failure_and_never_none() {
    let server = server_with_mammal(looked_up("Mammal", None, None)).await;
    declares_children(&server).await;
    Mock::given(method("POST"))
        .and(path("/r4b/ValueSet/$expand"))
        .respond_with(ResponseTemplate::new(503).set_body_json(outcome("transient")))
        .mount(&server)
        .await;
    let state = reading(&server).await;
    let props = page_props(
        &state,
        &format!("/hierarchy?system={ANIMALS_QUERY}&code=mammal"),
        &[],
    )
    .await;
    let concept = &props["shows"]["concept"]["value"];
    assert_eq!(json!(503), concept["childrenFailure"]["status"], "{props}");
    assert_eq!(json!(null), concept["childrenTotal"]);
    assert_eq!(json!("unread"), props["shows"]["notes"][0]["kind"]);
}

#[tokio::test]
async fn a_path_that_cannot_be_read_further_says_where_it_stops() {
    let server = server().await;
    Mock::given(method("GET"))
        .and(path("/r4b/CodeSystem/$lookup"))
        .and(query_param("code", "mammal"))
        .respond_with(ResponseTemplate::new(503).set_body_json(outcome("transient")))
        .with_priority(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/r4b/ValueSet/$expand"))
        .respond_with(ResponseTemplate::new(200).set_body_json(expanded(0, 1, None)))
        .mount(&server)
        .await;
    let state = reading(&server).await;
    let props = page_props(
        &state,
        &format!("/hierarchy?system={ANIMALS_QUERY}&code=cat"),
        &[],
    )
    .await;
    assert_eq!(
        json!("pathUnread"),
        props["shows"]["notes"][0]["kind"],
        "{props}"
    );
    assert_eq!(json!("mammal"), props["shows"]["notes"][0]["node"]["code"]);
}

#[tokio::test]
async fn a_system_that_could_not_be_asked_for_a_code_is_named_beside_the_results() {
    for (status, code) in [(403, "forbidden"), (500, "exception"), (422, "processing")] {
        let server = server().await;
        Mock::given(method("GET"))
            .and(path("/r4b/CodeSystem/$lookup"))
            .and(query_param("code", "cat"))
            .respond_with(ResponseTemplate::new(status).set_body_json(outcome(code)))
            .with_priority(1)
            .mount(&server)
            .await;
        let state = reading(&server).await;
        let props = page_props(
            &state,
            &format!("/concepts?q=cat&mode=code&system={ANIMALS_QUERY}"),
            &[],
        )
        .await;
        assert_eq!(json!("ready"), props["results"]["state"], "{props}");
        assert_eq!(json!(status), props["unasked"][0]["failure"]["status"]);
    }
}

#[tokio::test]
async fn a_code_a_system_calls_invalid_is_no_match() {
    let server = server().await;
    Mock::given(method("GET"))
        .and(path("/r4b/CodeSystem/$lookup"))
        .and(query_param("code", "cat"))
        .respond_with(ResponseTemplate::new(400).set_body_json(outcome("code-invalid")))
        .with_priority(1)
        .mount(&server)
        .await;
    let state = reading(&server).await;
    let props = page_props(
        &state,
        &format!("/concepts?q=cat&mode=code&system={ANIMALS_QUERY}"),
        &[],
    )
    .await;
    assert_eq!(json!([]), props["unasked"], "{props}");
}

/// The form of a new code system of the canonical `url` with `concepts`.
#[expect(
    clippy::disallowed_types,
    reason = "the bodies the page sends are JSON on the wire"
)]
fn new_system(url: &str, concepts: &Value) -> Request<Body> {
    let body = json!({
        "id": "",
        "versionId": "",
        "url": url,
        "version": "",
        "title": "Local codes",
        "name": "LocalCodes",
        "status": "draft",
        "content": "complete",
        "caseSensitive": true,
        "properties": [],
        "concepts": concepts,
    });
    Request::post("/code-system")
        .header(CONTENT_TYPE, "application/json")
        .header("sec-fetch-site", "same-origin")
        .header("x-inertia", "true")
        .header(REFERER, "https://console.example.org/code-system/new")
        .body(Body::from(body.to_string()))
        .expect("a request")
}

/// `request` with the session cookie `session`.
fn signed(mut request: Request<Body>, session: &str) -> Request<Body> {
    request
        .headers_mut()
        .insert(COOKIE, session.parse().expect("a cookie"));
    request
}

/// The canonical of a system the server does not hold.
const LOCAL: &str = "http://example.org/fhir/CodeSystem/local";

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the forms and the answers are JSON on the wire"
)]
async fn a_new_code_system_is_created_with_its_concepts() {
    let server = server().await;
    Mock::given(method("GET"))
        .and(path("/r4b/CodeSystem"))
        .and(query_param("url", LOCAL))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(
                json!({ "resourceType": "Bundle", "type": "searchset", "total": 0 }),
            ),
        )
        .with_priority(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/r4b/CodeSystem"))
        .and(body_partial_json(json!({
            "resourceType": "CodeSystem",
            "url": LOCAL,
            "status": "draft",
            "content": "complete",
            "concept": [{ "code": "one", "display": "First" }]
        })))
        .respond_with(ResponseTemplate::new(201))
        .expect(1)
        .mount(&server)
        .await;
    let provider = Provider::start().await;
    let (state, session) =
        signed_in_with_scopes(&server, &provider, &["openid", "user/CodeSystem.cu"]).await;
    let concepts =
        json!([{ "code": "one", "display": "First", "definition": "", "lifecycle": "active" }]);
    let answer = send(&state, signed(new_system(LOCAL, &concepts), &session)).await;
    assert!(answer.status().is_redirection(), "{}", answer.status());
    assert!(
        location(&answer).contains("/code-system?url="),
        "to the new system: {}",
        location(&answer)
    );
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the forms and the answers are JSON on the wire"
)]
async fn a_canonical_the_server_holds_and_a_code_named_twice_are_refused() {
    let server = server().await;
    Mock::given(method("POST"))
        .and(path("/r4b/CodeSystem"))
        .respond_with(ResponseTemplate::new(409).set_body_json(outcome("duplicate")))
        .expect(1)
        .mount(&server)
        .await;
    let provider = Provider::start().await;
    let (state, session) =
        signed_in_with_scopes(&server, &provider, &["openid", "user/CodeSystem.cu"]).await;
    let one = json!({ "code": "one", "display": "", "definition": "", "lifecycle": "active" });
    let answer = send(&state, signed(new_system(ANIMALS, &json!([one])), &session)).await;
    answer.assert_session_where("errors", |errors: Value| {
        errors == json!({ "default": { "url": ["taken"] } })
    });
    let answer = send(
        &state,
        signed(new_system(LOCAL, &json!([one, one])), &session),
    )
    .await;
    answer.assert_session_where("errors", |errors: Value| {
        errors
            == json!({ "default": { "concepts.0.code": ["twice"], "concepts.1.code": ["twice"] } })
    });
}

#[tokio::test]
async fn a_reader_who_may_not_edit_code_systems_gets_no_new_form() {
    let server = server().await;
    let provider = Provider::start().await;
    let (state, session) =
        signed_in_with_scopes(&server, &provider, &["openid", "user/CodeSystem.rs"]).await;
    let answer = send(&state, get("/code-system/new", &[session])).await;
    assert_eq!(StatusCode::FORBIDDEN, answer.status());
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the forms and the answers are JSON on the wire"
)]
async fn a_parent_that_is_no_concept_or_makes_a_circle_is_refused() {
    let server = server().await;
    let provider = Provider::start().await;
    let (state, session) =
        signed_in_with_scopes(&server, &provider, &["openid", "user/CodeSystem.cu"]).await;
    let row = |code: &str, parent: &str| json!({ "code": code, "display": "", "definition": "", "parent": parent, "lifecycle": "active" });
    let concepts = json!([
        row("a", "b"),
        row("b", "a"),
        row("c", "gone"),
        row("d", "a")
    ]);
    let answer = send(&state, signed(new_system(LOCAL, &concepts), &session)).await;
    answer.assert_session_where("errors", |errors: Value| {
        errors
            == json!({ "default": {
                "concepts.0.parent": ["circle"],
                "concepts.1.parent": ["circle"],
                "concepts.2.parent": ["unknown"]
            } })
    });
}
