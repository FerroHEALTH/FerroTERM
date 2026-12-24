#!/usr/bin/env bash
# SPDX-FileCopyrightText: Cadasto B.V.
# SPDX-License-Identifier: BUSL-1.1
# One tx-ecosystem mode that CI runs (conformance/tx-ecosystem/ci-modes.tsv),
# with the content it needs fetched from its public source for the run alone.
#
#   scripts/checks/tx-ecosystem-mode.sh --mode NAME [--fhir r4|r4b|r5]
#   scripts/checks/tx-ecosystem-mode.sh --self-test   # a line outside the allow-list is withheld
#
# Build the release binaries first: cargo build --release -p ferroterm-server
# -p ferroterm-build. CONTAINER names the container runtime (default docker;
# CONTAINER=podman works the same). The icd-11 mode runs WHO's image as
# linux/amd64, so it needs an amd64 host or amd64 emulation. The content is checked against the sha256 pinned below,
# built into an artifact, and served for the run. Content, artifact, report and
# server log all live in one temporary directory outside the repository, which
# is removed when the script exits: nothing licensed reaches the tree, the
# build cache (which saves target/), or an uploaded artifact. A public
# workflow's log is public, so the build and the run write to files there, and
# only the lines of the allow-list below are printed: case names, counts and
# the scripts' own messages. Any other line is withheld and fails the run.
# After the run, scripts/checks/tx-ecosystem-structure.sh tells why each
# failing case failed by its structure alone: statuses, issue codes, parameter
# names and element paths, never a value of an answer.
set -euo pipefail
cd "$(dirname "$0")/../.."

# The suite's SNOMED CT test edition, tx-source/snomed of the suite repository
# at the commit scripts/checks/tx-ecosystem.sh pins. The digest is the sha256
# of the `shasum -a 256` listing of every file, sorted by path.
SUITE_REPO=https://github.com/HL7/fhir-tx-ecosystem-ig
SUITE_COMMIT=c624672a3da966a7e6031e3de02febb901b5051a
SNOMED_SHA256=d24e33082f0ed9f5e173a5154442f466cf3fe45740ea92e7996cea89303443a1
# The ICF releases 2001a and 2017a, as the CodeSystem resources of the
# fhir.tx.support package (CC0-1.0, publisher WHO) on the FHIR package registry.
ICF_PACKAGE=https://packages-cdn.fhir.org/web/fhir.tx.support-1.0.5.tgz
ICF_SHA256=1de150b9c1d277280309f94ae7bea9e1b57c20685c898c00e10e2938cac46a1a
# WHO's local deployment of the ICD-API, image 2.6.0 by digest, serving
# release 2026-01 in English, Spanish and French under WHO's ICD-11 Terms of
# Use and License Agreement (section 2.3). The suite's icd-11 cases expect all
# three (`lookup-mms-source-details` carries the Foundation entity's es and fr
# designations), and WHO's container documentation lists `2026-01_en-es-fr` as
# a release to load. The digest of the walked cache pins the content.
ICD_API_IMAGE=whoicd/icd-api@sha256:1b77eb6dc43e0c65a12e9e9340ad178493c93488e728d0d936507cc57ada1b7c
# The platform the image runs as: its arm64 variant aborts while loading the
# release under podman's arm64 VM (2026-12-01), and CI runs amd64.
ICD_API_PLATFORM=linux/amd64
ICD11_RELEASE=2026-01
ICD11_LANGUAGES=en-es-fr
ICD11_SHA256=6b538a4d397cfd287de9c28d796592dd502df71e4f0526fe4b7c20c0bf130180

# The lines a run may print. None can carry a term: a case name is the suite's
# identifier, and the scripts' messages name counts, paths and system URIs.
ALLOWED='^(tx-ecosystem: |tx-ecosystem-mode: |served-artifacts: |fetching (validator_cli\.jar [0-9.]+|the suite at [0-9a-f]{40})$|newly passing \(add them to [A-Za-z0-9._/-]+\):$|REGRESSION: on the pass list but failing now:$|  [+-] [A-Za-z0-9._/-]+$|[a-z]+://[^ ]+: [0-9]+ concepts, [0-9]+ designations, [0-9]+ is-a edges, [0-9]+ words, written to [^ ]+$|[a-z]+://[^ ]+ [0-9-]+: [0-9]+ concepts, [0-9]+ designations, [0-9]+ postcoordination scales, [0-9]+ words, written to [^ ]+$|OMOP [0-9]{8}: [0-9]+ concepts, [0-9]+ designations, [0-9]+ relationships, [0-9]+ words, written to [^ ]+$|omop-suite-fixture: [0-9]+ concepts, [0-9]+ relationships, release [0-9]{8}$)'

# The lines of the structural report of each failing case, which carry no
# value of an answer (scripts/checks/tx-ecosystem-structure.sh).
STRUCTURE="$(scripts/checks/tx-ecosystem-structure.sh --line)"

