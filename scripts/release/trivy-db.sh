#!/usr/bin/env bash
# SPDX-FileCopyrightText: Cadasto B.V.
# SPDX-License-Identifier: BUSL-1.1
# Downloads the vulnerability database a scan reads, says how old it is, and
# refuses one that is too old.
#
# A scan with an old database gives a clean result for an advisory published
# since, and its record reads the same as one of a scan that knew it. Every
# lane that scans therefore runs this first and scans with
# TRIVY_SKIP_DB_UPDATE=true, so that all its scans read the database named
# here. Trivy's own default tries a mirror first, which can serve an older
# build; this takes the project's own registry and nothing else.
#
# The limit is 24 hours, the time after which the database itself says that it
# is due for an update (`NextUpdate`). No specification governs it: our own
# design, for Regulation (EU) 2024/2847 Annex I Part I(2)(a).
#
# Usage:
#   scripts/release/trivy-db.sh <out.json>   # {repository, updated_at, downloaded_at}
#   scripts/release/trivy-db.sh --self-test
#
# Exit codes: 0 the database is fresh, 1 it is too old, cannot be downloaded or
# does not say its age, 2 a usage error.
set -euo pipefail

readonly REPOSITORY="ghcr.io/aquasecurity/trivy-db:2"
readonly LIMIT_HOURS=24

fail() {
  echo "::error::trivy-db: $*" >&2
  exit 1
}

# epoch <RFC 3339 in UTC>: its seconds, or nothing for text that is no instant.
epoch() {
  jq -rn --arg at "$1" '$at | sub("\\.[0-9]+Z$"; "Z") | try fromdateiso8601 catch empty'
}

fetch() {
  local out="$1" about updated downloaded at now
  trivy image --download-db-only --db-repository "$REPOSITORY" --quiet \
    || fail "the database could not be downloaded from ${REPOSITORY}"
  about="$(trivy version --format json)" || fail "trivy does not say which database it holds"
  updated="$(jq -r '.VulnerabilityDB.UpdatedAt // empty' <<<"$about")" \
    || fail "trivy does not say which database it holds"
  downloaded="$(jq -r '.VulnerabilityDB.DownloadedAt // empty' <<<"$about")"
  at="$(epoch "$updated")"
  [[ -n "$at" ]] || fail "the database does not say when it was made (UpdatedAt '${updated}')"
  now="$(date -u +%s)"
  echo "trivy-db: ${REPOSITORY}, made ${updated}, $(( (now - at) / 3600 )) hour(s) ago"
  if [[ "$(( now - at ))" -gt "$(( LIMIT_HOURS * 3600 ))" ]]; then
    fail "the database was made ${updated}, more than ${LIMIT_HOURS} hours ago, so a scan would miss what was published since"
  fi
  jq -n --arg repository "$REPOSITORY" --arg updated "$updated" --arg downloaded "$downloaded" \
    '{repository: $repository, updated_at: $updated, downloaded_at: $downloaded}' > "$out"
}

# The self-test: a stub `trivy` answers each case.
self_test() {
  local tmp failed=0
  tmp="$(mktemp -d)"
  # shellcheck disable=SC2064 # expand now: $tmp is local and gone at EXIT time
  trap "rm -rf '$tmp'" EXIT
  mkdir "$tmp/bin"
  cat > "$tmp/bin/trivy" <<'SH'
#!/usr/bin/env bash
if [[ "$1" == image ]]; then
  printf '%s\n' "$*" > "$STUB_CALL"
  exit "${STUB_DOWNLOAD:-0}"
fi
printf '%s\n' "$STUB_VERSION"
SH
  chmod +x "$tmp/bin/trivy"

  # made <seconds ago>: what `trivy version` answers for a database that old.
  made() {
    jq -cn --argjson ago "$1" '{Version: "0", VulnerabilityDB: {
      UpdatedAt: (now - $ago | floor | todate | sub("Z$"; ".301891129Z")),
      DownloadedAt: (now | floor | todate)}}'
  }

  # expect <label> <exit> <output fragment> <version answer> [download exit]
  expect() {
    local label="$1" status="$2" want="$3" version="$4" download="${5:-0}" rc=0 said
    rm -f "$tmp/out.json"
    said="$(PATH="$tmp/bin:$PATH" STUB_CALL="$tmp/call" STUB_VERSION="$version" \
      STUB_DOWNLOAD="$download" bash "$0" "$tmp/out.json" 2>&1)" || rc=$?
    if [[ "$rc" -ne "$status" || "$said" != *"$want"* ]]; then
      printf 'self-test FAILED: %s: exit %s, expected %s with "%s": %s\n' "$label" "$rc" "$status" "$want" "$said" >&2
      failed=1
    elif [[ "$rc" -ne 0 && -e "$tmp/out.json" ]]; then
      echo "self-test FAILED: ${label}: a refusal wrote a record" >&2
      failed=1
    else
      echo "  self-test: ${label}"
    fi
  }

  expect "a database of two hours is accepted and its age said" 0 "2 hour(s) ago" "$(made 7200)"
  jq -e --arg repository "$REPOSITORY" '.repository == $repository and (.updated_at | endswith(".301891129Z"))' \
    "$tmp/out.json" >/dev/null || { echo "self-test FAILED: the record does not carry the date" >&2; failed=1; }
  grep -qF -- "--db-repository $REPOSITORY" "$tmp/call" \
    || { echo "self-test FAILED: the database is not asked from its named repository" >&2; failed=1; }
  expect "a database just inside the limit is accepted" 0 "23 hour(s) ago" "$(made 86000)"
  expect "a database past the limit is refused" 1 "more than ${LIMIT_HOURS} hours ago" "$(made 90000)"
  expect "a download that fails is refused" 1 "could not be downloaded" "$(made 7200)" 1
  expect "no database is refused" 1 "does not say when it was made" '{"Version":"0"}'
  expect "a date that is none is refused" 1 "does not say when it was made" '{"VulnerabilityDB":{"UpdatedAt":"yesterday"}}'
  expect "an answer that is no JSON is refused" 1 "does not say which database" 'trivy 0'

  [[ "$failed" -eq 0 ]] || { echo "trivy-db --self-test: FAILED" >&2; return 1; }
  echo "trivy-db --self-test: OK."
}

case "${1:-}" in
--self-test) self_test ;;
"" | -*)
  echo "usage: $0 <out.json> | --self-test" >&2
  exit 2
  ;;
*) fetch "$1" ;;
esac
