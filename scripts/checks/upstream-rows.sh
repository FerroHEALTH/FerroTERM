#!/usr/bin/env bash
# SPDX-FileCopyrightText: Cadasto B.V.
# SPDX-License-Identifier: BUSL-1.1
# The upstream-row guard (#1545). A row of conformance/tx-ecosystem/upstream.tsv
# says an open upstream-report issue holds a failing case, and a row of
# conformance/post-quantum-upstream.tsv a failing post-quantum use; each badge
# then colours by the rest (scripts/checks/conformance-badges.sh). This guard
# asks the tracker for every issue a row names and fails when one is closed,
# unknown, or carries no upstream-report label, so a row whose issue closes
# leaves the file and counts against the badge colour again. No specification
# governs this: our own design.
#
#   scripts/checks/upstream-rows.sh              # check the upstream rows
#   scripts/checks/upstream-rows.sh --self-test  # the cases, against a stub gh
#
# The badges are drawn from the committed rows, so conformance-badges.sh needs
# no tracker; this guard is where the tracker is read. It needs a `gh` that can
# read the repository's issues: locally your login, in CI the job's
# GITHUB_TOKEN with `issues: read`. When `gh` is absent, unauthenticated or
# offline, the guard says so and exits 0 outside CI and 1 in it, so it never
# blocks offline work and never passes CI unread.
#
# Exit 0 = every row names an open upstream-report issue (or the guard
# skipped), 1 = a row names another issue, 2 = a usage error.
set -euo pipefail
cd "$(dirname "$0")/../.."

readonly LABEL=upstream-report

# Checks every issue column $2 of the rows of file $1 names; prints one error
# per issue the tracker does not answer as an open upstream-report issue.
check_rows() {
  local file="$1" column="$2" number answer state labels fail=0 checked=0
  while IFS= read -r number; do
    checked=$((checked + 1))
    if ! answer="$(gh issue view "$number" --json state,labels \
      --jq '.state + " " + ([.labels[].name] | join(","))' 2>/dev/null </dev/null)"; then
      answer=UNKNOWN
    fi
    state="${answer%% *}"
    labels=",${answer#* },"
    if [[ "$state" = OPEN && "$labels" == *",$LABEL,"* ]]; then
      continue
    fi
    fail=1
    case "$state" in
      CLOSED) echo "::error file=$file::$file names #$number, which is closed: drop its rows, which count against the badge colour again, or name the open issue that holds them." >&2 ;;
      OPEN) echo "::error file=$file::$file names #$number, which carries no $LABEL label." >&2 ;;
      *) echo "::error file=$file::$file names #$number, which the tracker does not answer as an issue." >&2 ;;
    esac
  done < <(awk -F'\t' -v column="$column" '!/^#/ && NF && $column != "issue" { print $column }' "$file" | sort -un)
  if [[ "$fail" -eq 0 ]]; then
    echo "upstream-rows: $checked issue(s) named by $file, all open and labelled $LABEL."
  fi
  return "$fail"
}

# The cases of check_rows over a scratch file and a stub gh that answers #1
# open and labelled, #2 closed, #3 open without the label, and nothing else.
self_test() {
  local work issue
  work="$(mktemp -d)"
  mkdir -p "$work/bin"
  cat >"$work/bin/gh" <<'STUB'
#!/usr/bin/env bash
case "$3" in
  1) echo "OPEN documentation,upstream-report" ;;
  2) echo "CLOSED upstream-report" ;;
  3) echo "OPEN documentation" ;;
  *) exit 1 ;;
esac
STUB
  chmod +x "$work/bin/gh"
  printf 'surface\tmode\tcase\tissue\nr4\tgeneral\tx\t1\nr4\tgeneral\ty\t1\n' >"$work/rows.tsv"
  if ! PATH="$work/bin:$PATH" check_rows "$work/rows.tsv" 4 >/dev/null 2>&1; then
    echo "upstream-rows: self-test FAILED: rows naming an open labelled issue are refused" >&2
    rm -r "$work"
    return 1
  fi
  for issue in 2 3 4; do
    printf 'surface\tmode\tcase\tissue\nr4\tgeneral\tx\t1\nr5\tgeneral\tz\t%s\n' "$issue" >"$work/rows.tsv"
    if PATH="$work/bin:$PATH" check_rows "$work/rows.tsv" 4 >/dev/null 2>&1; then
      echo "upstream-rows: self-test FAILED: a row naming #$issue passes" >&2
      rm -r "$work"
      return 1
    fi
  done
  printf 'use\tissue\na use\t1\n' >"$work/rows.tsv"
  if ! PATH="$work/bin:$PATH" check_rows "$work/rows.tsv" 2 >/dev/null 2>&1; then
    echo "upstream-rows: self-test FAILED: a two-column row naming an open labelled issue is refused" >&2
    rm -r "$work"
    return 1
  fi
  printf 'use\tissue\na use\t2\n' >"$work/rows.tsv"
  if PATH="$work/bin:$PATH" check_rows "$work/rows.tsv" 2 >/dev/null 2>&1; then
    echo "upstream-rows: self-test FAILED: a two-column row naming a closed issue passes" >&2
    rm -r "$work"
    return 1
  fi
  rm -r "$work"
  echo "upstream-rows: self-test OK"
}

case "${1:-}" in
  --self-test)
    self_test
    exit
    ;;
  "") ;;
  *)
    echo "usage: $0 [--self-test]" >&2
    exit 2
    ;;
esac

if ! command -v gh >/dev/null 2>&1 || ! gh repo view --json name >/dev/null 2>&1; then
  if [[ -n "${CI:-}" ]]; then
    echo "upstream-rows: gh cannot read the repository, so the upstream rows are unchecked." >&2
    exit 1
  fi
  echo "upstream-rows: skipped: gh cannot read the repository (absent, unauthenticated or offline)."
  exit 0
fi
status=0
check_rows conformance/tx-ecosystem/upstream.tsv 4 || status=1
check_rows conformance/post-quantum-upstream.tsv 2 || status=1
exit "$status"
