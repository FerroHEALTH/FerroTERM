- The server serves an OMOP artifact as `https://fhir-terminology.ohdsi.org`.
  The concept name is the display. `$lookup` returns the OMOP columns, the
  domain, class and vocabulary concept ids, `source-concept-code` as a
  `Coding`, and each relationship as a `Coding`. The `domain` filter and the
  implicit value sets `https://fhir-terminology.ohdsi.org/ValueSet/[domain]`
  select one domain. A concept with an `invalid_reason` is inactive, as FHIR
  defines `inactive`.
