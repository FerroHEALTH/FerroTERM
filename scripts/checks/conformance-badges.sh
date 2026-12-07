#!/usr/bin/env bash
# SPDX-FileCopyrightText: Cadasto B.V.
# SPDX-License-Identifier: BUSL-1.1
# The conformance badges: one shields.io endpoint JSON per served FHIR version,
# derived from the committed pass lists of the HL7 terminology ecosystem suite
# (conformance/tx-ecosystem/, the lists CI gates on every push) and the suite
# total the suite script records, one per other mode (the rows of
# conformance/tx-ecosystem/ci-modes.tsv, which CI runs, and of hand-run.tsv,
# measured by hand), one naming the FHIR versions served, and the EHDS badges over
# conformance/ehds/. The numbers are never typed by hand: a badge
# says what the pass list says. The docs lane writes them into the site under
# /conformance/, and the README badges read them through
# https://img.shields.io/endpoint (https://shields.io/badges/endpoint-badge).
# Every badge, and every static badge in the README, carries a logo from
# scripts/checks/badge-logos/: the EU emblem on EU blue for an EU act, else a
# pictogram. A badge without one fails. The post-quantum badge counts the
# safe uses of conformance/post-quantum.tsv. Every run fails when the README
# shows a badge this script does not write or leaves out one it writes, and
# when the pass-list table of conformance/tx-ecosystem/README.md disagrees
# with the lists, the suite total or the mode rows, when the book's
# conformance page miscounts the cases not-applicable.tsv lists, and when its
# table of hand runs differs from the one hand-run.tsv renders. A badge whose
# label runs past 30 characters or whose message runs past 20 fails the run.
#
#   conformance-badges.sh <out-dir>
#   conformance-badges.sh --self-test         # a claimed certification or a missing logo is refused
#   conformance-badges.sh --write-tables      # rewrite the book's tables of hand runs and badge counts
set -euo pipefail
cd "$(dirname "$0")/../.."
# shellcheck source=scripts/checks/badge-logos/logo.sh
source scripts/checks/badge-logos/logo.sh

out="${1:?usage: conformance-badges.sh <out-dir> | --self-test | --write-tables}"
book=website/book/src/evaluate/conformance.md
hand_run=conformance/tx-ecosystem/hand-run.tsv
ci_modes=conformance/tx-ecosystem/ci-modes.tsv
held_rows=conformance/tx-ecosystem/upstream.tsv
not_claimed=conformance/tx-ecosystem/not-claimed.tsv
hand_open='<!-- hand-run.tsv: written by scripts/checks/conformance-badges.sh --write-tables -->'
hand_close='<!-- end of hand-run.tsv -->'
counts_open='<!-- badge counts: written by scripts/checks/conformance-badges.sh --write-tables -->'
counts_close='<!-- end of badge counts -->'

# The rows of a mode table, header and comments left out.
mode_rows() {
  local table="$1"
  awk -F'\t' '!/^#/ && NF && $1 != "surface"' "$table"
}

# The book's table of hand runs, rendered from hand-run.tsv between its markers.
hand_run_table() {
  printf '%s\n| mode | surface | ran | measured | test cases | why by hand |\n|---|---|---|---|---|---|\n' "$hand_open"
  mode_rows "$hand_run" | awk -F'\t' '{ printf "| `%s` | `/%s` | %s | %s | %s | %s |\n", $2, $1, $3, $4, $6, $5 }'
  printf '%s\n' "$hand_close"
}

# The page $4 with the block between the lines $1 and $2 replaced by the
# file $3, which carries both lines.
page_with_block() {
  local first="$1" last="$2" table="$3" page="$4"
  awk -v first="$first" -v last="$last" -v table="$table" '
    $0 == first { while ((getline line < table) > 0) print line; skip = 1; next }
    $0 == last { skip = 0; next }
    !skip { print }' "$page"
}

# The book page with its table of hand runs replaced by TABLE_FILE.
book_with_table() {
  local table_file="$1"
  page_with_block "$hand_open" "$hand_close" "$table_file" "$book"
}

