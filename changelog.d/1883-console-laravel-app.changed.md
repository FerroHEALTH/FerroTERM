- The console is a Laravel for Rust app with Inertia and React pages drawn
  with FerroUI's `@ferrohealth/ui`, signed in through `ferrohealth-session`
  0.45.0. It opens on an Overview of the code systems, value sets and
  concept maps the server serves; the other pages of the approved design
  follow. Every answer carries `Cache-Control: no-store` and a nonce-based
  Content-Security-Policy, and no token reaches the browser. The listener,
  the cookie key and the log are Laravel's environment variables
  (`SERVER_HOST`, `SERVER_PORT`, `APP_URL`, `APP_KEY`, `LOG_LEVEL`); the
  console's own file is the one `FERROTERM_CONSOLE_CONFIG` names, and its
  new `[site]` section names the organisation, the reader's profile page and
  the site's other FerroHEALTH consoles. The image serves the pages' bundle
  from `/app` and takes `APP_KEY` from the environment.
