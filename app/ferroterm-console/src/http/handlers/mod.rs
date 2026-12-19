// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The handlers of the console's pages, one module per area.
//!
//! A handler reads what its page shows from the terminology server, through
//! the reader's own [`FhirClient`], and answers an Inertia page whose props
//! are the typed view models of [`crate::view`]. A read that fails becomes
//! that part's failure, never an empty value.

pub(crate) mod auth;
pub(crate) mod code_system_editor;
pub(crate) mod code_systems;
pub(crate) mod concepts;
pub(crate) mod help;
pub(crate) mod hierarchy;
pub(crate) mod history;
pub(crate) mod operations;
pub(crate) mod overview;
pub(crate) mod preferences;
pub(crate) mod value_set_editor;
pub(crate) mod value_sets;

use ferrohealth_session::record::Held;

use crate::fhir::FhirClient;
use crate::state::ConsoleState;
use crate::upstream::Upstream;

/// The FHIR client of the reader whose request holds `held`: their token
/// rides every request, and a visitor's carries none.
#[must_use]
pub(crate) fn client(state: &ConsoleState, held: &Held) -> FhirClient {
    FhirClient::new(state.settings().ferroterm.shown_root())
        .with_upstream(Upstream::of(state, held))
}