# The cases of mode $2 on surface $1 that do not apply there, from the
# inventory scripts/checks/tx-ecosystem.sh holds to each run. Each badge counts
# them out of its fraction, and the book's conformance page names them (#1544).
not_applicable() {
  local surface="$1" mode="$2"
  awk -F'\t' -v surface="$surface" -v mode="$mode" '!/^#/ && $1 == surface && $2 == mode' \
    conformance/tx-ecosystem/not-applicable.tsv | wc -l | tr -d ' '
}

# The failing cases of mode $2 on surface $1 an open upstream report holds,
# which colour its badge as upstream's (#1545).
held() {
  local surface="$1" mode="$2"
  awk -F'\t' -v surface="$surface" -v mode="$mode" '!/^#/ && $1 == surface && $2 == mode' "$held_rows" | wc -l | tr -d ' '
}

# The field $2 of the not-claimed row of mode $1 (2: the badge message, 3: the
# reason), empty for a claimed mode.
claim_field() {
  local mode="$1" field="$2"
  awk -F'\t' -v mode="$mode" -v field="$field" '!/^#/ && $1 == mode { print $field }' "$not_claimed"
}

# The book's table of badge counts: per tx-ecosystem badge, what it passes,
# what applies, what it leaves out, what an upstream report holds, and what is
# left for FerroTERM to answer for, one row per badge `badge_rows` lists.
counts_table() {
  local surface mode ran passed applies tick='`'
  printf '%s\n| badge | passes | applies | not applicable | held upstream | FerroTERM'"'"'s to fix |\n|---|---|---|---|---|---|\n' "$counts_open"
  while IFS=$'\t' read -r surface mode ran; do
    passed="$(grep -c . "$(pass_list "$surface" "$mode")" || true)"
    applies=$((ran - $(not_applicable "$surface" "$mode")))
    if [[ -n "$(claim_field "$mode" 2)" ]]; then
      printf "| ${tick}%s${tick} ${tick}/%s${tick} | %s | not claimed | %s of %s | | not claimed: %s |\n" "$mode" "$surface" "$passed" "$ran" "$ran" "$(claim_field "$mode" 3)"
    else
      printf "| ${tick}%s${tick} ${tick}/%s${tick} | %s | %s | %s | %s | %s |\n" "$mode" "$surface" "$passed" "$applies" \
        "$(not_applicable "$surface" "$mode")" "$(held "$surface" "$mode")" "$((applies - passed - $(held "$surface" "$mode")))"
    fi
  done < <(badge_rows)
  printf '%s\n' "$counts_close"
}

# The surface, mode and count of cases of every tx-ecosystem badge.
badge_rows() {
  local version
  for version in r4 r4b r5 r6; do
    [[ ! -f "$(pass_list "$version" general)" ]] || printf '%s\tgeneral\t%s\n' "$version" "$total"
  done
  { mode_rows "$ci_modes"; mode_rows "$hand_run"; } | cut -f1-3
}

write_tables=""
[[ "$out" != "--write-tables" ]] || write_tables=1

self_test=""
[[ "$out" != "--self-test" ]] || self_test=1
if [[ -n "$self_test$write_tables" ]]; then
  out="$(mktemp -d)"
  trap 'rm -r "$out"' EXIT
fi
mkdir -p "$out"

total="$(tr -d '[:space:]' < conformance/tx-ecosystem/total.txt)"

# The text of file $1 with every run of white space read as one space, so a
# sentence the book wraps across lines still matches.
one_line() {
  local file="$1"
  tr -s '[:space:]' ' ' < "$file"
}

# The suite version the pin table names (docs/VERSIONS.md is the source of truth).
suite="$(grep -oE 'test cases [0-9]+\.[0-9]+\.[0-9]+' docs/VERSIONS.md | head -1 | sed 's/test cases //')"
[[ -n "$suite" ]] || { echo "conformance-badges: docs/VERSIONS.md names no suite version" >&2; exit 1; }

