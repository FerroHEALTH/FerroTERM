<!-- SPDX-FileCopyrightText: Cadasto B.V. -->
<!-- SPDX-License-Identifier: BUSL-1.1 -->

# ferroterm-audit

The audit trail both services keep. Hand-written; IHE ITI-20 (Record Audit
Event) and the RFC 3881 schema are the authority for the message, and the
family's `ihe-atna` crate builds, spools and sends it. Never a second
syslog sender, spool or message model here.

- An event carries identifiers and shapes only: no request body, no query
  value, no token. The subject of a credential reaches the message and the
  admin read, never a log line or a `Debug` rendering.
- Which requests are events is each service's decision; this crate records
  what it is given and reports each event's delivery.
