#!/usr/bin/env bash
# SPDX-FileCopyrightText: Cadasto B.V.
# SPDX-License-Identifier: BUSL-1.1
# The fuzz crate's shared pins follow the workspace.
#
# `fuzz/` is its own Cargo workspace with its own manifest and lock, so the
# root `[workspace.dependencies]` table never reaches it. For every registry
# crate `fuzz/Cargo.toml [dependencies]` names that the root table also names,
# the guard refuses a version requirement other than the root table's. For the
# FHIR model the fuzz targets parse (`LOCKED`), it also refuses a
# `fuzz/Cargo.lock` with no copy or more than one copy, and a locked version
# the root `Cargo.lock` does not hold. Any other shared crate may lock apart:
# Dependabot moves only the root lock, and a patch step there is no drift.
#
# Path and git dependencies are skipped: neither has a registry pin to
# follow. No FHIR or SNOMED CT specification governs this: our own design.
#
#   scripts/checks/fuzz-pins.sh [--self-test] [<repository root>]
#
# Exit 0 when every shared pin agrees, 1 on a drift.
set -euo pipefail

readonly LOCKED=(fhir-types)

# Prints `name<TAB>requirement` for each registry dependency of one manifest
# section, the single-line forms `name = "req"` and `name = { version = "req" }`.
requirements() {
  local manifest="$1" section="$2"
  awk -v section="[$section]" '
    /^\[/ { inside = ($0 == section); next }
    !inside || /^[[:space:]]*(#|$)/ { next }
    {
      name = $1
      if ($0 ~ /(path|git)[[:space:]]*=/) next
      if (match($0, /=[[:space:]]*"[^"]*"/)) {
        req = substr($0, RSTART, RLENGTH)
      } else if (match($0, /version[[:space:]]*=[[:space:]]*"[^"]*"/)) {
        req = substr($0, RSTART, RLENGTH)
      } else next
      sub(/^[^"]*"/, "", req); sub(/"$/, "", req)
      print name "\t" req
    }' "$manifest"
}

# Prints every locked version of one crate in a lock, one per line.
locked() {
  local lock="$1" crate="$2"
  awk -v name="\"$crate\"" '
    $1 == "name" && $3 == name { hit = 1; next }
    hit && $1 == "version" { gsub(/"/, "", $3); print $3; hit = 0 }
    /^\[\[package\]\]/ { hit = 0 }' "$lock"
}

check() {
  local root="$1" fail=0 name req want fuzz_versions root_versions count
  local -A workspace=()
  while IFS=$'\t' read -r name req; do
    workspace[$name]="$req"
  done < <(requirements "$root/Cargo.toml" workspace.dependencies)

  while IFS=$'\t' read -r name req; do
    want="${workspace[$name]:-}"
    [[ -n "$want" ]] || continue
    if [[ "$req" != "$want" ]]; then
      printf '  DRIFT: fuzz/Cargo.toml requires %s %s, the workspace pins %s\n' "$name" "$req" "$want" >&2
      fail=1
      continue
    fi
    if [[ " ${LOCKED[*]} " != *" $name "* ]]; then
      printf '  OK: %s %s\n' "$name" "$req"
      continue
    fi
    fuzz_versions="$(locked "$root/fuzz/Cargo.lock" "$name")"
    root_versions="$(locked "$root/Cargo.lock" "$name")"
    count="$(grep -c . <<<"$fuzz_versions" || true)"
    if [[ "$count" -ne 1 ]]; then
      printf '  DRIFT: fuzz/Cargo.lock holds %s copies of %s (%s), expected one\n' \
        "$count" "$name" "$(tr '\n' ' ' <<<"$fuzz_versions" | sed 's/ $//')" >&2
      fail=1
    elif ! grep -qxF "$fuzz_versions" <<<"$root_versions"; then
      printf '  DRIFT: fuzz/Cargo.lock resolves %s %s, the root Cargo.lock holds %s\n' \
        "$name" "$fuzz_versions" "$(tr '\n' ' ' <<<"$root_versions" | sed 's/ $//')" >&2
      fail=1
    else
      printf '  OK: %s %s, locked at %s in both workspaces\n' "$name" "$req" "$fuzz_versions"
    fi
  done < <(requirements "$root/fuzz/Cargo.toml" dependencies)
  return "$fail"
}

# Writes one synthetic repository: the root pins fhir-types 0.7.0 and serde 1.0.200.
fixture() {
  local dir="$1" fuzz_req="$2" fuzz_lock="$3"
  mkdir -p "$dir/fuzz"
  cat >"$dir/Cargo.toml" <<'EOF'
[workspace.dependencies]
# a comment
fhir-types = { version = "0.7.0", default-features = false, features = ["r4"] }
serde = "1.0.200"
EOF
  cat >"$dir/Cargo.lock" <<'EOF'
[[package]]
name = "fhir-types"
version = "0.7.0"

[[package]]
name = "serde"
version = "1.0.210"
EOF
  cat >"$dir/fuzz/Cargo.toml" <<EOF
[workspace]

[dependencies]
libfuzzer-sys = "0.4.13"
rf2 = { path = "../crates/rf2" }
fhir-types = $fuzz_req
serde = "1.0.200"

[[bin]]
name = "x"
EOF
  printf '%s\n' "$fuzz_lock" >"$dir/fuzz/Cargo.lock"
}

self_test() {
  local dir out
  dir="$(mktemp -d)"
  # shellcheck disable=SC2064 # $dir is expanded now, while it is still set.
  trap "rm -rf '$dir'" EXIT
  local serde_lock=$'[[package]]\nname = "serde"\nversion = "1.0.210"'
  local one=$'[[package]]\nname = "fhir-types"\nversion = "0.7.0"\n\n'"$serde_lock"
  local two=$'[[package]]\nname = "fhir-types"\nversion = "0.3.0"\n\n[[package]]\nname = "fhir-types"\nversion = "0.7.0"\n\n'"$serde_lock"
  local other=$'[[package]]\nname = "fhir-types"\nversion = "0.7.1"\n\n'"$serde_lock"

  fixture "$dir/agree" '"0.7.0"' "$one"
  check "$dir/agree" >/dev/null 2>&1 || { echo "self-test: agreeing pins refused" >&2; return 1; }

  fixture "$dir/table" '{ version = "0.7.0" }' "$one"
  check "$dir/table" >/dev/null 2>&1 || { echo "self-test: the table form refused" >&2; return 1; }

  fixture "$dir/apart" '"0.7.0"' "${one/1.0.210/1.0.211}"
  check "$dir/apart" >/dev/null 2>&1 || { echo "self-test: serde locked apart refused" >&2; return 1; }

  local name req lock want
  for name in requirement copies version; do
    case "$name" in
      requirement) req='"0.3.0"'; lock="$one"; want='requires fhir-types 0.3.0, the workspace pins 0.7.0' ;;
      copies) req='"0.7.0"'; lock="$two"; want='holds 2 copies of fhir-types (0.3.0 0.7.0)' ;;
      version) req='"0.7.0"'; lock="$other"; want='resolves fhir-types 0.7.1, the root Cargo.lock holds 0.7.0' ;;
      *) echo "self-test: no drift case named $name" >&2; return 1 ;;
    esac
    fixture "$dir/$name" "$req" "$lock"
    if out="$(check "$dir/$name" 2>&1)"; then
      echo "self-test: the $name drift passed" >&2
      return 1
    fi
    grep -qF "$want" <<<"$out" || { printf 'self-test: the %s drift said\n%s\n' "$name" "$out" >&2; return 1; }
  done
  echo "fuzz-pins self-test: ok"
}

if [[ "${1:-}" == "--self-test" ]]; then
  self_test
  exit
fi

root="${1:-$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)}"
echo "== fuzz pins (fuzz/Cargo.toml, fuzz/Cargo.lock <-> the workspace)"
check "$root"
