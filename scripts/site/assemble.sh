#!/usr/bin/env bash
# SPDX-FileCopyrightText: Cadasto B.V.
# SPDX-License-Identifier: BUSL-1.1
# assemble.sh: the site as GitHub Pages serves it, into one directory.
#
#   scripts/site/assemble.sh OUT
#
# The site is its own pages at the root and the mdBook under /docs/ (book.toml
# sets site-url = "/docs/"), both drawn with @ferrohealth/site, the package
# website/package.json pins:
#
#   * the release and its day are read again into website/site/figures.json. The
#     committed file holds real values, so an assembly without a network or a
#     token still makes a true page that is as old as the checkout. Set
#     FERRO_OFFLINE=1 to leave the file as it is.
#   * the conformance badges of this checkout, which the home page reads and
#     the site serves under /conformance/ (scripts/checks/conformance-badges.sh).
#   * the pages of website/site/, with the files of website/site/public/.
#   * the book, built from a staged copy with the package's theme, so the
#     repository keeps no second copy of it.
#
# The brand directory reaches the site root, where the pages and the book's
# theme address the marks and the favicons. The assembled site is then checked,
# and every address it has promised (website/site/addresses.txt) with it. No
# specification governs the assembly: our own design.
set -euo pipefail
cd "$(dirname "$0")/../.."

readonly OUT="${1:?usage: $0 OUT}"
readonly SITE=website/site
readonly TOOL=website/node_modules/.bin/ferrohealth-site

if [[ ! -x "$TOOL" ]]; then
  echo "assemble: run 'npm ci --prefix website --ignore-scripts' first" >&2
  exit 1
fi

rm -rf "${OUT:?}"
mkdir -p "$OUT/assets"

[[ "${FERRO_OFFLINE:-}" = 1 ]] || "$TOOL" figures "$SITE"
scripts/checks/conformance-badges.sh "$SITE/generated/conformance"
"$TOOL" build "$SITE" "$OUT"
cp -R "$SITE/generated/conformance" "$OUT/conformance"
cp -R assets/brand "$OUT/assets/"

# The staged copy keeps its place under the root, because its changelog page
# includes CHANGELOG.md from there. mdBook only logs an include it cannot
# read, so an error in its log fails the assembly.
stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT
book="$stage/website/book"
mkdir -p "$book"
cp CHANGELOG.md "$stage/"
cp -R website/book/. "$book/"
"$TOOL" book "$SITE" "$book/theme" ../../assets/brand/ferroterm-icon.svg
cp assets/brand/favicon.svg "$book/theme/favicon.svg"
cp assets/brand/favicon-32.png "$book/theme/favicon.png"
log="$stage/mdbook.log"
if ! mdbook build "$book" --dest-dir "$(cd "$OUT" && pwd)/docs" >"$log" 2>&1 || grep -q 'ERROR' "$log"; then
  cat "$log" >&2
  echo "assemble: mdbook did not build website/book whole" >&2
  exit 1
fi

"$TOOL" check "$SITE" "$OUT"

echo "assemble: site at $OUT"
