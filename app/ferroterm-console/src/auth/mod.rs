// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! Who is signed in, what their token lets them do, and the pages the
//! sign-in lands on.
//!
//! `ferrohealth-session`'s layer puts the request's [`Held`] in its
//! extensions; [`ConsoleSession`] is the Laravel request guard that reads it,
//! so `Authenticate::via::<ConsoleSession>()` protects a route and a handler
//! takes `Authenticated<Operator>`. The operator's tokens stay in the
//! session store: an [`Operator`] holds only the name and the granted
//! scopes. No specification governs this: our own design.

pub(crate) mod scopes;

use std::future::Future;

use axum::response::Response;
use ferrohealth_session::record::Held;
use ferrohealth_session::routes::{Pages, Stopped};
use http::request::Parts;
use laravel::auth::{Authenticatable, RequestGuard};
use laravel::container::singleton;
use laravel::hash::PasswordHash;
use laravel::http::IntoResponse as _;
use laravel::inertia::{self, props};
use laravel::prelude::*;
use serde::{Deserialize, Serialize};

use crate::auth::scopes::Letter;
use crate::lang::Locale;

/// The page a stopped sign-in and the sign-in itself are drawn on.
pub const SIGN_IN_PAGE: &str = "/sign-in";

/// The page a sign-out lands on when the provider offers no end-session
/// endpoint.
pub const SIGNED_OUT_PAGE: &str = "/signed-out";

/// The operator a session holds: the name the ID Token gave and the scopes
/// the access token was granted. Never a credential.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Operator {
    /// The operator's display name, when the ID Token carried one.
    pub name: Option<String>,
    /// The scopes the access token was granted.
    pub scopes: Vec<String>,
}

impl Operator {
    /// The operator `held` names, `None` for a visitor and a session whose
    /// token expired or ended.
    #[must_use]
    pub fn of(held: &Held) -> Option<Self> {
        match held {
            Held::SignedIn(session) => Some(Self {
                name: session.operator().map(str::to_owned),
                scopes: session.scopes().to_vec(),
            }),
            Held::TokenExpired | Held::Ended | Held::Absent => None,
        }
    }

    /// What the operator's scopes let them do on this console.
    #[must_use]
    pub fn abilities(&self) -> Abilities {
        let edits = |resource_type: &str| {
            scopes::can_any(&self.scopes, resource_type, Letter::Create)
                || scopes::can_any(&self.scopes, resource_type, Letter::Update)
        };
        let deletes =
            |resource_type: &str| scopes::can_any(&self.scopes, resource_type, Letter::Delete);
        Abilities {
            edit_code_systems: edits("CodeSystem"),
            edit_value_sets: edits("ValueSet"),
            edit_concept_maps: edits("ConceptMap"),
            delete_value_sets: deletes("ValueSet"),
            sync: self.scopes.iter().any(|scope| scope == scopes::SYNC),
            admin: self.scopes.iter().any(|scope| scope == scopes::ADMIN),
        }
    }
}

impl Authenticatable for Operator {
    type Id = Option<String>;

    fn auth_id(&self) -> Self::Id {
        self.name.clone()
    }

    fn auth_password(&self) -> Option<&PasswordHash> {
        None
    }

    fn remember_token(&self) -> Option<&str> {
        None
    }
}

/// What a page may offer the reader, from the scopes their token was granted.
/// The terminology server checks the token on every write as well.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one switch per control a page draws or leaves out"
)]
pub struct Abilities {
    /// Create or update a `CodeSystem`.
    pub edit_code_systems: bool,
    /// Create or update a `ValueSet`.
    pub edit_value_sets: bool,
    /// Create or update a `ConceptMap`.
    pub edit_concept_maps: bool,
    /// Delete a `ValueSet`.
    pub delete_value_sets: bool,
    /// Start a sync run and activate a staged release.
    pub sync: bool,
    /// Reload the served set on the admin listener.
    pub admin: bool,
}

/// The request guard over `ferrohealth-session`'s layer: the request's
/// operator, when its session is signed in.
#[singleton]
#[derive(Debug, Default)]
pub struct ConsoleSession;

impl RequestGuard for ConsoleSession {
    type User = Operator;

    fn user(
        &self,
        request: &mut Request,
    ) -> impl Future<Output = laravel::Result<Option<Operator>>> + Send {
        std::future::ready(Ok(request.extension::<Held>().and_then(Operator::of)))
    }
}

/// The console's sign-in pages: a stopped sign-in is the Inertia page
/// `Auth/Stopped`, whose props say why and whether to try again.
#[derive(Debug, Clone, Copy, Default)]
pub struct ConsolePages;

impl Pages for ConsolePages {
    fn stopped(&self, _parts: Parts, why: Stopped) -> impl Future<Output = Response> + Send {
        let page = inertia::render(
            "Auth/Stopped",
            props! { code => why.code(), retry => why.retry() },
        )
        .with_status(why.status());
        std::future::ready(page.into_response().into_http())
    }

    fn sign_in_page(&self) -> &'static str {
        SIGN_IN_PAGE
    }

    fn signed_out(&self) -> &'static str {
        SIGNED_OUT_PAGE
    }

    fn home(&self) -> &'static str {
        "/"
    }

    fn session_gone(&self, parts: &Parts) -> String {
        let locale = parts
            .headers
            .get(http::header::ACCEPT_LANGUAGE)
            .and_then(|value| value.to_str().ok())
            .and_then(Locale::from_accept_language);
        String::from(match locale {
            Some(Locale::Nl) => "De sessie is beëindigd; meld je opnieuw aan.",
            Some(Locale::En) | None => "The session has ended; sign in again.",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Abilities, Operator};

    fn operator(scopes: &[&str]) -> Operator {
        Operator {
            name: Some(String::from("Synthetic Reader")),
            scopes: scopes.iter().map(|scope| (*scope).to_owned()).collect(),
        }
    }

    #[test]
    fn the_abilities_follow_the_scopes_the_token_grants_and_no_other() {
        assert_eq!(
            operator(&[
                "user/CodeSystem.cud",
                "user/ValueSet.cud",
                "user/ConceptMap.cud",
                "__ferroterm.sync",
            ])
            .abilities(),
            Abilities {
                edit_code_systems: true,
                edit_value_sets: true,
                edit_concept_maps: true,
                delete_value_sets: true,
                sync: true,
                admin: false,
            }
        );
        assert_eq!(
            operator(&["openid", "system/ValueSet.u"]).abilities(),
            Abilities {
                edit_value_sets: true,
                ..Abilities::default()
            }
        );
        assert_eq!(
            operator(&["openid", "user/CodeSystem.rs"]).abilities(),
            Abilities::default(),
            "a read scope opens no editor"
        );
    }
}
