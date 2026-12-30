// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The Laravel application of the console: its cipher, its middleware, its
//! routes and its services.
//!
//! `configure` takes the [`ConsoleState`] the binary built, since reading
//! the OpenID Provider's metadata is async and happens before Laravel
//! starts. The cookies and the console's own session are encrypted with
//! AES-256-GCM. Every answer carries the security headers; the `web` group
//! carries Inertia's middleware and `ferrohealth-session`'s layer, which runs after
//! `PreventRequestForgery`, so one forgery check covers every unsafe
//! method, the sign-out included.

use axum::middleware::from_fn;
use ferrohealth_server::console_page;
use ferrohealth_session::cookies::{CookieNames, HOST_PREFIX};
use ferrohealth_session::routes::SessionLayer;
use laravel::Application;
use laravel::cookie::EncryptCookies;
use laravel::crypt::Cipher;
use laravel::foundation::ApplicationBuilder;
use laravel::http::layer;
use laravel::http::middleware::TokenMismatch;
use laravel::inertia;
use laravel::prelude::*;

use crate::http::middleware::handle_inertia_requests::HandleInertiaRequests;
use crate::http::middleware::security::security_headers;
use crate::log::{error_line, keep_request_id, request_line};
use crate::state::{COOKIES, ConsoleState};

/// The liveness probe's path, which `ferroterm-console healthcheck` asks.
///
/// Laravel answers it before any middleware, so a probe that names an address
/// other than the host of `APP_URL` is answered too.
pub(crate) const UP: &str = "/up";

/// The session flash key a notice for the next page is kept under.
pub const STATUS: &str = "status";

/// The application over `state`, ready to run or to test.
pub fn configure(state: ConsoleState) -> ApplicationBuilder {
    let sign_in = state.sign_in().clone();
    let site = state.settings().site.clone();
    let proxies = state.settings().server.trusted_proxies.clone();
    Application::configure()
        .with_config(|config, _| {
            config.app.cipher = Cipher::Aes256Gcm;
            config.app.name = String::from("FerroTERM");
        })
        .with_services(move |app| {
            app.instance(state);
        })
        .with_errors(|errors, _| {
            errors.report_all(error_line);
            errors.render(|_: &TokenMismatch, request, _| {
                request
                    .header("X-Inertia")
                    .map(|_inertia| Redirect::back().status(303).with(STATUS, "pageExpired"))
            });
        })
        .with_routing(|routing, _| {
            routing.web(crate::routes::web::routes).health(UP);
        })
        .with_middleware(move |middleware, _| {
            // NOTE: RFC 6265bis §4.1.3.2: the sign-in's cookies carry opaque random ids
            // that `ferrohealth-session` reads itself, so Laravel leaves them as set.
            let names = CookieNames::for_console(COOKIES);
            let (session, sign_in_cookie) = (names.session(), names.sign_in());
            middleware.replace(EncryptCookies::except([
                format!("{HOST_PREFIX}{session}"),
                format!("{HOST_PREFIX}{sign_in_cookie}"),
                session,
                sign_in_cookie,
            ]));
            middleware.prepend(keep_request_id);
            middleware.append(security_headers);
            // NOTE: RFC 7239 §8.1: a forwarded header is believed only from a proxy the operator
            // names; it says whether the browser is on https.
            middleware.trust_proxies(proxies.iter().map(ToString::to_string));
            // NOTE: laravel-rust 0.6 middleware.md, "Trusting proxies": a proxy that passes a client's
            // `X-Forwarded-Host` along would let the client choose the host of a redirect.
            middleware.trust_forwarded_headers(["X-Forwarded-For", "X-Forwarded-Proto"]);
            middleware.web(|web| {
                web.append(request_line);
                // A refused form goes back to its own page: `no-referrer` leaves the browser without a
                // `Referer`, and the last page the session saw can be a page of another tab.
                web.append(layer(from_fn(console_page::referer)))
                    .append(layer(SessionLayer::new(sign_in)))
                    .append(inertia::middleware(HandleInertiaRequests { site }));
            });
        })
}
