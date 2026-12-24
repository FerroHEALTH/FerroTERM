#!/usr/bin/env bash
# SPDX-FileCopyrightText: Cadasto B.V.
# SPDX-License-Identifier: BUSL-1.1
# The OMOP fixture the tx-ecosystem omop mode runs over, built from the
# suite's own omop test files: the concepts those files name, with the columns
# they state, as the tab-delimited tables of an OHDSI Athena export, and the
# FHIR system those files give each vocabulary, as the site's systems.csv.
#
#   scripts/checks/omop-suite-fixture.sh <suite>/tests/omop <out-dir>
#
# No specification governs this: our own design. No public OMOP source allows
# CI to load it (#1748), so the mode is measured over what the cases
# themselves state. The output holds names the suite took from licensed
# vocabularies: it lives only in the run's temporary directory, is never
# committed, and this script prints counts alone. A column the files do not
# state takes a value no case tests: domain `Observation`, class `Undefined`,
# standard `S`, valid from 1970-01-01 to 2099-12-31.
set -euo pipefail

[[ $# -eq 2 ]] || { echo "usage: omop-suite-fixture.sh <suite>/tests/omop <out-dir>" >&2; exit 2; }
dir=$1
out=$2
mkdir -p "$out"

OHDSI=https://fhir-terminology.ohdsi.org

# Every request and response, each as {file, body}.
files="$(for f in "$dir"/*.json; do jq -c --arg f "$(basename "$f")" '{file: $f, body: .}' "$f"; done | jq -s '.')"

# The facts the files state, one object per concept code.
facts="$(jq --arg ohdsi "$OHDSI" '
  def params: (.parameter // []);
  def request_of($f): ($f | sub("response-(parameters|outcome)"; "request-parameters"));
  (map({key: .file, value: .body}) | from_entries) as $by
  | [
      # $lookup: the code, its name, and every property.
      (.[] | select(.file | test("lookup-code.*response-parameters")) as $r
        | ($by[request_of($r.file)] | params | map(select(.name == "code")) | .[0].valueCode) as $code
        | {code: $code, name: ($r.body | params | map(select(.name == "display")) | .[0].valueString),
           properties: ($r.body | params | map(select(.name == "property")
             | {key: .part[0].valueCode, value: (.part[1] | del(.name) | to_entries[0].value)}))}),
      # $validate-code: a code the server knows comes back with its display.
      (.[] | select(.file | test("validate.*response-parameters")) | .body | params as $p
        | ($p | map(select(.name == "display")) | .[0].valueString) as $name
        | ($p | map(select(.name == "code")) | .[0].valueCode) as $code
        | select($name != null and $code != null) | {code: $code, name: $name, properties: []}),
      # $expand: each concept, with the properties it carries.
      (.[] | select(.file | test("expand.*response")) | .body.expansion.contains[]?
        | select(.system == $ohdsi)
        | {code: .code, name: .display, properties: [(.property // [])[] | {key: .code, value: (del(.code) | to_entries[0].value)}]}),
      # $translate: the source concept of a match, a concept of the target
      # vocabulary whose own code is the target; `originMap` names the
      # concept id of the vocabulary.
      (.[] | select(.file | test("translate.*response")) | .body | params[] | select(.name == "match")
        | (.part | map({key: .name, value: (.valueCoding // .valueCanonical // .valueCode)}) | from_entries) as $m
        | select($m.sourceConcept.system == $ohdsi and $m.concept != null)
        | {code: $m.sourceConcept.code, name: $m.concept.display,
           properties: [
             {key: "vocabulary-id", value: ({"http://loinc.org": "LOINC", "http://snomed.info/sct": "SNOMED"}[$m.concept.system] // "OMOP Extension")},
             {key: "vocabulary-concept-id", value: ($m.originMap | split("/") | last)},
             {key: "source-concept-code", value: {system: $m.concept.system, code: $m.concept.code}}
           ]}),
      # A relationship target named in a $lookup.
      (.[] | select(.file | test("lookup-code.*response")) | .body | params[] | select(.name == "property")
        | .part[1].valueCoding? // empty | select(.system == $ohdsi and .display != null)
        | {code: .code, name: .display, properties: []})
    ]
  | group_by(.code)
  | map({code: .[0].code, name: (map(.name) | map(select(. != null)) | .[0]),
         properties: (map(.properties) | add)})
' <<< "$files")"

# The release, from the version the responses expect (YYYYMMDD).
version="$(jq -r '[.[] | .body | (.parameter // [])[] | select(.name == "version") | (.valueString // empty) | select(test("^[0-9]{8}$"))] | first // empty' <<< "$files")"
[[ -n "$version" ]] || { echo "omop-suite-fixture: the files name no YYYYMMDD version" >&2; exit 1; }

jq -r --arg version "$version" '
  def prop($c; $k): ([$c.properties[] | select(.key == $k) | .value] | first);
  def text: if type == "object" then .code else tostring end;
  def dashless: if . == null then null else gsub("-"; "") end;
  "concept_id\tconcept_name\tdomain_id\tvocabulary_id\tconcept_class_id\tstandard_concept\tconcept_code\tvalid_start_date\tvalid_end_date\tinvalid_reason",
  (.[] | [
     .code, .name,
     (prop(.; "domain-id") // "Observation"),
     (prop(.; "vocabulary-id") // "OMOP Extension"),
     (prop(.; "concept-class-id") // "Undefined"),
     ((prop(.; "standard-concept") // "S") | if . == "NS" then "" else . end),
     ((prop(.; "source-concept-code") | if . == null then null else text end) // .code),
     ((prop(.; "valid-start-date") | dashless) // "19700101"),
     ((prop(.; "valid-end-date") | dashless) // "20991231"),
     (prop(.; "invalid-reason") // "")
   ] | @tsv)
' <<< "$facts" > "$out/CONCEPT.csv"

# The typed relationships the $lookup responses state.
jq -r '
  "concept_id_1\tconcept_id_2\trelationship_id\tvalid_start_date\tvalid_end_date\tinvalid_reason",
  (.[] | .code as $code | .properties[] | select(.value | type == "object" and .system == "https://fhir-terminology.ohdsi.org")
    | [$code, .value.code, .key, "19700101", "20991231", ""] | @tsv)
' <<< "$facts" > "$out/CONCEPT_RELATIONSHIP.csv"

# The vocabularies, domains and classes with the concept ids the files state,
# and the None row naming the release.
jq -r --arg version "$version" '
  def months: ["JAN","FEB","MAR","APR","MAY","JUN","JUL","AUG","SEP","OCT","NOV","DEC"];
  "vocabulary_id\tvocabulary_name\tvocabulary_reference\tvocabulary_version\tvocabulary_concept_id",
  (["None", "OMOP Standardized Vocabularies", "", "v5.0 \($version[6:8])-\(months[($version[4:6] | tonumber) - 1])-\($version[2:4])", "0"] | @tsv),
  ([.[] | {id: ([.properties[] | select(.key == "vocabulary-id") | .value] | first), concept: ([.properties[] | select(.key == "vocabulary-concept-id") | .value] | first)}
    | select(.id != null and .concept != null)] | unique[] | [.id, .id, "", "", .concept] | @tsv)
' <<< "$facts" > "$out/VOCABULARY.csv"
jq -r '
  "domain_id\tdomain_name\tdomain_concept_id",
  ([.[] | {id: ([.properties[] | select(.key == "domain-id") | .value] | first), concept: ([.properties[] | select(.key == "domain-concept-id") | .value] | first)}
    | select(.id != null and .concept != null)] | unique[] | [.id, .id, .concept] | @tsv)
' <<< "$facts" > "$out/DOMAIN.csv"
jq -r '
  "concept_class_id\tconcept_class_name\tconcept_class_concept_id",
  ([.[] | {id: ([.properties[] | select(.key == "concept-class-id") | .value] | first), concept: ([.properties[] | select(.key == "concept-class-concept-id") | .value] | first)}
    | select(.id != null and .concept != null)] | unique[] | [.id, .id, .concept] | @tsv)
' <<< "$facts" > "$out/CONCEPT_CLASS.csv"

# The system the files give the source codes of each vocabulary, none where
# they give none.
jq -r '
  def prop($c; $k): ([$c.properties[] | select(.key == $k) | .value] | first);
  "vocabulary_id,system",
  ([.[] | {id: prop(.; "vocabulary-id"), concept: prop(.; "vocabulary-concept-id"),
           system: (prop(.; "source-concept-code") | if type == "object" then .system else null end)}
    | select(.id != null and .concept != null)]
    | group_by(.id)[] | "\(.[0].id),\([.[].system | select(. != null)] | first // "")")
' <<< "$facts" > "$out/systems.csv"

echo "omop-suite-fixture: $(($(wc -l < "$out/CONCEPT.csv") - 1)) concepts, $(($(wc -l < "$out/CONCEPT_RELATIONSHIP.csv") - 1)) relationships, release $version"
