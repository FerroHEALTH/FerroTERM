#!/usr/bin/env bash
# SPDX-FileCopyrightText: Cadasto B.V.
# SPDX-License-Identifier: BUSL-1.1
#
# The SemVer judge of the published crates (.claude/rules/crates-publishing.md,
# #1208): cargo-semver-checks compares each crate's public API with a baseline
# and refuses a breaking change that the version does not answer with a minor
# bump while the line is 0.x (0.1.148 to 0.2.0), the rule of The Cargo Book,
# "SemVer Compatibility" (https://doc.rust-lang.org/cargo/reference/semver.html).
# A public dependency (scripts/checks/lib/public-deps.sh) moved to another
# compatibility line breaks a crate where the judge cannot see it, so a crate
# that stays on its line while one moves is refused too. Two passes judge each
# crate: the judge's default feature selection, and --only-explicit-features,
# what a dependent built with default-features = false compiles against. The
# judge runs every lint (`--release-type patch`) and names the level the
# change needs; the step from the baseline must reach it. No
# specification governs where the judge runs: our own design.
# crate-version-guard.sh names the crates to judge on a pull request and in the
# merge queue, against the target branch, and the release plan judges every
# crate it publishes against crates.io (scripts/release/publish-crates.sh
# semver).
#
#   semver.sh [--baseline-rev <rev>] [<crate>...]
#       Judge the named crates, or the published list, against <rev> or,
#       without it, against each crate's newest release on crates.io. A crate
#       whose version at <rev> is above its newest release is judged against
#       the release, since the line steps once per publish and its change is
#       part of the step the next publish carries. A crate at its baseline's
#       version, or new since it, is left out.
#   semver.sh --self-test
#       Check which baseline a crate is judged against, the level of a step,
#       the level read from the judge's summary and the step verdict.
#   semver.sh --pin
#       Print the cargo-semver-checks version docs/VERSIONS.md pins.
#
# The installed cargo-semver-checks must be the pinned version. Exit 0 when
# every crate's version answers its change, 1 when one does not, 2 on a usage
# or setup error.
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$root"
# shellcheck disable=SC1091 # shellcheck is not run with -x; the library is checked on its own
. scripts/checks/lib/public-deps.sh

usage() {
  echo "usage: semver.sh [--baseline-rev <rev>] [<crate>...] | --pin" >&2
  exit 2
}

# The Pin cell of the cargo-semver-checks row, its backticks stripped.
pin="$(awk -F'|' '{ k = $2; gsub(/[` ]/, "", k) } k == "cargo-semver-checks" { v = $3; gsub(/[^0-9.]/, "", v); print v; exit }' docs/VERSIONS.md)"
if [[ -z "$pin" ]]; then
  echo "semver: docs/VERSIONS.md pins no cargo-semver-checks version" >&2
  exit 2
fi
# Which baseline a crate at version $1 at the revision, with newest release
# $2, is judged against: `release` when the revision holds an unpublished
# version above the release, else `rev`.
baseline_kind() {
  local at_rev="$1" released="$2"
  if [[ -n "$released" ]] && [[ "$at_rev" != "$released" ]] &&
    [[ "$(printf '%s\n%s\n' "$at_rev" "$released" | sort -V | tail -n 1)" == "$at_rev" ]]; then
    echo release
  else
    echo rev
  fi
}
# The level of the step from $1 to $2 as cargo-semver-checks names it under
# The Cargo Book's rule: major when the left-most non-zero component moves,
# minor when the next one does, patch otherwise, and none for no step.
step_level() {
  local from="$1" to="$2" a1 a2 a3 b1 b2 b3
  IFS=. read -r a1 a2 a3 <<<"$from"
  IFS=. read -r b1 b2 b3 <<<"$to"
  if [[ "$a1" != "$b1" ]]; then
    echo major
  elif [[ "$a2" != "$b2" ]]; then
    if [[ "$b1" == 0 ]]; then echo major; else echo minor; fi
  elif [[ "$a3" != "$b3" ]]; then
    if [[ "$b1" == 0 ]] && [[ "$b2" == 0 ]]; then
      echo major
    elif [[ "$b1" == 0 ]]; then
      echo minor
    else
      echo patch
    fi
  else
    echo none
  fi
}

