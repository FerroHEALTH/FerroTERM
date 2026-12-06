- `$expand` leaves out an enumerated code the code system lacks and says so in
  an `expansion-issue`: a contained `OperationOutcome` with the
  `VALUESET_EXPANSION_INCLUDE_UNKNOWN_CODE` warning. A filter on such a code is
  refused as an invalid code (`VALUESET_EXPANSION_FILTER_UNKNOWN_CODE_ERROR`).
  `ValueSet/$validate-code` against a value set that names codes its code
  system lacks adds `VALUESET_INVALID_FOR_VALIDATION`: an error beside a code
  the value set does not hold, a warning beside a member, which stays valid.
- An expansion warns, in the same contained `OperationOutcome`, about a
  supplement that shares the url of the code system it supplements
  (`CODESYSTEM_CS_SUPP_SAME_URL`).
