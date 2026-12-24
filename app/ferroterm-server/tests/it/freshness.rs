// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! How long an answer to a `GET` stays valid, as `Cache-Control` and `ETag`
//! state it (RFC 9110, RFC 9111). How long is our own design (#2023).

#![expect(
    clippy::disallowed_types,
    reason = "the tests' fixtures and wire assertions are JSON"
)]

use axum::body::Body;
use ferrohealth_config::units::Duration;
use ferroterm_server::config::{Config, TerminologySection};
use ferroterm_testkit::fhir::{ANIMALS, CM_ANIMALS_COLOURS, VS_PETS};
use http::header::{
    ACCEPT, ACCEPT_LANGUAGE, AUTHORIZATION, CACHE_CONTROL, ETAG, IF_NONE_MATCH, VARY,
};
use http::{HeaderName, Request, Response, StatusCode};
use serde_json::json;

use crate::fixture::{Server, header, json as body_of};

/// What an answer that holds says under the default configuration.
const HOLDS: &str = "max-age=300, must-revalidate";

async fn get(server: &Server, uri: &str, sent: &[(HeaderName, &str)]) -> Response<Body> {
    let mut request = Request::get(uri);
    for (name, value) in sent {
        request = request.header(name, *value);
    }
    server
        .send(request.body(Body::empty()).expect("request"))
        .await
}

fn control(response: &Response<Body>) -> Option<String> {
    header(response, CACHE_CONTROL)
}

fn tag(response: &Response<Body>) -> String {
    header(response, ETAG).expect("an entity tag")
}

fn translate(code: &str) -> String {
    format!("/r4/ConceptMap/$translate?url={CM_ANIMALS_COLOURS}&system={ANIMALS}&code={code}")
}

/// The five operations, each asked so that it answers yes.
fn asked(base: &str) -> [String; 5] {
    [
        format!(
            "/{base}/ConceptMap/$translate?url={CM_ANIMALS_COLOURS}&{}",
            if base == "r6" {
                format!("sourceSystem={ANIMALS}&sourceCode=cat")
            } else {
                format!("system={ANIMALS}&code=cat")
            }
        ),
        format!("/{base}/CodeSystem/$lookup?system={ANIMALS}&code=cat"),
        format!("/{base}/CodeSystem/$validate-code?url={ANIMALS}&code=cat"),
        format!("/{base}/CodeSystem/$subsumes?system={ANIMALS}&codeA=cat&codeB=cat"),
        format!("/{base}/ValueSet/$expand?url={VS_PETS}"),
    ]
}

#[tokio::test]
async fn each_operation_states_how_long_its_answer_holds_and_answers_304() {
    let server = Server::start_with_resources();
    for uri in asked("r4").iter().chain(&asked("r6")) {
        let first = get(&server, uri, &[]).await;
        assert_eq!(first.status(), StatusCode::OK, "{uri}");
        assert_eq!(control(&first).as_deref(), Some(HOLDS), "{uri}");
        assert!(
            first
                .headers()
                .get_all(VARY)
                .iter()
                .any(|value| value == "Accept, Accept-Language, X-Cache-Id"),
            "{uri}"
        );
        let held = tag(&first);
        assert!(held.starts_with("W/\""), "{uri}: {held}");
        let again = get(
            &server,
            uri,
            &[(IF_NONE_MATCH, &format!("\"other\", {held}"))],
        )
        .await;
        assert_eq!(again.status(), StatusCode::NOT_MODIFIED, "{uri}");
        assert_eq!(tag(&again), held, "{uri}");
        assert_eq!(control(&again).as_deref(), Some(HOLDS), "{uri}");
        let body = axum::body::to_bytes(again.into_body(), usize::MAX)
            .await
            .expect("body");
        assert!(body.is_empty(), "{uri}");
    }
}

#[tokio::test]
async fn a_tag_no_longer_matches_once_a_resource_is_written_or_the_set_is_reloaded() {
    let server = Server::start_persisting();
    let uri = translate("cat");
    let first = tag(&get(&server, &uri, &[]).await);
    let written = server
        .put(
            "/r4/CodeSystem/new",
            &json!({"resourceType": "CodeSystem", "id": "new", "url": "http://example.org/new",
                "status": "active", "content": "complete", "concept": [{"code": "a"}]}),
        )
        .await;
    assert_eq!(written.status(), StatusCode::CREATED);
    let after = get(&server, &uri, &[(IF_NONE_MATCH, &first)]).await;
    assert_eq!(after.status(), StatusCode::OK);
    let second = tag(&after);
    assert_ne!(first, second);
    server.serving.reload().expect("the set loads again");
    let reloaded = get(&server, &uri, &[(IF_NONE_MATCH, &second)]).await;
    assert_eq!(reloaded.status(), StatusCode::OK);
    assert_ne!(second, tag(&reloaded));
}

