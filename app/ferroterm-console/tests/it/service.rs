// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The console's HTTP service: the liveness route, the browser security
//! headers every response carries, the policy's nonce on the root view's
//! scripts, and the same-origin rule for every unsafe request.

use axum::body::Body;
use ferrohealth_secret::secret_url::SecretUrl;
use ferrohealth_session::config::oidc::OidcSection;
use http::header::{
    CACHE_CONTROL, CONTENT_SECURITY_POLICY, CONTENT_TYPE, REFERRER_POLICY, X_CONTENT_TYPE_OPTIONS,
    X_FRAME_OPTIONS,
};
use http::{HeaderMap, Method, Request, StatusCode};
use laravel::testing::MakesHttpRequests as _;

use crate::provider::{Provider, console, get, send};

/// The value of `name` in `headers`, as text.
fn header<'h>(headers: &'h HeaderMap, name: &http::HeaderName) -> Option<&'h str> {
    headers.get(name).and_then(|value| value.to_str().ok())
}

/// The directive `name` of a Content-Security-Policy.
fn directive<'p>(policy: &'p str, name: &str) -> Option<&'p str> {
    policy
        .split(';')
        .map(str::trim)
        .find(|directive| directive.starts_with(name))
}

/// A `PUT` of the language form, from the site `site` names.
fn language_put(site: &str) -> Request<Body> {
    Request::put("/language")
        .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
        .header("sec-fetch-site", site)
        .body(Body::from("locale=nl"))
        .expect("a request")
}

#[tokio::test]
async fn the_liveness_route_answers_up() {
    let state = console(None, "").await;
    let response = send(&state, get("/up", &[])).await;
    assert_eq!(StatusCode::OK, response.status());
}

/// The image's health check asks a loopback address and a kubelet the pod's,
/// and neither is the host of `APP_URL`, which production requires of every
/// other request (Laravel for Rust 0.6, `middleware.md`, "Trusting hosts").
#[tokio::test]
async fn production_answers_the_liveness_route_at_an_address_that_is_not_its_host() {
    let state = console(None, "").await;
    let application = app::testing::configure(state)
        .with_envs([("APP_ENV", "production")])
        .create();
    for (path, expected) in [
        ("/up", StatusCode::OK),
        ("/sign-in", StatusCode::BAD_REQUEST),
    ] {
        let response = application
            .request(Method::GET, format!("http://127.0.0.1:3000{path}"))
            .await;
        assert_eq!(expected, response.status(), "{path}");
    }
}

/// Every response but the liveness route's, which Laravel answers before any
/// middleware (Laravel for Rust 0.6, `Routing::health`) with a fixed empty page.
#[tokio::test]
async fn every_response_carries_the_browser_security_headers() {
    let state = console(None, "").await;
    for path in ["/", "/sign-in", "/no-such-page"] {
        let response = send(&state, get(path, &[])).await;
        let headers = response.headers();
        assert_eq!(
            Some("nosniff"),
            header(headers, &X_CONTENT_TYPE_OPTIONS),
            "{path}"
        );
        assert_eq!(Some("DENY"), header(headers, &X_FRAME_OPTIONS), "{path}");
        assert_eq!(
            Some("no-referrer"),
            header(headers, &REFERRER_POLICY),
            "{path}"
        );
        assert_eq!(Some("no-store"), header(headers, &CACHE_CONTROL), "{path}");
        let policy = header(headers, &CONTENT_SECURITY_POLICY).expect("a policy");
        assert_eq!(
            Some("frame-ancestors 'none'"),
            directive(policy, "frame-ancestors"),
            "{path}"
        );
        assert_eq!(Some("object-src 'none'"), directive(policy, "object-src"));
        assert_eq!(Some("base-uri 'none'"), directive(policy, "base-uri"));
        assert_eq!(Some("form-action 'self'"), directive(policy, "form-action"));
    }
}

#[tokio::test]
async fn scripts_run_by_a_fresh_nonce_alone_and_styles_may_be_inline() {
    let state = console(None, "").await;
    let first = send(&state, get("/sign-in", &[])).await;
    let second = send(&state, get("/sign-in", &[])).await;
    let nonce = |policy: &str| {
        directive(policy, "script-src")
            .and_then(|scripts| scripts.split("'nonce-").nth(1))
            .and_then(|rest| rest.split('\'').next())
            .map(str::to_owned)
            .expect("a nonce")
    };
    let policy = header(first.headers(), &CONTENT_SECURITY_POLICY).expect("a policy");
    let again = header(second.headers(), &CONTENT_SECURITY_POLICY).expect("a policy");
    assert_ne!(
        nonce(policy),
        nonce(again),
        "each answer draws its own nonce"
    );
    assert!(nonce(policy).len() >= 22, "at least 128 bits: {policy}");
    assert_eq!(
        Some(format!("script-src 'nonce-{}' 'strict-dynamic'", nonce(policy)).as_str()),
        directive(policy, "script-src")
    );
    assert_eq!(
        Some("style-src 'self' 'unsafe-inline'"),
        directive(policy, "style-src")
    );
    assert!(!policy.contains("unsafe-eval"), "{policy}");
    let html = first.text();
    for script in html.split("<script").skip(1) {
        let tag = script.split('>').next().unwrap_or_default();
        if tag.contains("type=\"application/json\"") {
            continue;
        }
        assert!(
            tag.contains(&format!("nonce=\"{}\"", nonce(policy))),
            "every script carries the nonce: {tag}"
        );
    }
}

#[tokio::test]
async fn the_policy_admits_a_form_redirect_to_the_end_session_endpoint_s_origin() {
    let provider = Provider::start().await;
    let state = console(
        Some(OidcSection {
            end_session_endpoint: Some(SecretUrl::new(String::from(
                "https://idp.example:8443/logout?x=1",
            ))),
            ..provider.oidc()
        }),
        "",
    )
    .await;
    let response = send(&state, get("/sign-in", &[])).await;
    let policy = header(response.headers(), &CONTENT_SECURITY_POLICY).expect("a policy");
    assert_eq!(
        Some("form-action 'self' https://idp.example:8443"),
        directive(policy, "form-action")
    );
}

#[tokio::test]
async fn an_unsafe_request_from_the_console_s_own_page_passes() {
    let state = console(None, "").await;
    let response = send(&state, language_put("same-origin")).await;
    assert!(response.status().is_redirection(), "{}", response.status());
}

#[tokio::test]
async fn an_unsafe_request_another_site_sent_is_refused() {
    let state = console(None, "").await;
    for site in ["cross-site", "same-site"] {
        let response = send(&state, language_put(site)).await;
        assert_eq!(StatusCode::FORBIDDEN, response.status(), "{site}");
    }
}
