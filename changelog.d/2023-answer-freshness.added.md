- An answer to a `GET` of `$translate`, `$lookup`, `$validate-code`,
  `$subsumes` and `$expand` says how long it holds, with `Cache-Control` and
  an `ETag`, and `If-None-Match` answers `304` without running the operation
  (#2023). `terminology.answer_max_age` sets the time, five minutes by
  default. It is also how long an old answer can live after a reload; without
  a stated time a proxy could choose one of its own. Every other read says
  `no-cache`, and a refusal `no-store`.
