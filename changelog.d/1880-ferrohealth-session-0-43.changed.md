- The console builds on `ferrohealth-session` 0.43.0 and
  `ferrohealth-smart` 0.45.0. A code exchange the provider refuses with
  `invalid_grant` now ends the sign-in as refused (401) and offers a fresh
  sign-in, where it named the provider as failing (502) (RFC 6749 §5.2,
  RFC 7636 §4.6); the console still lands on the refused sign-in page.
  The console also answers `GET /launch`, the SMART App Launch 2.2.0 EHR
  launch, and refuses every launch, since it configures no `[oidc.launch]`.