for version in r4 r4b r5 r6; do
  list=conformance/tx-ecosystem/passing.txt
  [[ "$version" = r4b ]] || list="conformance/tx-ecosystem/passing-$version.txt"
  [[ -f "$list" ]] || continue
  passed="$(grep -c . "$list" || true)"
  inapplicable="$(not_applicable "$version" general)"
  applicable=$((total - inapplicable))
  message="$passed/$applicable"
  colour="$(badge_count_color "$passed" "$applicable" "$(held "$version" general)")"
  label="$(printf '%s' "$version" | tr '[:lower:]' '[:upper:]')"
  jq -cn --arg label "$label" --arg message "$message" --arg color "$colour" \
    --argjson logo "$(badge_logo_fields shield-check)" \
    '{schemaVersion: 1, label: $label, message: $message, color: $color} + $logo' > "$out/$version.json"
  echo "conformance-badges: $version $message, $inapplicable n/a ($colour)"
done

# The EHDS badges, self-tested: each counts a committed corpus that a test or
# scripts/checks/ehds-matrix.sh holds true, and names the exact version it
# measures. A corpus that does not exist yet writes no badge. The badges stay
# short, and the small caption under the README's conformance heading says
# once what they count (owner decision, 2026-11-25); a README without it fails.
# Every badge's colour follows its count N/M by the shared rule: green when
# all pass, yellow when some do, red when none do.
#
#   badge FILE LABEL N M SUFFIX LOGO [HELD]
badge() {
  local file="$1" label="$2" message="$3/$4$5" colour logo="$6"
  colour="$(badge_count_color "$3" "$4" "${7:-0}")"
  # A badge reports what a synthetic or free corpus proves, so it never claims
  # a certification or a conformity assessment (owner ruling, 2026-11-24).
  if printf '%s %s' "$label" "$message" | grep -qiE 'certified|compliant|conformant'; then
    echo "conformance-badges: '$label' claims a certification or conformity" >&2
    exit 1
  fi
  jq -cn --arg label "$label" --arg message "$message" --arg color "$colour" \
    --argjson logo "$(badge_logo_fields "$logo")" \
    '{schemaVersion: 1, label: $label, message: $message, color: $color} + $logo' > "$out/$file"
  echo "conformance-badges: $file $message"
}

# The pass list of a surface and a mode, named as scripts/checks/tx-ecosystem.sh
# names it.
pass_list() {
  local surface="$1" mode="$2" list=conformance/tx-ecosystem/passing
  [[ "$surface" = r4b ]] || list="$list-$surface"
  [[ "$mode" = general ]] || list="$list-$mode"
  printf '%s.txt' "$list"
}

if [[ -n "$write_tables" ]]; then
  table="$out/table.md"
  page="$out/page.md"
  for marker in "$hand_open" "$counts_open"; do
    grep -qxF "$marker" "$book" || { echo "conformance-badges: $book has no line $marker" >&2; exit 1; }
  done
  hand_run_table > "$table"
  book_with_table "$table" > "$page"
  counts_table > "$table"
  page_with_block "$counts_open" "$counts_close" "$table" "$page" > "$book"
  echo "conformance-badges: wrote the tables of hand runs and badge counts into $book"
  exit 0
fi

# The other modes: surface, mode and the cases the run ran, from ci-modes.tsv
# for a mode CI runs and from hand-run.tsv, with the day and the reason, for
# one measured by hand. scripts/checks/tx-ecosystem.sh fails a run whose count
# of cases differs from its row. Each badge is the count alone; the day and
# the reason of a hand run are on the book's conformance page.
mode_keys="$( { mode_rows "$ci_modes"; mode_rows "$hand_run"; } | cut -f1-2 | sort)"
if [[ -n "$(printf '%s\n' "$mode_keys" | uniq -d)" ]]; then
  echo "conformance-badges: a mode has a row in both $ci_modes and $hand_run:" >&2
  printf '%s\n' "$mode_keys" | uniq -d >&2
  exit 1
