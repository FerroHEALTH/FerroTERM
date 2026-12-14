#!/usr/bin/env bash
# SPDX-FileCopyrightText: Cadasto B.V.
# SPDX-License-Identifier: BUSL-1.1
# Installs the browser the console's journeys drive, Chrome for Testing and
# its matching chromedriver, at the release docs/VERSIONS.md pins (the one the
# `ui-e2e` job of ci.yml installs), each zip checked against its pinned SHA-256
# before it is unpacked (no specification governs this: our own design).
#
# The download URLs come from the Chrome for Testing JSON API, for the one
# pinned version and this platform. scripts/checks/versions.sh holds the
# version below to docs/VERSIONS.md and to the chrome-version of ci.yml.
# scripts/ui-e2e.sh runs this into target/journey-tools when neither
# FERROTERM_UI_E2E_CHROMEDRIVER nor PATH names a chromedriver.
#
# Usage:
#   scripts/release/journey-tools.sh DIR   install both into DIR, as
#                                          DIR/chrome-<platform>/ and
#                                          DIR/chromedriver-<platform>/
#   scripts/release/journey-tools.sh --paths DIR
#                                          print the chromedriver and the
#                                          Chrome binary DIR holds, one per
#                                          line, for this platform
set -Eeuo pipefail

chrome_version="159.0.8154.59"
chrome_linux64_sha256="90a50ae501264dcba9ebacf3986475a8ca4fc42c455d06e431da85bea4cca423"
chrome_mac_arm64_sha256="f5ee4cd641f1c3b0b15ec3f5126881fc08a9bf61a35c84b869379c842b6da0b4"
chromedriver_linux64_sha256="2c0b1f0fb3d0cbbdbb53616616c28826126e50edf83ef6f52f2688278f8c5c17"
chromedriver_mac_arm64_sha256="18a07cb9cc5585c70dd4fabd5b490825a74e43b73f49fda4e7881956a3d1da07"

api="https://googlechromelabs.github.io/chrome-for-testing/known-good-versions-with-downloads.json"

die() {
  echo "journey-tools: $*" >&2
  exit 1
}

# Prints the SHA-256 of FILE, with the tool the platform has.
digest_of() {
  local file="$1"
  if command -v sha256sum > /dev/null; then
    sha256sum "$file" | cut -d' ' -f1
  else
    shasum -a 256 "$file" | cut -d' ' -f1
  fi
}

# Checks FILE against the SHA-256 DIGEST.
verify() {
  local file="$1" digest="$2" found
  found="$(digest_of "$file")"
  [[ "$found" = "$digest" ]] || die "$file has SHA-256 $found, the pin is $digest"
}

# Downloads URL into FILE.
fetch() {
  local url="$1" file="$2"
  curl --fail --silent --show-error --location --retry 3 --output "$file" "$url"
}

# Prints the URL the API lists for the pinned version of PRODUCT (chrome or
# chromedriver) on PLATFORM, from the API answer in FILE.
url_of() {
  local product="$1" platform="$2" file="$3"
  jq -r --arg version "$chrome_version" --arg product "$product" --arg platform "$platform" \
    '.versions[] | select(.version == $version) | .downloads[$product][]?
      | select(.platform == $platform) | .url' "$file"
}

# Fetches PRODUCT for PLATFORM into DIR, checks it against DIGEST, and
# unpacks it, replacing an earlier copy.
install_one() {
  local product="$1" platform="$2" digest="$3" dir="$4" url zip
  url="$(url_of "$product" "$platform" "$dir/download/versions.json")"
  [[ -n "$url" ]] || die "the Chrome for Testing API lists no $product $chrome_version for $platform"
  zip="$dir/download/$product-$platform.zip"
  fetch "$url" "$zip"
  verify "$zip" "$digest"
  rm -rf "${dir:?}/$product-$platform"
  unzip -q "$zip" -d "$dir"
}

# Prints this platform's name in the API and the two binaries under DIR.
platform_paths() {
  local dir="$1"
  case "$(uname -s)-$(uname -m)" in
    Linux-x86_64)
      printf '%s\n%s\n%s\n' linux64 "$dir/chromedriver-linux64/chromedriver" "$dir/chrome-linux64/chrome"
      ;;
    Darwin-arm64)
      printf '%s\n%s\n%s\n' mac-arm64 "$dir/chromedriver-mac-arm64/chromedriver" \
        "$dir/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing"
      ;;
    *) die "no pinned digest for $(uname -s) $(uname -m); install Chrome for Testing $chrome_version by hand" ;;
  esac
}

install() {
  local dir="$1" platform chrome_sha driver_sha driver chrome said paths
  paths="$(platform_paths "$dir")"
  platform="$(sed -n 1p <<<"$paths")"
  driver="$(sed -n 2p <<<"$paths")"
  chrome="$(sed -n 3p <<<"$paths")"
  case "$platform" in
    linux64)
      chrome_sha="$chrome_linux64_sha256"
      driver_sha="$chromedriver_linux64_sha256"
      ;;
    *)
      chrome_sha="$chrome_mac_arm64_sha256"
      driver_sha="$chromedriver_mac_arm64_sha256"
      ;;
  esac
  command -v jq > /dev/null || die "jq reads the Chrome for Testing API; install it first"
  command -v unzip > /dev/null || die "unzip unpacks the downloads; install it first"
  mkdir -p "$dir/download"
  fetch "$api" "$dir/download/versions.json"
  install_one chrome "$platform" "$chrome_sha" "$dir"
  install_one chromedriver "$platform" "$driver_sha" "$dir"
  said="$("$driver" --version)"
  case "$said" in
    *"ChromeDriver $chrome_version "*) ;;
    *) die "the unpacked chromedriver says '$said', not $chrome_version" ;;
  esac
  [[ -x "$chrome" ]] || die "the Chrome zip holds no $chrome"
  echo "journey-tools: Chrome for Testing and chromedriver $chrome_version are in $dir"
}

case "${1:-}" in
  --paths)
    [[ $# -eq 2 ]] || { echo "usage: scripts/release/journey-tools.sh --paths DIR" >&2; exit 2; }
    platform_paths "$2" | sed 1d
    ;;
  "" | -*)
    echo "usage: scripts/release/journey-tools.sh DIR | --paths DIR" >&2
    exit 2
    ;;
  *)
    mkdir -p "$1"
    install "$(cd "$1" && pwd)"
    ;;
esac
