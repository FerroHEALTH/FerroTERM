#!/usr/bin/env bash
# SPDX-FileCopyrightText: Cadasto B.V.
# SPDX-License-Identifier: BUSL-1.1
# Fetches openEHR's code system of instruction states, and writes FerroTERM's
# two maps from it to the statuses of a FHIR request, into two packages below
# share/hl7v2/, the directory the server image carries and serves (#2062).
# The pin is a row of docs/VERSIONS.md. Re-run to refresh; commit the result.
#
#   scripts/vendor/openehr-states.sh           fetch and write
#   scripts/vendor/openehr-states.sh --check   check the committed tree, no network
#
# openEHR publishes the system as FHIR XML and the server loads JSON, so its
# form is changed and an id is added; its content is not. openEHR's file and
# licence stand apart from the maps, which are FerroTERM's own.
set -euo pipefail

cd "$(dirname "$0")/../.."
dest=share/hl7v2/openehr.terminology
readonly dest
readonly maps=share/hl7v2/openehr.maps
readonly SYSTEM=https://specifications.openehr.org/fhir/codesystem-instruction_states
readonly SOURCE=computable/FHIR/codesystem-instruction_states.xml
readonly REPORT=https://github.com/FerroHEALTH/FerroTERM/issues/2062

# One line for each state: the code, its equivalence and code in FHIR
# request-status, its equivalence and code in medicationrequest-status, and
# the reason. `-` is no code. No specification maps them: our own reading of
# the definitions on both sides.
readonly PAIRS=(
  '524 wider active wider active the order is made and nothing ended it'
  '526 wider active wider active the order is planned and nothing ended it'
  '527 wider on-hold wider on-hold the order waits before its first step'
  '528 wider revoked equivalent cancelled the order ended before its first step'
  '529 wider active wider active the order has a time and nothing ended it'
  '245 equivalent active equivalent active the order is being carried out'
  '530 wider on-hold wider on-hold the order waits after its first step'
  '531 wider revoked equivalent stopped the order ended after its first step and before its completion'
  '532 equivalent completed equivalent completed the order was carried out'
  '533 unmatched - unmatched - the time for the order passed; it may be done, cancelled or never begun, and no status of FHIR says that'
)

# check: ten states, and each of them once in each map.
check() {
  local system="$dest/CodeSystem-openehr-instruction-states.json" map states
  states="$(jq -c '[.concept[].code] | sort' "$system")"
  if [[ "$(jq -r .url "$system")" != "$SYSTEM" || "$(jq '.concept | length' "$system")" != 10 ]]; then
    echo "openehr-states: $system is not openEHR's system of ten states" >&2
    return 1
  fi
  for map in "$maps"/ConceptMap-*.json; do
    if [[ "$(jq -c '[.group[0].element[].code] | sort' "$map")" != "$states" ]]; then
      echo "openehr-states: $map does not name each state once" >&2
      return 1
    fi
  done
  if [[ ! -s "$dest/LICENSE" ]]; then
    echo "openehr-states: $dest lacks openEHR's licence" >&2
    return 1
  fi
  echo "openehr-states: OK (10 states, 2 maps)."
}

if [[ "${1:-}" == --check ]]; then
  check
  exit