fi
while IFS=$'\t' read -r surface mode ran measured reason measured_suite; do
  list="$(pass_list "$surface" "$mode")"
  if [[ ! -f "$list" || ! "$ran" =~ ^[0-9]+$ ]]; then
    echo "conformance-badges: mode row '$surface $mode $ran' names no pass list or count" >&2
    exit 1
  fi
  if [[ -n "$measured$reason" ]] && [[ ! "$measured" =~ ^[0-9]{4}-[0-9]{2}-[0-9]{2}$ || -z "$reason" ]]; then
    echo "conformance-badges: $hand_run row '$surface $mode' names no day or no reason" >&2
    exit 1
  fi
  passed="$(grep -c . "$list" || true)"
  applicable=$((ran - $(not_applicable "$surface" "$mode")))
  if [[ "$passed" -gt "$applicable" ]]; then
    echo "conformance-badges: $list lists $passed cases, more than the $applicable of its row's $ran that apply" >&2
    exit 1
  fi
  label="$mode $(printf '%s' "$surface" | tr '[:lower:]' '[:upper:]')"
  # A hand run measured on an earlier suite says which on its badge, since the
  # README heading names the suite the other badges were measured on.
  if [[ -n "$measured_suite" && "$measured_suite" != "$suite" ]]; then
    label="$label $measured_suite"
  fi
  file="$(printf '%s' "$mode" | tr '.' '-')-$surface.json"
  claim="$(claim_field "$mode" 2)"
  if [[ -n "$claim" ]]; then
    # A mode FerroTERM does not claim shows so, in the informational blue, and
    # the book's table of badge counts gives its count and the reason.
    jq -cn --arg label "$label" --arg message "$claim" --argjson logo "$(badge_logo_fields shield-check)" \
      '{schemaVersion: 1, label: $label, message: $message, color: "blue"} + $logo' > "$out/$file"
    echo "conformance-badges: $file $claim"
    continue
  fi
  badge "$file" "$label" "$passed" "$applicable" "" shield-check "$(held "$surface" "$mode")"
done < <(mode_rows "$ci_modes"; mode_rows "$hand_run")
if mode_rows "$hand_run" | awk -F'\t' '$4 == "" || $5 == "" || $6 !~ /^[0-9]+\.[0-9]+\.[0-9]+$/ { bad = 1 } END { exit !bad }'; then
  echo "conformance-badges: every row of $hand_run names the day it was measured, why CI does not run it and the test cases version it ran" >&2
  exit 1
fi

# The FHIR versions served, from the version table of the book's FHIR versions
# page; a version marked ballot-tracking there says so on the badge.
versions_page=website/book/src/integrate/fhir-versions.md
served="$(awk -F'|' '/served under `\/r[0-9a-z]+`/ {
  version = $2; gsub(/[[:space:]]/, "", version)
  printf "%s%s%s", sep, version, ($4 ~ /ballot/ ? " ballot" : ""); sep = "·"
}' "$versions_page")"
[[ -n "$served" ]] || { echo "conformance-badges: $versions_page names no served version" >&2; exit 1; }
jq -cn --arg message "$served" --argjson logo "$(badge_logo_fields exchange)" \
  '{schemaVersion: 1, label: "versions served", message: $message, color: "blue"} + $logo' > "$out/fhir-versions.json"
echo "conformance-badges: fhir-versions.json $served"

count_rows() {
  local file="$1"
  grep -cvE '^(#|[[:space:]]*$)' "$file" || true
}

mvc=conformance/ehds/mvc-synthetic.tsv
if [[ -f "$mvc" ]]; then
  listed="$(count_rows "$mvc")"
  badge ehds-mvc.json "MyHealth@EU MVC 10.1.0 import" \
    "$listed" "$listed" " value sets" eu
fi

