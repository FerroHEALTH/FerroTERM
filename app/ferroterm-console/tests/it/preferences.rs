// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The reader's choices: the Preferences page keeps them in this browser,
//! the language switch keeps the others, and Help states this build and
//! each FHIR root the server mounts.

use axum::body::Body;
use http::header::{CONTENT_TYPE, COOKIE, LOCATION};
use http::{HeaderValue, Request, StatusCode};
use serde_json::{Value, json};

use crate::provider::{console, cookie_pair, page_props, send};

/// The cookie the choices live in.
const PREFERENCES: &str = "ferroterm_preferences";

/// A `PUT` of `path` with the JSON body `body`, carrying `cookies`, as the
/// console's own page sends it.
#[expect(
    clippy::disallowed_types,
    reason = "the page props and the bodies the page sends are JSON on the wire"
)]
fn put_json(path: &str, body: &Value, cookies: &[String]) -> Request<Body> {
    let mut request = Request::put(path)
        .header(CONTENT_TYPE, "application/json")
        .header("sec-fetch-site", "same-origin");
    if !cookies.is_empty() {
        request = request.header(COOKIE, cookies.join("; "));
    }
    request
        .body(Body::from(body.to_string()))
        .expect("a request")
}

/// The choices a reader makes on the Preferences page.
#[expect(
    clippy::disallowed_types,
    reason = "the page props and the bodies the page sends are JSON on the wire"
)]
fn chosen() -> Value {
    json!({
        "language": "nl",
        "density": "compact",
        "dateFormat": "iso",
        "timeZone": "Europe/Amsterdam",
        "singleKeyShortcuts": false,
        "fhirVersion": "R5",
    })
}

#[tokio::test]
async fn saved_choices_read_back_on_the_next_page() {
    let state = console(None, "").await;
    let saved = send(&state, put_json("/preferences", &chosen(), &[])).await;
    assert!(saved.status().is_redirection(), "{}", saved.status());
    let cookie = cookie_pair(saved.headers(), PREFERENCES).expect("the choices are kept");
    let props = page_props(&state, "/preferences", &[cookie]).await;
    assert_eq!(
        Some(&chosen()),
        props.get("preferences"),
        "every choice reads back"
    );
    assert_eq!(
        Some(&json!("nl")),
        props.get("locale"),
        "the page speaks the chosen language"
    );
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the page props and the bodies the page sends are JSON on the wire"
)]
async fn a_reader_who_chose_nothing_gets_the_defaults() {
    let state = console(None, "").await;
    let props = page_props(&state, "/preferences", &[]).await;
    assert_eq!(
        Some(&json!({
            "language": null,
            "density": "comfortable",
            "dateFormat": "medium",
            "timeZone": null,
            "singleKeyShortcuts": true,
            "fhirVersion": "R4B",
        })),
        props.get("preferences")
    );
}

#[tokio::test]
async fn a_time_zone_that_is_no_zone_name_is_refused() {
    let state = console(None, "").await;
    for zone in ["<script>", "Europe/Atlantis"] {
        let mut body = chosen();
        body["timeZone"] = json!(zone);
        let refused = send(&state, put_json("/preferences", &body, &[])).await;
        assert_ne!(StatusCode::OK, refused.status(), "{zone}");
        assert_eq!(
            None,
            cookie_pair(refused.headers(), PREFERENCES),
            "a refused save keeps nothing: {zone}"
        );
    }
}

#[tokio::test]
#[expect(
    clippy::disallowed_types,
    reason = "the page props and the bodies the page sends are JSON on the wire"
)]
async fn the_language_switch_keeps_the_other_choices() {
    let state = console(None, "").await;
    let saved = send(&state, put_json("/preferences", &chosen(), &[])).await;
    let cookie = cookie_pair(saved.headers(), PREFERENCES).expect("the choices are kept");
    let switched = send(
        &state,
        put_json("/language", &json!({"locale": "en"}), &[cookie]),
    )
    .await;
    let cookie = cookie_pair(switched.headers(), PREFERENCES).expect("the switch is kept");
    let props = page_props(&state, "/preferences", &[cookie]).await;
    let mut expected = chosen();
    expected["language"] = json!("en");
    assert_eq!(Some(&expected), props.get("preferences"));
}

