<!-- SPDX-FileCopyrightText: Cadasto B.V. -->
<!-- SPDX-License-Identifier: BUSL-1.1 -->

# The FerroTERM Console

No FHIR or SNOMED CT specification governs a terminology server's user
interface: this is our own design. What the console *reads* is spec-bound, and
every citation below points at the FHIR specification, OpenID Connect, or a
pinned package's own documentation.

FerroTERM answers the FHIR terminology API and nothing else. Someone who has
just started it cannot see what it loaded, browse a hierarchy, or try an
expansion without writing a request by hand. The console closes that gap: an
overview of what the server serves, listings and detail pages for its code
systems, value sets and concept maps, a runner for each terminology operation,
and editors for the resources a deployment writes.

## 1. The shape

**The console is its own binary and its own image, a backend-for-frontend in
front of the server.** `ferroterm-console` is a Laravel for Rust app: its
handlers read the terminology server, build typed view models, and answer an
Inertia page that React draws in the browser with FerroUI's `@ferrohealth/ui`.
It reaches the terminology server over the server's public FHIR API, server to
server, and the terminology server serves no user interface of its own.

The console is one of the FerroHEALTH consoles that share one component
library, `@ferrohealth/ui`, one shell and one operator experience:

- **One family.** The consoles draw the same shell, navigation, tables, forms
  and empty, loading and error states from `@ferrohealth/ui`; FerroTERM keeps
  its teal brand through the library's `ferroterm` theme
  (`@ferrohealth/ui/themes/ferroterm.css`). A page draws with the library's
  components; what the library lacks is added to it, never built in one
  console.
- **No token in the browser.** The reader signs in at the console's server
  through `ferrohealth-session` (authorization code with PKCE, OpenID Connect
  Core 1.0 §3.1), which keeps the session in memory behind one `HttpOnly`
  cookie and presents the reader's access token to the terminology server.
  The browser is told only the reader's name and what the granted scopes let
  them change, which decides whether an edit control is drawn. The terminology
  server checks the token on every write.
- **The API-completeness claim still holds.** The console sends nothing but
  ordinary requests to the server's public FHIR API, all of them from its own
  server, whose target is checked against the four FHIR roots, `/health`, the
  sync service's admin routes and the server admin listener's `/reload`.
  Anything the console can do, a client can do.
- **Reading is open.** The server's read surface asks for no token, so a
  visitor reads every page. The sign-in is for editing, and a console
  configured with no `[oidc]` offers none and no editor.

## 2. The stack

| Concern | Choice |
|---|---|
| Server | Laravel for Rust (`laravel-rust`, `docs/VERSIONS.md`): routes in `src/routes/`, handlers in `src/http/handlers/`, the global and `web` middleware in `src/app.rs` |
| Sign-in | `ferrohealth-session`: its routes (`/login`, `/auth/callback`, `/logout`, `/session`) and its layer in the `web` group; `ConsoleSession` is the `RequestGuard` over it |
| Pages | Inertia pages under `resources/js/pages`, React 19 and `@ferrohealth/ui` (shadcn on Base UI, Tailwind 4) |
| Words | every word a page shows is a message of `resources/js/lang/` (`en`, `nl`); the server sends data and stable codes, never prose |
| Build | `npm run build` writes `public/build/`; `cargo build` builds the binary. CI runs the Node lane and the screens (`docs/ci-cd.md`) |
| Image | `docker/console/Dockerfile`: distroless static, the binary with `public/` and `resources/views/` under `/app`, and no Node runtime |

## 3. Pages

The design of record is the approved canvas of 48 FerroTERM screens. The
navigation is Terminology (Overview, Code systems, Concepts with Search and
Hierarchy, Value sets, Concept maps, History), Operations (Operations and
Translate), Content (Releases and Sync runs) and Server (Server, API usage,
Audit trail), with Settings and Help at the foot of the sidebar.

