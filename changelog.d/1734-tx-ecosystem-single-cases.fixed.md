- `$expand` lists a code of a case-insensitive FHIR code system as the code
  system spells it, whatever case the value set wrote it in.
- `$expand` applies a value set's own `system-version`, `check-system-version`
  and `force-system-version` (`valueset-expansion-parameter` on the compose,
  `valueCanonical` included) before it pins an include, and a version the
  request gives for the same system wins.
- `$expand` reports a global language pack as a `used-supplement` when its
  designation is what the text filter matched.
- `ValueSet/$validate-code` of a coding whose system is unknown and named by
  the value set with no version reports the system as unknown
  (`UNKNOWN_CODESYSTEM`) and echoes the coding's version.
- A supplement that has the url of the code system it supplements is warned
  about (`CODESYSTEM_CS_SUPP_SAME_URL`) when its version is asked for: the
  refused `$expand` carries the warning after its error, and
  `ValueSet/$validate-code` reports the supplement named as the system. An
  include version equal to the coding's version is no longer reported as a
  difference.
