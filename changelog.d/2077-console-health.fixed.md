- The console's container becomes healthy with the quickstart's settings.
  `ferroterm-console healthcheck` asks `127.0.0.1`, and the console answered
  400 to every host but the one of `APP_URL`. `/up` now answers at any
  address.
