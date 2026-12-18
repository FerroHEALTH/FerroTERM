// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The reader's language: one of the catalogs the frontend ships
//! (`resources/js/lang/`), kept in the console's own session.
//!
//! The server writes no prose, so the language decides only which catalog
//! the browser words a page with and the `lang` of the document. A reader
//! who chose none gets the first language of their `Accept-Language` the
//! console ships, else English. No specification governs this: our own
//! design.

use laravel::prelude::*;
use serde::{Deserialize, Serialize};

/// The session key the reader's language is kept under.
pub(crate) const SESSION_KEY: &str = "locale";

/// A language the console ships a catalog for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Locale {
    /// English.
    #[default]
    En,
    /// Dutch.
    Nl,
}

impl Locale {
    /// Every language the console ships, in the order the menu lists them.
    pub(crate) const ALL: [Self; 2] = [Self::En, Self::Nl];

    /// The BCP 47 tag of the language.
    #[must_use]
    pub(crate) const fn tag(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Nl => "nl",
        }
    }

    /// The language `tag` names, when the console ships it; a region
    /// subtag is ignored.
    #[must_use]
    pub(crate) fn parse(tag: &str) -> Option<Self> {
        let primary = tag.split(['-', '_']).next().unwrap_or_default().trim();
        Self::ALL
            .into_iter()
            .find(|locale| locale.tag().eq_ignore_ascii_case(primary))
    }

    /// The language of `request`: the reader's choice, else their
    /// `Accept-Language`, else English.
    #[must_use]
    pub(crate) fn of(request: &Request) -> Self {
        let chosen = request
            .session()
            .ok()
            .and_then(|session| session.get::<Self>(SESSION_KEY));
        chosen
            .or_else(|| {
                request
                    .header("accept-language")
                    .and_then(Self::from_accept_language)
            })
            .unwrap_or_default()
    }

    /// The first language of an `Accept-Language` value the console ships,
    /// in the order the reader listed them (RFC 9110 §12.5.4).
    #[must_use]
    pub(crate) fn from_accept_language(value: &str) -> Option<Self> {
        value
            .split(',')
            .filter_map(|range| range.split(';').next())
            .find_map(Self::parse)
    }
}

#[cfg(test)]
mod tests {
    use super::Locale;

    #[test]
    fn the_first_shipped_language_of_the_header_wins() {
        assert_eq!(
            Locale::from_accept_language("de-DE, nl;q=0.8, en;q=0.5"),
            Some(Locale::Nl)
        );
        assert_eq!(Locale::from_accept_language("fr, de"), None);
        assert_eq!(Locale::parse("en-GB"), Some(Locale::En));
    }
}
