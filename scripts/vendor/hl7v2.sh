#!/usr/bin/env bash
# SPDX-FileCopyrightText: Cadasto B.V.
# SPDX-License-Identifier: BUSL-1.1
# Fetches what a server needs to answer for HL7 version 2 into share/hl7v2/,
# which the server image carries at /usr/share/ferroterm/hl7v2: the version 2
# tables, HL7's own maps from those tables to FHIR, the registry entries
# that give a code system its address, and the few other systems an
# interface asks about (#2050). Every pin is a row of docs/VERSIONS.md. Re-run
# to refresh; commit the result.
#
#   scripts/vendor/hl7v2.sh           fetch and write
#   scripts/vendor/hl7v2.sh --check   check the committed tree, no network
#
# A file of HL7 is taken byte for byte or not at all. Left out are the maps
# that name SNOMED CT codes, whose content is never distributed here
# (.claude/rules/vendored-inputs.md), the maps of message structure, which
# translate no code, and the registry entries that R4 refuses. No
# specification governs the choice: our own design.
#
# corrections/ holds the few entries that correct a published one. Each says
# in its description what it corrects, and the script refuses one that HL7
# has made needless.
set -euo pipefail

cd "$(dirname "$0")/../.."
dest=share/hl7v2
readonly dest
readonly THO=hl7.terminology.r4
readonly GUIDE=hl7.fhir.uv.v2mappings
readonly REPORT=https://github.com/FerroHEALTH/FerroBRIDGE/issues/3083

# The short names of HL7 table 0396 that no registry entry states, each with
# the entry it belongs to.
readonly MNEMONICS=('LN v3-loinc' 'SCT v3-snomed-CT' 'UCUM v3-ucum')
# openEHR's names of three code systems, each with the entry it belongs to:
# the table of terminology identifiers in the RM 1.1.0 Support Information
# Model (SNOMED-CT, LOINC) and BASE 1.1.0 Base Types, TERMINOLOGY_ID (ICD10).
readonly OPENEHR=('SNOMED-CT v3-snomed-CT' 'LOINC v3-loinc' 'ICD10 icd10')
readonly OPENEHR_REPORT=https://github.com/FerroHEALTH/FerroTERM/issues/2050
readonly RETIRED_REPORT=https://github.com/FerroHEALTH/FerroTERM/issues/2063
# Systems no map of a table names: two whose hierarchy an interface asks for,
# and three the FHIR to OMOP guide 2.0.0 maps from.
readonly SYSTEMS=(condition-clinical v3-ParticipationType admit-source discharge-disposition immunization-origin)
# FerroBRIDGE's corrections of the guide's map of table 0202.
readonly TELEPHONE=(
  ConceptMap-table-hl70202-equipment-to-contact-point-system.json
  ConceptMap-table-hl70202-to-contact-point-use.json
)

# The result statuses of HL7 table 0085 the guide's map leaves without a FHIR
# status, each with the one it gets and what decides it. No specification maps
# them: our own reading of the two definitions. A result nobody verified never
# reads as final. N and O are no result and U changes one sent before, so the
# three stay without a target.
readonly STATUS_MAP=ConceptMap-table-hl70085-to-observation-status.json
readonly STATUSES=(
  'R preliminary not verified is a result whose data may be incomplete or unverified'
  'S preliminary partial results are data that may be incomplete'
  'I registered a pending result is registered and has no value yet'
  'V final a final result that was confirmed stays final'
  'B amended information added to a final result is new information after final'
)
readonly STATUS_REPORT=https://github.com/FerroHEALTH/FerroTERM/issues/2059

# check: the tree holds the three packages, no code of a licensed system, and
# no entry twice.
check() {
  local found id
  for found in "$dest/$THO" "$dest/$GUIDE" "$dest/corrections"; do
    if [[ "$(jq -r '.fhirVersions[0]' "$found/package.json")" != 4.0.1 ]]; then
      echo "hl7v2: $found is no FHIR R4 package" >&2
      return 1
    fi
  done
  found="$(jq -r 'select([.. | objects | select((.system? // .source? // .target? // "") | tostring
      | test("^http://(snomed\\.info|loinc\\.org)")) | select(has("concept") or has("element"))]
      | length > 0) | input_filename' "$dest"/*/*.json)"
  if [[ -n "$found" ]]; then
    printf 'hl7v2: a file lists codes of a licensed system:\n%s\n' "$found" >&2
    return 1
  fi
  id="$(jq -r 'select(.resourceType != null) | "\(.resourceType)/\(.id)"' "$dest"/*/*.json | sort | uniq -d)"
  if [[ -n "$id" ]]; then
    printf 'hl7v2: two files carry one id:\n%s\n' "$id" >&2
    return 1
  fi
  echo "hl7v2: OK ($(find "$dest" -name '*.json' | wc -l | tr -d ' ') files)."
}

