// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The `web` routes: the sign-in `ferrohealth-session` serves, and the
//! console's pages.
//!
//! Reading is open, as the terminology server's read surface asks for no
//! token: a visitor reads every page, and the sign-in is for editing. A
//! route that writes sits behind `Authenticate::via::<ConsoleSession>()`.

use ferrohealth_session::paths::{CALLBACK, LAUNCH, LOGIN, LOGOUT, SESSION};
use ferrohealth_session::routes::{callback, launch, login, logout, watch};
use http::Method;
use laravel::prelude::*;

use crate::auth::ConsoleSession;
use crate::auth::{ConsolePages, SIGN_IN_PAGE, SIGNED_OUT_PAGE};
use crate::http::handlers::{
    audit, auth, code_system_editor, code_systems, concept_map_editor, concept_maps, concepts,
    help, hierarchy, history, operations, overview, preferences, releases, server, settings,
    sync_runs, usage, value_set_editor, value_sets,
};
use laravel::auth::Authenticate;
use laravel::http::middleware::{LimitUploads, Timeout};

/// Registers every `web` route.
pub(crate) fn routes(route: &mut Router) {
    route.get(LOGIN, login::<ConsolePages>);
    route.get(LAUNCH, launch::<ConsolePages>);
    route.get(CALLBACK, callback::<ConsolePages>);
    route.post(LOGOUT, logout::<ConsolePages>);
    route.on(&[Method::GET, Method::POST], SESSION, watch::<ConsolePages>);
    route.get(SIGN_IN_PAGE, auth::sign_in);
    route.get(SIGNED_OUT_PAGE, auth::signed_out);
    route.get("/session-expired", auth::session_expired);
    route.put("/language", preferences::language);
    route.get("/preferences", preferences::show);
    route.put("/preferences", preferences::update);
    route.get("/help", help::show);

    route.get("/", overview::show);
    route.get("/code-systems", code_systems::index);
    route.get("/code-system", code_systems::show);
    route.get("/concepts", concepts::index);
    route.get("/hierarchy", hierarchy::show);
    route.get("/value-sets", value_sets::index);
    route.get("/value-set", value_sets::show);
    route.get("/concept-maps", concept_maps::index);
    route.get("/concept-map", concept_maps::show);
    route.get("/history", history::index);
    route.get("/history/resource", history::show);
    route.get("/operations", operations::index);
    route.get("/translate", operations::translate);
    route.get("/records", operations::records);
    route.get("/releases", releases::index);
    route.get("/release", releases::show);
    route.get("/sync-runs", sync_runs::index);
    route.get("/sync-run", sync_runs::show);
    route.get("/sync-run/log", sync_runs::log);
    route.get("/sync-run/record", sync_runs::record);
    route.get("/server", server::show);
    route.get("/settings", settings::show);
    route.get("/usage", usage::index);
    route.get("/usage/client", usage::show);
    route.get("/audit", audit::index);
    route.get("/audit/event", audit::show);
    route.get("/audit/event/record", audit::record);
    route
        .middleware(Authenticate::via::<ConsoleSession>())
        .group(|route| {
            route.get("/code-system/new", code_system_editor::create);
            route.get("/code-system/edit", code_system_editor::edit);
            route.post("/code-system", code_system_editor::store);
            route.put("/code-system", code_system_editor::update);
            route.get("/value-set/new", value_set_editor::create);
            route.get("/value-set/edit", value_set_editor::edit);
            route.post("/value-set", value_set_editor::store);
            route.put("/value-set", value_set_editor::update);
            route.post("/value-set/preview", value_set_editor::preview);
            route.delete("/value-set", value_sets::destroy);
            route.get("/concept-map/new", concept_map_editor::create);
            route.get("/concept-map/edit", concept_map_editor::edit);
            route.post("/concept-map", concept_map_editor::store);
            route.put("/concept-map", concept_map_editor::update);
            route.delete("/concept-map", concept_maps::destroy);
            route.post("/history/restore", history::store);
            // NOTE: the sync service holds an import, a run and a stop until they
            // answer, and an archive runs to gigabytes, so these routes wait longer.
            route
                .post("/releases", releases::store)
                .middleware(LimitUploads::bytes(releases::UPLOAD_LIMIT))
                .middleware(Timeout::after(1.hours()));
            route
                .post("/release/stop", releases::stop)
                .middleware(Timeout::after(1.hours()));
            route
                .post("/sync-runs", sync_runs::store)
                .middleware(Timeout::after(1.hours()));
            route
                .post("/activation", sync_runs::activate)
                .middleware(Timeout::after(1.hours()));
            route.post("/sync-run/cancel", sync_runs::cancel);
            route
                .post("/server/reload", server::reload)
                .middleware(Timeout::after(1.hours()));
            route.put("/settings", settings::update);
        });

    route.fallback(async || laravel::abort(404));
}
