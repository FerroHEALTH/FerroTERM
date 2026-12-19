- The sync service answers its runtime settings on `GET /settings`: the
  activation, the schedule and its time zone, the retention, the webhook
  (its scheme, host and port alone) and each source's subscription, each
  with where its value comes from (`default`, `file`, `environment`, `set`
  or `runtime`). `PATCH /settings` changes them with a JSON Merge Patch
  (`application/merge-patch+json`, RFC 7396) without a restart: a new
  schedule plans the next run at once, and the next run reads the rest. A
  key the deployment's file, a variable or `--set` sets is refused
  (`setting-fixed`), and the changed values survive a restart in
  `settings.json` beside the state file. Each change is an event on the
  audit trail.
