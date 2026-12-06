- `$translate` from the OMOP system to a vocabulary FHIR names a system for,
  LOINC among them, finds the implicit concept map
  `https://fhir-terminology.ohdsi.org/ConceptMap/[vocabulary_concept_id]`
  without a named map. A concept of that vocabulary translates to its own
  code, `equivalent`, and any other concept answers "No translations found".
  The map is built from the loaded OMOP release.
