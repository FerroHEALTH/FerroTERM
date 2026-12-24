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

A code HL7 maps to nothing answers `result` `false` and names no code. The
interface then keeps what the sender wrote.

## What is in it

| Directory | From | Holds |
|---|---|---|
| `hl7.terminology.r4` | HL7 Terminology 7.5.0 | the version 2 tables with their value sets, the other systems the maps name, and the registry entries (`NamingSystem`) of code systems and organisations |
| `hl7.fhir.uv.v2mappings` | HL7's v2-to-FHIR guide 1.0.0 | the maps from a table to FHIR |
| `corrections` | FerroTERM and FerroBRIDGE | five entries that correct a published one, each saying which |

HL7's resources are there byte for byte. The corrections are few and each has a
report:

- **Short names:** HL7 table 0396 names `LN`, `UCUM` and `SCT`, and no
  registry entry says which address they stand for. The three entries are
  HL7's own with that name added
  ([FerroBRIDGE #3083](https://github.com/FerroHEALTH/FerroBRIDGE/issues/3083)).
- **Mobile telephone:** the guide maps `CP` of table 0202 to a use where a
  kind of contact is asked. Two maps put it right
  ([FerroBRIDGE #1764](https://github.com/FerroHEALTH/FerroBRIDGE/issues/1764)).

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