# The order of a level: a patch step answers what needs none.
rank() {
  case "$1" in
    none | patch) echo 0 ;;
    minor) echo 1 ;;
    major) echo 2 ;;
    *) return 1 ;;
  esac
}

# The level the judge's output on stdin says the change needs (none, minor or
# major); empty when it printed no summary. The judge runs with
# `--release-type patch`, so its summary names the highest level a failed lint
# requires: a run classified by the version step alone skips every lint the
# step answers, and a minor step on 0.x skips them all.
judged_level() {
  awk '
    { gsub(/\033\[[0-9;]*m/, "") }
    $1 == "Summary" {
      if ($0 ~ /requires new major version/) level = "major"
      else if ($0 ~ /requires new minor version/) level = "minor"
      else level = "none"
    }
    END { if (level != "") print level }
  '
}

# The verdict on crate $1 stepping from $2 to $3 when the judge found the
# change needs level $4: the step must reach that level.
step_verdict() {
  local crate="$1" previous="$2" current="$3" needed="$4" step
  step="$(step_level "$previous" "$current")"
  if [[ "$(rank "$needed")" -gt "$(rank "$step")" ]]; then
    echo "::error::semver: $crate $previous -> $current is a $step-level step and its change needs $needed; a breaking change bumps the minor while the crate is 0.x (.claude/rules/crates-publishing.md)." >&2
    return 1
  fi
  echo "semver: $crate $previous -> $current is a $step-level step; its change needs $needed"
}

if [[ "${1:-}" == "--self-test" ]]; then
  [[ "$#" -eq 1 ]] || usage
  failures=0
  kind() {
    local want="$1" label="$2" got
    got="$(baseline_kind "$3" "$4")"
    if [[ "$got" != "$want" ]]; then
      echo "semver: self-test: $label: $got, wanted $want" >&2
      failures=$((failures + 1))
    fi
  }
  kind rev "a branch at its newest release" 0.1.3 0.1.3
  kind release "a branch holding an unpublished patch" 0.1.4 0.1.3
  kind release "a branch holding an unpublished minor" 0.2.0 0.1.3
  kind rev "a crate with no release" 0.1.0 ""
  kind rev "a branch below its newest release" 0.1.2 0.1.3

  # The level of a step, cargo-semver-checks' names under The Cargo Book.
  level() {
    local want="$1" from="$2" to="$3" got
    got="$(step_level "$from" "$to")"
    if [[ "$got" != "$want" ]]; then
      echo "semver: self-test: step $from -> $to: $got, wanted $want" >&2
      failures=$((failures + 1))
    fi
  }
  level minor 0.1.3 0.1.4
  level major 0.1.3 0.2.0
  level major 0.0.3 0.0.4
  level patch 1.2.3 1.2.4
  level minor 1.2.3 1.3.0
  level major 1.2.3 2.0.0
  level none 0.1.3 0.1.3

  # The level read from the judge's summary, with its colour codes.
  judged() {
    local want="$1" label="$2" summary="$3" got
    got="$(printf '%b\n' "$summary" | judged_level)"
    if [[ "$got" != "$want" ]]; then
      echo "semver: self-test: judged $label: '$got', wanted '$want'" >&2
      failures=$((failures + 1))
    fi
  }
  judged major "a major lint failed" '     Checked [   0.1s] 260 checks: 259 pass, 1 fail, 0 warn, 0 skip\n\n     Summary semver requires new major version: 1 major and 0 minor checks failed'
  judged minor "a minor lint failed" '     Summary semver requires new minor version: 0 major and 1 minor checks failed'
  judged none "every lint passed" '     \033[1;32mSummary\033[0m no semver update required'
  judged "" "no summary" 'error: failed to build rustdoc for crate demo'

  # The verdict on a step against the level the judge found.
  verdict() {
    local want="$1" label="$2" from="$3" to="$4" judged_as="$5" got=0
    step_verdict demo "$from" "$to" "$judged_as" > /dev/null 2>&1 || got=1
    if [[ "$got" -ne "$want" ]]; then
      echo "semver: self-test: verdict $label: exit $got, wanted $want" >&2
      failures=$((failures + 1))
    fi
  }
  verdict 1 "a break on a patch step" 0.1.3 0.1.4 major
  verdict 0 "a break on a minor step" 0.1.3 0.2.0 major
  verdict 0 "a break on a 0.0.z step" 0.0.3 0.0.4 major
  verdict 1 "a break at the released version" 0.1.3 0.1.3 major
  verdict 0 "a minor-level change on a patch step" 0.1.3 0.1.4 minor
  verdict 1 "a minor-level change at the released version" 0.1.3 0.1.3 minor
  verdict 0 "no change at the released version" 0.1.3 0.1.3 none
  verdict 0 "no change on a minor step" 0.1.3 0.2.0 none
  verdict 1 "a break on a patch step past 1.0" 1.2.3 1.2.4 major
  verdict 1 "a minor-level change on a patch step past 1.0" 1.2.3 1.2.4 minor
  [[ "$failures" -eq 0 ]] || exit 1
  echo "semver: self-test passed"
  exit 0
fi
if [[ "${1:-}" == "--pin" ]]; then
  [[ "$#" -eq 1 ]] || usage
  echo "$pin"
  exit 0
fi

baseline_rev=""
if [[ "${1:-}" == "--baseline-rev" ]]; then
  [[ "$#" -ge 2 ]] || usage
  baseline_rev="$2"
  shift 2
fi

if ! installed="$(cargo semver-checks --version 2>/dev/null)"; then
  echo "semver: cargo-semver-checks is not installed; install $pin (cargo binstall cargo-semver-checks@$pin)" >&2
  exit 2
fi
if [[ "$installed" != "cargo-semver-checks $pin" ]]; then
  echo "semver: found '$installed', docs/VERSIONS.md pins $pin" >&2
  exit 2
fi

# The `[package]` table's own `version` in the manifest on stdin.
package_version() {
  awk -F'"' '/^\[package\]/{p=1; next} /^\[/{p=0} p && /^version[[:space:]]*=/{print $2; exit}'
}

# The crates.io API document at path $1 under /api/v1/crates/.
crates_io() {
  local path="$1"
  curl --proto '=https' --tlsv1.2 -sSL --fail \
    -H 'User-Agent: ferroterm-semver (scripts/checks/semver.sh)' \
    "https://crates.io/api/v1/crates/$path" 2>/dev/null
}

# The newest stable release of crate $1 on crates.io; empty when it has none.
newest_release() {
  local crate="$1"
  crates_io "$crate" | jq -r '.crate.max_stable_version // empty' || true
}

# The version crate $1 has at revision $2, or its newest stable release on
# crates.io when $2 is empty; empty when it has none.
baseline_version() {
  local crate="$1" rev="$2"
  if [[ -n "$rev" ]]; then
    git show "$rev:crates/$crate/Cargo.toml" 2>/dev/null | package_version || true
  else
    newest_release "$crate"
  fi
}

# Whether $1 and $2 share their compatibility line: the major, and the minor
# too while the major is 0 (the Cargo caret rule).
same_line() {
  local a="$1" b="$2"
  if [[ "${a%%.*}" == "0" ]]; then
    [[ "$(cut -d. -f1-2 <<<"$a")" == "$(cut -d. -f1-2 <<<"$b")" ]]
  else
    [[ "${a%%.*}" == "${b%%.*}" ]]
  fi
}

# The public dependency lines of crate $1 in the tree, at revision $2, and of
# release $2 on crates.io.
tree_lines() {
  local crate="$1"
  manifest_requirements Cargo.toml "crates/$crate/Cargo.toml" | public_lines
}
revision_lines() {
  local crate="$1" rev="$2"
  manifest_requirements <(git show "$rev:Cargo.toml") <(git show "$rev:crates/$crate/Cargo.toml") | public_lines
}
release_lines() {
  local crate="$1" release="$2"
  crates_io "$crate/$release/dependencies" |
    jq -r '.dependencies[] | select(.kind == "normal") | "\(.crate_id) \(.req)"' | public_lines
}

# The public dependencies of crate $1 that moved to another compatibility line
# since version $2 at revision $3 (or the release, when $3 is empty). Against a
# revision, the newest release on crates.io counts too while it shares the
# line of $2: a move that landed under an unpublished patch still breaks the
# consumers of that release.
moved_since() {
  local crate="$1" previous="$2" rev="$3" current published moved=""
  current="$(tree_lines "$crate")"
  if [[ -n "$rev" ]]; then
    moved="$(moved_lines "$(revision_lines "$crate" "$rev")" "$current")"
    published="$(newest_release "$crate")"
    if [[ -n "$published" ]] && ! same_line "$published" "$previous"; then published=""; fi
  else
    published="$previous"
  fi
  if [[ -z "$moved" ]] && [[ -n "$published" ]]; then
    moved="$(moved_lines "$(release_lines "$crate" "$published")" "$current")"
  fi
  echo "$moved"
}

crates=("$@")
if [[ "${#crates[@]}" -eq 0 ]]; then
  while IFS= read -r crate; do crates+=("$crate"); done < <(bash scripts/release/publish-crates.sh crates)
fi

# The baselines build in a target directory of their own, so no other cargo
# run of this checkout reads or writes them while they build.
export CARGO_TARGET_DIR="$root/target/semver"
log="$(mktemp)"
trap 'rm -f "$log"' EXIT
failed=""
for crate in "${crates[@]}"; do
  [[ -f "crates/$crate/Cargo.toml" ]] || { echo "semver: no crate crates/$crate" >&2; exit 2; }
  current="$(package_version < "crates/$crate/Cargo.toml")"
  rev="$baseline_rev"
  against="${rev:-crates.io}"
  previous="$(baseline_version "$crate" "$rev")"
  if [[ -n "$rev" ]] && [[ -n "$previous" ]]; then
    released="$(newest_release "$crate")"
    if [[ "$(baseline_kind "$previous" "$released")" == release ]]; then
      echo "semver: $crate is at the unpublished $previous at $rev; judging against its release $released"
      rev=""
      against="crates.io"
      previous="$released"
    fi
  fi
  if [[ -z "$previous" ]]; then
    echo "semver: $crate has no release at $against to compare with"
    continue
  fi
  if [[ "$previous" == "$current" ]]; then
    echo "semver: $crate is at $current at $against too, nothing to judge"
    continue
  fi
  echo "semver: $crate $previous -> $current against $against"
  # `--release-type patch` makes the judge run every lint and name the level
  # the change needs; step_verdict then holds the step to it.
  args=(check-release --package "$crate" --release-type patch --color never)
  [[ -z "$rev" ]] || args+=(--baseline-rev "$rev")
  needed=none
  for pass in default --only-explicit-features; do
    status=0
    if [[ "$pass" == default ]]; then
      cargo semver-checks "${args[@]}" > "$log" 2>&1 || status=$?
    else
      cargo semver-checks "${args[@]}" "$pass" > "$log" 2>&1 || status=$?
    fi
    cat "$log"
    # Only a summary the judge printed counts as a judgement; a build that
    # fails, or a failure with no failed lint, is named apart from a break.
    level="$(judged_level < "$log")"
    if [[ -z "$level" ]] || { [[ "$status" -ne 0 ]] && [[ "$level" == none ]]; }; then
      echo "::error::semver: cargo-semver-checks could not judge $crate $current against $previous ($pass features, exit $status); see its output above." >&2
      failed="$failed $crate"
      continue 2
    fi
    echo "semver: $crate on $pass features needs $level"
    [[ "$(rank "$level")" -le "$(rank "$needed")" ]] || needed="$level"
  done
  if ! step_verdict "$crate" "$previous" "$current" "$needed"; then
    failed="$failed $crate"
    continue
  fi
  moved="$(moved_since "$crate" "$previous" "$rev")"
  if [[ -n "$moved" ]] && same_line "$previous" "$current"; then
    echo "::error::semver: $crate moves from $previous to $current while a public dependency moves to another compatibility line ($moved); that breaks its consumers, so it bumps the minor (.claude/rules/crates-publishing.md)." >&2
    failed="$failed $crate"
  fi
done

if [[ -n "$failed" ]]; then
  echo "semver: refused:$failed" >&2
  exit 1
fi
echo "semver: every judged version answers its change"
