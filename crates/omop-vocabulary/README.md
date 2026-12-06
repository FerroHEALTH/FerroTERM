<!-- SPDX-FileCopyrightText: Cadasto B.V. -->
<!-- SPDX-License-Identifier: BUSL-1.1 -->

# omop-vocabulary

OMOP Standardized Vocabularies export reading.

Locates the tables of an unpacked vocabulary export as OHDSI Athena delivers
it (`CONCEPT`, `CONCEPT_SYNONYM`, `CONCEPT_RELATIONSHIP`, `RELATIONSHIP`,
`VOCABULARY`, `DOMAIN`, `CONCEPT_CLASS`) and reads them streaming into typed
rows by the column names of the
[OMOP CDM v5.4](https://ohdsi.github.io/CommonDataModel/cdm54.html). The crate
ships no vocabulary content; a deployment brings its own export, and the
vocabularies in it keep their owners' licences.

## Where it sits

`omop-vocabulary` is one crate of [FerroTERM](https://github.com/FerroHEALTH/FerroTERM),
a pure-Rust FHIR terminology server for SNOMED CT, LOINC, and other clinical
code systems. `ferroterm-build --omop` reads an export through it.

## Licence

Business Source License 1.1 (`LICENSE`): free to read, build, modify, and
redistribute, free for non-production use and for non-commercial production
use; commercial production use needs a licence from the Licensor; each version
becomes Apache License 2.0 four years after it is published. Clinical
terminology content, the OMOP vocabularies included, is licensed by its
publishers and is never part of this crate.
