<!-- SPDX-FileCopyrightText: Cadasto B.V. -->
<!-- SPDX-License-Identifier: BUSL-1.1 -->

# Conformance

The badges on the repository's README show how much of the HL7 terminology
ecosystem test suite each served FHIR version passes:

![tx-ecosystem R4](https://img.shields.io/endpoint?url=https%3A%2F%2Fferroterm.eu%2Fconformance%2Fr4.json)
![tx-ecosystem R4B](https://img.shields.io/endpoint?url=https%3A%2F%2Fferroterm.eu%2Fconformance%2Fr4b.json)
![tx-ecosystem R5](https://img.shields.io/endpoint?url=https%3A%2F%2Fferroterm.eu%2Fconformance%2Fr5.json)

## What the suite is

The [HL7 terminology ecosystem implementation guide](https://hl7.org/fhir/uv/tx-ecosystem/)
publishes the test cases the FHIR Validator uses against terminology servers.
FerroTERM runs the suite's `general` mode with the FHIR Validator's `txTests`
command against a release build of the server, once per served FHIR version
(`/r4`, `/r4b`, `/r5`), on every pull request and every push to `main`. The
suite's commit, its test case version, and the validator version are pinned in
`docs/VERSIONS.md` and in `scripts/checks/tx-ecosystem.sh`.

## What the numbers mean

A badge reads `passed / total`. `passed` is the number of cases on the
committed pass list for that version (`conformance/tx-ecosystem/passing*.txt`
in the repository); `total` is the number of cases the suite ran. Continuous
integration fails when a listed case stops passing, and a case joins the list
in the same change that makes it pass, so the badge never says more than CI
has verified. The site regenerates the badge data from those lists on every
deploy.

The pass lists are the honest state, not a ceiling: the remaining cases and
their clusters are tracked on the issue tracker, and the lists grow with the
work. The suite's other modes (SNOMED CT, ICD-11, LOINC and more) have their
own lists beside the general ones, described [below](#the-other-modes).

## Where the remaining cases stand

The `general` mode counts 805 cases on every surface. With suite `9c2bbce`
and validator 7.0.8, `/r4` passes 745, `/r4b` 730 and `/r5` 744. Every case
that does not pass falls into one of the rows below. None of them needs
licensed content: the cases that do (SNOMED CT, LOINC, ICD-11, OMOP) sit in
the suite's other modes, which are not in these counts.

| Why the case does not pass | Tracked in | R4 | R4B | R5 |
|---|---|---|---|---|
| **Not run on this surface.** The case is gated to another FHIR version or to the `tx.fhir.org` mode, and the runner still counts it in the 805. | [#1361](https://github.com/FerroHEALTH/FerroTERM/issues/1361), [#1380](https://github.com/FerroHEALTH/FerroTERM/issues/1380) | 5 | 9 | 9 |
| **The R4B surface.** The suite targets R4 and R5: on `/r4b` its `$version$` stands for R4's `4.0.1` (the `metadata`, `exclude` and two `contained-nested` cases), and its `!4.0` gate lets two R5-only reverse `$translate` cases run against R4B, which keeps `reverse`. | [#1361](https://github.com/FerroHEALTH/FerroTERM/issues/1361), [#1380](https://github.com/FerroHEALTH/FerroTERM/issues/1380) | 0 | 11 | 0 |
| **FerroTERM's.** The cases send `useSupplement` to `CodeSystem/$validate-code`, which FerroTERM refuses as an undeclared input; the IG's supplement rule asks for it. | [#1547](https://github.com/FerroHEALTH/FerroTERM/issues/1547) | 10 | 10 | 10 |
| **FerroTERM's.** `$lookup` of a not-selectable code leaves out the `notSelectable` property when the request asks for another (`simple-lookup-zxx`, which also expects #1069's `warning`). | [#1548](https://github.com/FerroHEALTH/FerroTERM/issues/1548) | 1 | 1 | 1 |
| **FerroTERM's.** An expansion does not report a concept the value set deprecates (`vs-deprecation`, which also expects two extensions outside their contexts, #1107). | [#1549](https://github.com/FerroHEALTH/FerroTERM/issues/1549) | 1 | 1 | 1 |
| **No published definition.** The `$lookup` cases expect a `source` part on a designation, and `ec-validate-outside` expects no `version`, which no publication defines. | [#1376](https://github.com/FerroHEALTH/FerroTERM/issues/1376) | 10 | 10 | 11 |
| The cases send `reset` or `dispose` to `$closure`, which `ConceptMap-closure` does not declare and the IG leaves unwritten; nine more `closure` cases fail because the closure the first one sets up is never made. | [#1068](https://github.com/FerroHEALTH/FerroTERM/issues/1068) | 11 | 11 | 11 |
| The cases expect concept properties (`label`, `order`) and extension placements no published definition allows. | [#1107](https://github.com/FerroHEALTH/FerroTERM/issues/1107) | 8 | 8 | 8 |
| The cases turn on `versionsMatch`, an expansion parameter no publication defines. | [#507](https://github.com/FerroHEALTH/FerroTERM/issues/507) | 8 | 8 | 8 |
| The cases expect R5's `$lookup` `definition` output on R4 and R4B, whose OperationDefinitions do not declare it. | [#1330](https://github.com/FerroHEALTH/FerroTERM/issues/1330) | 4 | 4 | 0 |
| The cases send an input the operation does not declare (`codingX` in a batch) and expect the reference server's own wording. | [#349](https://github.com/FerroHEALTH/FerroTERM/issues/349) | 2 | 2 | 2 |
| **Total not passing** | | 60 | 75 | 61 |

The first two rows do not apply on their surface: 5 cases on R4, 20 on
R4B and 9 on R5. Each badge counts them out of its fraction, so R4 reads
`745/800`, R4B `730/785` and R5 `744/796`, and of the 60 cases R4 does not
pass, 55 are FerroTERM's to answer for, 52 on R5 and 55 on R4B. The cases
and their reasons are listed in `conformance/tx-ecosystem/not-applicable.tsv`,
which every CI run of the suite checks against the cases the runner skipped
and the cases that fail only on R4B.

The first three rows are FerroTERM's to fix, each under its issue. The
rest are upstream reports: FerroTERM answers what the published
OperationDefinitions and extensions define, and each report names the change
upstream that would settle it. `conformance/tx-ecosystem/upstream.tsv` names
the issue that holds each of those cases, and every CI run of the suite
checks that each still runs and fails.

## The other modes

Each of the suite's other modes has its own badge, labelled `<mode> <surface>`
under the README's suite heading, which reads `passed/ran`: `ran` is the number
of cases the mode runs that apply on the surface. Every mode run carries the
suite's `metadata` case, which on `/r4b` asserts R4's `4.0.1` for the reason
the R4B-surface row above gives, so each mode's badge on `/r4b` leaves the
`metadata` case out of both numbers (`not-applicable.tsv` lists it per mode).

A mode whose content CI may fetch runs in CI, weekly and on demand
(`.github/workflows/tx-ecosystem-modes.yml`), against its committed pass list
and the count `conformance/tx-ecosystem/ci-modes.tsv` records. The lane fetches
the content from its public source, checks it against a pinned sha256, and
deletes it when the run ends; none of it is committed, cached or uploaded.
`snomed` runs this way, over the suite's own SNOMED CT test edition, with
`mimetypes`, which needs no content beyond the IANA media types registry the
server ships, `omop`, which fetches nothing because the server loads no
OMOP vocabulary, `icf`, over the ICF releases of the `fhir.tx.support`
package, and `icd-11`, over WHO's ICD-API local deployment, which the lane
starts from its image digest and walks into the three ICD-11 artifacts.

The modes CI does not run yet are measured by hand before a release. Their
counts, the day of each run and the reason are in
`conformance/tx-ecosystem/hand-run.tsv`, and the table below is written from
it:

<!-- hand-run.tsv: written by scripts/checks/conformance-badges.sh --write-tables -->
| mode | surface | ran | measured | why by hand |
|---|---|---|---|---|
| `loinc` | `/r4b` | 110 | 2026-12-01 | run over the full LOINC 2.83 release, which loinc.org gives out only behind an account login, so no CI lane can fetch it; the suite's own LOINC subset carries no licence text and 213 of the 1777 codes the cases name (#1437) |
| `loinc` | `/r5` | 110 | 2026-12-01 | run over the full LOINC 2.83 release, which loinc.org gives out only behind an account login, so no CI lane can fetch it; the suite's own LOINC subset carries no licence text and 213 of the 1777 codes the cases name (#1437) |
| `tx.fhir.org` | `/r4b` | 189 | 2026-12-01 | run over the full LOINC 2.83 release, which loinc.org gives out only behind an account login, so no CI lane can fetch it; the suite's own LOINC subset carries no licence text and 213 of the 1777 codes the cases name (#1437) |
| `tx.fhir.org` | `/r5` | 189 | 2026-12-01 | run over the full LOINC 2.83 release, which loinc.org gives out only behind an account login, so no CI lane can fetch it; the suite's own LOINC subset carries no licence text and 213 of the 1777 codes the cases name (#1437) |
<!-- end of hand-run.tsv -->

Every tx-ecosystem badge colours by the cases FerroTERM answers for: green
when all of them pass, yellow-green when every failing case that applies is
held by an open upstream report (`conformance/tx-ecosystem/upstream.tsv`,
each row naming its issue), and yellow otherwise. A mode FerroTERM does not
claim reads `n/a` with its reason (`conformance/tx-ecosystem/not-claimed.tsv`).
The table below is written from those files and the pass lists:

<!-- badge counts: written by scripts/checks/conformance-badges.sh --write-tables -->
| badge | passes | applies | not applicable | held upstream | FerroTERM's to fix |
|---|---|---|---|---|---|
| `general` `/r4` | 745 | 800 | 5 | 43 | 12 |
| `general` `/r4b` | 730 | 785 | 20 | 43 | 12 |
| `general` `/r5` | 744 | 796 | 9 | 40 | 12 |
| `snomed` `/r4b` | 326 | 377 | 1 | 11 | 40 |
| `mimetypes` `/r4b` | 40 | 51 | 1 | 11 | 0 |
| `omop` `/r4b` | 1 | not claimed | 40 of 40 | | not claimed: the IG makes the OMOP requirements conditional on the `omop` mode (`requirements.md` §OMOP), and FerroTERM loads no OMOP vocabulary |
| `icf` `/r4b` | 79 | 95 | 1 | 13 | 3 |
| `icd-11` `/r4b` | 28 | 144 | 1 | 11 | 105 |
| `loinc` `/r4b` | 62 | 109 | 1 | 11 | 36 |
| `loinc` `/r5` | 63 | 110 | 0 | 11 | 36 |
| `tx.fhir.org` `/r4b` | 29 | not claimed | 189 of 189 | | not claimed: the suite says the mode is "for tests that are intended to be and written specifically for tx.fhir.org - internal QA. There is no need for other servers to pass these tests" (`tests/readme.md`) |
| `tx.fhir.org` `/r5` | 31 | not claimed | 189 of 189 | | not claimed: the suite says the mode is "for tests that are intended to be and written specifically for tx.fhir.org - internal QA. There is no need for other servers to pass these tests" (`tests/readme.md`) |
<!-- end of badge counts -->

![tx-ecosystem snomed R4B](https://img.shields.io/endpoint?url=https%3A%2F%2Fferroterm.eu%2Fconformance%2Fsnomed-r4b.json)
![tx-ecosystem icd-11 R4B](https://img.shields.io/endpoint?url=https%3A%2F%2Fferroterm.eu%2Fconformance%2Ficd-11-r4b.json)
![tx-ecosystem icf R4B](https://img.shields.io/endpoint?url=https%3A%2F%2Fferroterm.eu%2Fconformance%2Ficf-r4b.json)
![tx-ecosystem loinc R4B](https://img.shields.io/endpoint?url=https%3A%2F%2Fferroterm.eu%2Fconformance%2Floinc-r4b.json)
![tx-ecosystem loinc R5](https://img.shields.io/endpoint?url=https%3A%2F%2Fferroterm.eu%2Fconformance%2Floinc-r5.json)
![tx-ecosystem tx.fhir.org R4B](https://img.shields.io/endpoint?url=https%3A%2F%2Fferroterm.eu%2Fconformance%2Ftx-fhir-org-r4b.json)
![tx-ecosystem tx.fhir.org R5](https://img.shields.io/endpoint?url=https%3A%2F%2Fferroterm.eu%2Fconformance%2Ftx-fhir-org-r5.json)
![tx-ecosystem mimetypes R4B](https://img.shields.io/endpoint?url=https%3A%2F%2Fferroterm.eu%2Fconformance%2Fmimetypes-r4b.json)
![tx-ecosystem omop R4B](https://img.shields.io/endpoint?url=https%3A%2F%2Fferroterm.eu%2Fconformance%2Fomop-r4b.json)

The `snomed` mode runs over the suite's own SNOMED CT test edition with
`terminology.default_language = "en-US"`, because its expected displays are the
US English preferred terms. That is a deployment's choice of language
reference set: no specification picks one, and the shipped default is `en`.

`conformance/tx-ecosystem/README.md` says what each mode needs and why its
open cases stay open.

## What the numbers are not

The suite is the ecosystem's test suite, not a certification. Passing a case
means the server answers as the suite expects; it does not make the server an
HL7-certified product, and HL7 issues no such certification for terminology
servers. Registration in the HL7 terminology ecosystem is a separate step and
will be linked from this page when it exists.

## The EHDS badges

Two badges under **EHDS (self-tested)** in the README report the European
Health Data Space terminology work. Each counts a committed corpus that a
test proves over synthetic or freely licensed data, because FerroTERM ships
no licensed content; neither is a certification or a conformity assessment.

- **MyHealth@EU MVC 10.1.0 import** counts the value sets of a synthetic
  package shaped like the CI build of the Master Value Sets Catalogue 10.1.0
  that the server answers after `ferroterm-build --fhir-package` imports it
  (`conformance/ehds/mvc-synthetic.tsv`, held to the fixture by a server
  test). The real catalogue is the operator's to load.
- **EEHRxF draft 2026-11-23 Art 6** counts the coding systems of
  the draft EEHRxF implementing act whose loader a test proves over a
  synthetic fixture, of the 16 the draft names
  (`conformance/ehds/art6-code-systems.tsv`, each row naming its test,
  checked by `scripts/checks/ehds-matrix.sh`).