if [[ "${1:-}" == --check ]]; then
  check
  exit
elif [[ $# -gt 0 ]]; then
  echo "usage: $0 [--check]" >&2
  exit 2
fi

# pin LABEL: the version and the sha256 of the docs/VERSIONS.md row LABEL.
pin() {
  awk -F'|' -v want="$1" '{ label = $2; gsub(/^[[:space:]]+|[[:space:]]+$/, "", label) }
    label == want { v = $3; gsub(/^[[:space:]]+/, "", v); split(v, w, /[[:space:]]/); print w[1], w[3]; exit }' docs/VERSIONS.md
}

work="$(mktemp -d)"
trap 'rm -r "$work"' EXIT

# fetch PACKAGE VERSION SHA256: unpacks the package under $work/PACKAGE.
fetch() {
  curl --proto '=https' --tlsv1.2 -fsSL -o "$work/$1.tgz" "https://packages.fhir.org/$1/$2"
  echo "$3  $work/$1.tgz" | shasum -a 256 -c - >/dev/null
  mkdir "$work/$1"
  tar -xzf "$work/$1.tgz" -C "$work/$1" package
}

read -r tho_version tho_sha <<<"$(pin 'HL7 Terminology (THO)')"
read -r guide_version guide_sha <<<"$(pin 'HL7 v2-to-FHIR guide')"
read -r bridge_commit _ <<<"$(pin 'FerroBRIDGE table 0202 corrections')"
[[ -n "$tho_sha" && -n "$guide_sha" && "$bridge_commit" =~ ^[0-9a-f]{40}$ ]] || {
  echo "hl7v2: docs/VERSIONS.md lacks a pin" >&2
  exit 1
}
fetch "$THO" "$tho_version" "$tho_sha"
fetch "$GUIDE" "$guide_version" "$guide_sha"
tho="$work/$THO/package"
guide="$work/$GUIDE/package"

mkdir -p "$dest/$THO" "$dest/$GUIDE" "$dest/corrections"
find "$dest/$THO" "$dest/$GUIDE" "$dest/corrections" -name '*.json' -delete

# manifest FROM TO: the package manifest without its FHIR dependencies. A
# scanner reads the file as an npm manifest, and an npm package that carries
# the name of a FHIR package is another party's (GHSA-qg8x-2hq5-hwf3).
manifest() {
  jq 'del(.dependencies)' "$1/package.json" >"$2/package.json"
}

# The guide's maps of a table, but for those that name SNOMED CT.
manifest "$guide" "$dest/$GUIDE"
left=()
for map in "$guide"/ConceptMap-table-*.json; do
  if jq -e '[.group[]? | .source, .target] | index("http://snomed.info/sct")' "$map" >/dev/null; then
    left+=("$(basename "$map")")
  else
    cp "$map" "$dest/$GUIDE/"
  fi
done

# The tables, and every system and value set of HL7 Terminology a map names.
manifest "$tho" "$dest/$THO"
cp "$tho"/CodeSystem-v2-*.json "$tho"/ValueSet-v2-*.json "$dest/$THO/"
while read -r url; do
  kind="${url#http://terminology.hl7.org/}"
  file="$tho/${kind%%/*}-${kind#*/}.json"
  [[ -f "$file" ]] || { echo "hl7v2: $url is not in $THO" >&2; exit 1; }
  cp "$file" "$dest/$THO/"
done < <(jq -r '.sourceUri, .sourceCanonical, .targetUri, .targetCanonical, (.group[]? | .source, .target)
  | strings | select(startswith("http://terminology.hl7.org/"))' "$dest/$GUIDE"/ConceptMap-*.json | sort -u)

for id in "${SYSTEMS[@]}"; do
  cp "$tho/CodeSystem-$id.json" "$dest/$THO/"
done

# The registry entries. One without the type R4 requires (1..1) is refused by
# every R4 reader (#1705); one that a correction replaces would answer twice.
refused=()
replaced=()
for entry in "$tho"/NamingSystem-*.json; do
  id="$(jq -r .id "$entry")"
  if [[ " ${MNEMONICS[*]} ${OPENEHR[*]} " == *" $id "* ]]; then
    replaced+=("$(basename "$entry")")
  elif jq -e 'any(.uniqueId[]; .type == null)' "$entry" >/dev/null; then
    refused+=("$(basename "$entry")")
  else
    cp "$entry" "$dest/$THO/"
  fi
done

# The corrections.
for pair in "${MNEMONICS[@]}"; do
  read -r name entry <<<"$pair"
  source="$tho/NamingSystem-$entry.json"
  title="$(jq -er --arg code "$name" '.concept[] | select(.code == $code) | .display' "$tho/CodeSystem-v2-0396.json")"
  if jq -e --arg code "$name" 'any(.uniqueId[]; .value == $code)' "$source" >/dev/null; then
    echo "hl7v2: HL7 states $name in $entry now; drop its correction" >&2
    exit 1
  fi
  id="v2-0396-$(tr '[:upper:]' '[:lower:]' <<<"$name")"
  jq --arg id "$id" --arg code "$name" --arg entry "$entry" --arg title "$title" \
    --arg version "$tho_version" --arg report "$REPORT" '
    del(.text, .meta, .extension)
    | .id = $id
    | .description = ("A correction of http://terminology.hl7.org/NamingSystem/\($entry) of HL7 Terminology \($version), "
        + "served in its place: the entry of HL7 with one uniqueId added, the short name \($code) that HL7 table 0396 "
        + "(http://terminology.hl7.org/CodeSystem/v2-0396) gives the system as \"\($title)\". HL7 states such a name in this "
        + "form for ICD-10 alone (http://terminology.hl7.org/NamingSystem/icd10). A uniqueId without the type FHIR R4 "
        + "requires is left out. The report: \($report). This entry goes once HL7 states the name.")
    | .uniqueId = [.uniqueId[] | select(.type != null)]
        + [{type: "other", value: $code, preferred: true, comment: "The code system mnemonic of HL7 v2 table 0396."}]
  ' "$source" >"$dest/corrections/NamingSystem-$id.json"
done
# openEHR's names, added to the correction of the same entry where there is
# one, so that a system has one entry.
# An entry HL7 retired stands as ours and active: a client that follows FHIR
# passes a retired one over, and nothing took the place of the address
# (<https://hl7.org/fhir/R4/codesystem-publication-status.html>).
revived=()
for pair in "${OPENEHR[@]}"; do
  read -r name entry <<<"$pair"
  file="$(grep -lF "terminology.hl7.org/NamingSystem/$entry of" "$dest"/corrections/NamingSystem-*.json || true)"
  if [[ -z "$file" ]]; then
    file="$dest/corrections/NamingSystem-openehr-$entry.json"
    jq --arg id "openehr-$entry" --arg entry "$entry" --arg version "$tho_version" '
      del(.text, .meta, .extension) | .id = $id
      | .description = ("A correction of http://terminology.hl7.org/NamingSystem/\($entry) of HL7 Terminology \($version), "
          + "served in its place: the entry of HL7 with a name added.")' "$tho/NamingSystem-$entry.json" >"$file"
  fi
  jq --arg code "$name" --arg report "$OPENEHR_REPORT" '
    .description += " openEHR names the system \($code), and that name is added: \($report)."
    | .uniqueId += [{type: "other", value: $code, preferred: false, comment: "The openEHR terminology identifier."}]
  ' "$file" >"$work/named.json"
  mv "$work/named.json" "$file"
  if [[ "$(jq -r .status "$file")" == retired ]]; then
    jq --arg report "$RETIRED_REPORT" '
      .status = "active" | .publisher = "Cadasto B.V. (FerroTERM)" | del(.contact)
      | .description += (" The status is FerroTERM\u0027s correction too: HL7 retired its entry, a client that follows FHIR passes a "
          + "retired entry over, and FHIR R4 still gives the system this address (http://hl7.org/fhir/R4/icd.html): \($report).")
    ' "$file" >"$work/active.json"
    mv "$work/active.json" "$file"
    revived+=("$name")
  fi
done
for map in "${TELEPHONE[@]}"; do
  curl --proto '=https' --tlsv1.2 -fsSL -o "$dest/corrections/$map" \
    "https://raw.githubusercontent.com/FerroHEALTH/FerroBRIDGE/$bridge_commit/terminology/hl7v2-values/$map"
done
# The guide's map of table 0085 with a target for the codes above. A row HL7
# has filled itself is taken from HL7, so the correction of it goes.
status="$dest/corrections/ConceptMap-table-hl70085-result-to-observation-status.json"
jq --arg version "$guide_version" --arg report "$STATUS_REPORT" '
  del(.text, .meta, .extension)
  | .id = "table-hl70085-result-to-observation-status"
  | .url as $corrected
  | .url = "https://ferroterm.eu/fhir/v2mappings/ConceptMap/\(.id)"
  | .name = "FerroTERMHl70085ResultToObservationStatus"
  | .title = "FerroTERM correction: HL7 table 0085 to observation-status"
  | .publisher = "Cadasto B.V. (FerroTERM)"
  | del(.contact, .version, .date, .copyright, .jurisdiction)
  | .description = ("A correction by FerroTERM, not published by HL7, of \($corrected) of hl7.fhir.uv.v2mappings \($version): "
      + "the rows HL7 gives a target stand as HL7 wrote them, and codes HL7 leaves without one get theirs here, each with its "
      + "reason as a comment. The report: \($report).")
  | .group = [.group[] | select(.target != null)]' "$guide/$STATUS_MAP" >"$status"
for row in "${STATUSES[@]}"; do
  read -r code to why <<<"$row"
  if jq -e --arg code "$code" 'any(.group[].element[]; .code == $code and any(.target[]?; .code != null))' \
    "$guide/$STATUS_MAP" >/dev/null; then
    echo "hl7v2: HL7 gives $code of table 0085 a status now; drop its correction" >&2
    exit 1
  fi
  display="$(jq -er --arg code "$code" '.concept[] | select(.code == $code) | .display' "$tho/CodeSystem-v2-0085.json")"
  jq --arg code "$code" --arg to "$to" --arg why "$why" --arg display "$display" '
    .group[0].element += [{code: $code, display: $display,
      target: [{code: $to, equivalence: "equivalent", comment: "FerroTERM, not HL7: \($why)."}]}]' \
    "$status" >"$work/status.json"
  mv "$work/status.json" "$status"
done
jq -n --arg version "$tho_version" '{name: "eu.ferroterm.hl7v2.corrections", version: $version,
  license: "BUSL-1.1", canonical: "https://ferroterm.eu", fhirVersions: ["4.0.1"],
  description: "Corrections of HL7 resources, each naming the one it corrects",
  author: "Cadasto B.V."}' >"$dest/corrections/package.json"

# The names, with a comma between two.
named() {
  local joined
  joined="$(printf ', %s' "$@")"
  printf '%s' "${joined:2}"
}

{
  cat <<PROV
# Provenance: HL7 version 2 tables, maps and registry entries

Written by \`scripts/vendor/hl7v2.sh\`; never edit a file here, re-run the
script. The server image carries this directory at
\`/usr/share/ferroterm/hl7v2\`.

## $THO

- Source: \`$THO\` $tho_version, <https://packages.fhir.org/$THO/$tho_version>
- Package sha256: $tho_sha
- License: CC0 1.0 (the package's \`license\`)
- Taken, byte for byte: every version 2 table (\`CodeSystem-v2-*\`,
  \`ValueSet-v2-*\`), every other code system and value set a map below names,
  and the \`NamingSystem\` entries. Also these systems, which no map names:
  $(named "${SYSTEMS[@]}")
- \`package.json\` states no \`dependencies\`, here and below: a scanner reads
  them as npm packages, and those of the same name are not HL7's.
- Left out, since FHIR R4 requires a \`type\` they lack (#1705): $(named "${refused[@]}")
- Left out, since a correction stands in their place: $(named "${replaced[@]}")

## $GUIDE

- Source: \`$GUIDE\` $guide_version, <https://packages.fhir.org/$GUIDE/$guide_version>
- Package sha256: $guide_sha
- License: CC0 1.0 (the package's \`license\`)
- Taken, byte for byte: the maps of a table (\`ConceptMap-table-*\`).
- Left out, since they list SNOMED CT codes: $(named "${left[@]}")

## corrections

- The \`NamingSystem\` entries are HL7's with one line added, the short name
  of table 0396 (<$REPORT>) or openEHR's name of the system
  (<$OPENEHR_REPORT>)
- Of these names, HL7 holds the following in an entry it retired, and the
  correction is active and FerroTERM's own
  (<$RETIRED_REPORT>): $(named "${revived[@]}")
- \`$(basename "$status")\` is the guide's map of table 0085
  with a target of ours for the codes R, S, I, V and B, each marked in its
  comment (<$STATUS_REPORT>)
- The other \`ConceptMap\` files correct the guide's map of table 0202 and are
  FerroBRIDGE's, byte for byte, at commit $bridge_commit:
  <https://github.com/FerroHEALTH/FerroBRIDGE/issues/1764>
- License: BUSL-1.1

Fetched: $(date -u +%Y-%m-%d)
PROV
} >"$dest/PROVENANCE.md"
check
