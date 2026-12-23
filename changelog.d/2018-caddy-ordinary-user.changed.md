- Caddy runs as an ordinary user without a capability in the HTTPS overlay
  (#2018). Its certificates live in a new volume, `caddy-state`. At the first
  start it obtains them again, and on localhost its CA is a new one, so export
  and trust its certificate again. The volume `caddy-data` can go.
