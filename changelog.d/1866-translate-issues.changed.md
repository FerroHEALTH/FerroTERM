- `ConceptMap/$translate` says why a map the request names gives no
  translation, in an `issues` OperationOutcome with one `error` per reason:
  a map the server does not know (`not-found`), a code outside the map's
  source scope or targets outside the requested target scope (`not-in-vs`),
  and no group to the target or no mapping for the code (`code-rule`). Each
  issue names the map and the code. A request that names no map gets the
  `code-rule` issue of each map that applied and has no mapping for the code.
  A named map the server does not know now answers HTTP 200 with
  `result = false`, where it answered 404 before, as the terminology
  ecosystem IG requires. The build takes `fhir-types` 0.10.0, which declares
  the output.
