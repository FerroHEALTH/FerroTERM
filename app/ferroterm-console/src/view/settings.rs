// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! What the Settings page shows of the console's own sign-in: each value
//! with where it came from, and no secret.
//!
//! The values are the configuration the console started with, so the page
//! reads them and changes none. No specification governs this page: our own
//! design.

use ferrohealth_config::provenance::Source;
use serde::{Serialize, Serializer};
use url::Url;

use crate::config::settings::Settings;

/// Where a value came from, written as the sync service writes an origin
/// (`default`, `file`, `environment` or `set`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Sourced(Source);

impl Serialize for Sourced {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(&self.0)
    }
}

/// One value of the sign-in and where it came from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct Fact {
    /// The dotted configuration key.
    pub(crate) key: &'static str,
    /// The value as the page writes it.
    pub(crate) value: String,
    /// Where it came from.
    pub(crate) source: Sourced,
}

/// The console's sign-in as the Settings page shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SignIn {
    /// The values, in the order the page draws them; empty when the
    /// console offers no sign-in.
    pub(crate) facts: Vec<Fact>,
    /// Where the client's secret or private key came from, when it has one;
    /// the value itself is never read here.
    pub(crate) secret: Option<Sourced>,
}

impl SignIn {
    /// The sign-in of `settings`.
    pub(crate) fn of(settings: &Settings) -> Self {
        let source = |key: &str| Sourced(settings.source_of(key));
        let session = &settings.session;
        let timeouts = [
            Fact {
                key: "session.idle_timeout",
                value: session.idle_timeout.to_string(),
                source: source("session.idle_timeout"),
            },
            Fact {
                key: "session.absolute_timeout",
                value: session.absolute_timeout.to_string(),
                source: source("session.absolute_timeout"),
            },
        ];
        let Some(oidc) = &settings.oidc else {
            return Self {
                facts: Vec::new(),
                secret: None,
            };
        };
        let mut facts = vec![
            Fact {
                key: "oidc.issuer",
                value: shown(oidc.issuer.expose()),
                source: source("oidc.issuer"),
            },
            Fact {
                key: "oidc.client_id",
                value: oidc.client_id.clone(),
                source: source("oidc.client_id"),
            },
        ];
        facts.push(Fact {
            key: "oidc.scopes",
            value: oidc.scopes.join(" "),
            source: source("oidc.scopes"),
        });
        facts.extend(timeouts);
        let secret = if oidc.private_key.is_some() || oidc.private_key_file.is_some() {
            Some(source("oidc.private_key"))
        } else if oidc.client_secret.is_some() || oidc.client_secret_file.is_some() {
            Some(source("oidc.client_secret"))
        } else {
            None
        };
        Self { facts, secret }
    }
}

/// `url` without the user information, query and fragment that could carry
/// a credential.
fn shown(url: &str) -> String {
    let Ok(mut parsed) = Url::parse(url) else {
        return String::new();
    };
    // NOTE: RFC 3986 §3.2.1: user information may hold a password, and a query
    // may carry a key, so neither is drawn.
    parsed.set_query(None);
    parsed.set_fragment(None);
    if parsed.set_username("").is_err() || parsed.set_password(None).is_err() {
        return String::new();
    }
    let root = parsed.path() == "/";
    let mut drawn: String = parsed.into();
    // NOTE: OpenID Connect Discovery 1.0 §4.3: an issuer is compared as written, so
    // the root slash the parser adds is not drawn.
    let written = url.split(['?', '#']).next().unwrap_or(url);
    if root && !written.ends_with('/') {
        drawn.pop();
    }
    drawn
}

#[cfg(test)]
mod tests {
    use super::shown;

    #[test]
    fn an_issuer_is_drawn_without_its_user_information_or_query() {
        assert_eq!(
            "https://id.example.org/realms/term",
            shown("https://someone:hidden@id.example.org/realms/term?key=hidden#part")
        );
    }

    #[test]
    fn an_issuer_is_drawn_as_written_without_a_root_slash_it_lacks() {
        assert_eq!("https://id.example.org", shown("https://id.example.org"));
        assert_eq!("https://id.example.org/", shown("https://id.example.org/"));
    }

    #[test]
    fn an_issuer_that_is_no_url_is_drawn_empty() {
        assert_eq!("", shown("not a url"));
    }
}
