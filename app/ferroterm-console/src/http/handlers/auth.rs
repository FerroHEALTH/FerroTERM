// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The pages around the sign-in: the sign-in page, the page a sign-out lands
//! on and the page an ended session lands on.
//!
//! `ferrohealth-session` serves the sign-in itself (`/login`,
//! `/auth/callback`, `/logout`, `/session`); these pages only say where the
//! reader stands. Leaving a session clears Inertia's encrypted history, so
//! no page the reader saw can be restored from the browser's history.

use laravel::container::Inject;
use laravel::inertia::{self, Page, props};

use crate::state::ConsoleState;

/// `GET /sign-in`: the sign-in, offered when the console has a provider.
#[laravel::auth::page(login)]
pub(crate) async fn sign_in(state: Inject<ConsoleState>) -> Page {
    inertia::render(
        "Auth/SignIn",
        props! {
            configured => state.sign_in().party().is_some(),
        },
    )
}

/// `GET /signed-out`: the confirmation of a sign-out.
///
/// # Errors
/// Returns a `500` when the route runs without Inertia's middleware.
pub(crate) async fn signed_out() -> laravel::Result<Page> {
    inertia::clear_history()?;
    Ok(inertia::render("Auth/SignedOut", props! {}))
}

/// `GET /session-expired`: the page the session watch sends a reader to
/// when their session ended.
///
/// # Errors
/// Returns a `500` when the route runs without Inertia's middleware.
pub(crate) async fn session_expired() -> laravel::Result<Page> {
    inertia::clear_history()?;
    Ok(inertia::render("Auth/SessionExpired", props! {}))
}