matrix=conformance/ehds/art6-code-systems.tsv
if [[ -f "$matrix" ]]; then
  systems="$(count_rows "$matrix")"
  proven="$(grep -vE '^(#|[[:space:]]*$)' "$matrix" | awk -F'\t' '$3 != "-"' | wc -l | tr -d ' ')"
  badge ehds-art6.json "EEHRxF draft 2026-11-23 Art 6" \
    "$proven" "$systems" " loaders" eu
fi

# The post-quantum safe uses of conformance/post-quantum.tsv, drawn by the
# shared helper and coloured with the failing rows an open upstream report
# holds; scripts/checks/post-quantum.sh holds both files to the tree.
pq_held="$(awk -F'\t' '!/^#/ && NF && $1 != "use"' conformance/post-quantum-upstream.tsv | wc -l | tr -d ' ')"
badge_post_quantum conformance/post-quantum.tsv "$pq_held" > "$out/post-quantum.json"
echo "conformance-badges: post-quantum.json $(jq -r .message "$out/post-quantum.json")"

# Every badge is its count alone, within the shared length limits; the
# breakdown is the book's conformance page and conformance/tx-ecosystem/README.md.
badge_length_check "$out"/*.json || exit 1
badge_length_readme README.md || exit 1
badge_block_check README.md || exit 1
badge_render_check README.md || exit 1
# The suite badges carry no suite version, so their README heading names it.
grep -qxF "**HL7 tx-ecosystem $suite**<br>" README.md || {
  echo "conformance-badges: README.md has no heading **HL7 tx-ecosystem $suite**<br> over the suite badges" >&2
  exit 1
}

# The README shows exactly the badges this script writes.
readme_badges=README.md
written="$(find "$out" -maxdepth 1 -name '*.json' -exec basename {} \; | sort)"
shown="$(grep -oE 'ferroterm\.eu%2Fconformance%2F[^)]+\.json' "$readme_badges" | sed 's/.*%2F//' | sort -u)"
if [[ "$written" != "$shown" ]]; then
  echo "conformance-badges: the README's endpoint badges differ from the badges written (- written, + shown):" >&2
  diff <(printf '%s\n' "$written") <(printf '%s\n' "$shown") | grep -E '^[<>]' | sed -e 's/^</  -/' -e 's/^>/  +/' >&2
  exit 1
fi

# The pass-list table of conformance/tx-ecosystem/README.md says what the lists,
# the suite total and hand-run.tsv say, row for row, and its prose names the
# day of each hand run.
table=conformance/tx-ecosystem/README.md
table_failures=0
while IFS=$'\t' read -r surface mode ran; do
  list="$(pass_list "$surface" "$mode")"
  row="| \`$mode\` | \`/$surface\` | \`${list##*/}\` | $(grep -c . "$list" || true) of $ran |"
  if ! grep -qF -- "$row" "$table"; then
    echo "conformance-badges: $table has no row starting $row" >&2
    table_failures=$((table_failures + 1))
  fi
done < <(badge_rows)
tick='`'
table_row="^[|] ${tick}[^${tick}]+${tick} [|] ${tick}/"
if [[ "$(grep -cE "$table_row" "$table")" != "$(badge_rows | wc -l | tr -d ' ')" ]]; then
  echo "conformance-badges: $table has a pass-list row that no list or mode row accounts for" >&2
  table_failures=$((table_failures + 1))
fi
for measured in $(mode_rows "$hand_run" | cut -f4 | sort -u); do
  if ! one_line "$table" | grep -qF "measured by hand on $measured"; then
    echo "conformance-badges: $table does not say the hand runs were measured by hand on $measured" >&2
    table_failures=$((table_failures + 1))
  fi
done
# The book's table of hand runs is the one hand-run.tsv renders.
rendered="$(mktemp)"
hand_run_table > "$rendered"
if ! grep -qxF "$hand_open" "$book" || ! diff -q <(book_with_table "$rendered") "$book" > /dev/null; then
  echo "conformance-badges: the table of hand runs in $book differs from $hand_run; run conformance-badges.sh --write-tables" >&2
  table_failures=$((table_failures + 1))
