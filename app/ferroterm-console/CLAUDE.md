<!-- SPDX-FileCopyrightText: Cadasto B.V. -->
<!-- SPDX-License-Identifier: BUSL-1.1 -->

# CLAUDE.md (`app/ferroterm-console`)

The FerroTERM Console: a Laravel for Rust app with Inertia and React, drawn
with FerroUI's `@ferrohealth/ui`, a backend-for-frontend in front of the
terminology server. Its own binary and image (`ferroterm-console`,
`docker/console/Dockerfile`). The design is `docs/console.md`; this console's
rules are **`.claude/rules/console-ui.md`**, which loads whenever a file in
this directory is read. Nothing below repeats either.

Four properties decide most questions in this crate:

- **The crate depends on no workspace crate.** Every request goes through
  `crate::fhir` as one `fhir::exchange::Exchange`, sent server to server by
  `crate::upstream`. `scripts/checks/console-boundary.sh` walks the resolved
  closure and fails on an edge into the engine.
- **A page is a handler, a typed view model and a React page.** The handler
  under `src/http/handlers/` reads the server, `src/view.rs` holds the props
  it answers, and `resources/js/pages/` draws them. The server sends data and
  stable codes; every word is a message of `resources/js/lang/`.
- **No code system is a special case.** Every page renders from
  `TerminologyCapabilities` and the operations. The test
  `neutrality::no_page_names_a_code_system` refuses a canonical written into
  a page, a handler or the editors' logic.
- **No token reaches the browser.** The sign-in is `ferrohealth-session`'s;
  `auth::ConsoleSession` is the guard over its record, and the shared props
  carry the reader's name and abilities alone.

## Layout

| Path | What it is |
|---|---|
| `src/lib.rs`, `src/main.rs`, `src/command.rs` | the library, the binary and its subcommands |
| `src/app.rs`, `src/testing.rs` | the application (middleware, routes, error pages) and its test configuration |
| `src/state.rs`, `src/config/` | what every request shares, and the console's configuration |
| `src/routes/`, `src/http/` | the routes, the middleware (security headers, Inertia's shared props) and the handlers |
| `src/auth/`, `src/lang.rs` | who is signed in and what they may change; the reader's language |
| `src/view.rs`, `src/said.rs` | the view models the pages read, and the stable codes of what the server said |
| `src/upstream.rs`, `src/fhir/` | the client of the FHIR server, the requests and the minimum the pages read of each answer |
| `src/authoring/` | the editors' models, plain values with unit tests |
| `resources/` | the root view, the stylesheet and theme, and the React pages, layouts and messages |
| `tests/it/`, `tests/e2e/`, `tests/site/` | the Rust tests over Laravel's test client; the Playwright screens CI runs; the screens of the family's website |

## Gates

`cargo fmt`, `cargo clippy -p ferroterm-console --all-targets`, `cargo
nextest run -p ferroterm-console`, and in this directory `npm run check`,
`npm run types:check` and `npm test`. The Playwright screens run in CI's
`console` job only, never on a shared machine.