| Page | Address | What it reads |
|---|---|---|
| Overview | `/` | `TerminologyCapabilities`, the counts of value sets and concept maps, `/health`, the usage of the last day by operation, the latest writes and the releases served and waiting |
| Code systems | `/code-systems`, `/code-system?url=` | `TerminologyCapabilities` and the published `CodeSystem` resources (`_summary=true` where an index serves the system) |
| Code system editor | `/code-system/edit?url=` | the stored `CodeSystem`, written back with `If-Match` |
| Concepts | `/concepts`, `/hierarchy` | an inline `ValueSet/$expand` for words and expressions, `CodeSystem/$lookup` for a code, and for a concept its `$lookup` with the `parent` property and its children through `$expand` where the version declares the filter |
| Value sets | `/value-sets`, `/value-set?id=` | the published `ValueSet` resources, one `ValueSet` and its `$expand` |
| Value set composer | `/value-set/new`, `/value-set/edit?id=` | the stored `ValueSet`, previewed with `$expand` on the unsaved draft and written with `If-Match` |
| Concept maps | `/concept-maps`, `/concept-map?id=` | the published `ConceptMap` resources and one of them, as mappings, a graph and JSON |
| Concept map editor | `/concept-map/new`, `/concept-map/edit?id=` | the stored `ConceptMap`, written with `If-Match` |
| History | `/history`, `/history/resource` | `_history` of the stored resources, one resource's revisions compared with the current version |
| Operations | `/operations` | `$lookup`, `$validate-code`, `$subsumes` and `$expand`, every parameter in the query string |
| Translate | `/translate` | `ConceptMap/$translate` |
| Releases | `/releases`, `/release` | the sync service's `GET /releases` and `GET /runs`; an import streams the uploaded file from disk to its `POST /releases` |
| Sync runs | `/sync-runs`, `/sync-run` | the sync service's `GET /runs`, `GET /runs/{id}` and its build log |
| Server | `/server` | each FHIR root's `CapabilityStatement`, `/health`, and the admin listener's `/reload` |
| API usage | `/usage`, `/usage/client` | `GET /usage` on the server's admin listener |
| Audit trail | `/audit`, `/audit/event` | `GET /audit` on the server's and the sync service's admin listeners |
| Settings | `/settings` | the sync service's `GET /settings` and `PATCH /settings`; the console's own sign-in settings |
| Sign-in, signed out, session expired | `/sign-in`, `/signed-out`, `/session-expired` | nothing: the sign-in's own states; every stop `ferrohealth-session` names is the `Auth/Stopped` page with its code |
| Preferences | `/preferences` | nothing: the reader's choices, kept in this browser |
| Help | `/help` | each FHIR root's `CapabilityStatement` for About, and this build's commit, date and components |
| No access, not found, unavailable | any address | nothing: the `Error` page for a `403`, a `404` and a `5xx` |

The command menu (`Ctrl K`) finds pages and the code systems, value sets and
concept maps whose name or canonical holds what the reader types
(`/records`). The keyboard shortcuts dialog, the user menu with its
language and theme, the product switcher, the concept sheet, the import
sheet, the delete dialogs and the phone menu are parts of these pages.

A part a page reads that failed is drawn beside the parts that read, with
the request it sent and the server's own words; a read the server did not
answer, or answered with a `5xx`, offers to read the page again.

The canvas's Loading screen has no page of its own: every page arrives drawn
by the console's server through Inertia, so no page waits on a read in the
browser, and Inertia's progress bar marks a navigation in flight.

No code system is a special case: every page renders from
`TerminologyCapabilities` and the operations.

## 4. State

Every parameter a page runs with lives in its query string, so a page is a
link a reader can send and the back button walks it. No identifier of a
resource reaches a URL path that a span or a log records. The reader's
choices (language, density, date format, time zone, single-key shortcuts and
the default FHIR version) are kept in this browser in one cookie Laravel seals
and signs, for 400 days; `@ferrohealth/ui` keeps the theme in the browser's
local storage. The console holds no store of its own, so a choice follows the
browser, not the person. Every page names the request id its answer carries,
and Help's diagnostic copies the last five with the versions and nothing
else. Inertia's history encryption is on, and the signed-out and
session-expired pages clear it, so the back button shows no page of a session
that ended.

## 5. Security

Every answer carries a Content-Security-Policy whose `script-src` admits only
the scripts that carry the answer's fresh nonce (`'strict-dynamic'`), with
`style-src 'self' 'unsafe-inline'` for the components' inline styles,
`frame-ancestors 'none'` and `form-action` the console and the provider's
end-session origin, plus `nosniff`, `DENY` framing, no referrer and
`Cache-Control: no-store`. No link is prefetched. A request that is not a
safe method must come from the console's own origin (Laravel's
`PreventRequestForgery`). Laravel's cookies are sealed with AES-256-GCM; the
sign-in's two cookies are `__Host-`, `Secure`, `HttpOnly` and `SameSite=Lax`
and carry opaque random ids. A sign-out ends the session, revokes its token at
the provider when it publishes a revocation endpoint (RFC 7009 §2.1), and
follows the provider's end-session endpoint when the session holds an ID
Token (OpenID Connect RP-Initiated Logout 1.0 §2); otherwise it lands on the
signed-out page. The pages send no telemetry from the browser.

## 6. Testing

The Rust tests (`tests/it`) drive the app through Laravel's test client: the
sign-in, the refresh, the sign-out, the session watch, the security headers
and the props each page answers. The pages' own logic has Vitest cases beside
it under `resources/js`. The `console` job of `ci.yml` builds the bundle,
starts a FerroTERM server over the invented code systems of
`e2e/fixtures/codesystems`, the sync service over the invented releases of
`e2e/fixtures/index` and the console in front of them, and captures every
page with Playwright on a desktop and a phone. A second console, over an
empty server with no sync service and a reader who may change nothing, draws
the empty, forbidden and unavailable states. Every capture is taken in the
light theme and again in the dark one, and each is held to WCAG 2.2 AA by
axe. The screenshots are an artifact a reviewer checks against the canvas.
