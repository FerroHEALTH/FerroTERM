- The server and the sync service keep an audit trail: every write through
  the FHIR API, every reload and every sync run is an event, the last 1000
  read at `GET /audit` and `GET /audit/{id}` on each admin listener, and each
  sent to an Audit Record Repository named in `[audit]` as an IHE ITI-20
  message over TLS syslog, spooled until the repository takes it.
