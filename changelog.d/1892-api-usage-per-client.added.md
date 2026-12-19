- The admin listener answers `GET /usage`: the requests to the FHIR bases per
  token client and per operation over the last 1 to 336 hours, with refusals,
  failures, the 95th percentile latency and the last call, kept in memory by
  the hour. Requests without a verified credential count as one anonymous
  row, and no token or subject is kept.
