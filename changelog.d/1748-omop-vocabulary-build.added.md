- `ferroterm-build --omop` reads an OMOP Standardized Vocabularies export as
  OHDSI Athena delivers it (`CONCEPT`, `CONCEPT_SYNONYM`,
  `CONCEPT_RELATIONSHIP`, `RELATIONSHIP`, `VOCABULARY`, `DOMAIN`,
  `CONCEPT_CLASS`) into an artifact for the system
  `https://fhir-terminology.ohdsi.org`, versioned by the release the export
  names. `--omop-vocabularies` keeps only the vocabularies an operator is
  licensed for. The reader is the new crate `omop-vocabulary`.
