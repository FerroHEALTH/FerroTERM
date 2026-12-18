// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The reader's display choices, kept in this browser.
//!
//! The console holds no store of its own, so the choices live in one
//! cookie that Laravel encrypts and signs on the `web` routes. They outlive
//! a sign-out, as a browser's settings do, and hold nothing about a patient
//! or a token. The theme stays with `@ferrohealth/ui`'s `ThemeProvider`,
//! which keeps it in the browser's local storage so the root view draws the
//! first paint in it. No specification governs this: our own design.

use laravel::cookie::Cookie;
use laravel::prelude::*;
use serde::{Deserialize, Serialize};

use crate::config::TimeZoneName;
use crate::fhir::version::FhirVersion;
use crate::lang::Locale;

/// The cookie the choices live in.
pub(crate) const COOKIE: &str = "ferroterm_preferences";

/// How dense lists are drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Density {
    /// Room around each row.
    #[default]
    Comfortable,
    /// More rows on a screen.
    Compact,
}

/// How a date is written.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "lowercase")]
pub(crate) enum DateFormat {
    /// The month as a word, `18 Dec 2026`.
    #[default]
    Medium,
    /// ISO 8601, `2026-12-18`.
    Iso,
    /// Digits in the language's order, `18-12-2026`.
    Short,
}

/// The reader's choices, each with its default.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub(crate) struct Preferences {
    /// The language the reader chose, else their browser's.
    pub(crate) language: Option<Locale>,
    /// How dense lists are drawn.
    pub(crate) density: Density,
    /// How dates are written.
    pub(crate) date_format: DateFormat,
    /// The time zone dates are shown in, else the site's.
    pub(crate) time_zone: Option<TimeZoneName>,
    /// Whether a single key, `?` or `G` then a letter, acts as a shortcut.
    pub(crate) single_key_shortcuts: bool,
    /// The FHIR version a page reads first.
    pub(crate) fhir_version: FhirVersion,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            language: None,
            density: Density::Comfortable,
            date_format: DateFormat::Medium,
            time_zone: None,
            single_key_shortcuts: true,
            fhir_version: FhirVersion::R4B,
        }
    }
}

impl Preferences {
    /// The choices `request` carries, or the defaults.
    #[must_use]
    pub(crate) fn of(request: &Request) -> Self {
        // An unreadable cookie keeps no choice: the browser may hold one
        // this build cannot read, or one that was altered.
        request
            .cookie(COOKIE)
            .and_then(|value| serde_json::from_str(&value).ok())
            .unwrap_or_default()
    }

    /// The cookie that keeps these choices, for 400 days.
    ///
    /// # Errors
    ///
    /// Fails when the choices do not encode, which a plain record of enums
    /// and strings never does.
    pub(crate) fn cookie(&self) -> Result<Cookie, serde_json::Error> {
        Ok(Cookie::new(COOKIE, serde_json::to_string(self)?).forever())
    }
}

#[cfg(test)]
mod tests {
    use super::{DateFormat, Density, Preferences};
    use crate::config::TimeZoneName;
    use crate::fhir::version::FhirVersion;

    #[test]
    fn the_choices_read_back_as_they_were_written() {
        let chosen = Preferences {
            language: Some(crate::lang::Locale::Nl),
            density: Density::Compact,
            date_format: DateFormat::Iso,
            time_zone: Some(
                TimeZoneName::try_from(String::from("Europe/Amsterdam")).expect("a zone"),
            ),
            single_key_shortcuts: false,
            fhir_version: FhirVersion::R5,
        };
        let written = serde_json::to_string(&chosen).expect("encodes");
        assert_eq!(
            chosen,
            serde_json::from_str::<Preferences>(&written).expect("decodes"),
            "a cookie reads back as the choices it kept"
        );
    }

    #[test]
    fn a_cookie_with_an_unknown_field_is_refused() {
        assert!(
            serde_json::from_str::<Preferences>(r#"{"colour":"red"}"#).is_err(),
            "a field the console does not know is no choice of the reader's"
        );
    }
}
