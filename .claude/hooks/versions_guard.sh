#!/usr/bin/env bash
# SPDX-FileCopyrightText: Cadasto B.V.
# SPDX-License-Identifier: BUSL-1.1
# .claude/hooks/versions_guard.sh: the pin matrix guard.
#
# When an edited file is docs/VERSIONS.md or a file that repeats a pin (the
# product version, the licence parameters, a vendored corpus's
# PROVENANCE.md or the vendor script that writes it), run
# scripts/checks/versions.sh. The console pins are the agent kit's
# console_pins_guard.sh, a hook of its own.
#
#   versions_guard.sh          Claude Code PostToolUse hook (Edit|Write)
#
# Exit 2 names each finding. No specification governs the pins: our own
# design.

set -uo pipefail

command -v jq >/dev/null 2>&1 || { echo "versions_guard: needs jq" >&2; exit 1; }

payload="$(cat)" || exit 0
file="$(jq -r '.tool_input.file_path // empty' <<<"$payload" 2>/dev/null)" || exit 0
[[ -n "$file" ]] || exit 0
case "$file" in */node_modules/* | */target/*) exit 0 ;; *) ;; esac
root="${CLAUDE_PROJECT_DIR:-$(cd "$(dirname "$0")/../.." && pwd)}"
rel="${file#"$root"/}"
base="$(basename "$file")"

watched=0
case "$rel" in
docs/VERSIONS.md | LICENSE | NOTICE | Cargo.toml | rust-toolchain.toml | CITATION.cff | compose.yaml | README.md | website/site/pages/index.js | scripts/vendor/*.sh) watched=1 ;;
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
