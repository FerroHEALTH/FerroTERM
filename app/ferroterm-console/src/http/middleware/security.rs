// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The headers every answer carries: the Content-Security-Policy with a nonce
//! per request, `no-store`, no referrer, no sniffing and no framing.
//!
//! Scripts run only with the request's nonce (CSP Level 3 §6.1.11,
//! `'strict-dynamic'` trusting what a nonced script loads); styles may be
//! inline, as Base UI and React Flow position their parts with a `style`
//! attribute (owner decision 2026-12-18). Nothing a page shows is kept by a
//! cache or the back-forward cache (RFC 9111 §5.2.2.5). A sign-out that ends
//! at the provider leaves through a form, so `form-action` names the
//! provider's end-session origin beside the console's own.

use http::HeaderValue;
use http::header::{
    CACHE_CONTROL, CONTENT_SECURITY_POLICY, REFERRER_POLICY, X_CONTENT_TYPE_OPTIONS,
    X_FRAME_OPTIONS,
};
use laravel::container::Inject;
use laravel::http::{Next, Request, Response, middleware};
use laravel::view;

use crate::state::ConsoleState;

/// The bytes of randomness in a nonce, more than the 128 bits CSP asks for.
const NONCE_LENGTH: usize = 32;

/// Sets the nonce the root view's scripts carry and the headers of the
/// answer.
#[middleware]
pub(crate) async fn security_headers(
    state: Inject<ConsoleState>,
    request: Request,
    next: Next,
) -> Response {
    let nonce = laravel::str::random(NONCE_LENGTH);
    view::use_csp_nonce(&nonce);
    let policy = policy(&nonce, &form_action(&state));
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    if let Ok(value) = HeaderValue::from_str(&policy) {
        headers.insert(CONTENT_SECURITY_POLICY, value);
    }
    headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    headers.insert(REFERRER_POLICY, HeaderValue::from_static("no-referrer"));
    headers.insert(X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    headers.insert(X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    response
}

/// The Content-Security-Policy of a page whose scripts carry `nonce` and
/// whose forms may go to `form_action`.
#[must_use]
pub(crate) fn policy(nonce: &str, form_action: &str) -> String {
    format!(
        "default-src 'self'; script-src 'nonce-{nonce}' 'strict-dynamic'; \
         style-src 'self' 'unsafe-inline'; img-src 'self' data:; font-src 'self'; \
         connect-src 'self'; worker-src 'self'; object-src 'none'; base-uri 'none'; \
         form-action {form_action}; frame-ancestors 'none'"
    )
}

/// The `form-action` sources: the console, and the origin of the provider's
/// end-session endpoint when it publishes one.
fn form_action(state: &ConsoleState) -> String {
    let end_session = state
        .sign_in()
        .party()
        .and_then(|party| party.provider().end_session_endpoint())
        .map(url::Url::origin)
        .filter(url::Origin::is_tuple);
    match end_session {
        Some(origin) => format!("'self' {}", origin.ascii_serialization()),
        None => String::from("'self'"),
    }
}

#[cfg(test)]
mod tests {
    use super::{NONCE_LENGTH, policy};

    #[test]
    fn scripts_need_the_nonce_and_nothing_frames_the_console() {
        let nonce = laravel::str::random(NONCE_LENGTH);
        let policy = policy(&nonce, "'self'");
        assert!(policy.contains(&format!("script-src 'nonce-{nonce}' 'strict-dynamic'")));
        assert!(!policy.contains("unsafe-eval"), "{policy}");
        assert!(policy.contains("frame-ancestors 'none'"));
        assert!(policy.contains("object-src 'none'"));
        assert!(policy.contains("base-uri 'none'"));
    }
}
