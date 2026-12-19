#!/usr/bin/env bash
# SPDX-FileCopyrightText: Cadasto B.V.
# SPDX-License-Identifier: BUSL-1.1
# console-screens.sh: refresh the book's console screenshots, and the root
# README's picture with them, from the screens a CI run captured.
#
#   scripts/site/console-screens.sh RUN_ID
#
# The `console` job of ci.yml draws every page of the console over the
# invented code systems and releases of e2e/fixtures and uploads the captures
# as the `console-screens` artifact, one folder per Playwright project
# (`screens/desktop`, `screens/phone`). This script downloads that artifact of
# the run RUN_ID with `gh run download` and replaces every image under
# website/book/src/images/console/ with the desktop capture of the same name,
# so the committed set is the set refreshed and no image of an earlier console
# stays. A dark capture is named <page>-dark (the `overview-dark` test draws
# the overview under `prefers-color-scheme: dark`).
#
# The root README shows the overview as a <picture>: overview-dark.png as the
# `prefers-color-scheme: dark` source and overview.png as the image. The
# script refuses a run that lacks either capture and a README whose picture
# names other files. captured.txt records the run and its commit. No
# specification governs the screenshots: our own design.
set -euo pipefail
cd "$(dirname "$0")/../.."

readonly RUN="${1:?usage: $0 RUN_ID}"
[[ "$RUN" =~ ^[0-9]+$ ]] || {
  echo "console-screens: a run id is a number: $RUN" >&2
  exit 2
}
readonly REPO="FerroHEALTH/FerroTERM"
readonly IMG=website/book/src/images/console
readonly PICTURE='<picture><source media="(prefers-color-scheme: dark)" srcset="website/book/src/images/console/overview-dark.png"><img src="website/book/src/images/console/overview.png"'

grep -qF "$PICTURE" README.md || {
  echo "console-screens: README.md shows no <picture> of $IMG/overview.png with overview-dark.png as its dark source" >&2
  exit 1
}

work="$(mktemp -d)"
trap 'rm -r -- "$work"' EXIT
gh run download "$RUN" --repo "$REPO" --name console-screens --dir "$work"
readonly SHOTS="$work/screens/desktop"
[[ -d "$SHOTS" ]] || {
  echo "console-screens: run $RUN has no desktop captures" >&2
  exit 1
}

mkdir -p "$IMG"
wanted=(overview overview-dark)
for kept in "$IMG"/*.png; do
  [[ -e "$kept" ]] || continue
  wanted+=("$(basename "$kept" .png)")
done
for page in "${wanted[@]}"; do
  [[ -f "$SHOTS/$page.png" ]] || {
    echo "console-screens: run $RUN has no desktop capture of $page" >&2
    exit 1
  }
done
find "$IMG" -maxdepth 1 -type f \( -name '*.png' -o -name 'captured.txt' \) -delete
for page in "${wanted[@]}"; do
  cp "$SHOTS/$page.png" "$IMG/$page.png"
done
sha="$(gh run view "$RUN" --repo "$REPO" --json headSha --jq .headSha)"
printf '# SPDX-FileCopyrightText: Cadasto B.V.\n# SPDX-License-Identifier: BUSL-1.1\nrun %s, commit %s\n' "$RUN" "$sha" >"$IMG/captured.txt"
echo "console-screens: $(find "$IMG" -maxdepth 1 -name '*.png' | wc -l | tr -d ' ') captures from run $RUN"
