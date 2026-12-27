// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The console's configuration, read by `ferrohealth-config`.
//!
//! The tree's defaults, the TOML file `FERROTERM_CONSOLE_CONFIG` names and
//! every `FERROTERM_CONSOLE__SECTION__KEY` override, with every secret
//! reachable through a `<key>_file` sibling read at start. What Laravel for
//! Rust owns (the listener, `APP_KEY`, `APP_URL`, the log) is read from its
//! own `APP_*`, `SERVER_*` and `LOG_*` variables.
//!
//! [`Config`] is the tree as written, every default in its struct's
//! `Default` impl; [`Config::load`] reads it and
//! [`Config::resolve`](crate::config::Config::resolve) turns it into the
//! checked [`settings::Settings`] the server runs on. An override names its
//! key by path, `FERROTERM_CONSOLE__FERROTERM__SERVER__URL` for
//! `[ferroterm.server] url`. No
//! specification governs the configuration: our own design.
//!
//! ```toml
//! [site]
//! organisation = "Acme Hospital"
//! profile_url = "https://smart.example.org/profile"
//! time_zone = "Europe/Amsterdam"
//! products = [{ id = "ferropix", url = "https://pix.example.org/" }]
//!
//! [ferroterm]
//! public_url = "https://terminology.example.org/"
//!
//! [ferroterm.server]
//! url = "http://ferroterm:8080/"
//! timeout = "30s"
//!
//! [ferroterm.sync]
//! url = "http://ferroterm-sync:8090/"
//!
//! [ferroterm.admin]
//! url = "http://ferroterm:8081/"
//!
//! [oidc]
//! issuer = "https://idp.example.org/realms/ferroterm"
//! client_id = "ferroterm-console"
//! client_secret_file = "/run/secrets/viewer-client-secret"
//! redirect_uri = "https://console.example.org/auth/callback"
//! post_logout_redirect_uri = "https://console.example.org/signed-out"
//! offline_access = true
//!
//! [session]
//! store = "memory"
//! idle_timeout = "30min"
//! absolute_timeout = "12h"
//! ```
//!
//! The `[oidc]` and `[session]` sections are `ferrohealth-session`'s
//! (`ferrohealth_session::config`): an endpoint `[oidc]` leaves out is read
//! from the provider's metadata when the console starts.

pub mod error;
pub mod settings;

use std::collections::BTreeMap;
use std::path::Path;

use ferrohealth_config::loader::{Loaded, Loader};
use ferrohealth_config::units::Duration;
use ferrohealth_secret::secret_url::SecretUrl;
use ferrohealth_server::client_address::TrustedProxy;
use ferrohealth_session::config::oidc::OidcSection;
use ferrohealth_session::config::session::SessionSection;
use ferrohealth_smart::config::endpoint::EndpointSection;
use ferrohealth_smart::jws::algorithm::Algorithm;
use serde::Deserialize;

use crate::config::error::Error;

/// The environment prefix: `FERROTERM_CONSOLE__FERROTERM__SERVER__URL` sets
/// `[ferroterm.server] url`, and `FERROTERM_CONSOLE_CONFIG` names the file.
pub const PREFIX: &str = "FERROTERM_CONSOLE";

/// The loader of the console's tree, with the product's
/// `[ferroterm.server]` defaults layered under the file key by key, so a
/// table written in part keeps the console's timeout.
///
/// # Errors
/// Returns the loader's error when the prefix is refused, which it never is
/// for [`PREFIX`], or when the defaults do not serialize to a table.
pub fn loader() -> Result<Loader, ferrohealth_config::error::ConfigError> {
    Loader::new(PREFIX)?.defaults("ferroterm.server", &*Ferroterm::default().server)
}

/// The configuration tree as written.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// `[server]`: the proxies in front of the console.
    pub server: Server,
    /// `[site]`: the organisation, the reader's profile and the products
    /// the site runs beside FerroTERM.
    pub site: Site,
    /// `[ferroterm]`: the terminology server the console is a client of.
    pub ferroterm: Ferroterm,
    /// `[session]`: the sign-in sessions.
    pub session: SessionSection,
    /// `[oidc]`: the OpenID Provider operators sign in with; without it the
    /// console offers no sign-in.
    pub oidc: Option<OidcSection>,
    /// `[jose]`: whether the sign-in's ID Token verifies with ML-DSA alone.
    pub jose: Jose,
}

/// `[server]`, what the console knows of the proxy that ends its TLS.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Server {
    /// The proxies whose `X-Forwarded-For` and `X-Forwarded-Proto` headers are
    /// believed, each an address or a CIDR block. Empty, the headers of every
    /// request are ignored. No other forwarded header is read.
    pub trusted_proxies: Vec<TrustedProxy>,
}

/// `[site]`, which every page's frame shows. It holds no secret and no
/// identity, so it reaches the browser as written.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, serde::Serialize)]
#[serde(default, deny_unknown_fields, rename_all = "snake_case")]
pub struct Site {
    /// The organisation's name, under the product in the sidebar.
    pub organisation: String,
    /// The reader's profile page at FerroSMART, the user menu's Profile.
    pub profile_url: Option<String>,
    /// The other FerroHEALTH products the site runs, for the switcher.
    pub products: Vec<Sibling>,
    /// The time zone dates are shown in for a reader who chose none.
    pub time_zone: TimeZoneName,
}

