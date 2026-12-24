#!/usr/bin/env bash
# SPDX-FileCopyrightText: Cadasto B.V.
# SPDX-License-Identifier: BUSL-1.1
# The comparison pages say which release their measured figures came from. No
# specification governs this: our own design.
#
#   scripts/checks/measured-release.sh              check the two pages
#   scripts/checks/measured-release.sh --self-test  prove each refusal
#
# website/site/pages/comparison.js and website/book/src/evaluate/comparison.md
# are written by hand, so a release bump could put a new number above old
# measurements. Each page has to hold the sentence "Measured with FerroTERM
# <version> on <day>" with the `ferroterm_version` and the day of `taken_at` of
# the newest record set under bench/records, and the resident sizes its two
# SNOMED CT records hold. Neither page may name a release in the heading of
# FerroTERM's column or row.
set -euo pipefail
cd "$(dirname "$0")/../.."

readonly PAGES=(website/site/pages/comparison.js website/book/src/evaluate/comparison.md)

# check ROOT: every page of the tree at ROOT against its newest record set.
check() {
  local root="$1" dir version day sizes page text status=0 size
  dir="$(find "$root/bench/records" -mindepth 1 -maxdepth 1 -type d | sort | tail -1)"
  [[ -n "$dir" ]] || { echo "measured-release: no record set under bench/records" >&2; return 1; }
  version="$(jq -rs 'map(.ferroterm_version) | unique | join(" ")' "$dir"/snomed-ct-*.json)"
  day="$(jq -rs 'map(.taken_at[0:10]) | unique | join(" ")' "$dir"/snomed-ct-*.json)"
  sizes="$(jq -r '.rss_warm_bytes | if . < 1e9 then "\(. / 1e6 | round) MB"
    else "\(. / 1e7 | round / 100) GB" end' "$dir"/snomed-ct-*.json)"
  for page in "${PAGES[@]}"; do
    text="$(tr -s '[:space:]' ' ' < "$root/$page")"
    if ! grep -qF "Measured with FerroTERM $version on $day" <<< "$text"; then
      echo "measured-release: $page does not say \"Measured with FerroTERM $version on $day\", as ${dir#"$root/"} has it" >&2
      status=1
    fi
    while IFS= read -r size; do
      grep -qF "$size" <<< "$text" || {
        echo "measured-release: $page does not name the resident size $size of ${dir#"$root/"}" >&2
        status=1
      }
    done <<< "$sizes"
    if grep -qE '(<th scope="col">|\| )FerroTERM v?[0-9]+\.[0-9]' <<< "$text"; then
      echo "measured-release: $page names a release in the heading of FerroTERM's column; its text says which release it was read against" >&2
      status=1
    fi
  done
  return "$status"
}

self_test() {
  local work page
  work="$(mktemp -d)"
  trap 'rm -rf "$work"' RETURN
  fail() {
    echo "measured-release: self-test FAILED: $*" >&2
    exit 1
  }
  # tree NAME VERSION: a tree whose pages name 0.1.4 and whose records VERSION.
  tree() {
    mkdir -p "$work/$1/bench/records/2026-09-23-invented"
    printf '{"ferroterm_version":"%s","taken_at":"2026-09-22T10:00:00Z","rss_warm_bytes":942669824}\n' "$2" \
      > "$work/$1/bench/records/2026-09-23-invented/snomed-ct-a.json"
    printf '{"ferroterm_version":"%s","taken_at":"2026-09-22T10:00:01Z","rss_warm_bytes":1143996416}\n' "$2" \
      > "$work/$1/bench/records/2026-09-23-invented/snomed-ct-b.json"
    for page in "${PAGES[@]}"; do
      mkdir -p "$work/$1/$(dirname "$page")"
      printf 'Measured with FerroTERM\n 0.1.4 on 2026-09-22: 943 MB and 1.14 GB\n' > "$work/$1/$page"
    done
  }
  tree sound 0.1.4
  check "$work/sound" 2> /dev/null || fail "a sound tree was refused"
  tree measured-again 0.2.0
  if check "$work/measured-again" 2> /dev/null; then fail "figures of an older record set passed"; fi
  tree renumbered 0.1.4
  sed 's/0\.1\.4/0.7.9/' "$work/sound/${PAGES[0]}" > "$work/renumbered/${PAGES[0]}"
  if check "$work/renumbered" 2> /dev/null; then fail "a release no record names passed"; fi
  tree resized 0.1.4
  sed 's/943 MB/900 MB/' "$work/sound/${PAGES[1]}" > "$work/resized/${PAGES[1]}"
  if check "$work/resized" 2> /dev/null; then fail "a size no record holds passed"; fi
  tree heading 0.1.4
  printf '<th scope="col">FerroTERM 0.7.9</th>\n' >> "$work/heading/${PAGES[0]}"
  if check "$work/heading" 2> /dev/null; then fail "a release in the column's heading passed"; fi
  tree row 0.1.4
  printf '| FerroTERM 0.7.9 | Rust |\n' >> "$work/row/${PAGES[1]}"
  if check "$work/row" 2> /dev/null; then fail "a release in the row's heading passed"; fi
  echo "measured-release: self-test OK"
}

case "${1:-}" in
  --self-test) self_test ;;
  "")
    check .
    echo "measured-release: OK, both comparison pages name the release and the day their figures were measured."
    ;;
  *)
    echo "usage: scripts/checks/measured-release.sh [--self-test]" >&2
    exit 2
    ;;
esac