# Prints the lines of FILE the allow-list admits, and fails naming how many it
# withheld.
print_allowed() {
  local file=$1 withheld
  grep -E -e "$ALLOWED" -e "$STRUCTURE" "$file" || true
  withheld="$(grep -cvE -e "$ALLOWED" -e "$STRUCTURE" "$file" || true)"
  if [[ "$withheld" != 0 ]]; then
    echo "tx-ecosystem-mode: $withheld line(s) of output withheld, since they may quote licensed content" >&2
    return 1
  fi
}

if [[ "${1:-}" == "--self-test" ]]; then
  probe="$(mktemp)"
  trap 'rm -f "$probe"' EXIT
  printf '%s\n' "tx-ecosystem: 283 of 394 snomed tests pass on /r4b (test cases 1.12.0 at 54ae123, runner 7.0.8)" \
    "omop-suite-fixture: 10 concepts, 4 relationships, release 20240716" \
    "OMOP 20240716: 10 concepts, 10 designations, 4 relationships, 27 words, written to /tmp/x/index/omop" \
    "REGRESSION: on the pass list but failing now:" "  - snomed/lookup-de" > "$probe"
  print_allowed "$probe" > /dev/null || { echo "tx-ecosystem-mode: self-test: a run's own lines are withheld" >&2; exit 1; }
  for leak in "    The display 'Liver problem' is not valid" "  - snomed/lookup with a display" \
    '{"level":"WARN","message":"code 300338006"}' "Exception in thread main"; do
    printf '%s\n' "$leak" > "$probe"
    if print_allowed "$probe" > /dev/null 2>&1; then
      echo "tx-ecosystem-mode: self-test: '$leak' is printed" >&2
      exit 1
    fi
  done
  scripts/checks/tx-ecosystem-structure.sh --self-test
  echo "tx-ecosystem-mode: self-test OK"
  exit 0
fi

mode=""
fhir=r4b
while [[ $# -gt 0 ]]; do
  case "$1" in
    --mode) mode=$2; shift 2 ;;
    --fhir) fhir=$2; shift 2 ;;
    *) echo "unknown argument: $1" >&2; exit 2 ;;
  esac
done
[[ -n "$mode" ]] || { echo "usage: tx-ecosystem-mode.sh --mode NAME [--fhir r4|r4b|r5]" >&2; exit 2; }
if ! awk -F'\t' -v s="$fhir" -v m="$mode" '!/^#/ && $1 == s && $2 == m { found = 1 } END { exit !found }' \
  conformance/tx-ecosystem/ci-modes.tsv; then
  echo "tx-ecosystem-mode: conformance/tx-ecosystem/ci-modes.tsv has no row for $mode on /$fhir" >&2
  exit 2
fi
if [[ "$(grep -c "^SUITE_COMMIT=$SUITE_COMMIT\$" scripts/checks/tx-ecosystem.sh)" != 1 ]]; then
  echo "tx-ecosystem-mode: the content pin differs from the suite commit of scripts/checks/tx-ecosystem.sh" >&2
  exit 1
fi

# The container runtime, docker unless CONTAINER names another.
runtime="${CONTAINER:-docker}"
scratch="$(mktemp -d "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/tx-ecosystem-mode.XXXXXX")"
# A container a recipe starts is removed with its volumes.
container=""
trap '[[ -z "$container" ]] || "$runtime" rm -f -v "$container" > /dev/null 2>&1 || true; rm -rf "$scratch"' EXIT

# The sha256 of a directory: the sorted listing of its files' digests, hashed.
tree_digest() {
  local dir="$1"
  (cd "$dir" && find . -type f -print0 | LC_ALL=C sort -z | xargs -0 shasum -a 256 | shasum -a 256 | cut -d' ' -f1)
}

