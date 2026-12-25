<!-- SPDX-FileCopyrightText: Cadasto B.V. -->
<!-- SPDX-License-Identifier: BUSL-1.1 -->

# The console

The FerroTERM Console is the browser interface of a FerroTERM deployment. It
is its own program and its own image, `ferroterm-console`, which you run
beside the server. It is one of the FerroHEALTH consoles and looks like the
others: the same shell, navigation, tables and forms, drawn with FerroUI, in
FerroTERM's teal.

The console calls FerroTERM server to server and answers each page to your
browser. What it reads and writes of code systems, value sets and concept maps
goes over the public FHIR API, which any other FHIR client can call. Reloading
the served set, the API usage and the audit trail come from the server's admin
listener, and imports, releases and synchronisation from the sync service's.
The terminology server serves no user interface itself.

## What it shows

The console opens on the **Overview**, in the shape every FerroHEALTH
console's first page shares. Four figures come first: the code systems with
the versions served, the value sets with the expansions of the day, the
concept maps with the translations of the day, and the requests of the last
24 hours with their p95 latency and refusals. **Needs attention** follows: a
server that does not answer its health route, releases that wait to be
activated, requests that failed, and every part of the page that could not
be read, each linking to the page that deals with it. When nothing needs
attention it says so in one line. Below are a chart of the day's requests by
operation, the state of the server and the sync service, and the latest
changes from the audit trail, where repeated writes of one caller to one
resource read as one change with a count. A part that cannot be read says so
with the address it asked and the server's own words, and offers Retry when
the server did not answer or answered with an error of its own.

**Code systems** lists every code system the server declares, and a code
system's page shows its details, its served versions and the properties it
defines. **Concepts** searches by words, by code, or with an expression
constraint on a code system that declares one, and opens a match in a side
sheet. A concept's page shows it in its hierarchy with its names,
properties, mappings and children. When you are signed in with the right to
change code systems, a code system the server stores opens in an editor. A
save names the version you opened; if someone saved a newer version first,
the console keeps your draft and offers to reload theirs.

**Value sets** lists every value set the server publishes, filtered by status,
origin and publisher. A value set's page shows each include and exclude with
what it selects, its expansion, and the resource as JSON. With the right to
change value sets you compose a stored one from clauses: the preview shows
the codes the unsaved draft selects, a clause that breaks a FHIR invariant
says which, and a save someone overtook keeps your draft. A delete asks you
to type the value set's name first. A concept's page starts a new value set
from that concept.

**History** lists every revision written to the code systems, value sets
and concept maps the server stores. One resource's history compares a
revision with the current version element by element, and restores it as a
new version.

**Operations** runs `$lookup`, `$validate-code`, `$subsumes` and `$expand`
with every parameter in the address, so a run can be linked and reloaded.
The result lists each output parameter, the request to copy, and the
answer as JSON. A refusal is drawn as the server's `OperationOutcome`.

**Concept maps** lists every `ConceptMap` the server serves with the code
systems it maps between and how many mappings it holds. A concept map's
page lists its mappings by source code and relationship, draws them as a
graph from source codes to target codes, and shows the resource as JSON.
With the `user/ConceptMap.cud` scope you edit a stored one group by group:
a target with no relationship, or a relationship that needs a comment in
the FHIR version you read, is named on its row before the save, and a save
someone overtook keeps your draft. A delete asks you to type the map's
name first.

**Translate** runs `ConceptMap/$translate` from a code system and a code,
optionally to one target system or through one concept map, and lists each
match with its relationship and the map it came from.

The command menu (`Ctrl K` or `⌘ K`) finds the code systems, value sets and
concept maps whose name or canonical holds what you type, beside the pages.

**Releases** lists the code system releases the server reads and the items
waiting in staging, led by the import being built with its steps and, while
it builds, the build's stage and the share it has done. **Import a
release**, on the code systems list and on Releases, sends an RF2 archive or
one FHIR terminology resource to the sync service with the sha256 its
publisher gives, to stage or to serve once built. The console streams the
file through and never holds it whole. A release's page shows its details
and the import that built it, with its build log and the files the build read,
each with its rows and sha256. **Stop serving** asks
first, and shows the sync service's refusal when the release is the last one
of its code system.

**Sync runs** lists every run of the sync service with its trigger, outcome
and what it took, under the last run, what waits to be activated and the
codes in your own resources the last release changed. A run's page shows
what it took and where each item stands, the steps of an import, which it
follows until the build ends, the findings and the errors. With the
`__ferroterm.sync` scope you run the sync now, activate what is staged and
cancel a build. A refusal of the sync service names its problem.

