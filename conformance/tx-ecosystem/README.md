<!-- SPDX-FileCopyrightText: Cadasto B.V. -->
<!-- SPDX-License-Identifier: BUSL-1.1 -->

# The HL7 terminology ecosystem suite

The suite (<https://build.fhir.org/ig/HL7/fhir-tx-ecosystem-ig/>) groups its
cases into modes, and a run picks one. This directory holds one committed pass
list per mode and served surface: the tests FerroTERM passes, one name per
line, sorted. CI runs the suite with the FHIR Validator's `txTests` command
(`scripts/checks/tx-ecosystem.sh`, the validator and the suite commit pinned
there) and fails when a listed test stops passing. A test that starts passing
is printed by the script; add it to the list in the same change that earns it.
`total.txt` records the number of cases the `general` mode runs; the script
fails when a run disagrees with it. `ci-modes.tsv` records, for each other mode
CI runs, the cases it runs, and `hand-run.tsv` records, for each mode measured
by hand, the cases the run ran, the day it was measured and why CI does not
run it; the script fails a mode run whose count differs from its row.
`scripts/checks/conformance-badges.sh` turns the lists, the total and the two
mode tables into the README's badges at site build time, each badge its count
alone, writes the book's table of hand runs from `hand-run.tsv`, and fails
when the table below disagrees with them.

`not-applicable.tsv` lists, per surface and mode, the cases a run counts
that do not apply there, each with its reason. `gated` rows are the cases
whose own `mode` or `version` gate makes the runner skip them in that mode's
run: the `general` ones, the 11 `loinc` cases that declare
`"mode": "tx.fhir.org"`, and the `version`-gated `UCUM` and `bugs` cases of
the `tx.fhir.org` mode. The CI modes declare no gated case at the suite pin.
`r4b-surface` rows are the cases that fail on `/r4b` only because the suite
targets R4 and R5 (the IG's `r4.md`) and leaves `$version$` unsubstituted
there: eleven `general` cases, and the `metadata` case of every mode run on
`/r4b`. The script fails a run whose skips differ from its `gated` rows
(#1562), and any run in which an `r4b-surface` case passes or is missing. Each
badge counts these cases out of its fraction, and the book's conformance
page names each surface's count of them; the script fails the page when it
differs from the file (#1544; the upstream report is #1380).

`upstream.tsv` lists, per surface and mode, the failing cases an open
`upstream-report` issue holds, each with that issue. A badge whose every
failing case that applies is held reads yellow-green; any other failing case
keeps it yellow. The script fails a run in which a held case passes or is
missing, and `scripts/checks/upstream-rows.sh` fails CI when a row names an
issue that is closed, unknown or not an `upstream-report` (#1545).

`not-claimed.tsv` lists the modes FerroTERM runs and measures but does not
claim, each with its reason: `omop`, whose requirements the IG makes
conditional on the mode and which the lane measures over a fixture built from
the suite's own files, and
`tx.fhir.org`, which the suite's own `tests/readme.md` calls the reference
server's internal QA. Their badges read `n/a` with the reason, and the book's
table of badge counts gives what each run passed.

## What is committed, per mode

The `general` rows were recorded on 2026-12-06 with validator 7.0.8 and suite
`54ae12377c4b6d8d558a655b9ad23b88556dfd06` (test cases 1.12.0). Every
mode run also carries the two mode-independent `metadata` cases and the 11
`closure` cases, so a mode's count is 13 above the suite's own. The `snomed`,
`mimetypes`, `omop`, `icf` and `icd-11` rows are held by their CI lanes
(`.github/workflows/tx-ecosystem-modes.yml`), `snomed` over the suite's test
edition, `icf` over the ICF `CodeSystem` resources of `fhir.tx.support` 1.0.5,
and `icd-11` over the three artifacts built from the WHO ICD-API local
deployment of release 2026-01 in English, Spanish and French; their lanes ran
on the same suite on 2026-12-06. The `loinc` and `tx.fhir.org` rows were
measured by hand on 2026-12-01 on suite `9c2bbce` (test cases 1.11.0) with
validator 7.0.8, over an artifact built from the full LOINC 2.83 release
(`Loinc_2.83.zip`). Until the next hand run their badges name 1.11.0, and
their rows in `not-applicable.tsv` are the ones that run checked.

| mode | surface | pass list | passed of ran | needs | open failures |
|---|---|---|---|---|---|
| `general` | `/r4b` | `passing.txt` | 962 of 1115 | nothing | #1068, #1069, #1376, #1107, #507, #349, #1330, #1723, #1725, #1726, #1729, #1730, #1733, #1734 (the breakdown on the book's conformance page) |
| `general` | `/r4` | `passing-r4.txt` | 977 of 1115 | nothing | #1068, #1069, #1376, #1107, #507, #349, #1330, #1723, #1725, #1726, #1729, #1730, #1733, #1734 (the breakdown on the book's conformance page) |
| `general` | `/r5` | `passing-r5.txt` | 977 of 1115 | nothing | #1068, #1069, #1376, #1107, #507, #349, #1330, #1723, #1725, #1726, #1729, #1730, #1733, #1734 (the breakdown on the book's conformance page) |
| `snomed` | `/r4b` | `passing-snomed.txt` | 345 of 394 | the suite's SNOMED CT test edition, with `terminology.default_language = "en-US"` (the script sets it) | #1419, #349, #1547, #1068, #1380, #1730, #1740 |
| `icd-11` | `/r4b` | `passing-icd-11.txt` | 122 of 147 | the three ICD-11 artifacts | #1391, #1068, #1380, #1690, #1691, #1730, #1739 |
| `icf` | `/r4b` | `passing-icf.txt` | 81 of 96 | the standalone ICF releases | #1330, #1376, #1068, #1380 |
| `loinc` | `/r4b` | `passing-loinc.txt` | 62 of 110 | a LOINC release, measured on test cases 1.11.0 | #1383, #1068, #1380 |
| `loinc` | `/r5` | `passing-r5-loinc.txt` | 63 of 110 | a LOINC release, measured on test cases 1.11.0 | #1383, #1068 |
| `tx.fhir.org` | `/r4b` | `passing-tx.fhir.org.txt` | 29 of 189 | a LOINC release, measured on test cases 1.11.0 | #1384, #1068, #1380 |
| `tx.fhir.org` | `/r5` | `passing-r5-tx.fhir.org.txt` | 31 of 189 | a LOINC release, measured on test cases 1.11.0 | #1384, #1068 |
| `mimetypes` | `/r4b` | `passing-mimetypes.txt` | 47 of 59 | nothing | #1068, #1380 |
| `omop` | `/r4b` | `passing-omop.txt` | 24 of 40 | a fixture built from the suite's omop files | #1364, #1754, #1768, #1068, #1380 |

CI runs `general` on every push, on all three surfaces, and the modes of
`ci-modes.tsv` weekly and on demand, each lane fetching its content from its
public source, checking its pinned sha256 and deleting it at the end of the
run. A lane's public log carries case names and counts only: a regression is
named, and its message stays in the run's deleted output. The modes of `hand-run.tsv` are run by hand before a release and their
lists are refreshed in the same change.

## What each mode needs to run

- **`general`** needs nothing to run: the runner supplies every code system and
  value set the cases declare in their own setup. Four of them reach past that
  setup for terminology the FHIR specification defines
  (<https://hl7.org/fhir/R4B/terminologies-systems.html>), which the server
  serves itself.
- **`snomed`** needs the suite's own SNOMED CT test edition: the small
  subontology the IG repository ships under `tx-source/snomed` (at
  `9c2bbce`), which its `readme.md` says "must be imported with a specific
  URI `http://snomed.info/xsct/31000003106/version/20250909`". Build it with
  `ferroterm-build --rf2 <a directory holding Snapshot/ with its Terminology
  and Refset folders> --rf2-unpublished` and run `--mode snomed --index
  <artifact>`; `scripts/checks/tx-ecosystem-mode.sh --mode snomed` does all of
  it. It is SNOMED CT content under SNOMED International's licence (its
  `Readme.txt`), so it is fetched for the run and never committed.
- **`icd-11`** needs the three ICD-11 artifacts built from the WHO ICD-API
  local deployment (`--mode icd-11 --index <mms>,<icf>,<entity>`);
  `scripts/checks/tx-ecosystem-mode.sh --mode icd-11` starts the container by
  digest under WHO's terms (section 2.3 of the ICD-11 Terms of Use and License
  Agreement), walks it and deletes the cache. It runs the image as
  `linux/amd64`, so a hand run needs an amd64 host or amd64 emulation;
  `CONTAINER=podman` picks podman over docker. Test cases 1.11.0 rewrite it (132
  cases) against the IG's own `icd-11.md`. `post-coordination-metadata` and
  the `classificationCode` output are served (#1605, #1607), as are the
  `classificationCode` property of an expansion entry and a cluster member's
  own qualifiers inside its `value` (#1681). The cases still open are the
  ones #1391 lists. Two cases are held by upstream reports: `expand-adhoc-enum`
  expects the title where the value set fixes its own display, "the text to
  display to the user for this concept in the context of this valueset"
  (`ValueSet.compose.include.concept.display`, #1690), and
  `expand-pcs-filter-code` expects the echoed `filter` in lower case where the
  request sent it in upper case (#1691).
- **`icf`** (70 cases, and `icf-ec` with 13) needs the standalone ICF releases
  of `icf.md`, `http://hl7.org/fhir/sid/icf` `2001a` and `2017a`, in a
  directory `FERROTERM__TERMINOLOGY__CODE_SYSTEMS` names. They come as
  `CodeSystem` resources in the `fhir.tx.support` package, under WHO's terms,
  and FerroTERM ships none of them. Every `icf` case passes. Of `icf-ec`, the
  three `$lookup` cases want a top-level `definition` (#1330), a designation
  `source` (#1376), or a qualified code without the `notSelectable` that
  `icf.md` gives it and a `used-supplement` for a global supplement that
  contributes nothing (#1376). Two send `useSupplement` on
  `CodeSystem/$validate-code`, which #1547 accepts once `fhir-types` declares
  it.
- **`loinc`** needs a LOINC artifact (`--mode loinc --index <loinc>`), since
  the release needs a LOINC account. Test cases 1.11.0 moved the LOINC cases
  here from `tx.fhir.org`, and every request names LOINC 2.83. #1383
  clusters what stays open by cause.
- **`tx.fhir.org`** runs over the same LOINC artifact. The suite's own
  `tests/readme.md` says this mode is "for tests that are intended to be and
  written specifically for tx.fhir.org - internal QA. There is no need for
  other servers to pass these tests". The section below clusters what stays
  open.
- **`mimetypes`** needs nothing: BCP 13 is served from the vendored IANA media
  types registry. What stays open is the cross-mode `closure` and `/r4b`
  `metadata` cases.
- **`omop`** needs the OMOP standardized vocabularies, which OHDSI distributes
  through Athena under per-vocabulary licences. No public source allows CI to
  load them, so the lane builds a fixture from the suite's own omop files
  (`scripts/checks/omop-suite-fixture.sh`): the concepts those files name, in
  the run's temporary directory alone, and `ferroterm-build --omop` serves it
  (#1748). Its setup ValueSet states no `ValueSet.status`, so the expansions
  the suite expects carry none (#1364); `omop-lookup-code3` expects a deleted
  concept to be active (#1754); `translate-loinc-implicit` names its map
  under a second name in `used-conceptmap` (#1768), and its LOINC target is
  not validated on the lane, which loads no LOINC release by the licensing
  rule.
- **Every mode** also runs the 11 `closure` cases (#1068) and, on `/r4b`, the
  `metadata` case the suite writes for R4 (#1380).

## The `tx.fhir.org` mode, clustered by cause

160 cases stay open on `/r4b` and 158 on `/r5`. Beyond the 11 `closure`
cases and the `/r4b` `metadata` case, #1384 holds the clusters that go past
the IG's requirements:

- **61 cases call `ValueSet/$compare`** (the `compare` and `related2` suites).
  The IG says `$compare` is "**not** a requirement for registration in the
  ecosystem" (`requirements.md` §$compare at `9c2bbce`), and no FHIR
  version's core package declares the operation.
- **26 `langcodes` `$validate-code` cases**: 14 send `system` on
  `CodeSystem/$validate-code`, which every version declares as an output only
  (#349), and 12 forbid the `version` output that R5 declares.
- **`langcodes/expand-lang-language` and `-both`** expand as the IG requires
  and differ only on the wording of `valueset-unclosed-reason`.
- **`extension-codes-3166` (6)** want ISO 3166's user-assigned codes as a
  reserved code space of the server's ISO 3166 system.
- **`bugs`, `UCUM` and `tx.fhir.org`** are the reference server's regression
  corpora: SNOMED CT, CPT, NDC and HGVS content this run does not serve, and
  that server's own data and wording (ISO 3166 totals and versions, composed
  BCP 47 displays, UCUM canonical forms and designations).

The IG's own BCP 47 expansion rules are served: a `region` or a `script`
filter alone answers `too-costly`, and all language codes expand to the
common-languages value set, marked unclosed. `langcodes/expand-lang-script`
left the pass lists for it: the case expects `not-supported`, where the IG
says a `script` filter alone "SHALL answer `too-costly`" (`requirements.md`
at `9c2bbce`, IETF Language Codes). `expand-langcodes-all` differs on the
unversioned `used-codesystem`, the `total` and some displays. #1384 records
both.

## Known failures that cut across every mode

- **Nine cases send a parameter the operation does not declare.** Seven send
  `version` on `ValueSet/$validate-code`, which declares `systemVersion` and
  `valueSetVersion` as its inputs and `version` only as an output; one sends
  `limit` on `$expand`, declared in the specification only on
  `Observation/$stats`; one sends `allowMaximumSizeExpansion`, declared
  nowhere. The IG's own requirements page asks for none of the three and
  requires `count` for `$expand` instead. So each answers 400 before the
  behaviour the case is about is reached. #349 holds the adjudication.
- **The `metadata` case fails on `/r4b`.** It asserts
  `CapabilityStatement.fhirVersion` is `4.0.1`; `/r4b` correctly reports
  `4.3.0`. It is on the `/r4` and `/r5` lists and off every `/r4b` one, and
  `not-applicable.tsv` counts it out of every badge on `/r4b` (#1380).

## What the `general` mode still holds open

The book's conformance page (`website/book/src/evaluate/conformance.md`,
"Where the remaining cases stand") breaks down every `general` case that
does not pass, per surface, and each row names its open issue or its gate.
