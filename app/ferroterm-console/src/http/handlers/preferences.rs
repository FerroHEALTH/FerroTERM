// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The reader's language, kept in the console's own session.

use laravel::prelude::*;

use crate::lang::{Locale, SESSION_KEY};

/// The language a reader chose.
#[laravel::input]
#[validate(anyone)]
pub(crate) struct LanguageInput {
    /// One of the languages the console ships.
    #[validate(required.message("language"))]
    locale: Locale,
}

/// `PUT /language`: keeps the reader's language and goes back.
pub(crate) async fn language(session: Session, Valid(input): Valid<LanguageInput>) -> Redirect {
    session.put(SESSION_KEY, input.locale);
    Redirect::back()
}
