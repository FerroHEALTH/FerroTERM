#!/usr/bin/env bash
# SPDX-FileCopyrightText: Cadasto B.V.
# SPDX-License-Identifier: BUSL-1.1
#
# https.sh: the quickstart behind Caddy, checked end to end (no
# specification governs this: our own design).
#
#   CONSOLE_BINARY=<static ferroterm-console> scripts/quickstart/https.sh
#
# It starts compose.yaml with compose.caddy.yaml on localhost, with Caddy's
# own CA and the console image built from CONSOLE_BINARY and the pages under
# app/ferroterm-console/public/, and checks what the book's page promises:
# the console and the FHIR roots answer over HTTPS, the plain ports are
# closed, http goes on to https, the console's cookies are Secure, a refused
# form goes back to its own page over https, and neither log names an
# address. The server image is the published one. It needs docker with
# compose, curl, jq and openssl, no index/, secrets/ or dist/ directory in
# the checkout, and ports 80 and 443 free. It writes its logs to LANE_DIR.

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
: "${CONSOLE_BINARY:?the static ferroterm-console binary}" "${LANE_DIR:?the run directory}"
binary="$(realpath "$CONSOLE_BINARY")"
mkdir -p "$LANE_DIR"
cd "$root"

fail() {
  echo "https: $*" >&2
  exit 1
}

for made in index secrets dist; do
  [[ -e "$made" ]] && fail "a $made/ directory exists in the checkout; this run makes its own"
done
case "$(uname -m)" in
  x86_64) arch=amd64 ;;
  aarch64 | arm64) arch=arm64 ;;
  *) fail "no image architecture for $(uname -m)" ;;
esac

readonly IMAGE=ghcr.io/ferrohealth/ferroterm-console:https-check
cat > "$LANE_DIR/console-image.yaml" << YAML
services:
  console:
    image: $IMAGE
YAML
compose=(docker compose -f compose.yaml -f compose.caddy.yaml -f "$LANE_DIR/console-image.yaml")
# A check is a throwaway run, never an installation, so it sends no report.
export FERROTERM__USAGE_REPORT__ENABLED=false

OLD_VOLUME=""
cleanup() {
  "${compose[@]}" logs --no-color > "$LANE_DIR/compose.log" 2>&1 || true
  "${compose[@]}" down --volumes --remove-orphans > /dev/null 2>&1 || true
  [[ -z "$OLD_VOLUME" ]] || docker volume rm "$OLD_VOLUME" > /dev/null 2>&1 || true
  rm -rf "$root/index" "$root/secrets" "$root/dist"
}
trap cleanup EXIT

staged="dist/console/linux_$arch"
mkdir -p "$staged/resources" index secrets
install -m 0755 "$binary" "$staged/ferroterm-console"
[[ -f app/ferroterm-console/public/build/manifest.json ]] || fail "the console's pages are not built"
cp -R app/ferroterm-console/public "$staged/public"
cp -R app/ferroterm-console/resources/views "$staged/resources/views"
docker build --quiet -f docker/console/Dockerfile -t "$IMAGE" . > /dev/null
printf 'APP_KEY=base64:%s\n' "$(openssl rand -base64 32)" > secrets/console.env
openssl rand -hex 16 > secrets/console_oidc_client_secret
chmod 0644 secrets/console_oidc_client_secret

# The volume an overlay up to 0.7.9 leaves behind, which belongs to root.
caddy_image="$("${compose[@]}" config --format json | jq -r '.services.caddy.image')"
OLD_VOLUME="$("${compose[@]}" config --format json | jq -r '.name')_caddy-data"
docker volume create "$OLD_VOLUME" > /dev/null
docker run --rm --user 0:0 --network none -v "$OLD_VOLUME:/data" --entrypoint sh "$caddy_image" \
  -c 'mkdir -p /data/caddy/pki && chown -R 0:0 /data && chmod -R 0700 /data/caddy' ||
  fail "the volume of an older overlay could not be made"
