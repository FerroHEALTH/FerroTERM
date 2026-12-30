- The console can read the client secret the quickstart's commands write on
  Linux. They wrote it as `0600`, which the console (uid 65532) could not
  open. It is now `0644` in a `./secrets` directory only you can open
  (`0700`). For files you already have, run
  `chmod 700 secrets && chmod 644 secrets/*`.