/// An IANA time zone name the bundled time zone database holds, such as
/// `Europe/Amsterdam`; the browser writes dates in it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, serde::Serialize, laravel::prelude::Newtype)]
#[serde(try_from = "String", into = "String")]
pub struct TimeZoneName(String);

impl Default for TimeZoneName {
    fn default() -> Self {
        Self(String::from("UTC"))
    }
}

impl TryFrom<String> for TimeZoneName {
    type Error = UnknownTimeZone;

    fn try_from(name: String) -> Result<Self, Self::Error> {
        match jiff::tz::db().get(&name) {
            Ok(_) => Ok(Self(name)),
            Err(_) => Err(UnknownTimeZone),
        }
    }
}

impl From<TimeZoneName> for String {
    fn from(name: TimeZoneName) -> Self {
        name.0
    }
}

/// A time zone name the IANA time zone database does not hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("not a time zone of the IANA time zone database")]
pub struct UnknownTimeZone;

/// A FerroHEALTH product beside FerroTERM.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Sibling {
    /// Which product it is; the switcher draws its name and mark.
    pub id: Product,
    /// Its console's address.
    pub url: String,
}

/// The FerroHEALTH products a site may run beside FerroTERM, by the id
/// `@ferrohealth/ui`'s `familyProducts` names each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Product {
    /// `ferrobridge`.
    Ferrobridge,
    /// `ferroehr`.
    Ferroehr,
    /// `ferrofed`.
    Ferrofed,
    /// `ferropix`.
    Ferropix,
    /// `ferrosmart`.
    Ferrosmart,
    /// `ferrotask`.
    Ferrotask,
}

/// `[jose]`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Jose {
    /// Whether the console accepts an ID Token signed with ML-DSA alone
    /// (RFC 9964 §5): ML-DSA-44, ML-DSA-65 or ML-DSA-87. Off, it accepts
    /// those beside the classical algorithms.
    pub post_quantum_only: bool,
}

impl Jose {
    /// The algorithms an ID Token of the sign-in may be signed with: the
    /// three ML-DSA parameter sets under `post_quantum_only`, else every
    /// asymmetric algorithm `ferrohealth-smart` verifies, ML-DSA among them.
    #[must_use]
    pub fn id_token_algorithms(&self) -> Vec<Algorithm> {
        Algorithm::all()
            .iter()
            .copied()
            .filter(|algorithm| !self.post_quantum_only || algorithm.is_ml_dsa())
            .collect()
    }
}

impl Config {
    /// Reads the configuration of the running process: the file `path`
    /// names, or the one `FERROTERM_CONSOLE_CONFIG` names, the environment
    /// and the `--set` pairs `sets`.
    ///
    /// # Errors
    /// Returns [`Error::Load`] when the file cannot be read, a key or
    /// variable is unknown, or a value does not read as its key.
    pub fn load(path: Option<&Path>, sets: &[(String, String)]) -> Result<Loaded<Self>, Error> {
        Ok(loader()?.load_with(path, sets)?)
    }

    /// Reads `text` as TOML and applies `environment` over it.
    ///
    /// Reading the sources and reading the process environment are separate
    /// so a test can state both: setting an environment variable is `unsafe`
    /// in edition 2024 and this workspace forbids `unsafe`.
    ///
    /// # Errors
    /// Returns [`Error::Load`] for TOML that does not read as this tree and
    /// for an override that names no key.
    pub fn from_sources(
        text: Option<&str>,
        environment: &BTreeMap<String, String>,
    ) -> Result<Self, Error> {
        let loaded: Loaded<Self> = loader()?.load_sources(text, None, environment)?;
        Ok(loaded.into_parts().0)
    }
}

/// `[ferroterm]`: the terminology server, its sync service and its admin
/// listener, each an outbound endpoint table the console calls with the
/// signed-in reader's credential.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Ferroterm {
    /// The root the server's readers reach it at, which the console shows
    /// beside every request it makes; `[ferroterm.server] url` when unset.
    pub public_url: Option<String>,
    /// `[ferroterm.server]`: the root of the terminology server's HTTP
    /// surface, under which it serves its FHIR roots (`/r4`, `/r4b`, `/r5`,
    /// `/r6`) and `/health`, with the timeout, retry and TLS of each call.
    pub server: Box<EndpointSection>,
    /// `[ferroterm.sync]`: the root of the sync service's admin listener,
    /// whose runs and releases the Releases and Sync runs pages show and
    /// whose import, stop, Run now and Activate they post; none when unset. The reader's token must carry the
    /// listener's product scope (`__ferroterm.sync` by default).
    pub sync: Option<Box<EndpointSection>>,
    /// `[ferroterm.admin]`: the root of the terminology server's admin
    /// listener, whose `POST /reload` the Server screen offers as Reload the
    /// served set; none when unset. The reader's token must carry
    /// `__ferroterm.admin`.
    pub admin: Option<Box<EndpointSection>>,
}

impl Default for Ferroterm {
    fn default() -> Self {
        Self {
            public_url: None,
            server: Box::new(EndpointSection {
                url: SecretUrl::new("http://127.0.0.1:8080/"),
                timeout: Duration::from_secs(30),
                ..EndpointSection::default()
            }),
            sync: None,
            admin: None,
        }
    }
}