#[tokio::test]
async fn help_states_this_build_and_each_root_on_its_own() {
    let state = console(None, "").await;
    let props = page_props(&state, "/help", &[]).await;
    let names: Vec<&str> = props["build"]["components"]
        .as_array()
        .expect("components")
        .iter()
        .filter_map(|component| component["name"].as_str())
        .collect();
    assert_eq!(
        vec![
            "laravel-rust",
            "ferrohealth-session",
            "@ferrohealth/ui",
            "react"
        ],
        names
    );
    let roots = props["roots"].as_array().expect("roots");
    let versions: Vec<&str> = roots
        .iter()
        .filter_map(|root| root["version"].as_str())
        .collect();
    assert_eq!(
        vec!["R4", "R4B", "R5", "R6"],
        versions,
        "every mounted root, in release order"
    );
    assert!(
        roots
            .iter()
            .all(|root| root["software"]["state"] == json!("failed")),
        "a root the console cannot reach is that root's failure, never a blank"
    );
}

#[tokio::test]
async fn every_page_names_the_request_its_answer_carries() {
    let state = console(None, "").await;
    let response = send(&state, crate::provider::get("/help", &[])).await;
    let header = response
        .headers()
        .get("x-request-id")
        .and_then(|value| value.to_str().ok())
        .expect("a request id")
        .to_owned();
    let html = response.text();
    assert!(
        html.contains(&format!("\"requestId\":\"{header}\"")),
        "the page names the request id its answer carries"
    );
}

#[tokio::test]
async fn a_refused_form_goes_back_to_the_page_the_script_names() {
    let state = console(None, "").await;
    let mut refused = chosen();
    if let Some(choices) = refused.as_object_mut() {
        choices.insert("density".to_owned(), json!("invented"));
    }
    let mut request = put_json("/preferences", &refused, &[]);
    for (name, value) in [("x-inertia", "true"), ("console-page", "/preferences")] {
        request
            .headers_mut()
            .insert(name, HeaderValue::from_static(value));
    }
    let answer = send(&state, request).await;
    let back = answer.headers().get(LOCATION);
    assert!(
        back.and_then(|back| back.to_str().ok())
            .is_some_and(|back| back.ends_with("/preferences")),
        "{}: {back:?}",
        answer.status()
    );
}

/// The page a browser names as the one a form came from.
const PAGE: (&str, &str) = ("referer", "https://console.example.org/preferences");

/// Where a refused form lands: sent over plain `http` with the headers of a
/// proxy that ends TLS and `header`, to a console that trusts `proxies`.
async fn refused_form_behind(proxies: &str, header: (&'static str, &'static str)) -> String {
    let state = console(
        None,
        &format!("[server]\ntrusted_proxies = [\"{proxies}\"]\n"),
    )
    .await;
    let mut refused = chosen();
    if let Some(choices) = refused.as_object_mut() {
        choices.insert("density".to_owned(), json!("invented"));
    }
    let mut request = put_json("http://console.example.org/preferences", &refused, &[]);
    for (name, value) in [
        ("x-inertia", "true"),
        ("x-forwarded-proto", "https"),
        ("x-forwarded-for", "203.0.113.7"),
        header,
    ] {
        request
            .headers_mut()
            .insert(name, HeaderValue::from_static(value));
    }
    let answer = send(&state, request).await;
    answer
        .headers()
        .get(LOCATION)
        .and_then(|back| back.to_str().ok())
        .expect("a redirect")
        .to_owned()
}

// The harness sends every request from 127.0.0.1.
#[tokio::test]
async fn a_refused_form_behind_a_trusted_proxy_goes_back_to_its_page_over_https() {
    assert_eq!(
        "https://console.example.org/preferences",
        refused_form_behind("127.0.0.1", PAGE).await
    );
}

// NOTE: laravel-rust 0.6 middleware.md, "Trusting proxies": a proxy may pass a client's
// `X-Forwarded-Host` along, and a redirect with no page to go back to is built from the host.
#[tokio::test]
async fn a_forged_forwarded_host_reaches_no_redirect() {
    assert_eq!(
        "https://console.example.org/",
        refused_form_behind("127.0.0.1", ("x-forwarded-host", "evil.example.org")).await
    );
}

// NOTE: RFC 7239 §8.1: a forwarded header anybody can send says nothing about the browser.
#[tokio::test]
async fn the_forwarded_headers_of_any_other_sender_are_ignored() {
    assert_eq!(
        "http://console.example.org/",
        refused_form_behind("10.0.0.0/8", PAGE).await,
        "the console takes the request as it came, over http"
    );
}
