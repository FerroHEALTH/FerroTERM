- **Breaking:** the console logs through the same log as the server. A line
  names the template of a route and no longer the path, and the log goes to
  standard output, as JSON in the image. `LOG_CHANNEL` and the framework's
  other channels are no longer read. `LOG_LEVEL`, `RUST_LOG` and
  `LOG_FORMAT` keep their meaning (#2006).
- The console runs on laravel-rust 0.5.0 (#2006).
- The book no longer promises a `[telemetry]` section in the console's file,
  which the console refuses (#2006).
