- **Breaking:** the Caddy overlay `compose.caddy.yaml`, with its
  `Caddyfile`, takes the place of the `proxied` profile in `compose.yaml`
  (#2005). It serves the console and the FHIR roots over HTTPS on one host
  name, and Caddy is the only service with a published port. Start it with
  `docker compose -f compose.yaml -f compose.caddy.yaml up`, and set
  `FERROTERM_HOST` and `FERROTERM_BIND_HOST` where you set
  `FERROTERM_DOMAIN`.