elif [[ $# -gt 0 ]]; then
  echo "usage: $0 [--check]" >&2
  exit 2
fi

commit="$(awk -F'|' '$2 ~ /^ openEHR terminology component / { split($3, w, " "); print w[1]; exit }' docs/VERSIONS.md)"
[[ "$commit" =~ ^[0-9a-f]{40}$ ]] || {
  echo "openehr-states: docs/VERSIONS.md lacks the pin" >&2
  exit 1
}

work="$(mktemp -d)"
trap 'rm -r "$work"' EXIT
raw="https://raw.githubusercontent.com/openEHR/specifications-TERM/$commit"
curl --proto '=https' --tlsv1.2 -fsSL -o "$work/states.xml" "$raw/$SOURCE"
curl --proto '=https' --tlsv1.2 -fsSL -o "$work/LICENSE" "$raw/LICENSE"

# The JSON form of the elements the file uses (https://hl7.org/fhir/R4/json.html).
cat >"$work/json.xsl" <<'XSL'
<xsl:stylesheet version="1.0" xmlns:xsl="http://www.w3.org/1999/XSL/Transform" xmlns:f="http://hl7.org/fhir">
  <xsl:output method="text" encoding="UTF-8"/>
  <xsl:template match="/f:CodeSystem">
    <xsl:text>{"resourceType":"CodeSystem","id":"openehr-instruction-states"</xsl:text>
    <xsl:apply-templates select="*[not(self::f:contact or self::f:concept)]"/>
    <xsl:text>,"contact":[</xsl:text><xsl:apply-templates select="f:contact"/>
    <xsl:text>],"concept":[</xsl:text><xsl:apply-templates select="f:concept"/><xsl:text>]}</xsl:text>
  </xsl:template>
  <xsl:template match="f:contact|f:concept|f:telecom|f:designation">
    <xsl:if test="position() &gt; 1">,</xsl:if>
    <xsl:text>{"":null</xsl:text>
    <xsl:apply-templates select="*[@value]"/>
    <xsl:if test="f:telecom">,"telecom":[<xsl:apply-templates select="f:telecom"/>]</xsl:if>
    <xsl:if test="f:designation">,"designation":[<xsl:apply-templates select="f:designation"/>]</xsl:if>
    <xsl:text>}</xsl:text>
  </xsl:template>
  <xsl:template match="f:caseSensitive|f:experimental|f:count">,"<xsl:value-of select="name()"/>":<xsl:value-of select="@value"/></xsl:template>
  <xsl:template match="*[@value]" priority="-1">,"<xsl:value-of select="name()"/>":"<xsl:value-of select="@value"/>"</xsl:template>
  <xsl:template match="*" priority="-2"><xsl:message terminate="yes">an element this script does not read: <xsl:value-of select="name()"/></xsl:message></xsl:template>
</xsl:stylesheet>
XSL

mkdir -p "$dest" "$maps"
find "$dest" "$maps" -name '*.json' -delete
mv "$work/LICENSE" "$dest/LICENSE"
xsltproc --nonet "$work/json.xsl" "$work/states.xml" | jq 'walk(if type == "object" then del(.[""]) else . end)' \
  >"$dest/CodeSystem-openehr-instruction-states.json"
version="$(jq -r .version "$dest/CodeSystem-openehr-instruction-states.json")"
jq -n --arg version "$version" '{name: "org.openehr.terminology.states", version: $version, license: "CC-BY-SA-3.0",
  canonical: "https://specifications.openehr.org/fhir", fhirVersions: ["4.0.1"],
  description: "The instruction states of openEHR, as FHIR JSON", author: "openEHR International"}' >"$dest/package.json"

# write ID TITLE TARGET COLUMN: one map, the pairs of the column that starts at COLUMN.
write() {
  local id="$1" title="$2" target="$3" column="$4" row fields why display
  local file="$maps/ConceptMap-$id.json"
  jq -n --arg id "$id" --arg title "$title" --arg target "$target" --arg system "$SYSTEM" --arg version "$version" \
    --arg report "$REPORT" '{resourceType: "ConceptMap", id: $id, url: "https://ferroterm.eu/fhir/openehr/ConceptMap/\($id)",
      name: ($id | split("-") | map((.[0:1] | ascii_upcase) + .[1:]) | join("")), title: $title, status: "active",
      experimental: false, publisher: "Cadasto B.V. (FerroTERM)",
      description: ("A map by FerroTERM, published by neither openEHR nor HL7, from the instruction states of the openEHR "
        + "terminology \($version) to \($target). It says what one state is; which step of an order counts is for its reader to decide. "
        + "The pairs are our reading of the definitions, each with its reason as a comment. The report: \($report)."),
      group: [{source: $system, sourceVersion: $version, target: $target, element: []}]}' >"$file"
  for row in "${PAIRS[@]}"; do
    read -ra fields <<<"$row"
    why="${fields[*]:5}"
    display="$(jq -er --arg code "${fields[0]}" '.concept[] | select(.code == $code) | .display' \
      "$dest/CodeSystem-openehr-instruction-states.json")"
    jq --arg code "${fields[0]}" --arg display "$display" --arg kind "${fields[$column]}" \
      --arg to "${fields[$((column + 1))]}" --arg why "$why" '
      .group[0].element += [{code: $code, display: $display, target: [
        (if $to == "-" then {} else {code: $to} end) + {equivalence: $kind, comment: "FerroTERM: \($why)."}]}]' \
      "$file" >"$work/map.json"
    mv "$work/map.json" "$file"
  done
}
write openehr-instruction-states-to-request-status 'openEHR instruction states to FHIR request-status' \
  http://hl7.org/fhir/request-status 1
write openehr-instruction-states-to-medicationrequest-status 'openEHR instruction states to FHIR medicationrequest-status' \
  http://hl7.org/fhir/CodeSystem/medicationrequest-status 3
jq -n --arg version "$version" '{name: "eu.ferroterm.openehr.maps", version: $version, license: "BUSL-1.1",
  canonical: "https://ferroterm.eu", fhirVersions: ["4.0.1"],
  description: "Maps from the openEHR terminology to FHIR, by FerroTERM", author: "Cadasto B.V."}' >"$maps/package.json"

cat >"$dest/PROVENANCE.md" <<PROV
# Provenance: openEHR's instruction states

Written by \`scripts/vendor/openehr-states.sh\`; never edit a file here, re-run
the script.

- Source: \`$SOURCE\` of <https://github.com/openEHR/specifications-TERM> at
  commit $commit, release $version of the openEHR terminology
- Author: openEHR International (<https://openehr.org>)
- License: CC BY-SA 3.0 (<https://creativecommons.org/licenses/by-sa/3.0/>);
  \`LICENSE\` is openEHR's own file
- Changed: the FHIR XML is written as FHIR JSON, and the resource gets the id
  \`openehr-instruction-states\`, which openEHR's file lacks. Every other value
  is openEHR's. The changed file stands under the same licence.
- \`package.json\` is FerroTERM's, so that the server loads the directory.
- The maps to FHIR stand in \`../openehr.maps\` and are FerroTERM's own.

Fetched: $(date -u +%Y-%m-%d)
PROV
cat >"$maps/PROVENANCE.md" <<PROV
# Provenance: maps from openEHR's instruction states to FHIR

Written by \`scripts/vendor/openehr-states.sh\`; never edit a file here, change
the pairs in the script and re-run it.

- Author: Cadasto B.V. (FerroTERM). Neither openEHR nor HL7 publishes such a
  map; the pairs are our reading, each with its reason (<$REPORT>)
- License: BUSL-1.1
PROV
check
