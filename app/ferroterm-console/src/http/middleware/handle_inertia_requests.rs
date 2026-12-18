// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! Inertia's middleware: the props every page shares, history encryption,
//! and the error page.
//!
//! Every page shares the console's own facts, the reader's language and
//! other choices and, for a signed-in reader, their name, what their scopes
//! let them do and what is left of their session, so the shell draws the
//! user menu and watches the session's end. Every page also names the
//! request id its answer carries, which Help's diagnostic copies. No token
//! and no scope string reaches a prop. Each page's history entry is
//! encrypted (Inertia's history encryption), and the sign-out clears it.

use std::future::Future;

use ferrohealth_session::record::Held;
use laravel::inertia::{self, Config, Props, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::auth::{Abilities, Operator};
use crate::config::Site;
use crate::lang::Locale;

/// Inertia's middleware for the console, sharing the `[site]` it was built
/// with.
#[derive(Debug, Clone)]
pub(crate) struct HandleInertiaRequests {
    /// `[site]`, which every page's frame shows.
    pub(crate) site: Site,
}

/// The signed-in reader as every page sees them.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Reader {
    /// The name the ID Token gave, when it gave one.
    pub(crate) name: Option<String>,
    /// What the reader's scopes let a page offer.
    pub(crate) abilities: Abilities,
}

/// What is left of the session as the page was drawn: the seconds before
/// its idle or its absolute lifetime ends, whichever comes first, which
/// `useSessionWatch` of `@ferrohealth/ui` counts down.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SessionReport {
    /// The seconds left.
    pub(crate) seconds_left: u32,
}

impl inertia::Middleware for HandleInertiaRequests {
    fn share(&self, request: &Request) -> impl Future<Output = laravel::Result<Props>> + Send {
        let held = request.extension::<Held>();
        let reader = held.and_then(Operator::of).map(|operator| Reader {
            abilities: operator.abilities(),
            name: operator.name,
        });
        let left = match held {
            Some(Held::SignedIn(session)) => Some(SessionReport {
                seconds_left: session.left().idle.min(session.left().absolute),
            }),
            _ => None,
        };
        std::future::ready(Ok(props! {
            locale => Locale::of(request),
            preferences => crate::preferences::Preferences::of(request),
            product => crate::view::product(),
            site => self.site.clone(),
            status => request
                .session()
                .ok()
                .and_then(|session| session.get::<String>(crate::app::STATUS)),
            reader => reader,
            session => left,
            requestId => request.id(),
        }))
    }

    fn configure(&self, config: Config) -> Config {
        config.encrypt_history(true)
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}
