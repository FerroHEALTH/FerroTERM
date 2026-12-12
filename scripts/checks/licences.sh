#!/usr/bin/env bash
# SPDX-FileCopyrightText: Cadasto B.V.
# SPDX-License-Identifier: BUSL-1.1
# The licence split (no specification governs this: our own design, the
# owner's decision of 2026-12-12). The project's own code is BUSL-1.1
# (LICENSE); the open-format reader crates in OPEN are MIT OR Apache-2.0.
#
# An open crate says `license = "MIT OR Apache-2.0"`, ships LICENSE-MIT and
# LICENSE-APACHE in its package and no BUSL LICENSE, and every SPDX licence
# header under it names the dual licence. Every other crates/* member
# inherits BUSL-1.1 from the workspace, and no file outside the open crates
# claims MIT or Apache-2.0. deny.toml grants no BUSL-1.1 exception to an
# open crate. Vendored trees (a directory with a PROVENANCE.md) keep their
# upstream terms and are skipped.
#
#   scripts/checks/licences.sh              check the tree
#   scripts/checks/licences.sh --self-test  check the check
#
# Exit 0 when the tree keeps the split. Exit 1 naming each breach.
set -euo pipefail

readonly OPEN=(sct-ecl sct-scg loinc rxnorm-rrf icd11 classification gstandaard labcodeset dhd-thesaurus rf2)
readonly DUAL='MIT OR Apache-2.0'

if [[ "${1:-}" == "--self-test" ]]; then
  script="$(cd "$(dirname "$0")" && pwd)/$(basename "$0")"
  tmp="$(mktemp -d)"
  trap 'rm -rf "$tmp"' EXIT
  base="$tmp/base"
  mkdir -p "$base/scripts/checks" "$base/app"
  cp "$script" "$base/scripts/checks/licences.sh"
  printf 'Business Source License 1.1\n' >"$base/LICENSE"
  printf '[workspace.package]\nlicense = "BUSL-1.1"\n' >"$base/Cargo.toml"
  printf '[licenses]\nexceptions = [\n  { allow = ["BUSL-1.1"], crate = "concept-graph" },\n]\n' >"$base/deny.toml"
  printf '// SPDX-License-Identifier: BUSL-1.1\n' >"$base/app/main.rs"
  for name in "${OPEN[@]}"; do
    dir="$base/crates/$name"
    mkdir -p "$dir/src"
    printf '[package]\nname = "%s"\nlicense = "%s"\ninclude = ["src/**", "README.md", "LICENSE-MIT", "LICENSE-APACHE"]\n' "$name" "$DUAL" >"$dir/Cargo.toml"
    printf 'MIT License\n\nCopyright (c) 2026 Cadasto B.V.\n' >"$dir/LICENSE-MIT"
    printf 'Apache License\nVersion 2.0, January 2004\n' >"$dir/LICENSE-APACHE"
    printf '// SPDX-License-Identifier: %s\n' "$DUAL" >"$dir/src/lib.rs"
  done
  mkdir -p "$base/crates/sct-ecl/vendor" "$base/crates/concept-graph/src"
  printf 'upstream\n' >"$base/crates/sct-ecl/vendor/PROVENANCE.md"
  printf '# SPDX-License-Identifier: Apache-2.0\n' >"$base/crates/sct-ecl/vendor/grammar.sh"
  printf '[package]\nname = "concept-graph"\nlicense.workspace = true\n' >"$base/crates/concept-graph/Cargo.toml"
  printf 'Business Source License 1.1\n' >"$base/crates/concept-graph/LICENSE"
  printf '// SPDX-License-Identifier: BUSL-1.1\n' >"$base/crates/concept-graph/src/lib.rs"
  (cd "$base" && git init -q && git add -A && bash scripts/checks/licences.sh >/dev/null 2>&1) || {
    echo "self-test: a tree that keeps the split failed" >&2
    exit 1
  }
  # Each case breaks the split once, in a fresh copy, and must be named.
  case_n=0
  breaks() {
    local want="$1" change="$2" out
    case_n=$((case_n + 1))
    local tree="$tmp/case$case_n"
    cp -R "$base" "$tree"
    (cd "$tree" && eval "$change" && git add -A)
    if out="$(cd "$tree" && bash scripts/checks/licences.sh 2>&1)"; then
      echo "self-test: $want passed" >&2
      exit 1
    fi
    grep -q "$want" <<<"$out" || {
      echo "self-test: '$want' was not reported; got: $out" >&2
      exit 1
    }
  }
  breaks 'crates/concept-graph/Cargo.toml is not on the open list' \
    "sed -i.bak 's/^license.workspace = true/license = \"$DUAL\"/' crates/concept-graph/Cargo.toml && rm crates/concept-graph/Cargo.toml.bak"
  breaks 'stale licence claim at app/lib.rs' \
    "printf '// SPDX-License-Identifier: $DUAL\n' >app/lib.rs"
  breaks 'crates/loinc/src/lib.rs:1 names BUSL-1.1' \
    "printf '// SPDX-License-Identifier: BUSL-1.1\n' >crates/loinc/src/lib.rs"
  breaks 'crates/loinc has no LICENSE-MIT' 'git rm -q -f crates/loinc/LICENSE-MIT'
  breaks 'crates/rf2 still ships a LICENSE' "printf 'x\n' >crates/rf2/LICENSE"
  breaks 'crates/icd11/Cargo.toml does not say license' \
    "printf '[package]\nname = \"icd11\"\nlicense = \"Apache-2.0\"\ninclude = [\"LICENSE-MIT\", \"LICENSE-APACHE\"]\n' >crates/icd11/Cargo.toml"
  breaks 'deny.toml grants BUSL-1.1 to the open crate loinc' \
    "printf '  { allow = [\"BUSL-1.1\"], crate = \"loinc\" },\n' >>deny.toml"
  echo "ok: licences self-test (the dual licence outside the open list, BUSL inside it, a missing licence text and a BUSL exception fail; vendored trees are skipped)"
  exit 0
