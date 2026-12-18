// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! What every request shares: the resolved settings, the sign-in and the
//! outbound clients of the terminology server, its sync service and its
//! admin listener.
//!
//! The state is built before the Laravel application is configured, since
//! reading the OpenID Provider's metadata is async, and the application
//! holds it as a service handlers take with `Inject<ConsoleState>`.

use std::sync::Arc;

use ferrohealth_session::cookies::CookieNames;
use ferrohealth_session::routes::SignIn;
use ferrohealth_session::sessions::Sessions;
use ferrohealth_smart::client::outbound::{OutboundClient, OutboundError};
use ferrohealth_smart::config::ServerTls;
use ferrohealth_smart::config::endpoint::EndpointSection;

use crate::auth::ConsolePages;
use crate::config::settings::Settings;

/// The base name of the console's sign-in cookies: the session cookie is
/// `ferroterm_console_session` and the pending sign-in cookie
/// `ferroterm_console_sign_in`, each under the `__Host-` prefix when
/// `Secure`.
pub const COOKIES: &str = "ferroterm_console";

/// Why the console could not start.
#[derive(Debug, thiserror::Error)]
pub enum StartError {
    /// The outbound client of an endpoint table could not be built.
    #[error("the HTTP client of the console could not be built")]
    Client(#[source] Box<OutboundError>),
    /// The OpenID Provider's relying party could not be built, its metadata
    /// unread among the reasons.
    #[error("the sign-in at the OpenID Provider could not be set up")]
    Provider(#[source] Box<ferrohealth_session::config::ConfigError>),
}

/// The outbound clients of the terminology server, its sync service and its
/// admin listener, one per endpoint table.
#[derive(Debug, Clone)]
pub struct Upstreams {
    /// `[ferroterm.server]`.
    pub server: OutboundClient,
    /// `[ferroterm.sync]`, when one is configured.
    pub sync: Option<OutboundClient>,
    /// `[ferroterm.admin]`, when one is configured.
    pub admin: Option<OutboundClient>,
}

impl Upstreams {
    /// The outbound clients of `settings`, which `config check` builds with
    /// nothing else.
    ///
    /// # Errors
    /// Returns [`StartError::Client`] when an endpoint table, its TLS or its
    /// engine is refused.
    pub fn of(settings: &Settings) -> Result<Self, StartError> {
        let build = |endpoint: &EndpointSection, key| {
            OutboundClient::build(endpoint, key, &ServerTls)
                .map_err(|error| StartError::Client(Box::new(error)))
        };
        let ferroterm = &settings.ferroterm;
        Ok(Self {
            server: build(&ferroterm.server_endpoint, "ferroterm.server")?,
            sync: ferroterm
                .sync_endpoint
                .as_ref()
                .map(|endpoint| build(endpoint, "ferroterm.sync"))
                .transpose()?,
            admin: ferroterm
                .admin_endpoint
                .as_ref()
                .map(|endpoint| build(endpoint, "ferroterm.admin"))
                .transpose()?,
        })
    }
}

/// What every request handler shares.
#[derive(Debug, Clone)]
pub struct ConsoleState {
    settings: Arc<Settings>,
    sign_in: SignIn<ConsolePages>,
    upstream: Upstreams,
}

impl ConsoleState {
    /// The state for `settings`, with an empty session store and, when
    /// `[oidc]` is set, the relying party at its provider, whose metadata is
    /// read here for every endpoint `[oidc]` leaves out, accepting the ID
    /// Token algorithms `[jose]` names.
    ///
    /// # Errors
    /// Returns [`StartError::Client`] when an outbound client cannot be
    /// built and [`StartError::Provider`] when the relying party cannot.
    pub async fn new(settings: Settings) -> Result<Self, StartError> {
        let upstream = Upstreams::of(&settings)?;
        let party = match &settings.sign_in.provider {
            Some(provider) => Some(
                provider
                    .relying_party()
                    .await
                    .map_err(|error| StartError::Provider(Box::new(error)))?
                    .with_algorithms(settings.jose.id_token_algorithms()),
            ),
            None => None,
        };
        let sessions = Sessions::new(
            settings.sign_in.store.clone(),
            CookieNames::for_console(COOKIES),
        );
        Ok(Self {
            settings: Arc::new(settings),
            sign_in: SignIn::new(sessions, party, ConsolePages),
            upstream,
        })
    }

    /// The resolved configuration.
    #[must_use]
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// The sign-in: the session store and the relying party.
    #[must_use]
    pub const fn sign_in(&self) -> &SignIn<ConsolePages> {
        &self.sign_in
    }

    /// The outbound clients of the terminology server, the sync service and
    /// the admin listener.
    #[must_use]
    pub const fn upstream(&self) -> &Upstreams {
        &self.upstream
    }
}
