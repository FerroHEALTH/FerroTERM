- `$expand` answers from the expansion a value set carries when the value set
  has no compose, or its compose names a code system the server does not hold.
  The answer applies `count`, `offset`, `filter`, `activeOnly`,
  `excludeNotForUI` and `excludeNested` to the stored codes. A request the
  stored expansion cannot answer is refused with a 400 and the
  `VALUESET_STORED_EXPANSION_PARTIAL`, `_PARAMETER`, `_MISSING` or `_VERSION`
  message id. Those requests are one for only part of an expansion, one that
  leaves out or contradicts what the expansion was made with, one that asks for
  content it lacks, and one that names another code system version.
