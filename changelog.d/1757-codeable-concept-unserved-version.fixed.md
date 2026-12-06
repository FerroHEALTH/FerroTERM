- `CodeSystem/$validate-code` of a `codeableConcept` whose coding names a
  code system version the server does not hold echoes the `codeableConcept`,
  leaves out `system` and `version`, and places the issue at the coding
  (`CodeableConcept.coding[0].system`).
