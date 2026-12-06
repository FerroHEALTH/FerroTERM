<!-- SPDX-FileCopyrightText: Cadasto B.V. -->
<!-- SPDX-License-Identifier: BUSL-1.1 -->

# omop-vocabulary

The OMOP Standardized Vocabularies export reader. Hand-written; the OMOP CDM
v5.4 vocabulary tables (<https://ohdsi.github.io/CommonDataModel/cdm54.html>)
are the authority for the columns and their meaning.

- An Athena download holds one tab-delimited file per table with a header row
  (`CONCEPT.csv`, `CONCEPT_SYNONYM.csv`, ...). Columns are read by their
  header name, streaming, into typed rows; the order of the columns is the
  export's business.
- The export carries vocabularies under their owners' licences (CPT4 needs a
  UMLS licence, others their publisher's terms). The export is never
  committed, and fixtures are shaped like the tables with invented concepts
  (`tools/ferroterm-testkit/src/omop.rs`).
