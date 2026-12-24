#!/usr/bin/env bash
# SPDX-FileCopyrightText: Cadasto B.V.
# SPDX-License-Identifier: BUSL-1.1
# icd10cm-index.sh: build the ICD-10-CM index the website's screens are drawn
# over.
#
#   scripts/site/icd10cm-index.sh INDEX_ROOT
#
# ICD-10-CM is published in the public domain by the United States government.
# The two archives of its fiscal year 2026 release are fetched from the CMS
# into a temporary directory, each held to its SHA-256, and built under
# INDEX_ROOT by the ferroterm-build of this checkout. No byte of the release is
# committed (docs/terminologies.md).
#
# A CMS server that does not answer leaves the index out with a warning and
# exit 0, because the pictures gate no change to the console. An archive with
# another checksum fails. `ready=true` goes to $GITHUB_OUTPUT once the index
# stands. No specification governs the screenshots: our own design.
set -euo pipefail
cd "$(dirname "$0")/../.."

readonly ROOT="${1:?usage: $0 INDEX_ROOT}"
readonly RELEASE=(
  "https://www.cms.gov/files/zip/2026-code-descriptions-tabular-order.zip 55a9124a27ca78a4a5c41e1101eda064ec2e08d105ff9e78d1fbd1a83298ef11"
  "https://www.cms.gov/files/zip/2026-code-tables-tabular-and-index.zip abfc45a54e4edc215cbaa2f0d18b30112db2bf9141857c9f8902390a495e6696"
)

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

sources=()
for entry in "${RELEASE[@]}"; do
  url="${entry%% *}"
  want="${entry##* }"
  file="$work/${url##*/}"
  if ! curl -fsSL --proto '=https' --proto-redir '=https' --tlsv1.2 --max-time 120 \
    --retry 3 --retry-delay 5 --retry-all-errors -o "$file" "$url"; then
    echo "::warning::icd10cm-index: $url does not answer, so this run draws no screens for the website"
    exit 0
  fi
  got="$(shasum -a 256 "$file" | cut -d' ' -f1)"
  [[ "$got" == "$want" ]] || {
    echo "icd10cm-index: $url has the SHA-256 $got, not $want" >&2
    exit 1
  }
  sources+=(--icd10cm "$file")
done

mkdir -p "$ROOT"
cargo run --locked -p ferroterm-build -- --index-root "$ROOT" "${sources[@]}"
echo "ready=true" >>"${GITHUB_OUTPUT:-/dev/null}"