fi
counts_table > "$rendered"
if ! grep -qxF "$counts_open" "$book" || ! diff -q <(page_with_block "$counts_open" "$counts_close" "$rendered" "$book") "$book" > /dev/null; then
  echo "conformance-badges: the table of badge counts in $book differs from the pass lists, $held_rows and $not_claimed; run conformance-badges.sh --write-tables" >&2
  table_failures=$((table_failures + 1))
fi
rm -f "$rendered"
# The book's conformance page names, per surface, the general cases that do
# not apply there, as not-applicable.tsv counts them, and the fraction each
# general badge reads, and says each mode badge on /r4b leaves out its R4B
# surface cases.
inapplicable_sentence="do not apply on their surface: $(not_applicable r4 general) cases on R4, $(not_applicable r4b general) on R4B and $(not_applicable r5 general) on R5."
if ! one_line "$book" | grep -qF "$inapplicable_sentence"; then
  echo "conformance-badges: $book does not say the first two rows $inapplicable_sentence" >&2
  table_failures=$((table_failures + 1))
fi
fraction_sentence="R4 reads \`$(jq -r .message "$out/r4.json")\`, R4B \`$(jq -r .message "$out/r4b.json")\` and R5 \`$(jq -r .message "$out/r5.json")\`"
if ! one_line "$book" | grep -qF "$fraction_sentence"; then
  echo "conformance-badges: $book does not say $fraction_sentence" >&2
  table_failures=$((table_failures + 1))
fi
mode_sentence="badge on \`/r4b\` leaves the \`metadata\` case out of both numbers"
while IFS= read -r mode; do
  if ! { mode_rows "$ci_modes"; mode_rows "$hand_run"; } | awk -F'\t' -v mode="$mode" '$1 == "r4b" && $2 == mode { found = 1 } END { exit !found }'; then
    echo "conformance-badges: not-applicable.tsv holds an r4b $mode row, and no mode row runs $mode on /r4b" >&2
    table_failures=$((table_failures + 1))
  fi
done < <(awk -F'\t' '!/^#/ && $1 == "r4b" && $2 != "general" && $2 != "mode" { print $2 }' conformance/tx-ecosystem/not-applicable.tsv | sort -u)
if ! one_line "$book" | grep -qF "$mode_sentence"; then
  echo "conformance-badges: $book does not say each mode $mode_sentence" >&2
  table_failures=$((table_failures + 1))
fi
[[ "$table_failures" -eq 0 ]] || exit 1

