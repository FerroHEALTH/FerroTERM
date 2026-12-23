#!/usr/bin/env bash
# SPDX-FileCopyrightText: Cadasto B.V.
# SPDX-License-Identifier: BUSL-1.1
# Fetches the published CodeSystems, ValueSets and ConceptMaps the console's
# editors are tested over, verbatim, into
# app/ferroterm-console/tests/fixtures/published/<version>/, from the HL7 FHIR
# core packages and digests docs/VERSIONS.md pins, and rewrites the provenance
# stamp. Re-run to refresh; commit the result.
#
#   scripts/vendor/fhir-published.sh
#
# Source: the core package of each FHIR version, under CC0 1.0 (the package's
# own `license`). A resource that carries codes of SNOMED CT, LOINC or another
# licensed system is refused, since the package's licence does not cover them.
set -euo pipefail

cd "$(dirname "$0")/../.."
data=app/ferroterm-console/tests/fixtures/published

# Nested concepts, a system's own `status`, declarations with descriptions,
# extensions, narratives, dependsOn and product rules, and unmapped codes.
names=(CodeSystem-concept-map-equivalence CodeSystem-concept-properties CodeSystem-example-metadata-2
  CodeSystem-item-type CodeSystem-v3-EntityCode ConceptMap-101 ConceptMap-cm-address-use-v2
  ConceptMap-example-metadata-2 ValueSet-example-metadata-2 ValueSet-item-type ValueSet-security-labels)

# The pin of the docs/VERSIONS.md row named $1: the version and the sha256.
pin() {
  awk -F'|' -v item="$1" '{ label = $2; gsub(/^[[:space:]]+|[[:space:]]+$/, "", label) }
    label == item { v = $3; gsub(/^[[:space:]]+/, "", v); split(v, w, /[[:space:]]/); print w[1], w[3]; exit }' docs/VERSIONS.md
}

work=$(mktemp -d)
trap 'rm -r "$work"' EXIT
rows=""
for entry in r4:4.0.1 r4b:4.3.0 r5:5.0.0 r6:6.0.0-snapshot1; do
  root="${entry%%:*}"
  package="hl7.fhir.${root}.core"
  read -r version digest <<<"$(pin "$package (published resources)")"
  if [[ "${version:-}" != "${entry#*:}" || -z "${digest:-}" ]]; then
    echo "fhir-published: docs/VERSIONS.md does not pin $package at ${entry#*:}" >&2
    exit 1
  fi
  source="https://hl7.org/fhir/${version}/${package}.tgz"
  [[ "$root" == r6 ]] || source="https://packages.fhir.org/${package}/${version}"
  curl --proto '=https' --tlsv1.2 -fsSL -o "$work/$root.tgz" "$source"
  echo "$digest  $work/$root.tgz" | shasum -a 256 -c - >/dev/null
  mkdir -p "$work/$root" "$work/out/$root"
  tar -xzf "$work/$root.tgz" -C "$work/$root"
  [[ "$(jq -r .license "$work/$root/package/package.json")" == "CC0-1.0" ]] || {
    echo "fhir-published: $package is not under CC0 1.0" >&2
    exit 1
  }
  for name in "${names[@]}"; do
    file="$work/$root/package/${name}.json"
    [[ -f "$file" ]] || continue
    if jq -e '[.. | strings | select(test("snomed|loinc|nlm\\.nih|who\\.int"))] | length > 0' "$file" >/dev/null; then
      echo "fhir-published: ${root}/${name} carries codes of a licensed system" >&2
      exit 1
    fi
    cp "$file" "$work/out/$root/"
  done
  rows+="| \`${root}\` | \`${package}\` ${version} | <${source}> | \`${digest}\` |"$'\n'
done

mkdir -p "$data"
for root in r4 r4b r5 r6; do
  mkdir -p "$data/$root"
  find "$data/$root" -type f -name '*.json' -delete
  cp "$work/out/$root/"*.json "$data/$root/"
done

cat > "$data/PROVENANCE.md" <<PROV
# Provenance: published FHIR resources

Vendored verbatim; never edit a file here, re-run \`scripts/vendor/fhir-published.sh\`.

Whole CodeSystems, ValueSets and ConceptMaps of the HL7 FHIR core packages,
which the console's editors open and save in \`src/authoring/published.rs\`.
None carries a code of SNOMED CT, LOINC or another licensed system.

| Folder | Package | Source | sha256 |
|---|---|---|---|
${rows}
- Fetched: $(date -u +%Y-%m-%d)
- License: CC0 1.0 (the \`license\` of each package)
PROV
echo "fhir-published: vendored into $data"
