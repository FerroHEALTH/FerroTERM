<!-- SPDX-FileCopyrightText: Cadasto B.V. -->
<!-- SPDX-License-Identifier: BUSL-1.1 -->

# Serving an HL7 version 2 interface

**Audience:** operators who run FerroTERM beside an interface that reads HL7
version 2 messages, such as FerroBRIDGE, and turns them into FHIR.

Such an interface asks two things for each message: which FHIR code stands
for a code of an HL7 table, and which code system a short name such as `LN`
means. HL7 publishes both answers under CC0 1.0, and the server image carries
them.

<!-- toc -->

## Turn it on

The `compose.yaml` of a release serves it with no setting: start the server
as [Install and run](install.md) shows. Anywhere else, name the directory in
the image:

```yaml
environment:
  FERROTERM__TERMINOLOGY__CODE_SYSTEMS: /usr/share/ferroterm/hl7v2
```

- **With packages of your own:** list the paths with commas between them, this
  one among them.
- **With the synchronisation overlay:** `compose.sync.yaml` names the
  directory the service writes and nothing else. Add this path there unless
  the national service sends HL7 Terminology itself.
- **From the binary:** import HL7's packages with
  [`ferroterm-build --fhir-package`](loading-snomed.md#loading-the-myhealtheu-master-value-sets-catalogue).

## Check it

A final result (`F` in table 0085) is the FHIR status `final`:

```sh
curl -s 'http://localhost:8080/r4/ConceptMap/$translate?url=http://hl7.org/fhir/uv/v2mappings/ConceptMap/table-hl70085-to-observation-status&system=http://terminology.hl7.org/CodeSystem/v2-0085&code=F'
```

`LN` is LOINC, so the entry this finds holds the address `http://loinc.org`:

```sh
curl -s 'http://localhost:8080/r4/NamingSystem?kind=codesystem&value:exact=LN'
```

openEHR's names work the same way: `SNOMED-CT`, `LOINC` and `ICD10`.

A code HL7 maps to nothing answers `result` `false` and names no code. The
interface then keeps what the sender wrote.

### A result that is not final yet

HL7's map of table 0085 gives eight result statuses no FHIR status. FerroTERM
adds a map of its own for five of them, beside HL7's:

| Code | What it says | FHIR status |
|---|---|---|
| `R` | entered, not verified | `preliminary` |
| `S` | partial | `preliminary` |
| `I` | the specimen is in the laboratory, the result is pending | `registered` |
| `V` | final, reviewed and confirmed | `final` |
| `B` | final, with information added | `amended` |

These five are our reading, not HL7's, and each says so in its comment. HL7's own
rows stand in the map as HL7 wrote them. `N`, `O` and `U` have no status in
either: the first two are no result, and `U` changes one sent before.

```sh
curl -s 'http://localhost:8080/r4/ConceptMap/$translate?url=https://ferroterm.eu/fhir/v2mappings/ConceptMap/table-hl70085-result-to-observation-status&system=http://terminology.hl7.org/CodeSystem/v2-0085&code=R'
```

## What became of an openEHR order

An openEHR record says what became of an order as the state a later step led
to: code 524 is "initial", 532 is "completed". The same directory in the image
holds openEHR's code system of these ten states and two maps from it, one for
any FHIR request and one for a prescription:

| State | FHIR `request-status` | FHIR `medicationrequest-status` |
|---|---|---|
| 524 initial, 526 planned, 529 scheduled, 245 active | `active` | `active` |
| 527 postponed, 530 suspended | `on-hold` | `on-hold` |
| 528 cancelled | `revoked` | `cancelled` |
| 531 aborted | `revoked` | `stopped` |
| 532 completed | `completed` | `completed` |
| 533 expired | none | none |

The pairs are FerroTERM's reading of the definitions. Neither openEHR nor HL7
publishes such a map, and each row gives its reason as a comment. An expired
order may be done, cancelled or never begun, and no status of FHIR says that,
so the answer is `result` `false`. A map says what one state is. Which step of
an order counts is for the interface to decide.

```sh
curl -s 'http://localhost:8080/r4/ConceptMap/$translate?url=https://ferroterm.eu/fhir/openehr/ConceptMap/openehr-instruction-states-to-request-status&system=https://specifications.openehr.org/fhir/codesystem-instruction_states&code=532'
```

A deployment that already names `/usr/share/ferroterm/hl7v2` serves them with no
change. One that names only paths of its own adds this one.

## Your laboratory's own test names

An analyser names a test by its maker's own code. Which LOINC code that is,
you know, or the maker does: ask for the LIVD file of your instrument.
FerroTERM ships no such list.

Put the file in `./releases` beside `compose.yaml` and load it with one
command. You give two addresses of your own: one for the instrument's codes
and one for the map.

```sh
docker compose run --rm build \
  --lab-tests /releases/analyser-1.xlsx \
  --lab-system https://lab.example.org/analyser-1 \
  --lab-map https://lab.example.org/ConceptMap/analyser-1
docker compose kill --signal HUP ferroterm
```

The second command has the server read the list. It answers at once with the
new list, or keeps the old one when something is wrong. Give the interface
the same two addresses: it asks for a code of the first through the second.

### The files it takes

| File | What is read |
|---|---|
| A LIVD workbook (`.xlsx`) | the worksheet `LOINC mapping` |
| A delimited export (`.csv`), or a table of your own | the columns below |
| A LIVD Bundle (`.json`, HL7's FHIR form) | its map, joined to the code the instrument sends |
| Your own FHIR R4 `ConceptMap` (`.json`) | the map as you wrote it; its `url` and source are the two addresses |

A table needs three columns, by the names LIVD gives them: `Vendor Analyte
Code` (what the instrument sends), `Vendor Analyte Name` and `LOINC term`
(empty when there is none; `LOINC Code` is read too). With these, the build
also reads:

- **To help you choose:** `Vendor Specimen Description`, `Vendor Result
  Description`, `Vendor Comment` and `LOINC Long Name`.
- **For the version:** `Publication Version ID`. Without it, add
  `--lab-version`.
- **For the instrument:** `Manufacturer` and `Model`. When a file covers
  several models the build lists them, and you name one with `--lab-model`,
  since two models may use one code for two tests.

A wrong file is refused whole, with each row that is wrong, and the list you
had stays.

### One code, two LOINC codes

A maker may list one test with several LOINC codes, for example one for each
unit. LIVD leaves that choice to a person, so FerroTERM does not guess. The
build names each such test with its rows:

```text
  1069 Glucose
    <first LOINC code> <its name> (row 7: Serum, mmol/L)
    <second LOINC code> <its name> (row 8: Serum, mg/dL)
```

Until you choose, a translation answers both, and an interface that needs one
takes neither. Choose the one your instrument reports by adding
`--lab-choose 1069=<LOINC code>`, once for each test.

### What is loaded now

The map is a resource like any other, and a record beside it says which file
it came from, with its sha256, and when:

```sh
curl -s 'http://localhost:8080/r4/ConceptMap?url=https://lab.example.org/ConceptMap/analyser-1'
curl -s 'http://localhost:8080/r4/Provenance?target=https://lab.example.org/ConceptMap/analyser-1%7C<version>'
```

A new list under the same `--lab-map` takes the place of the old one.

### LOINC beside it

A translation works without LOINC. With LOINC loaded, the server also checks
that each code exists and gives its name. Download the release from
<https://loinc.org/downloads/> with a free account and accept its licence,
then build it once ([Loading LOINC](loading-snomed.md)):

```sh
docker compose run --rm build --loinc /releases/Loinc_2.83.zip
```

A LIVD file carries LOINC content too, so LOINC's terms hold for it
(<https://loinc.org/license/>).

## What it costs

An interface sends the codes of one message as one `batch`. For a laboratory
message with ten results that is 32 translations, and the server answers them in
one go:

| Half of the batches within | 95 of 100 within | 99 of 100 within |
|---|---|---|
| 1.2 ms | 1.3 ms | 1.5 ms |

- **Memory:** about 35 MB more than without the content.
- **Start-up:** less than one second in all, the content included.

These figures come from the [performance gate](../contribute/performance-gate.md)
of 2026-12-24, over 1,000 batches at 50 requests a second, sent from the same
machine: a GitHub runner with 4 virtual processors of an AMD EPYC 9V74 and 16 GB
of memory. The server also held a test edition of 50,000 concepts. The gate
measures the batch on every change to the server and refuses one that makes it a
quarter slower. Over a network, the time of the network comes on top.

## What is in it

| Directory | From | Holds |
|---|---|---|
| `hl7.terminology.r4` | HL7 Terminology 7.5.0 | the version 2 tables with their value sets, the other systems the maps name, five systems beside them, and the registry entries (`NamingSystem`) of code systems and organisations |
| `hl7.fhir.uv.v2mappings` | HL7's v2-to-FHIR guide 1.0.0 | the maps from a table to FHIR |
| `corrections` | FerroTERM and FerroBRIDGE | seven entries that correct a published one, each saying which |
| `openehr.terminology` | openEHR's terminology 3.1.0, CC BY-SA 3.0 | the code system of the instruction states, written from FHIR XML as JSON, with openEHR's licence |
| `openehr.maps` | FerroTERM | the two maps from those states to FHIR |

HL7's resources are there byte for byte. The corrections are few and each has a
report:

- **Short names:** HL7 table 0396 names `LN`, `UCUM` and `SCT`, and no
  registry entry says which address they stand for. The three entries are
  HL7's own with that name added
  ([FerroBRIDGE #3083](https://github.com/FerroHEALTH/FerroBRIDGE/issues/3083)).
- **openEHR's names:** a record in openEHR calls a system `SNOMED-CT`,
  `LOINC` or `ICD10`, and no registry entry of HL7 says so. The name is
  added to the entry of the system
  ([#2050](https://github.com/FerroHEALTH/FerroTERM/issues/2050)). HL7 retired
  its entry for ICD-10 and put none in its place, and a client that follows
  FHIR passes a retired entry over. This one is FerroTERM's own and active
  ([#2063](https://github.com/FerroHEALTH/FerroTERM/issues/2063)).
- **Mobile telephone:** the guide maps `CP` of table 0202 to a use where a
  kind of contact is asked. Two maps put it right
  ([FerroBRIDGE #1764](https://github.com/FerroHEALTH/FerroBRIDGE/issues/1764)).

The five systems beside the maps are `condition-clinical`,
`v3-ParticipationType`, `admit-source`, `discharge-disposition` and
`immunization-origin`. An interface asks which code lies under another, or
translates from them to OMOP.

## What is left out

FerroTERM distributes no SNOMED CT content, so four maps of the guide are
missing, because they list SNOMED CT codes:

| HL7 table | Holds |
|---|---|
| 0165 | administration method |
| 0276 | appointment reason |
| 0443 | provider role |
| 0488 | specimen collection method |

A code of these tables is not translated: `$translate` answers `result`
`false` and says that it does not know the map. If you hold a SNOMED CT
licence, take the four files from HL7's own package into a directory beside
`compose.yaml`:

```sh
mkdir -p hl7v2-snomed
curl -fsSL https://packages.fhir.org/hl7.fhir.uv.v2mappings/1.0.0 \
  | tar -xz -C hl7v2-snomed --strip-components=1 \
    package/ConceptMap-table-hl70165-to-sct.json \
    package/ConceptMap-table-hl70276-to-sct.json \
    package/ConceptMap-table-hl70443-to-v3-participationtype.json \
    package/ConceptMap-table-hl70488-to-v2-0488.json
```

Mount the directory read-only and name both paths:

```yaml
environment:
  FERROTERM__TERMINOLOGY__CODE_SYSTEMS: /usr/share/ferroterm/hl7v2,/data/hl7v2-snomed
volumes:
  - ./hl7v2-snomed:/data/hl7v2-snomed:ro
```

Take the four files alone. The server refuses to start when two loaded files
carry the same id, and the rest of the package is in the image already.