index=""
case "$mode" in
  snomed)
    ig="$scratch/ig"
    git init -q "$ig"
    git -C "$ig" remote add origin "$SUITE_REPO"
    git -C "$ig" sparse-checkout set tx-source/snomed
    git -C "$ig" fetch -q --depth 1 origin "$SUITE_COMMIT"
    git -C "$ig" checkout -q FETCH_HEAD
    digest="$(tree_digest "$ig/tx-source/snomed")"
    if [[ "$digest" != "$SNOMED_SHA256" ]]; then
      echo "tx-ecosystem-mode: the SNOMED CT test edition hashes to $digest, not $SNOMED_SHA256" >&2
      exit 1
    fi
    # The edition ships Terminology/ and Refset/ with no Snapshot/ above them,
    # and is imported under the unpublished xsct URI its readme names.
    mkdir -p "$scratch/edition/Snapshot"
    mv "$ig/tx-source/snomed/Terminology" "$ig/tx-source/snomed/Refset" "$scratch/edition/Snapshot/"
    index="$scratch/index/snomed"
    status=0
    target/release/ferroterm-build --rf2 "$scratch/edition" --rf2-unpublished --out "$index" > "$scratch/build.log" 2>&1 || status=$?
    print_allowed "$scratch/build.log" || status=1
    [[ "$status" == 0 ]] || { echo "tx-ecosystem-mode: the build of the SNOMED CT test edition failed" >&2; exit 1; }
    rm -rf "$ig" "$scratch/edition"
    ;;
  mimetypes)
    # BCP 13 is served from the vendored IANA media types registry.
    ;;
  omop)
    # No public OMOP source allows CI to load it (#1748), so the vocabulary is
    # the fixture built from the suite's own omop files: the concepts they
    # name, as an Athena export. It names concepts the suite took from
    # licensed vocabularies, so it lives in the scratch directory alone.
    ig="$scratch/ig"
    git init -q "$ig"
    git -C "$ig" remote add origin "$SUITE_REPO"
    git -C "$ig" sparse-checkout set tests/omop
    git -C "$ig" fetch -q --depth 1 origin "$SUITE_COMMIT"
    git -C "$ig" checkout -q FETCH_HEAD
    index="$scratch/index/omop"
    status=0
    { scripts/checks/omop-suite-fixture.sh "$ig/tests/omop" "$scratch/omop" \
        && target/release/ferroterm-build --omop "$scratch/omop" --omop-systems "$scratch/omop/systems.csv" --out "$index"; } > "$scratch/build.log" 2>&1 || status=$?
    print_allowed "$scratch/build.log" || status=1
    [[ "$status" == 0 ]] || { echo "tx-ecosystem-mode: the OMOP fixture did not build" >&2; exit 1; }
    rm -rf "$ig" "$scratch/omop"
    ;;
  icf)
    curl --proto '=https' --tlsv1.2 -sSfL -o "$scratch/package.tgz" "$ICF_PACKAGE"
    digest="$(shasum -a 256 "$scratch/package.tgz" | cut -d' ' -f1)"
    if [[ "$digest" != "$ICF_SHA256" ]]; then
      echo "tx-ecosystem-mode: the fhir.tx.support package hashes to $digest, not $ICF_SHA256" >&2
      exit 1
    fi
    mkdir -p "$scratch/code-systems"
    tar -xzf "$scratch/package.tgz" -C "$scratch/code-systems" --strip-components 1 \
      package/CodeSystem-icf-2001a.json package/CodeSystem-icf-2017a.json
    rm "$scratch/package.tgz"
    export FERROTERM__TERMINOLOGY__CODE_SYSTEMS="$scratch/code-systems"
    ;;
  icd-11)
    # The deployment downloads the release on first start; no request leaves
    # the runner afterwards, and analytics stay off.
    container="tx-ecosystem-icd-api-$$"
    "$runtime" run -d --platform "$ICD_API_PLATFORM" --name "$container" -p 127.0.0.1:8382:80 -e acceptLicense=true \
      -e saveAnalytics=false -e include="${ICD11_RELEASE}_${ICD11_LANGUAGES}" "$ICD_API_IMAGE" > /dev/null
    api=http://127.0.0.1:8382
    ready=""
    for _ in $(seq 1 360); do
      if curl -sf -H 'API-Version: v2' -H 'Accept-Language: en' "$api/icd/release/11/$ICD11_RELEASE/mms" > /dev/null 2>&1; then
        ready=1
        break
      fi
      sleep 5
    done
    [[ -n "$ready" ]] || { echo "tx-ecosystem-mode: the ICD-API deployment did not answer within 30 minutes" >&2; exit 1; }
    echo "tx-ecosystem-mode: the ICD-API deployment answered after $SECONDS s"
    walk_start=$SECONDS
    index="$scratch/index/icd11"
    status=0
    target/release/ferroterm-build --icd11 "$scratch/cache" --icd11-api "$api" --icd11-release "$ICD11_RELEASE" \
      --icd11-languages "${ICD11_LANGUAGES//-/,}" --out "$index" > "$scratch/build.log" 2>&1 || status=$?
    print_allowed "$scratch/build.log" || status=1
    [[ "$status" == 0 ]] || { echo "tx-ecosystem-mode: the walk and build of ICD-11 failed" >&2; exit 1; }
    echo "tx-ecosystem-mode: walked and built ICD-11 in $((SECONDS - walk_start)) s"
    "$runtime" rm -f -v "$container" > /dev/null
    container=""
    digest="$(tree_digest "$scratch/cache")"
    if [[ "$digest" != "$ICD11_SHA256" ]]; then
      echo "tx-ecosystem-mode: the walked ICD-11 cache hashes to $digest, not $ICD11_SHA256" >&2
      exit 1
    fi
    rm -rf "$scratch/cache"
    index="$index/mms,$index/icf,$index/entity"
    ;;
  *)
    echo "tx-ecosystem-mode: no content recipe for $mode" >&2
    exit 2
    ;;
esac

status=0
scripts/checks/tx-ecosystem.sh --mode "$mode" --fhir "$fhir" --index "$index" --out "$scratch/out" --names-only \
  > "$scratch/run.log" 2>&1 || status=$?
print_allowed "$scratch/run.log" || status=1
# Why each failing case failed, by its structure alone: no value of an answer
# reaches the log, so the licensed modes can be read from it.
if [[ -f "$scratch/out/report.json" ]]; then
  scripts/checks/tx-ecosystem-structure.sh "$scratch/out" target/tx-ecosystem/suite/tests \
    > "$scratch/structure.log" 2>&1 || true
  print_allowed "$scratch/structure.log" || status=1
fi
exit "$status"
