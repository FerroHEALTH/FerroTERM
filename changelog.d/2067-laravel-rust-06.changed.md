- The console runs on laravel-rust 0.6.0 and `@ferrohealth/ui` 0.36.3.
- The console believes `X-Forwarded-For` and `X-Forwarded-Proto` of a trusted
  proxy and no other forwarded header. A proxy that passes a client's
  `X-Forwarded-Host` along no longer lets the client choose the host of a
  redirect.
- The code system editor marks every row that repeats a code, where it marked
  only the later ones.
