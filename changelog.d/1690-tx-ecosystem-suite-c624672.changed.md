- The conformance runs use the HL7 terminology ecosystem test cases at
  `c624672`. The `general` mode counts 1167 cases: `/r4` passes 1061, `/r4b`
  1052 and `/r5` 1072. Fourteen new cases pass. `translate-6b`, and in the
  `icd-11` mode `translate-ciel2b`, now expect an `issues` output on
  `$translate` (#1866), and 24 new cases are missing
  behaviour (#1867). In the `loinc` mode the three LOINC to SNOMED CT
  translations pass now that the suite makes their `note` optional (#1798). In
  `snomed`, `snomed-expand-property` and two new cases pass. In the
  `tx.fhir.org` mode, four UCUM `$validate-code` cases expect UCUM version 2.2,
  where the server serves 2.3.
