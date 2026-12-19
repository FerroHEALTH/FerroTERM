<!-- SPDX-FileCopyrightText: Cadasto B.V. -->
<!-- SPDX-License-Identifier: BUSL-1.1 -->

# ferroterm-audit

The audit trail of the FerroTERM server and the sync service. Every write
through the FHIR API, every reload of the served set and every sync run is
an event. The trail keeps the last 1000 events in memory for `GET /audit` on
the service's admin listener, and sends each one to an Audit Record
Repository as an IHE ITI-20 message (RFC 3881 schema, a syslog frame over TLS
per RFC 5425) through the family's `ihe-atna` crate, spooled until the
repository takes it.

The `[audit]` table configures the repository; see the book's
[audit trail](../../website/book/src/operate/audit.md) page. The crate is
consumed inside this workspace only.
