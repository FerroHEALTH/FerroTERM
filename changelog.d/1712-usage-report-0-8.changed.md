- The FerroPULSE usage report speaks TLS 1.3 alone by default, with
  X25519MLKEM768 first, where it accepted TLS 1.2 as well
  (`ferrohealth-usage-report` 0.8.0); the post-quantum inventory listed it
  as TLS 1.3 before this was true. `usage_report.min_version = "1.2"`
  lowers the minimum.
