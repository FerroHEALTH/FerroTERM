#!/usr/bin/env bash
# SPDX-FileCopyrightText: Cadasto B.V.
# SPDX-License-Identifier: BUSL-1.1
# .claude/hooks/versions_guard.sh: the pin guard.
#
# Two checks, one hook:
#   - the pin matrix: when an edited file is docs/VERSIONS.md or a file that
#     repeats a pin (the product version, the licence parameters, a vendored
#     corpus's PROVENANCE.md or the vendor script that writes it), run
#     scripts/checks/versions.sh;
#   - the console pins of FerroUI's agent kit: every dependency,
#     devDependency, optionalDependency and override of a console's
#     package.json is an exact version (`1.2.3`, `1.2.3-rc.1` or an `npm:`
#     alias to one), and the workspace requires `laravel-rust` as `=X.Y.Z`
#     with X.Y.Z the version `.agents/skills/PROVENANCE.md` records, so the
#     framework skills move with the framework.
#
#   versions_guard.sh          Claude Code PostToolUse hook (Edit|Write)
#   versions_guard.sh --all    checks every console's pins; CI runs this form
#
# Exit 2 (hook) or 1 (--all) names each finding. No specification governs
# the pins: our own design.

set -uo pipefail

findings=""

# The `laravel-rust` requirement of the workspace or, failing that, of the
# console's own Cargo.toml.
laravel_requirement() {
  local console="$1" root="$2" file req
  for file in "$console/Cargo.toml" "$root/Cargo.toml"; do
    [[ -f "$file" ]] || continue
    req="$(sed -nE 's/^[[:space:]]*laravel-rust[[:space:]]*=[[:space:]]*(\{[^}]*version[[:space:]]*=[[:space:]]*)?"([^"]+)".*/\2/p' "$file" | head -n 1)"
    if [[ -n "$req" ]]; then
      printf '%s\t%s\n' "$file" "$req"
      return
    fi
  done
}

check_console() {
  local console="$1" root="$2"
  local pkg="$console/package.json"
  local provenance="$root/.agents/skills/PROVENANCE.md"
  local exact='^(npm:(@[^/]+/)?[^@]+@)?[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$'
  if [[ -f "$pkg" ]]; then
    if ! jq -e . "$pkg" >/dev/null 2>&1; then
      findings+=$'\n'"  $pkg is not valid JSON"
    else
      findings+=$'\n'"$(jq -r --arg re "$exact" --arg pkg "$pkg" '
        [ (.dependencies // {}), (.devDependencies // {}), (.optionalDependencies // {}), (.overrides // {}) ]
        | add // {}
        | to_entries[]
        | select((.value | type) == "string")
        | select((.value | test($re)) | not)
        | "  \($pkg) \(.key): \"\(.value)\" is not an exact version"' "$pkg")"
    fi
  fi
  local found cargo req want
  found="$(laravel_requirement "$console" "$root")"
  [[ -n "$found" ]] || return 0
  cargo="${found%%$'\t'*}"
  req="${found#*$'\t'}"
  if [[ ! "$req" =~ ^=[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
    findings+=$'\n'"  $cargo requires laravel-rust \"$req\"; pin it as \"=X.Y.Z\""
  fi
  want="$(sed -nE 's/.*laravel-rust ([0-9]+\.[0-9]+\.[0-9]+).*/\1/p' "$provenance" 2>/dev/null | head -n 1)"
  if [[ -z "$want" ]]; then
    findings+=$'\n'"  $provenance is missing or names no laravel-rust version; copy the skills from FerroUI's agent kit"
  elif [[ "${req#=}" != "$want" ]]; then
    findings+=$'\n'"  $cargo pins laravel-rust ${req#=}, the skills in .agents/skills/ are $want's; copy the skills of FerroUI's agent kit for ${req#=}"
  fi
}

check_every_console() {
  local root="$1" console
  for console in "$root"/app/*-console; do
    [[ -d "$console" ]] && check_console "$console" "$root"
  done
}

report() {
  findings="$(printf '%s' "$findings" | sed '/^[[:space:]]*$/d')"
  [[ -z "$findings" ]] && return 0
  echo "versions_guard: the console pins disagree:" >&2
  printf '%s\n' "$findings" >&2
  echo "Pin the version you read on the registry (npm install <pkg>@<version> --save-exact) and keep laravel-rust and .agents/skills/ on one version." >&2
  return 1
}

command -v jq >/dev/null 2>&1 || { echo "versions_guard: needs jq" >&2; exit 1; }

if [[ "${1:-}" == --all ]]; then
  root="$(git rev-parse --show-toplevel)"
  check_every_console "$root"
  report || exit 1
  echo "versions_guard: every console's pins agree"
  exit 0
fi

payload="$(cat)" || exit 0
file="$(jq -r '.tool_input.file_path // empty' <<<"$payload" 2>/dev/null)" || exit 0
[[ -n "$file" ]] || exit 0
case "$file" in */node_modules/* | */target/*) exit 0 ;; *) ;; esac
root="${CLAUDE_PROJECT_DIR:-$(cd "$(dirname "$0")/../.." && pwd)}"
rel="${file#"$root"/}"
base="$(basename "$file")"

case "$rel" in
app/*-console/package.json | app/*-console/Cargo.toml) check_console "$root/$(dirname -- "$rel")" "$root" ;;
Cargo.toml | .agents/skills/PROVENANCE.md) check_every_console "$root" ;;
*) ;;
esac
report || exit 2

watched=0
case "$rel" in
docs/VERSIONS.md | LICENSE | NOTICE | Cargo.toml | rust-toolchain.toml | CITATION.cff | compose.yaml | README.md | website/landing/index.html | scripts/vendor/*.sh) watched=1 ;;
.agents/*) ;;
*)
  case "$base" in
  VERSIONS.md | LICENSE | NOTICE | rust-toolchain.toml | CITATION.cff | compose.yaml | README.md | Dockerfile | PROVENANCE.md) watched=1 ;;
  *) ;;
  esac
  ;;
esac

[[ "$watched" -eq 1 ]] || exit 0
[[ -x "$root/scripts/checks/versions.sh" ]] || exit 0
if ! out="$("$root/scripts/checks/versions.sh" 2>&1)"; then
  printf '%s\n' "$out" >&2
  exit 2
fi
exit 0
