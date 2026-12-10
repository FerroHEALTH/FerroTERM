- A client FerroTERM builds over the rustls defaults, the console's and the
  sync service's clients and the ICD-API client of `ferroterm-build`
  included, falls back to X25519 again with a peer that lacks
  X25519MLKEM768, where rustls 0.23.48 made it agree on P-384. FerroTERM
  takes `ferrohealth-server` 0.16.5, whose `run::Run` installs the family
  provider as the rustls process default, with `ferrohealth-config` 0.5.3,
  `ferrohealth-telemetry` 0.6.4 and `ferrohealth-usage-report` 0.9.1;
  `ferroterm-build` installs the same order itself, and no manifest enables
  rustls's retired `prefer-post-quantum` feature.
