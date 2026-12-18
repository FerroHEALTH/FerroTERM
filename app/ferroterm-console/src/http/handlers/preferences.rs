// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The reader's choices (`crate::preferences`): the Preferences page, its
//! save, and the language the user menu switches.

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::app::STATUS;
use crate::fhir::version::FhirVersion;
use crate::lang::Locale;
use crate::preferences::{DateFormat, Density, Preferences};

/// The language a reader chose in the user menu.
#[laravel::input]
#[validate(anyone)]
pub(crate) struct LanguageInput {
    /// One of the languages the console ships.
    #[validate(required.message("language"))]
    locale: Locale,
}

/// Everything the Preferences page saves.
#[laravel::input]
#[serde(rename_all = "camelCase")]
#[validate(anyone)]
pub(crate) struct PreferencesInput {
    /// One of the languages the console ships.
    #[validate(required.message("language"))]
    language: Locale,
    /// How dense lists are drawn.
    #[validate(required.message("density"))]
    density: Density,
    /// How dates are written.
    #[validate(required.message("dateFormat"))]
    date_format: DateFormat,
    /// An IANA time zone name, else the browser's own.
    #[validate(max_length(64), regex(r"\A[A-Za-z]+(?:[/_+-][A-Za-z0-9]+)*\z").message("timeZone"))]
    time_zone: Option<String>,
    /// Whether single keys act as shortcuts.
    #[validate(required.message("singleKeyShortcuts"))]
    single_key_shortcuts: bool,
    /// The FHIR version a page reads first.
    #[validate(required.message("fhirVersion"))]
    fhir_version: FhirVersion,
}

/// `GET /preferences`: the reader's choices.
pub(crate) async fn show(request: Request) -> Page {
    let chosen = Preferences::of(&request);
    inertia::render(
        "Preferences",
        props! {
            preferences => chosen,
            fhirVersions => FhirVersion::ALL,
        },
    )
}

/// `PUT /preferences`: keeps the reader's choices and goes back.
///
/// # Errors
///
/// Fails with a `500` when the choices do not encode.
pub(crate) async fn update(Valid(input): Valid<PreferencesInput>) -> laravel::Result<Redirect> {
    let chosen = Preferences {
        language: Some(input.language),
        density: input.density,
        date_format: input.date_format,
        time_zone: input.time_zone,
        single_key_shortcuts: input.single_key_shortcuts,
        fhir_version: input.fhir_version,
    };
    Ok(Redirect::back()
        .with(STATUS, "preferencesSaved")
        .with_cookie(chosen.cookie()?))
}

/// `PUT /language`: keeps the reader's language and goes back.
///
/// # Errors
///
/// Fails validation when the language is not one the console ships, and
/// with a `500` when the choices do not encode.
pub(crate) async fn language(request: Request) -> laravel::Result<Redirect> {
    let input: LanguageInput = request.validate().await?;
    let chosen = Preferences {
        language: Some(input.locale),
        ..Preferences::of(&request)
    };
    Ok(Redirect::back().with_cookie(chosen.cookie()?))
}
