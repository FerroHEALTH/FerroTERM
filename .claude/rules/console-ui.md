---
paths: ["app/ferroterm-console/**"]
---

<!-- SPDX-FileCopyrightText: Cadasto B.V. -->
<!-- SPDX-License-Identifier: BUSL-1.1 -->

# The FerroTERM Console's own rules (`app/ferroterm-console`)

The console is a Laravel for Rust app (`laravel-rust`, the app's library is
named `app`) whose pages are React components that Inertia hands their
props, drawn with `@ferrohealth/ui`, the family's React library on shadcn
(FerroHEALTH/FerroUI). `docs/console.md` is the design; the pins are in the
Console toolchain table of `docs/VERSIONS.md`. No specification governs the
rendering stack: the owner's decision of 2026-12-18 for every FerroHEALTH
console. The design of record is the approved canvas of 48 FerroTERM
screens.

## 1. The library leads the UI

- **The shell, the common pages and every generic block are
  `@ferrohealth/ui`'s**: `AppShell` (sidebar, top bar, the command palette,
  the shortcut legend, the account menu), the sign-in, signed-out and
  expired pages, Forbidden, Not found and Unavailable, Preferences, Help,
  the audit trail, the settings sections, `DataTable`, `PageHeader`,
  `StatCards`, `EmptyState`, `ErrorState` and the rest of FerroUI's
  `docs/api.md`, read at the tag of the pinned version. The console writes
  its own pages and the parts only FerroTERM has (the concept hierarchy,
  the value set composer, the concept map graph on FerroUI's React Flow
  layer), composed from the library's primitives.
- **A gap is an issue on FerroHEALTH/FerroUI**, named on the FerroTERM
  issue that waits on it: never a local copy, a wrapper, a stylesheet
  override or a second component. Until the release lands, the page uses
  what exists.
- **`@ferrohealth/ui` is pinned exactly** in `package.json` at the version
  of `docs/VERSIONS.md`; `package-lock.json` is committed and CI installs
  with `npm ci`. A `file:` or git dependency is never committed.

## 2. The shape

- **A FHIR client and nothing else.** Every request is an ordinary request
  to the server's public FHIR API, built in `crate::fhir` and sent from the
  console's server (`crate::upstream::Upstream`). The console depends on no
  workspace crate; `scripts/checks/console-boundary.sh` walks the resolved
  closure and fails on an edge into the engine. The FHIR model is
  `fhir-types` from crates.io, at the release that served each answer. A
  page that needs what the server does not serve gets a server issue first,
  and never draws data the server did not send.
- **A route is a handler that renders an Inertia page**
  (`src/routes/web.rs`, `src/http/handlers/`): it reads what the page
  needs, then renders the page component under `resources/js/pages/` with
  typed props from `crate::view`, never a `serde_json::Value`. A part a
  page reads that failed is `view::Part::Failed` with its `Failure`, which
  the page draws as the library's error state beside the parts that read.
- **No code system is a special case.** Every page renders from
  `TerminologyCapabilities` and the operations;
  `neutrality::no_page_names_a_code_system` refuses a canonical written
  into a page, a handler or the editors' logic.
- **Every word is a message** of `resources/js/lang/<locale>.ts`, English
  and Dutch, typed by the English catalog; the library's own words come
  from its `I18nProvider`. The server sends data and stable codes (a
  sign-in stop's code, a failure's kind), never prose. The locale is a
  session value set by `PUT /language`.
- **Pages render in the browser.** The image carries no Node runtime: the
  release ships the Vite bundle under `public/build/` and the root view
  `resources/views/app.html` beside the binary.
- **A form is an Inertia form** that posts to the console and is answered
  with a `303` back to its page, the outcome as a flash notice and a
  refusal as validation errors.
- **Reading is open.** A visitor reads every page, as the server's read
  surface asks for no token; the sign-in is for editing, and a console with
  no `[oidc]` offers none. What a reader may change is
  `auth::Abilities`, from the granted scopes.

## 3. Privacy guarantees, each held by a test

- **No token in any answer**: the access token, the refresh token, a code
  and a verifier stay in `ferrohealth-session`'s server-side session; the
  shared props carry the reader's name and abilities alone
  (`tests/it/sessions.rs`, `tests/it/sign_in.rs`).
- **`Cache-Control: no-store`, `Referrer-Policy: no-referrer`, `nosniff`,
  `DENY` framing and a nonce-based Content-Security-Policy on every
  answer** (the global `security_headers` middleware,
  `tests/it/service.rs`), and Inertia history encryption on every page,
  cleared on the signed-out and session-expired pages.
- **No identifier in a path**: a resource is named in the query string,
  never in a path a span or a log records.
- **No clinical value, token or password in a log line, a `Debug`
  rendering or an error**: a refusal from the server is logged by its
  status and kind only.

## 4. Tests and screens

- **Rust:** `cargo nextest run -p ferroterm-console` drives the app
  in-process (`app::testing`, `laravel::testing`) against a `wiremock`
  OpenID Provider and FerroTERM server: the sign-in, the guards, the
  privacy guarantees and each page's props, refusals included.
- **Browser:** the CI job `console` runs `npm run check`, the type check,
  `npm test`, the build and `npm audit`, then Playwright (`tests/e2e/`)
  against the console over a FerroTERM server that loads
  `e2e/fixtures/codesystems`. Each page is captured on a desktop and a
  phone and checked with axe at WCAG 2.2 AA; the `console-screens`
  artifact holds the captures.
- **Every page is checked on its CI screenshots against the approved
  canvas** before its pull request merges, and improved where it differs.
- Locally: `npm ci`, `npm run check`, `npm run types:check`, `npm test` and
  `npm run build` in `app/ferroterm-console`. The browser run is CI's,
  never a shared machine's.
