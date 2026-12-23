- Caddy runs as an ordinary user without a capability in the HTTPS overlay
  (#2018). Its certificates live in a new volume, `caddy-state`, because the
  old one belongs to root. At the first start Caddy obtains them again; on
  localhost its CA is a new one, so export and trust its certificate again.
  Nothing reads the old volume any more. It holds the private keys of the old
  certificates, so remove it once the new start works: `docker volume ls`
  names it, `<project>_caddy-data`, and `docker volume rm` removes it.