#[tokio::test]
async fn two_requests_that_differ_never_share_a_tag() {
    let server = Server::start_with_resources();
    let uri = translate("cat");
    let mut tags = vec![
        tag(&get(&server, &uri, &[]).await),
        tag(&get(&server, &uri, &[(ACCEPT, "application/fhir+xml")]).await),
        tag(&get(&server, &uri, &[(ACCEPT_LANGUAGE, "nl")]).await),
        tag(&get(&server, &uri.replace("/r4/", "/r4b/"), &[]).await),
        tag(&get(&server, &format!("{uri}&_format=xml"), &[]).await),
    ];
    let asked = tags.len();
    tags.sort();
    tags.dedup();
    assert_eq!(tags.len(), asked);
}

#[tokio::test]
async fn an_answer_that_says_no_is_checked_before_each_use() {
    let server = Server::start_with_resources();
    for uri in [
        translate("no-such-code"),
        format!("/r4/CodeSystem/$validate-code?url={ANIMALS}&code=no-such-code"),
    ] {
        let first = get(&server, &uri, &[]).await;
        assert_eq!(first.status(), StatusCode::OK, "{uri}");
        assert_eq!(control(&first).as_deref(), Some("no-cache"), "{uri}");
        let again = get(&server, &uri, &[(IF_NONE_MATCH, &tag(&first))]).await;
        assert_eq!(again.status(), StatusCode::NOT_MODIFIED, "{uri}");
        assert_eq!(control(&again).as_deref(), Some("no-cache"), "{uri}");
    }
}

// RFC 9111 §3.5: `must-revalidate` lets a shared cache keep the answer to a request with a credential.
#[tokio::test]
async fn an_answer_asked_with_a_credential_is_private() {
    let server = Server::start_with_resources();
    let answer = get(
        &server,
        &translate("cat"),
        &[(AUTHORIZATION, "Bearer synthetic")],
    )
    .await;
    assert_eq!(
        control(&answer).as_deref(),
        Some("private, max-age=300, must-revalidate")
    );
}

#[tokio::test]
async fn an_answer_over_the_clients_own_cache_is_never_kept() {
    let server = Server::start_with_resources();
    let (status, started) = server
        .post(
            "/r4/$cache-control?mode=start",
            &json!({"resourceType": "Parameters"}),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{started}");
    let id = started["parameter"][0]["valueId"].as_str().expect("an id");
    let cache = HeaderName::from_static("x-cache-id");
    let answer = get(&server, &translate("cat"), &[(cache, id)]).await;
    assert_eq!(answer.status(), StatusCode::OK);
    assert_eq!(control(&answer).as_deref(), Some("no-store"));
    assert_eq!(header(&answer, ETAG), None);
}

#[tokio::test]
async fn a_refusal_is_never_kept_and_every_other_read_is_checked() {
    let server = Server::start_with_resources();
    for uri in [
        "/r4/CodeSystem/$lookup?system=http://example.org/none&code=a",
        "/r4/CodeSystem/none",
        "/r4/ConceptMap/$translate?reverse=perhaps",
    ] {
        let refused = get(&server, uri, &[]).await;
        assert!(!refused.status().is_success(), "{uri}");
        assert_eq!(control(&refused).as_deref(), Some("no-store"), "{uri}");
        assert_eq!(header(&refused, ETAG), None, "{uri}");
    }
    for uri in ["/r4/metadata", "/r4/CodeSystem", "/r5/$versions"] {
        let read = get(&server, uri, &[]).await;
        assert_eq!(read.status(), StatusCode::OK, "{uri}");
        assert_eq!(control(&read).as_deref(), Some("no-cache"), "{uri}");
    }
}

#[tokio::test]
async fn a_star_matches_an_answer_and_no_refusal() {
    let server = Server::start_with_resources();
    let star = [(IF_NONE_MATCH, "*")];
    let answer = get(&server, &translate("cat"), &star).await;
    assert_eq!(answer.status(), StatusCode::NOT_MODIFIED);
    let refused = get(&server, "/r4/CodeSystem/$lookup?code=a", &star).await;
    assert!(refused.status().is_client_error());
}

#[tokio::test]
async fn the_operator_sets_how_long_an_answer_holds() {
    for (max_age, stated) in [
        (Duration::from_secs(90), "max-age=90, must-revalidate"),
        (Duration::ZERO, "no-cache"),
    ] {
        let dir = tempfile::tempdir().expect("tempdir");
        ferroterm_testkit::fhir::write_code_systems(dir.path()).expect("writes the resources");
        let config = Config {
            terminology: TerminologySection {
                code_systems: vec![dir.path().to_path_buf()],
                answer_max_age: max_age,
                ..TerminologySection::default()
            },
            ..Config::default()
        };
        let server = Server::start_with_config(dir, config);
        let uri = format!("/r4/CodeSystem/$lookup?system={ANIMALS}&code=cat");
        let answer = get(&server, &uri, &[]).await;
        assert_eq!(control(&answer).as_deref(), Some(stated));
        let (status, _) = body_of(answer).await;
        assert_eq!(status, StatusCode::OK);
    }
}
