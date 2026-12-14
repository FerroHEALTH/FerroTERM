- `[server] compression_level`, the level gzip and Brotli compress a
  response at, 1 (fastest) to 9 (smallest), 3 by default
  (`ferrohealth-server` 0.17.0). Responses were compressed at gzip 6 and
  Brotli 4 before; a level outside 1 to 9 is refused at startup.