**Server** lists the FHIR roots the server answers on, each with the FHIR
version, the number of operations and the software its `CapabilityStatement`
names, and links each root's statement. A root that does not answer says so
in its row. Beside it are the health route's answer and the releases the
server serves and stages. With the `__ferroterm.admin` scope you reload the
served set on the server's admin listener, after a confirmation.

**API usage** reads `GET /usage` on the server's admin listener and counts
the calls of the last day, seven days or fourteen days: the requests, the
clients, the share refused and the 95th percentile latency, the requests
per hour split by answer, and one row per token client with its scopes, its
top operation and its last call. The calls no credential named are one row.
A client's page shows its calls by operation, its scopes, the FHIR roots it
called and when it was first and last seen.

**Audit trail** reads `GET /audit` on both admin listeners, the server's and
the sync service's, and lists their events together, newest first, searched
and filtered by outcome, event and service (see [The audit trail](audit.md)).
Each service keeps its last 1,000 events since it started.
A trail one service cannot answer is that service's failure above the
other's events. An event's page shows what happened, to what, how it ended,
who asked and from where, where its audit message is, and the event as JSON
to read or download.

The settings page has two tabs. Synchronisation reads the sync service's
runtime settings (the [sync chapter](sync.md#runtime-settings) lists them)
and saves a change to a value the deployment leaves open; a value the
configuration file, an environment variable or a `--set` argument sets is
marked so and cannot be changed. Sign-in shows the console's own issuer,
client, scopes and session timeouts with where each came from, and never a
secret.

## Running it

With the quickstart, the `console` profile starts the console beside the
server. The console seals its cookies with a key of its own, which you make
once:

```console
$ printf 'APP_KEY=base64:%s\n' "$(openssl rand -base64 32)" > secrets/console.env
$ docker compose --profile console up
$ open http://localhost:3000
```

Run the binary yourself from the directory that holds its `public/` and
`resources/` folders, as the image does from `/app`:

```console
$ FERROTERM_CONSOLE_CONFIG=console.toml ferroterm-console serve
$ FERROTERM_CONSOLE_CONFIG=console.toml ferroterm-console config check
$ ferroterm-console healthcheck
```

The console is a Laravel for Rust app, so the listener, the key and the log
are Laravel's environment variables: `SERVER_HOST` and `SERVER_PORT` (the
image listens on `0.0.0.0:3000`), `APP_URL` (the address readers open),
`APP_KEY` (the AES-256-GCM key, `base64:` and 32 random bytes), `LOG_LEVEL`
(or `RUST_LOG`; `info` by default) and `LOG_FORMAT` (`json` in the image, `text`
elsewhere). The log goes to standard output, with one line for each request:
the method, the route's template, the status, the duration and the request's
id. No line names a path or a query. `healthcheck` asks `/up` on `SERVER_PORT` over loopback.

The console's own configuration is a TOML file named by
`FERROTERM_CONSOLE_CONFIG`. Every key can be set from the environment as
`FERROTERM_CONSOLE__<SECTION>__<KEY>`, for example
`FERROTERM_CONSOLE__FERROTERM__SERVER__URL`, and every secret also reads
from a file through its `_file` sibling, whose trailing line ending is
dropped. An unknown key, or a `FERROTERM_CONSOLE__` variable that names
none, is refused at start.

```toml
[site]
# The organisation, under the product in the sidebar.
organisation = "Example Hospital"
# The reader's profile page at the sign-in service, the user menu's Profile.
profile_url = "https://auth.example.org/profile"
# The other FerroHEALTH consoles of this site, for the product switcher.
products = [{ id = "ferropix", url = "https://pix.example.org/" }]
# The IANA time zone dates are shown in for a reader who chose none; UTC
# when unset.
time_zone = "Europe/Amsterdam"

[ferroterm]
# The address readers see the FHIR API at, shown beside each request.
public_url = "https://terminology.example.org/"

[ferroterm.server]
# Where the console reaches the server, on your private network.
url = "http://ferroterm:8080/"
timeout = "30s"

[ferroterm.sync]
# The synchronisation service's admin listener. The service listens on
# 127.0.0.1:8181 unless its `listen` names an address the console reaches,
# such as 0.0.0.0:8181 on a private network.
url = "http://ferroterm-sync:8181/"

[ferroterm.admin]
# The server's admin listener.
url = "http://ferroterm:8081/"

[session]
store = "memory"
secure_cookie = true
idle_timeout = "30min"
absolute_timeout = "8h"
max_sessions = 1000

[oidc]
issuer = "https://idp.example.org/realms/ferroterm"
client_id = "ferroterm-console"
client_secret_file = "/run/secrets/console-client-secret"
redirect_uri = "https://console.example.org/auth/callback"
scopes = ["openid", "fhirUser", "user/CodeSystem.cud", "user/ValueSet.cud", "user/ConceptMap.cud", "__ferroterm.sync", "__ferroterm.admin"]
post_logout_redirect_uri = "https://console.example.org/signed-out"
```

The `[oidc]` and `[session]` sections are the ones every FerroHEALTH
console reads (`ferrohealth-session`). The console reads the provider's
endpoints from its metadata (`<issuer>/.well-known/openid-configuration`)
when it starts; set `authorization_endpoint`, `token_endpoint`, `jwks_uri`,
`end_session_endpoint` or `revocation_endpoint` to use another address, and
`[oidc.tls] trust_roots_file` to trust a private certificate authority, or
`trust_roots_without_revocation_file` for one that publishes no revocation
service (the outbound TLS table of
[Configuration](configuration.md#telemetry)). `config check` reads no
provider, so it works offline. Spans of time are durations such as `"30s"`
or `"8h"`.

Register both addresses at the provider: `redirect_uri`, where a sign-in comes
back, and `post_logout_redirect_uri`, where a sign-out does. Without the
second, a person stays on the provider's page after Log out.

The console accepts an ID Token signed with ML-DSA-44, ML-DSA-65 or
ML-DSA-87 (RFC 9964) and with the classical RS256 to PS512, ES256, ES384 and
EdDSA. `[jose] post_quantum_only = true` accepts the three ML-DSA parameter
sets alone, for a provider that signs with ML-DSA.

With the synchronisation overlay `compose.sync.yaml`, the server's admin
listener binds `127.0.0.1:8081` and the sync service runs in the server's
network namespace, so a console in another container reaches neither; the
pages that read them then need the console in the same namespace, or a
listener bound to an interface the console reaches, with TLS
([Syncing from a national terminology service](sync.md#running-it)).

`[ferroterm.server]`, `[ferroterm.sync]` and `[ferroterm.admin]` are the
family's outbound endpoint table: `url`, `timeout`, `connect_timeout`,
`retry` (`max_attempts`, `initial_backoff`, `max_backoff`; a read, update or
delete is tried again after a failed connection, a timeout or a `5xx`, and a
create is sent once) and `tls`, the outbound TLS table of
[Configuration](configuration.md#telemetry). A table takes no
`credentials`: every call carries the signed-in reader's, and a table that
sets one refuses the start. `[ferroterm.server]` defaults to
`http://127.0.0.1:8080/` with a timeout of `"30s"`, and a key the table
leaves out keeps its default; `[ferroterm.sync]` and `[ferroterm.admin]`
take the family's (`timeout = "10s"`). `[session] store = "memory"`, the
only store, keeps the sessions in the console's process, so a restart signs
every reader out. Run the console as one instance, or route each session to
one replica at the ingress. The console speaks plain HTTP; put it behind an
ingress that terminates TLS.

## Signing in

Reading is open: a visitor reads every page, because the server's read
surface asks for no token. Signing in is for editing. Without an `[oidc]`
section the console offers no sign-in and no editing.

With one, the console signs you in at your identity provider with the
authorization code flow and PKCE and keeps the session on its own server,
behind one cookie the browser cannot read; the browser never holds a token.
Register the console as a client at the provider with the redirect address
`https://your-console/auth/callback` and the scopes above, and point the
terminology server at the same issuer with an `[auth.issuer.<name>]` table
that names the audience the provider puts in the console's tokens
([Configuration](configuration.md#authentication)), so it accepts the tokens
the console presents on your behalf:

```toml
[auth.issuer.tx]
issuer = "https://auth.example.org/realms/tx"
audience = ["https://tx.example.org"]
```

The authorization server's registry decides which clients get a token for
this audience, so the table lists no client. The same table admits a backend
client's client credentials token, such as the synchronisation service's,
whose `sub` is its `client_id` (RFC 9068 §2.2). The issuer signs access
tokens typed `at+jwt` (RFC 9068 §2.1); FerroSMART does
([Running behind FerroSMART](behind-ferrosmart.md)). A role that gets none of
the three `user/` scopes reads the server and changes nothing.

The console signs you in at `/login`, the provider sends you back to
`/auth/callback`, **Log out** posts to `/logout`, and the page asks
`/session` what your session has left. When the session ends, the page
takes you to the session-expired page.

**Log out** ends the session, revokes its token where the provider publishes
a revocation endpoint (RFC 7009), and takes you to the provider's end-session
endpoint when one is configured and the session holds an ID Token; otherwise
it lands on the signed-out page.

## Your browser

Every page is answered with `Cache-Control: no-store` and a
Content-Security-Policy that runs only the console's own scripts. The
console keeps your preferences (`/preferences`) in one sealed cookie and the
theme in your browser's local storage, and sends no telemetry from the
browser. Help's Report a problem copies the console's version and build,
what each FHIR root names itself, and the request ids of your last five
pages, and nothing else.
