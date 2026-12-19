<!-- SPDX-FileCopyrightText: Cadasto B.V. -->
<!-- SPDX-License-Identifier: BUSL-1.1 -->

# Health, metrics, and request identifiers

FerroTERM answers the FerroHEALTH health routes under `/health`, a Prometheus scrape at
`GET /metrics`, and names every request with an `X-Request-Id`. None of these
is a FHIR interaction: the routes live off the FHIR base path, so a probe or a
scrape is never mistaken for a terminology request.

## Health

The server, the synchronisation service and the console answer the same
three routes, the ones every FerroHEALTH product serves:

| Route | Answers |
|---|---|
| `GET /health/liveness` | `200` with `{"state":"up"}` while the process runs. It checks nothing. |
| `GET /health/readiness` | `200` while the process is ready and `503` otherwise, with the readiness document: `state` (`up`, `degraded` or `down`), `phase` (`booting`, `serving` or `draining`) and `indicators`, each named with its state and never its detail. |
| `GET /health` | The status of `/health/readiness` with `{"state":…}` alone. |

The server binds its listener only after every index and `CodeSystem`
directory it was configured with is open, and refuses to start on a missing
or damaged one, so a ready answer means the deployment serves what it was told
to serve. One exception: a `CodeSystem`, `ValueSet`, `ConceptMap`,
`NamingSystem` or `Provenance` in a package directory that its FHIR version
refuses (a `NamingSystem.uniqueId` without the `type` R4 requires, for
example) is not served, and the rest of the package is. A resource that
depends on a refused one finds it absent, as if the package never held it: a
`ValueSet` over a refused `CodeSystem` answers `not-found` for that system. A
supplement of a refused `CodeSystem` is refused too, naming its target. The
server logs each refused resource with its package, file, id and the rule it
broke, and the readiness indicator `packages` reports `degraded` while any is
refused; a degraded server is still ready. On `SIGTERM` or `SIGINT` the process moves to `draining`:
`/health` and `/health/readiness` answer `503` at once, the listeners keep
accepting for `server.drain_delay` so a load balancer stops sending new
requests, and the requests in flight then get `server.shutdown_timeout` to
finish before the server exits (see
[The HTTP server](configuration.md#the-http-server)). `/health/liveness` keeps
answering `200` throughout. The admin listener answers the same three routes.

The container image has no shell and no HTTP client, so the probe is a
subcommand of the binary:

```console
$ ferroterm healthcheck
```

It sends one `GET /health/readiness` to `server.listen`, on the loopback when
the server listens on every interface, under `server.base_path`, and over the
TLS `[server.tls]` configures, accepting only the certificate the server's own
file holds. It waits at most three seconds and exits 0 with no output on
`200`. Otherwise it exits 1 with the reason on stderr: `unhealthy: readiness
answered 503`, `unhealthy: cannot connect to …`, or `unhealthy: readiness did
not answer in time`. The image declares it as its `HEALTHCHECK` (every ten
seconds, a five-second limit, a sixty-second start period for reading an
edition), and the shipped `compose.yaml` states the same block, so
`docker compose up --wait` and `condition: service_healthy` work. Kubernetes
ignores the image's instruction: point its liveness probe at
`GET /health/liveness` and its readiness probe at `GET /health/readiness`.

## Scraping

```bash
curl -s http://127.0.0.1:8080/metrics
```

The exposition is the Prometheus text format, served as `text/plain`.
The request histogram follows the OpenTelemetry HTTP semantic conventions, the
metric every FerroHEALTH product exports, and the two product metrics carry
the `ferroterm` prefix:

| Metric | Type | Labels | What it says |
|---|---|---|---|
| `http_server_request_duration_seconds` | histogram | `http_request_method`, `http_route`, `http_response_status_code`, `network_protocol_version`, `url_scheme`, and `error_type` on a `5xx` | how long each request took; its `_count` is the requests answered |
| `ferroterm_code_system_loaded` | gauge | `system`, `version` | one per code system version loaded |
| `ferroterm_reloads_total` | counter | `outcome` (`ok`, `failed`) | the reloads of the served set |

`http_route` is the matched route, `/r4b/CodeSystem/$lookup`, never the URI, so
the series count stays bounded no matter how many codes clients ask about. A
method outside the HTTP standard set is counted as `_OTHER`. The duration
buckets are the ones the semantic conventions advise, from 5 milliseconds to
10 seconds.

With a `[telemetry.otlp]` table the same metrics are also pushed to an
OpenTelemetry collector over OTLP/gRPC, beside the server's spans
(see [Configuration](configuration.md#telemetry)).

`ferroterm_code_system_loaded` describes the set the server answers from now:
a [reload](reloading.md#reloading-the-served-set) that drops a version
drops its series, and one that adds a version adds one. Both `outcome` series
of `ferroterm_reloads_total` start at zero, so
`increase(ferroterm_reloads_total{outcome="failed"}[1h]) > 0` is an alert you
can write before the first reload happens. A failed reload means the server is still
answering from the old set and the content on disk did not open; the
`the served set was not reloaded` log line carries the reason.

A scrape configuration is one job:

```yaml
scrape_configs:
  - job_name: ferroterm
    static_configs:
      - targets: ["ferroterm:8080"]
```

The endpoint carries no code system content and no request bodies, so it is
safe to expose to a monitoring network. It is not authenticated: keep it on an
internal listener or behind the same reverse proxy rules as the rest of the
server (see [Configuration](configuration.md)).

## API usage per client

`GET /usage` on the admin listener answers who called the FHIR bases, per
token client and per operation, over the last `hours` hours (1 to 336, 24
when the query names none). The console's API usage and overview pages read
it. It needs the admin scope, as every admin route does.

```console
$ curl -sS -H "Authorization: Bearer $ADMIN_TOKEN" \
    'http://127.0.0.1:8081/usage?hours=168'
```

The answer carries the totals, the figures per operation, one row per client
and one entry per hour. Each set of figures counts the requests, the ones
answered with a `4xx` (`refused`) and with a `5xx` (`failed`), and
`p95_ms`, the upper bound of the latency bucket the 95th percentile falls in.
A client row adds its `top_operation`, `first_seen`, `last_call`, the FHIR
`versions` it called and the `scopes` its last credential granted.

A client is the `client_id` of a credential the server verified, which it
does on the routes that change something. Every other request, and every
request while `[auth]` is off, counts under one `anonymous` row. The record
keeps no token, no subject and nothing a request named. It lives in memory,
holds 14 days by the hour and at most 256 named clients (a further client
counts as `unlisted`), and starts empty after a restart. A query outside 1 to
336 hours, or with any other parameter, is a `400` problem.

## Request identifiers

Every response carries `X-Request-Id`, and every request's log line carries
the server's own id, a UUID it makes for that request. A client that sends
the header gets its own value back, so a trace started at the caller stays one
trace, but its value never reaches the log: it is free text that may name a
patient. An id that is empty, longer than 128 characters, or not printable
ASCII is not echoed, and the response carries the server's id instead.

The log line says whether the client sent an id of its own:

```json
{"timestamp":"2026-09-05T09:21:04.113Z","level":"INFO","message":"request",
 "method":"GET","route":"/r4b/CodeSystem/$lookup","status":200,
 "latency_ms":0.42,"request_id":"0f0f6c1e-9d0e-4a5f-8c1a-1f6b0f1f6b0f",
 "client_named":false,"system":"http://snomed.info/sct","code":"73211009"}
```

So a client that reports a slow or refused call gives you the time and the
route, and the response's `X-Request-Id` when it sent none of its own, and the
log line, the status, and the latency follow from it. Bodies are never logged.
Of the query, the line carries only the `system`, `url`, `version`, `code`,
`codeA` and `codeB` parameters a request stated, as the fields `system`,
`url`, `version`, `code`, `code_a` and `code_b`, each cut at 64 characters.
