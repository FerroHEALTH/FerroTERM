<!-- SPDX-FileCopyrightText: Cadasto B.V. -->
<!-- SPDX-License-Identifier: BUSL-1.1 -->

# The audit trail

The server and the sync service each keep an audit trail. These are the
events:

- **A write through the FHIR API** (server): a create, update or delete of a
  resource, and an operation that writes, such as `$closure`. A read and a
  read operation are no events.
- **A reload of the served set** (server): `POST /reload` on the admin
  listener, or `SIGHUP`.
- **A sync run** (sync service): every run, whatever started it.
- **A change to the runtime settings** (sync service): every
  `PATCH /settings`, made or refused ([Runtime settings](sync.md#runtime-settings)).

Every event records when it happened, the action, the outcome (`success`,
`refused` for a `4xx` answer, `failed` otherwise), the status, the subject
and client of a verified credential, where the request came from (`fhir`,
`admin`, `signal`, `schedule` or `command`), the resource type and id or the
run, and the request id the request log carries. It records no request
body, no query value and no token.

## Reading the trail

`GET /audit` on a service's admin listener answers the last 1000 events,
newest first, as `{"events": [...]}`. `GET /audit/{id}` answers one event, or
a `404` problem when the trail no longer keeps it. Both need the admin scope
of the service (see [Authentication](configuration.md#authentication)). Each
event names its delivery: `not_configured`, `queued`, `sent` with the time,
`quarantined` (the repository refused it for good), or `unsent` (the spool
refused it).

The trail in memory is lost on a restart; the repository is the record.

## Sending to an Audit Record Repository

Name the repository in the `[audit]` table, the same table in the server's
and the sync service's configuration:

```toml
[audit]
repository = "tls://arr.example.org:6514"
spool_dir = "/data/audit-spool"
source_id = "tx-prod-1"
enterprise_site = "example-hospital"

[audit.tls]
trust_roots_file = "/etc/ferroterm/arr-ca.pem"
client_identity_file = "/etc/ferroterm/audit-client.pem"
```

| Key | Meaning | Default |
|---|---|---|
| `repository` | `tls://host[:port]` (port 6514), a syslog stream over TLS 1.3 with your client certificate (RFC 5425), or `tcp://host:port` for a development repository reached without encryption, which logs a warning at start. Any other scheme refuses the start. | none (the trail is kept in memory alone) |
| `spool_dir` | The directory each message waits in until the repository takes it, so a restart loses none. Unset, the spool is in memory. | none |
| `source_id` | The `AuditSourceID` and syslog host name of every message. | the service name, `ferroterm` or `ferroterm-sync` |
| `enterprise_site` | The `AuditEnterpriseSiteID`, when your deployment names one. | none |
| `[audit.tls]` | The family's outbound TLS table for a `tls://` repository: `client_identity_file` (the client certificate chain and key in one PEM), `trust_roots_file` (roots beside the platform's; a chain to one connects only once a revocation check cleared it), `trust_roots_without_revocation_file` and `min_version`. | the platform roots, no client certificate |

Each message is an IHE ITI-20 Record Audit Event in the RFC 3881 schema:
a write is the `rest` event of the HL7 audit event types with the FHIR
`restful-interaction` as its subtype, a reload the DICOM `110100`
Application Activity event, a sync run the DICOM `110107` Import event, and a settings change the DICOM
`110113` Security Alert event with the `110131` Software Configuration type. A message the repository does not take is
sent again with backoff; after the retry limit it is quarantined, and the
event shows it.