if [[ -n "$self_test" ]]; then
  # Each surface's badge is its count alone, over the cases that apply there;
  # the book page names the cases that do not.
  for version in r4 r4b r5; do
    if ! jq -er '.message | test("^[0-9]+/[0-9]+$")' "$out/$version.json" > /dev/null; then
      echo "conformance-badges: self-test: the $version badge is more than its count" >&2
      exit 1
    fi
    if [[ "$(jq -r '.message | split("/")[1]' "$out/$version.json")" != "$((total - $(not_applicable "$version" general)))" ]]; then
      echo "conformance-badges: self-test: the $version badge counts a case that does not apply on it" >&2
      exit 1
    fi
  done
  if one_line "$book" | grep -qF "do not apply on their surface: 999 cases on R4,"; then
    echo "conformance-badges: self-test: the not-applicable sentence matches a wrong count" >&2
    exit 1
  fi
  badge_length_check "$out"/*.json || exit 1
  # A book page whose table of hand runs lost a row is caught.
  hand_run_table | sed '4d' > "$out/table.md"
  if diff -q <(book_with_table "$out/table.md") "$book" > /dev/null; then
    echo "conformance-badges: self-test: a table of hand runs short of a row passes" >&2
    exit 1
  fi
  rm "$out/table.md"
  badge long.json "tx-ecosystem 1.12.0 terminology tx.fhir.org R4B" 29 297 " cases passed of all" shield-check > /dev/null
  if badge_length_check "$out/long.json" 2>/dev/null; then
    echo "conformance-badges: self-test: a badge past the length limits passes" >&2
    exit 1
  fi
  rm "$out/long.json"
  badge_length_self_test > /dev/null || exit 1
  badge_count_color_self_test > /dev/null || exit 1
  printf '[![x](https://img.shields.io/badge/CRA-information%%20for%%20all%%20users-blue?logo=x)](x)\n' > "$out/long.md"
  if badge_length_readme "$out/long.md" 2>/dev/null; then
    echo "conformance-badges: self-test: a static badge past 20 characters passes" >&2
    exit 1
  fi
  rm "$out/long.md"
  for claim in "FHIR R4 certified" "EHDS compliant" "Conformant terminology"; do
    if (badge probe.json "$claim" 1 1 "" eu) 2>/dev/null; then
      echo "conformance-badges: self-test: '$claim' was written" >&2
      exit 1
    fi
  done
  badge probe.json "EEHRxF draft 2026-11-23 Art 6 code systems" 1 16 " loaders" eu > /dev/null
  badge_logo_check "$out"/*.json || exit 1
  # Each tx-ecosystem badge is checked with the cases held upstream on it.
  checked=()
  for file in "$out"/*.json; do
    entry="$file"
    while IFS=$'\t' read -r surface mode _; do
      name="$(printf '%s' "$mode" | tr '.' '-')-$surface.json"
      [[ "$mode" != general ]] || name="$surface.json"
      [[ "$(basename "$file")" != "$name" ]] || entry="$file=$(held "$surface" "$mode")"
    done < <(badge_rows)
    [[ "$(basename "$file")" != post-quantum.json ]] || entry="$file=$pq_held"
    checked+=("$entry")
  done
  badge_color_check "${checked[@]}" || exit 1
  for want in "0 16 red" "1 16 yellow" "16 16 brightgreen"; do
    read -r passed whole colour <<<"$want"
    badge colour.json "EEHRxF draft 2026-11-23 Art 6 code systems" "$passed" "$whole" " loaders" eu > /dev/null
    [[ "$(jq -r .color "$out/colour.json")" == "$colour" ]] || {
      echo "conformance-badges: self-test: $passed of $whole is not $colour" >&2
      exit 1
    }
  done
  jq -c '.color = "blue"' "$out/colour.json" > "$out/blue.json"
  if badge_color_check "$out/blue.json" 2>/dev/null; then
    echo "conformance-badges: self-test: a counted badge in blue passes" >&2
    exit 1
  fi
  rm "$out/blue.json" "$out/colour.json"
  [[ "$(jq -r '.namedLogo + .labelColor' "$out/probe.json")" == "europeanunion#003399" ]] || {
    echo "conformance-badges: self-test: the EEHRxF badge carries no EU emblem on EU blue" >&2
    exit 1
  }
  jq -c 'del(.namedLogo)' "$out/probe.json" > "$out/bare.json"
  if badge_logo_check "$out/bare.json" 2>/dev/null; then
    echo "conformance-badges: self-test: a badge without a logo passes" >&2
    exit 1
  fi
  printf '[![x](https://img.shields.io/badge/x-y-blue)](x)\n' > "$out/README.md"
  if badge_logo_readme "$out/README.md" 2>/dev/null; then
    echo "conformance-badges: self-test: a static badge without a logo passes" >&2
    exit 1
  fi
  badge_logo_readme README.md || exit 1
  printf '**Conformance and compliance**<br>\n%s<br>\n' "$badge_caption" > "$out/README.md"
  badge_caption_check "$out/README.md" || exit 1
  printf '**Conformance and compliance**<br>\n' > "$out/README.md"
  if badge_caption_check "$out/README.md" 2>/dev/null; then
    echo "conformance-badges: self-test: a README without the conformance caption passes" >&2
    exit 1
  fi
  badge_caption_check README.md || exit 1
  echo "conformance-badges: self-test OK"
  exit 0
fi