docker run --rm --user 65532:65532 --network none -v "$OLD_VOLUME:/data" --entrypoint sh "$caddy_image" \
  -c 'test ! -w /data/caddy' ||
  fail "an ordinary user can write the volume of an older overlay"

"${compose[@]}" up --detach --quiet-pull > "$LANE_DIR/up.log" 2>&1 ||
  fail "the quickstart did not come up behind Caddy ($LANE_DIR/up.log)"
answers() {
  local url="$1"
  for _ in $(seq 1 60); do
    curl -fsS -o /dev/null "$url" 2> /dev/null && return 0
    sleep 2
  done
  return 1
}
for _ in $(seq 1 30); do
  "${compose[@]}" cp caddy:/data/caddy/pki/authorities/local/root.crt "$LANE_DIR/root.crt" \
    > /dev/null 2>&1 && break
  sleep 2
done
[[ -s "$LANE_DIR/root.crt" ]] || fail "Caddy made no CA for localhost"
export CURL_CA_BUNDLE="$LANE_DIR/root.crt"

answers https://localhost/up || fail "the console did not answer over HTTPS ($LANE_DIR/compose.log)"
stated="$(curl -fsS 'https://localhost/r4b/metadata?mode=terminology' | jq -r '.implementation.url // empty')"
[[ "$stated" = https://localhost/r4b ]] || fail "the server states its FHIR root as '$stated'"
echo "https: the console and the FHIR roots answer over HTTPS"
[[ "$("${compose[@]}" exec -T caddy id -u)" = 65532 ]] || fail "Caddy does not run as an ordinary user"
echo "https: Caddy starts as an ordinary user beside the root-owned volume of an older overlay"

for closed in 8080 3000; do
  status=0
  curl -s -o /dev/null --max-time 5 "http://localhost:$closed/" || status=$?
  # NOTE: curl's manual, EXIT CODES: 7, "Failed to connect to host".
  [[ "$status" -eq 7 ]] || fail "port $closed is open beside Caddy (curl exit $status)"
done
[[ "$(curl -sS -o /dev/null -w '%{redirect_url}' http://localhost/help)" = https://localhost/help ]] ||
  fail "Caddy does not send http to https"
echo "https: no plain port is open, and http goes on to https"

# A form the console refuses, sent as a browser on its Preferences page sends it.
jar="$LANE_DIR/cookies.txt"
curl -fsS -c "$jar" -D "$LANE_DIR/page.txt" -o "$LANE_DIR/page.html" https://localhost/preferences
# A page with no content is a 200 too, so the page object says which page it is.
grep -qF '"component":"Preferences"' "$LANE_DIR/page.html" || fail "the console did not draw its Preferences page"
grep -i '^set-cookie:' "$LANE_DIR/page.txt" > "$LANE_DIR/set.txt" || fail "the page set no cookie"
! grep -viE '; *secure' "$LANE_DIR/set.txt" || fail "a cookie of the console is not Secure"
back="$(curl -sS -b "$jar" -o /dev/null -w '%{redirect_url}' -X PUT \
  -H 'Sec-Fetch-Site: same-origin' -H 'X-Inertia: true' -H 'Content-Type: application/json' \
  -H 'Referer: https://localhost/preferences' -d '{"density":"invented"}' \
  'https://localhost/preferences?ferroterm-check=named-in-the-address')"
[[ "$back" = https://localhost/preferences ]] || fail "a refused form went to '$back'"
echo "https: a refused form goes back to its own page over HTTPS"

for service in caddy console; do
  "${compose[@]}" logs --no-color --no-log-prefix "$service" > "$LANE_DIR/$service.log" 2>&1
  ! grep -q 'named-in-the-address' "$LANE_DIR/$service.log" ||
    fail "the log of $service names an address ($LANE_DIR/$service.log)"
done
grep -qF '"route":"/preferences"' "$LANE_DIR/console.log" || fail "the console logged no line for the form"
echo "https: no log names an address"
