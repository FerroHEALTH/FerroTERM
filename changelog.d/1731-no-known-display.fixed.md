- `$validate-code` of a wrong display for a code with no display of its own,
  only designations that are not displays, says there is no known display and
  names those designations under the `NO_KNOWN_DISPLAY` message id.
  `CodeSystem/$validate-code` of a `codeableConcept` with no `url` takes the
  system from its first coding, and a coding that fails keeps its own issues
  at its own path.
