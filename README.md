<!-- SPDX-FileCopyrightText: Cadasto B.V. -->
<!-- SPDX-License-Identifier: BUSL-1.1 -->
<div align="center">

<img src="assets/brand/ferroterm-lockup-auto.svg" alt="FerroTERM" width="290">

**The FHIR terminology server for SNOMED CT, LOINC, ICD and every other code system, in one binary.**

[Documentation](https://ferroterm.eu/docs/) ·
[Quick start](#quick-start) ·
[What it implements](#what-it-implements) ·
[Licensing](https://ferroterm.eu/docs/evaluate/licensing.html)

**Project**<br>
[![Release](https://img.shields.io/github/v/release/FerroHEALTH/FerroTERM?sort=semver&logo=github&label=release)](https://github.com/FerroHEALTH/FerroTERM/releases/latest)
[![CI](https://img.shields.io/github/actions/workflow/status/FerroHEALTH/FerroTERM/ci.yml?branch=main&logo=githubactions&logoColor=white&label=CI)](https://github.com/FerroHEALTH/FerroTERM/actions/workflows/ci.yml)
[![License: BUSL-1.1](https://img.shields.io/badge/License-BUSL--1.1-blue?logo=data%3Aimage%2Fsvg%2Bxml%3Bbase64%2CPHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAyNCAyNCI%2BPHBhdGggZmlsbD0ibm9uZSIgc3Ryb2tlPSIjZmZmIiBzdHJva2Utd2lkdGg9IjIiIHN0cm9rZS1saW5lY2FwPSJyb3VuZCIgc3Ryb2tlLWxpbmVqb2luPSJyb3VuZCIgZD0iTTEyIDN2MThNNyAyMWgxME00IDdoMTZNNCA3TDEgMTRhMyAzIDAgMCAwIDYgMFpNMjAgN2wtMyA3YTMgMyAwIDAgMCA2IDBaIi8%2BPC9zdmc%2B)](LICENSE)
[![Docs](https://img.shields.io/badge/docs-ferroterm.eu-blue?logo=mdbook)](https://ferroterm.eu/docs/)
[![GHCR](https://img.shields.io/badge/ghcr.io-ferroterm-2496ED?logo=docker&logoColor=white)](https://github.com/FerroHEALTH/FerroTERM/pkgs/container/ferroterm)
[![Image pulls](https://img.shields.io/badge/dynamic/json?url=https%3A%2F%2Fghcr-badge.elias.eu.org%2Fapi%2FFerroHEALTH%2FFerroTERM%2Fferroterm&query=downloadCount&label=image%20pulls&logo=github)](https://github.com/FerroHEALTH/FerroTERM/pkgs/container/ferroterm)

**Quality and security**<br>
[![OpenSSF Scorecard](https://img.shields.io/ossf-scorecard/github.com/FerroHEALTH/FerroTERM?label=openssf%20scorecard&logo=data%3Aimage%2Fsvg%2Bxml%3Bbase64%2CPHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAyNCAyNCI%2BPHBhdGggZmlsbD0ibm9uZSIgc3Ryb2tlPSIjZmZmIiBzdHJva2Utd2lkdGg9IjIiIHN0cm9rZS1saW5lY2FwPSJyb3VuZCIgc3Ryb2tlLWxpbmVqb2luPSJyb3VuZCIgZD0iTTEyIDJsOCAzdjZjMCA1LTMuNSA5LjUtOCAxMS00LjUtMS41LTgtNi04LTExVjVaTTguNSAxMmwyLjUgMi41IDQuNS01Ii8%2BPC9zdmc%2B)](https://scorecard.dev/viewer/?uri=github.com/FerroHEALTH/FerroTERM)
[![Quality gate](https://img.shields.io/sonar/quality_gate/FerroHEALTH_FerroTERM?server=https%3A%2F%2Fsonarcloud.io&logo=sonarqubecloud&label=quality%20gate)](https://sonarcloud.io/summary/overall?id=FerroHEALTH_FerroTERM)
[![Coverage](https://img.shields.io/sonar/coverage/FerroHEALTH_FerroTERM?server=https%3A%2F%2Fsonarcloud.io&logo=sonarqubecloud&label=coverage)](https://sonarcloud.io/summary/new_code?id=FerroHEALTH_FerroTERM)
[![CodeQL](https://img.shields.io/github/actions/workflow/status/FerroHEALTH/FerroTERM/codeql.yml?branch=main&logo=github&label=CodeQL)](https://github.com/FerroHEALTH/FerroTERM/actions/workflows/codeql.yml)
[![Signed releases](https://img.shields.io/badge/releases-signed-brightgreen?logo=github)](https://ferroterm.eu/docs/operate/verifying-releases.html)
[![SLSA Build Level 3](https://slsa.dev/images/gh-badge-level3.svg)](https://ferroterm.eu/docs/operate/verifying-releases.html)

<sub>Self-tested and self-assessed; none is a certification.</sub><br>
**HL7 tx-ecosystem 1.12.0**<br>
[![tx-ecosystem R4](https://img.shields.io/endpoint?url=https%3A%2F%2Fferroterm.eu%2Fconformance%2Fr4.json)](https://ferroterm.eu/docs/evaluate/conformance.html)
[![tx-ecosystem R4B](https://img.shields.io/endpoint?url=https%3A%2F%2Fferroterm.eu%2Fconformance%2Fr4b.json)](https://ferroterm.eu/docs/evaluate/conformance.html)
[![tx-ecosystem R5](https://img.shields.io/endpoint?url=https%3A%2F%2Fferroterm.eu%2Fconformance%2Fr5.json)](https://ferroterm.eu/docs/evaluate/conformance.html)
[![tx-ecosystem snomed R4B](https://img.shields.io/endpoint?url=https%3A%2F%2Fferroterm.eu%2Fconformance%2Fsnomed-r4b.json)](https://ferroterm.eu/docs/evaluate/conformance.html#the-other-modes)
[![tx-ecosystem icd-11 R4B](https://img.shields.io/endpoint?url=https%3A%2F%2Fferroterm.eu%2Fconformance%2Ficd-11-r4b.json)](https://ferroterm.eu/docs/evaluate/conformance.html#the-other-modes)
[![tx-ecosystem icf R4B](https://img.shields.io/endpoint?url=https%3A%2F%2Fferroterm.eu%2Fconformance%2Ficf-r4b.json)](https://ferroterm.eu/docs/evaluate/conformance.html#the-other-modes)
[![tx-ecosystem loinc R4B](https://img.shields.io/endpoint?url=https%3A%2F%2Fferroterm.eu%2Fconformance%2Floinc-r4b.json)](https://ferroterm.eu/docs/evaluate/conformance.html#the-other-modes)
[![tx-ecosystem loinc R5](https://img.shields.io/endpoint?url=https%3A%2F%2Fferroterm.eu%2Fconformance%2Floinc-r5.json)](https://ferroterm.eu/docs/evaluate/conformance.html#the-other-modes)
[![tx-ecosystem tx.fhir.org R4B](https://img.shields.io/endpoint?url=https%3A%2F%2Fferroterm.eu%2Fconformance%2Ftx-fhir-org-r4b.json)](https://ferroterm.eu/docs/evaluate/conformance.html#the-other-modes)
[![tx-ecosystem tx.fhir.org R5](https://img.shields.io/endpoint?url=https%3A%2F%2Fferroterm.eu%2Fconformance%2Ftx-fhir-org-r5.json)](https://ferroterm.eu/docs/evaluate/conformance.html#the-other-modes)
[![tx-ecosystem mimetypes R4B](https://img.shields.io/endpoint?url=https%3A%2F%2Fferroterm.eu%2Fconformance%2Fmimetypes-r4b.json)](https://ferroterm.eu/docs/evaluate/conformance.html#the-other-modes)
[![tx-ecosystem omop R4B](https://img.shields.io/endpoint?url=https%3A%2F%2Fferroterm.eu%2Fconformance%2Fomop-r4b.json)](https://ferroterm.eu/docs/evaluate/conformance.html#the-other-modes)

**FHIR**<br>
[![FHIR versions served](https://img.shields.io/endpoint?url=https%3A%2F%2Fferroterm.eu%2Fconformance%2Ffhir-versions.json)](https://ferroterm.eu/docs/integrate/fhir-versions.html)

**EHDS**<br>
[![MyHealth@EU MVC 10.1.0 (CI) import](https://img.shields.io/endpoint?url=https%3A%2F%2Fferroterm.eu%2Fconformance%2Fehds-mvc.json)](https://ferroterm.eu/docs/evaluate/conformance.html)
[![EEHRxF draft 2026-11-23 Art 6 code systems](https://img.shields.io/endpoint?url=https%3A%2F%2Fferroterm.eu%2Fconformance%2Fehds-art6.json)](https://ferroterm.eu/docs/evaluate/conformance.html)

**Security and compliance**<br>
[![Post-quantum safe uses, self-assessed](https://img.shields.io/endpoint?url=https%3A%2F%2Fferroterm.eu%2Fconformance%2Fpost-quantum.json)](docs/post-quantum.md)
[![CRA](https://img.shields.io/badge/CRA-risk%20assessment-blue?logo=europeanunion&labelColor=003399&logoColor=FFCC00)](https://ferroterm.eu/docs/evaluate/cra-risk-assessment.html)

</div>


## What FerroTERM is

Health records are full of codes. A diagnosis is a SNOMED CT or ICD code, a
lab result a LOINC code, a medicine a code from a national drug database.
These code systems (the shared lists of medical terms) are what let two
systems agree that they mean the same thing. Every application that records
or exchanges clinical data needs to look codes up, check them and search
them.

FerroTERM answers those questions for every application at once. It is a
FHIR terminology server in pure Rust: it loads the code systems you are
licensed for and serves them over the HL7 FHIR terminology API. Look up a
code, check that a code belongs to a list, find every narrower term,
translate a code from one system to another. It runs as one program over
an index built once per release, with no JVM, database or search engine to
operate beside it.

It is for hospitals and national eHealth programmes that need one
terminology service for all their applications, for vendors and integrators
that need SNOMED CT, LOINC or ICD in their products without a heavy
terminology stack, and for terminology teams that edit and publish value
sets.

<picture><source media="(prefers-color-scheme: dark)" srcset="website/book/src/images/console/overview-dark.png"><img src="website/book/src/images/console/overview.png" alt="The FerroTERM console's Overview: four figures for code systems, value sets, concept maps and requests, what needs attention, the day's requests by operation, the server and sync service, and the latest changes"></picture>

## What it implements

- [The FHIR terminology API](https://ferroterm.eu/docs/integrate/fhir-api.html): `$lookup`, `$validate-code`, `$subsumes`, `$expand`, `$translate` and `$closure`
- [FHIR R4, R4B, R5 and the R6 ballot](https://ferroterm.eu/docs/integrate/fhir-versions.html), each in its own version's shapes, in JSON and XML
- [Value sets, implicit value sets and ECL](https://ferroterm.eu/docs/integrate/ecl-value-sets.html), the SNOMED CT Expression Constraint Language
- [Stored value sets, code systems and concept maps](https://ferroterm.eu/docs/integrate/persisted-resources.html) with history, when you name a database
- [Syncing from a national terminology service](https://ferroterm.eu/docs/operate/sync.html), one way into a running server
- [The console](https://ferroterm.eu/docs/operate/console.html), its own image: an overview of what the server serves, the code systems with their editions and properties, the concept search, a concept in its hierarchy, the code system editor, the value sets with their composer and expansion, the history of stored resources with compare and restore, the concept maps with their mappings, graph and editor, the operation runners and translate, the releases with the import of a release, the sync runs, the server with its roots and the reload, the API usage per client, the audit trail of the server and the sync service, and the settings of the sync service and the sign-in

It serves these code systems, each from the release you are licensed for,
with UCUM and the registries built in:

<!-- code-systems:begin -->
SNOMED CT, LOINC, UCUM, BCP 47, BCP 13, ISO 3166-1, ICD-10 (WHO), ICD-10-NL,
ICD-10-CM, ICD-11 MMS, ICD-11 ICF, ICD-11 Foundation, ICF (standalone), ATC/DDD, ICPC-2, RxNorm,
OMOP Standardized Vocabularies,
the DHD Diagnosethesaurus and Verrichtingenthesaurus, the G-Standaard, the
Nederlandse Labcodeset, the NHG ICPC-1 to SNOMED CT map, NPU, ICD-O-3, EMDN,
ISCO-08, ORPHAcodes, the DICOM Controlled Terminology (DCM), EDQM Standard
Terms, EMA SPOR, the SNOMED CT Global Patient Set, UDI device identifiers,
the EHDS identifier types, and any FHIR `CodeSystem`, `ValueSet`, and `ConceptMap` resources (HL7
Terminology's 900+ systems load this way).
<!-- code-systems:end -->

The [code systems page](https://ferroterm.eu/docs/evaluate/code-systems.html)
lists, per system, the versions handled, the build command and the licence
position.

## Quick start

The quickstart runs the published image with nothing loaded: it serves UCUM,
BCP 47, BCP 13 and ISO 3166-1 from the binary, and the tables and maps HL7
publishes for version 2 from the image. You need Docker Compose
2.23.1 or newer, `curl`, `jq` and `openssl`, and no checkout. Every release
attaches the quickstart as one self-contained `compose.yaml`; download the
latest release's into an empty directory:

```sh
curl -fsSLO https://github.com/FerroHEALTH/FerroTERM/releases/latest/download/compose.yaml
```

Make the index directory and the console's secret beside it, and start the
server:

<!-- tour:start -->
```sh
mkdir -p index secrets && chmod 700 secrets
openssl rand -hex 16 > secrets/console_oidc_client_secret
chmod 644 secrets/*
docker compose up --wait
```

Look up a unit of measure:

<!-- tour:lookup -->
```sh
curl --fail-with-body -s 'http://localhost:8080/r4b/CodeSystem/$lookup?system=http://unitsofmeasure.org&code=mg/dL' \
  | jq -e '.resourceType == "Parameters"'
```

Translate a code of HL7 version 2, here the status `F` of a laboratory result:

<!-- tour:translate -->
```sh
curl --fail-with-body -s 'http://localhost:8080/r4/ConceptMap/$translate?url=http://hl7.org/fhir/uv/v2mappings/ConceptMap/table-hl70085-to-observation-status&system=http://terminology.hl7.org/CodeSystem/v2-0085&code=F' \
  | jq -e '.parameter[] | select(.name == "match") | .part[] | select(.name == "concept") | .valueCoding.code == "final"'
```

The steps are part of
[`scripts/quickstart/tour.sh`](scripts/quickstart/tour.sh), which CI runs
over the repository's `compose.yaml`, the file each release attaches. A
clinical code system such as SNOMED CT is a release you hold a licence for:
the `build` service of the same file turns it into an index under `./index`
once, and the server reads that index at startup.
[Install and run](https://ferroterm.eu/docs/operate/install.html) and
[loading code systems](https://ferroterm.eu/docs/operate/loading-snomed.html)
continue from here.

## Deploy it

Every release publishes, from one tag:

- the server image `ghcr.io/ferrohealth/ferroterm`, the sync image
  `ghcr.io/ferrohealth/ferroterm-sync` and the console image
  `ghcr.io/ferrohealth/ferroterm-console`, for `linux/amd64` and
  `linux/arm64`;
- the `ferroterm`, `ferroterm-build` and `ferroterm-sync` binaries for
  `x86_64` and `aarch64` Linux, on glibc and on musl, and the quickstart
  `compose.yaml`, on the [GitHub release](https://github.com/FerroHEALTH/FerroTERM/releases).

[Install and run](https://ferroterm.eu/docs/operate/install.html) covers
compose and the container by hand,
[hardware sizing](https://ferroterm.eu/docs/operate/hardware-sizing.html)
the memory each code system needs, and
[health, metrics and request identifiers](https://ferroterm.eu/docs/operate/observability.html)
what an orchestrator reads.

## Security and conformance

- **What you install:** every release artifact carries signed SLSA Build
  Level 3 provenance and an SBOM you verify before you run it
  ([Verifying releases](https://ferroterm.eu/docs/operate/verifying-releases.html)).
- **Conformance:** the conformance badges above come from the HL7
  terminology ecosystem test suite, run against every change, with a
  committed pass list per FHIR version
  ([Conformance](https://ferroterm.eu/docs/evaluate/conformance.html)).
- **Measured:** every figure below comes from a benchmark record committed
  to the repository, and a check fails when a page and the records disagree.

The source is public and every feature is in this repository; there is no
paid edition with extra functions.

<details>
<summary><b>Speed and footprint</b>, measured per code system</summary>

<!-- bench-table:begin -->
| Code system | Release | Concepts | Build | Peak build memory | Index on disk | Resident | `$lookup` | `$validate-code` | `$subsumes` | `$expand` (small) | `$expand` (large) | Search | Snowstorm |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| [ICD-10-CM](bench/records/2026-09-23-apple-m2/icd-10-cm-2026-09-22T23-23-19-858381Z.json) | 2026 | 98,827 | 1.51 s | 359 MB | 44 MB | 91 MB | 105 µs | 60 µs | 58 µs | n/a | n/a | n/a | not run |
| [ICD-10-NL](bench/records/2026-09-23-apple-m2/icd-10-nl-2026-09-22T23-23-22-144431Z.json) | 2021 | 42,769 | 880.52 ms | 221 MB | 21 MB | 66 MB | 96 µs | 60 µs | 64 µs | n/a | n/a | n/a | not run |
| [ICD-11 MMS](bench/records/2026-09-23-apple-m2/icd-11-mms-2026-09-22T23-23-27-084934Z.json) | 2026-01 | 37,211 | n/a | n/a | 44 MB | 99 MB | 138 µs | 59 µs | n/a | 129 µs | 116 µs | 139 µs | not run |
| [LOINC](bench/records/2026-09-23-apple-m2/loinc-2026-09-22T23-23-17-47383Z.json) | 2.83 | 257,266 | 8.15 s | 2.54 GB | 310 MB | 440 MB | 136 µs | 56 µs | n/a | 126 µs | 7.23 ms | 283 µs | not run |
| [RxNorm (prescribable subset)](bench/records/2026-09-23-apple-m2/rxnorm-prescribable-subset-2026-09-22T23-23-24-615167Z.json) | 09082026 | 81,468 | 4.58 s | 667 MB | 77 MB | 133 MB | 388 µs | 114 µs | n/a | n/a | n/a | n/a | not run |
| [SNOMED CT (International edition)](bench/records/2026-09-23-apple-m2/snomed-ct-international-edition-2026-09-22T23-23-13-36281Z.json) | 20260901 | 535,502 | 14.12 s | 3.06 GB | 559 MB | 943 MB | 217 µs | 66 µs | 59 µs | 215 µs | 1.7 ms | 353 µs | not run |
| [SNOMED CT (Netherlands edition)](bench/records/2026-09-23-apple-m2/snomed-ct-netherlands-edition-2026-09-22T23-23-10-140124Z.json) | 20260630 | 548,949 | 17.66 s | 3.88 GB | 864 MB | 1.14 GB | 222 µs | 66 µs | 59 µs | 285 µs | 2.28 ms | 817 µs | not run |

Warm p50 over 200 HTTP round trips on one machine (Apple M2, 17.18 GB, macos/aarch64), FerroTERM 0.1.4 serving FHIR R4B, taken 2026-09-22. The records are under `bench/records/`; the [benchmarks page](https://ferroterm.eu/benchmarks.html) has the method, the cold and tail latencies, and how to reproduce a record.
<!-- bench-table:end -->

</details>

## Crates

The SNOMED CT, LOINC, ICD, RxNorm and Dutch release readers and the
terminology engine are published as Rust crates.

| Crate | What it does | Version | Docs | Downloads |
|---|---|---|---|---|
| [`rf2`](https://crates.io/crates/rf2) | The SNOMED CT RF2 release loader and typed component model | [![crates.io](https://img.shields.io/crates/v/rf2?logo=rust&label=crates.io)](https://crates.io/crates/rf2) | [![docs.rs](https://img.shields.io/docsrs/rf2?logo=docsdotrs&label=docs.rs)](https://docs.rs/rf2) | [![downloads](https://img.shields.io/crates/d/rf2?logo=rust&label=downloads)](https://crates.io/crates/rf2) |
| [`concept-graph`](https://crates.io/crates/concept-graph) | The SNOMED CT ontology as CSR adjacency and roaring transitive-closure bitmaps | [![crates.io](https://img.shields.io/crates/v/concept-graph?logo=rust&label=crates.io)](https://crates.io/crates/concept-graph) | [![docs.rs](https://img.shields.io/docsrs/concept-graph?logo=docsdotrs&label=docs.rs)](https://docs.rs/concept-graph) | [![downloads](https://img.shields.io/crates/d/concept-graph?logo=rust&label=downloads)](https://crates.io/crates/concept-graph) |
| [`concept-store`](https://crates.io/crates/concept-store) | The disk-backed columnar concept and description store | [![crates.io](https://img.shields.io/crates/v/concept-store?logo=rust&label=crates.io)](https://crates.io/crates/concept-store) | [![docs.rs](https://img.shields.io/docsrs/concept-store?logo=docsdotrs&label=docs.rs)](https://docs.rs/concept-store) | [![downloads](https://img.shields.io/crates/d/concept-store?logo=rust&label=downloads)](https://crates.io/crates/concept-store) |
| [`designation-index`](https://crates.io/crates/designation-index) | The fst and roaring description search index | [![crates.io](https://img.shields.io/crates/v/designation-index?logo=rust&label=crates.io)](https://crates.io/crates/designation-index) | [![docs.rs](https://img.shields.io/docsrs/designation-index?logo=docsdotrs&label=docs.rs)](https://docs.rs/designation-index) | [![downloads](https://img.shields.io/crates/d/designation-index?logo=rust&label=downloads)](https://crates.io/crates/designation-index) |
| [`sct-ecl`](https://crates.io/crates/sct-ecl) | The SNOMED CT Expression Constraint Language lexer, parser and evaluator | [![crates.io](https://img.shields.io/crates/v/sct-ecl?logo=rust&label=crates.io)](https://crates.io/crates/sct-ecl) | [![docs.rs](https://img.shields.io/docsrs/sct-ecl?logo=docsdotrs&label=docs.rs)](https://docs.rs/sct-ecl) | [![downloads](https://img.shields.io/crates/d/sct-ecl?logo=rust&label=downloads)](https://crates.io/crates/sct-ecl) |
| [`sct-scg`](https://crates.io/crates/sct-scg) | The SNOMED CT Compositional Grammar lexer, parser and printer | [![crates.io](https://img.shields.io/crates/v/sct-scg?logo=rust&label=crates.io)](https://crates.io/crates/sct-scg) | [![docs.rs](https://img.shields.io/docsrs/sct-scg?logo=docsdotrs&label=docs.rs)](https://docs.rs/sct-scg) | [![downloads](https://img.shields.io/crates/d/sct-scg?logo=rust&label=downloads)](https://crates.io/crates/sct-scg) |
| [`loinc`](https://crates.io/crates/loinc) | The LOINC release loader and typed row model | [![crates.io](https://img.shields.io/crates/v/loinc?logo=rust&label=crates.io)](https://crates.io/crates/loinc) | [![docs.rs](https://img.shields.io/docsrs/loinc?logo=docsdotrs&label=docs.rs)](https://docs.rs/loinc) | [![downloads](https://img.shields.io/crates/d/loinc?logo=rust&label=downloads)](https://crates.io/crates/loinc) |
| [`classification`](https://crates.io/crates/classification) | The ClaML and ICD-10-CM tabular readers into one classification model | [![crates.io](https://img.shields.io/crates/v/classification?logo=rust&label=crates.io)](https://crates.io/crates/classification) | [![docs.rs](https://img.shields.io/docsrs/classification?logo=docsdotrs&label=docs.rs)](https://docs.rs/classification) | [![downloads](https://img.shields.io/crates/d/classification?logo=rust&label=downloads)](https://crates.io/crates/classification) |
| [`dhd-thesaurus`](https://crates.io/crates/dhd-thesaurus) | The DHD Diagnosethesaurus and Verrichtingenthesaurus reader | [![crates.io](https://img.shields.io/crates/v/dhd-thesaurus?logo=rust&label=crates.io)](https://crates.io/crates/dhd-thesaurus) | [![docs.rs](https://img.shields.io/docsrs/dhd-thesaurus?logo=docsdotrs&label=docs.rs)](https://docs.rs/dhd-thesaurus) | [![downloads](https://img.shields.io/crates/d/dhd-thesaurus?logo=rust&label=downloads)](https://crates.io/crates/dhd-thesaurus) |
| [`gstandaard`](https://crates.io/crates/gstandaard) | The G-Standaard (Z-Index) product ladder reader | [![crates.io](https://img.shields.io/crates/v/gstandaard?logo=rust&label=crates.io)](https://crates.io/crates/gstandaard) | [![docs.rs](https://img.shields.io/docsrs/gstandaard?logo=docsdotrs&label=docs.rs)](https://docs.rs/gstandaard) | [![downloads](https://img.shields.io/crates/d/gstandaard?logo=rust&label=downloads)](https://crates.io/crates/gstandaard) |
| [`labcodeset`](https://crates.io/crates/labcodeset) | The Nederlandse Labcodeset publication reader | [![crates.io](https://img.shields.io/crates/v/labcodeset?logo=rust&label=crates.io)](https://crates.io/crates/labcodeset) | [![docs.rs](https://img.shields.io/docsrs/labcodeset?logo=docsdotrs&label=docs.rs)](https://docs.rs/labcodeset) | [![downloads](https://img.shields.io/crates/d/labcodeset?logo=rust&label=downloads)](https://crates.io/crates/labcodeset) |
| [`icd11`](https://crates.io/crates/icd11) | ICD-11 entities from the WHO ICD-API local deployment, cached and read | [![crates.io](https://img.shields.io/crates/v/icd11?logo=rust&label=crates.io)](https://crates.io/crates/icd11) | [![docs.rs](https://img.shields.io/docsrs/icd11?logo=docsdotrs&label=docs.rs)](https://docs.rs/icd11) | [![downloads](https://img.shields.io/crates/d/icd11?logo=rust&label=downloads)](https://crates.io/crates/icd11) |
| [`rxnorm-rrf`](https://crates.io/crates/rxnorm-rrf) | The RxNorm Rich Release Format reader and typed row model | [![crates.io](https://img.shields.io/crates/v/rxnorm-rrf?logo=rust&label=crates.io)](https://crates.io/crates/rxnorm-rrf) | [![docs.rs](https://img.shields.io/docsrs/rxnorm-rrf?logo=docsdotrs&label=docs.rs)](https://docs.rs/rxnorm-rrf) | [![downloads](https://img.shields.io/crates/d/rxnorm-rrf?logo=rust&label=downloads)](https://crates.io/crates/rxnorm-rrf) |
| [`fhir-terminology`](https://crates.io/crates/fhir-terminology) | The FHIR terminology operations over the code system provider seam | [![crates.io](https://img.shields.io/crates/v/fhir-terminology?logo=rust&label=crates.io)](https://crates.io/crates/fhir-terminology) | [![docs.rs](https://img.shields.io/docsrs/fhir-terminology?logo=docsdotrs&label=docs.rs)](https://docs.rs/fhir-terminology) | [![downloads](https://img.shields.io/crates/d/fhir-terminology?logo=rust&label=downloads)](https://crates.io/crates/fhir-terminology) |

## Part of FerroHEALTH

FerroTERM is one of five [FerroHEALTH](https://ferrohealth.eu) servers.
Each does one job and reaches the others only over published standards:
FerroEHR stores the record, FerroBRIDGE translates it to FHIR and the OMOP
research model, FerroFED connects records across organisations and borders,
FerroPIX matches patient identities, and FerroTERM serves the code systems.
Any FHIR client can use FerroTERM.

## Documentation

- [The FerroTERM book](https://ferroterm.eu/docs/): evaluate, integrate,
  operate and contribute, and the
  [FerroHEALTH book](https://ferrohealth.eu/docs/) for what the family
  shares
- [What FerroTERM is](https://ferroterm.eu/docs/evaluate/what-ferroterm-is.html),
  [architecture at a glance](https://ferroterm.eu/docs/evaluate/architecture.html)
  and [how it compares](https://ferroterm.eu/docs/evaluate/comparison.html)
- [Benchmarks](https://ferroterm.eu/docs/evaluate/benchmarks.html), the
  [changelog](CHANGELOG.md) and the
  [GitHub releases](https://github.com/FerroHEALTH/FerroTERM/releases)

## Support and contributing

- [Support](SUPPORT.md) and the [security policy](SECURITY.md)
- [Contributing](CONTRIBUTING.md), [code of conduct](CODE_OF_CONDUCT.md),
  [governance](GOVERNANCE.md), [maintainers](MAINTAINERS.md) and the
  [AI statement](AI_STATEMENT.md)

## Licence

Business Source License 1.1 ([LICENSE](LICENSE)): free outside production
and for non-commercial production use, a commercial licence from Cadasto
B.V. for other production use, and Apache License 2.0 four years after each
version. The open-format reader crates (`rf2`, `sct-ecl`, `sct-scg`,
`loinc`, `rxnorm-rrf`, `icd11`, `classification`, `gstandaard`,
`labcodeset` and `dhd-thesaurus`) are MIT OR Apache-2.0 from their next
release on. The code systems keep their own licences, and the
[licensing page](https://ferroterm.eu/docs/evaluate/licensing.html) says
which applies to you.
