// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The liveness probe, outside the `web` group: it starts no session and sets
//! no cookie, and the global middleware still gives it the security headers.

use laravel::prelude::*;

/// The probe's path, which `ferroterm-console healthcheck` and the image's
/// health check ask.
pub(crate) const UP: &str = "/up";

/// Registers the probe.
pub(crate) fn routes(route: &mut Router) {
    route.get(UP, async || "up");
}
