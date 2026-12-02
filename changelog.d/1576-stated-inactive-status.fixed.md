- `$validate-code` on a `CodeSystem` concept that states `status = inactive`
  now returns `status = inactive` beside `inactive = true`, as the
  tx-ecosystem IG asks (§223). A concept made inactive only by
  `inactive = true` or a past `retirementDate` states no status and still
  returns none.
