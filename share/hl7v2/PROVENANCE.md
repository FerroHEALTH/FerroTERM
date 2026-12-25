# Provenance: HL7 version 2 tables, maps and registry entries

Written by `scripts/vendor/hl7v2.sh`; never edit a file here, re-run the
script. The server image carries this directory at
`/usr/share/ferroterm/hl7v2`.

## hl7.terminology.r4

- Source: `hl7.terminology.r4` 7.5.0, <https://packages.fhir.org/hl7.terminology.r4/7.5.0>
- Package sha256: 1da3004587602c3f5120061abc2309fef1f96668a477a9964354fa9af6fa6e60
- License: CC0 1.0 (the package's `license`)
- Taken, byte for byte: every version 2 table (`CodeSystem-v2-*`,
  `ValueSet-v2-*`), every other code system and value set a map below names,
  and the `NamingSystem` entries. Also these systems, which no map names:
  condition-clinical, v3-ParticipationType, admit-source, discharge-disposition, immunization-origin
- `package.json` states no `dependencies`, here and below: a scanner reads
  them as npm packages, and those of the same name are not HL7's.
- Left out, since FHIR R4 requires a `type` they lack (#1705): NamingSystem-MeSH.json
- Left out, since a correction stands in their place: NamingSystem-icd10.json, NamingSystem-v3-loinc.json, NamingSystem-v3-snomed-CT.json, NamingSystem-v3-ucum.json

## hl7.fhir.uv.v2mappings

- Source: `hl7.fhir.uv.v2mappings` 1.0.0, <https://packages.fhir.org/hl7.fhir.uv.v2mappings/1.0.0>
- Package sha256: 49004948e7589ccc663b3df89f831b3cbf4c2dd1ef67c859633dd50cc81581a0
- License: CC0 1.0 (the package's `license`)
- Taken, byte for byte: the maps of a table (`ConceptMap-table-*`).
- Left out, since they list SNOMED CT codes: ConceptMap-table-hl70165-to-sct.json, ConceptMap-table-hl70276-to-sct.json, ConceptMap-table-hl70443-to-v3-participationtype.json, ConceptMap-table-hl70488-to-v2-0488.json

## corrections

- The `NamingSystem` entries are HL7's with one line added, the short name
  of table 0396 (<https://github.com/FerroHEALTH/FerroBRIDGE/issues/3083>) or openEHR's name of the system
  (<https://github.com/FerroHEALTH/FerroTERM/issues/2050>)
- Of these names, HL7 holds the following in an entry it retired, and the
  correction is active and FerroTERM's own
  (<https://github.com/FerroHEALTH/FerroTERM/issues/2063>): ICD10
- `ConceptMap-table-hl70085-result-to-observation-status.json` is the guide's map of table 0085
  with a target of ours for the codes R, S, I, V and B, each marked in its
  comment (<https://github.com/FerroHEALTH/FerroTERM/issues/2059>)
- The other `ConceptMap` files correct the guide's map of table 0202 and are
  FerroBRIDGE's, byte for byte, at commit 824267b4a654c0d76d8d225e3900070b5d7134b0:
  <https://github.com/FerroHEALTH/FerroBRIDGE/issues/1764>
- License: BUSL-1.1

Fetched: 2026-12-25