fi

if [[ $# -ne 0 ]]; then
  echo "usage: $0 [--self-test]" >&2
  exit 2
fi

cd "$(dirname "$0")/../.."

fail=0
bad() {
  echo "licences: $*" >&2
  fail=1
}
is_open() {
  local name
  for name in "${OPEN[@]}"; do [[ "$name" == "$1" ]] && return 0; done
  return 1
}

excludes=()
while IFS= read -r provenance; do
  excludes+=(":(exclude)$(dirname "$provenance")/**")
done < <(git ls-files '*PROVENANCE.md')

grep -q 'Business Source License 1.1' LICENSE || bad "LICENSE is not the Business Source License 1.1"
awk '/^\[workspace\.package\]/{f=1;next} /^\[/{f=0} f && /^license = "BUSL-1\.1"$/{ok=1} END{exit !ok}' Cargo.toml \
  || bad "the root Cargo.toml [workspace.package] does not say license = \"BUSL-1.1\""

for name in "${OPEN[@]}"; do
  [[ -f "crates/$name/Cargo.toml" ]] || bad "the open list names $name, which is not a crates/* member"
done

open_paths=()
for manifest in crates/*/Cargo.toml; do
  [[ -f "$manifest" ]] || continue
  dir="$(dirname "$manifest")"
  name="$(awk -F'"' '/^\[package\]/{p=1} p && /^name = /{print $2; exit}' "$manifest")"
  if is_open "$name"; then
    open_paths+=(":(exclude)$dir/**")
    grep -qx "license = \"$DUAL\"" "$manifest" || bad "$manifest does not say license = \"$DUAL\""
    grep -q 'Cadasto B\.V\.' "$dir/LICENSE-MIT" 2>/dev/null && grep -q '^MIT License' "$dir/LICENSE-MIT" \
      || bad "$dir has no LICENSE-MIT naming Cadasto B.V."
    grep -q 'Apache License' "$dir/LICENSE-APACHE" 2>/dev/null && grep -q 'Version 2.0, January 2004' "$dir/LICENSE-APACHE" \
      || bad "$dir has no LICENSE-APACHE with the Apache License 2.0 text"
    [[ ! -e "$dir/LICENSE" ]] || bad "$dir still ships a LICENSE beside its dual licence texts"
    grep -E '^include = ' "$manifest" | grep -q '"LICENSE-MIT"' && grep -E '^include = ' "$manifest" | grep -q '"LICENSE-APACHE"' \
      || bad "$manifest does not package LICENSE-MIT and LICENSE-APACHE"
    while IFS= read -r hit; do
      [[ -n "$hit" ]] || continue
      file=${hit%%:*}
      rest=${hit#*:}
      line=${rest%%:*}
      text=${rest#*:}
      id=$(sed -E 's/.*SPDX-License-Identifier:[[:space:]]*//; s/[[:space:]]*(-->|\*\/)[[:space:]]*$//; s/[[:space:]]+$//' <<<"$text")
      [[ "$id" == "$DUAL" ]] || bad "$file:$line names $id, not $DUAL"
    done < <(git grep -nE '^[[:space:]]*(//|#|<!--|/\*|\*)[[:space:]]*SPDX-License-Identifier:' -- "$dir" ${excludes[@]+"${excludes[@]}"} || true)
    if grep -qE "crate = \"$name\"" deny.toml && grep -E "crate = \"$name\"" deny.toml | grep -q 'BUSL-1\.1'; then
      bad "deny.toml grants BUSL-1.1 to the open crate $name"
    fi
  else
    grep -qx 'license.workspace = true' "$manifest" \
      || bad "$manifest is not on the open list and does not inherit the workspace licence"
    for text in LICENSE-MIT LICENSE-APACHE; do
      [[ ! -e "$dir/$text" ]] || bad "$dir ships $text but is not on the open list"
    done
  fi
done

# Outside the open crates no first-party file claims MIT or Apache-2.0.
while IFS= read -r hit; do
  [[ -n "$hit" ]] || continue
  case "$hit" in
    crates/*/Cargo.toml:*) bad "${hit%%:*} is not on the open list but claims MIT or Apache-2.0" ;;
    *) bad "stale licence claim at $hit" ;;
  esac
done < <(git grep -n -E 'SPDX-License-Identifier: (MIT|Apache-2\.0)|License-MIT|License-Apache|^license = ".*(MIT|Apache-2\.0)|^license: (MIT|Apache-2\.0)|image\.licenses="?(MIT|Apache)' \
  -- . ':!scripts/checks/licences.sh' ':!website/book/mermaid.min.js' ':!CHANGELOG.md' \
  ${excludes[@]+"${excludes[@]}"} ${open_paths[@]+"${open_paths[@]}"} || true)

if [[ $fail -ne 0 ]]; then
  exit 1
fi
echo "licences: ${#OPEN[@]} open crates are $DUAL; everything else is BUSL-1.1"
